pub mod command;
pub mod filter;

use std::sync::atomic::Ordering;

use crate::state::{AppState, Event, MessageKind};

/// Filters a normalized event. Receipt and rejection counters are updated here;
/// the caller broadcasts the returned event and records successful sends.
pub fn process(event: Event, state: &AppState) -> Option<Event> {
    match event {
        Event::Delete { id } => {
            state.tombs.lock().insert(id.clone());
            Some(Event::Delete { id })
        }
        Event::DeleteAuthor { author_id } => {
            state.banned.lock().insert(author_id.clone());
            Some(Event::DeleteAuthor { author_id })
        }
        Event::Chat(comment) => {
            state.counters.received.fetch_add(1, Ordering::Relaxed);
            let config = state.config();

            let filtered = state.tombs.lock().contains(&comment.id)
                || state.banned.lock().contains(&comment.author.id)
                || (config.filter.drop_system_messages && comment.kind == MessageKind::Membership)
                || filter::exceeds_max_length(&comment, &config.filter)
                || filter::matches_ng_word(&comment, &config.filter)
                || filter::matches_ng_user(&comment, &config.filter);

            if filtered {
                state.counters.filtered.fetch_add(1, Ordering::Relaxed);
                return None;
            }

            let cooldown = config.filter.same_user_cooldown_ms;
            if cooldown > 0 {
                let mut last_by_author = state.last_by_author.lock();
                if filter::is_cooling_down(
                    last_by_author.get(&comment.author.id).copied(),
                    comment.received_at,
                    cooldown,
                ) {
                    state.counters.filtered.fetch_add(1, Ordering::Relaxed);
                    return None;
                }
                last_by_author.insert(comment.author.id.clone(), comment.received_at);
            }

            if config.commands.enabled {
                let (_, body) = command::parse(&comment.text, &config.commands);
                if body.trim().is_empty() {
                    state.counters.filtered.fetch_add(1, Ordering::Relaxed);
                    return None;
                }
            }

            Some(Event::Chat(comment))
        }
        other => Some(other),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    use crate::config::Config;
    use crate::state::{AppState, Author, ChatComment, Event, MessageKind, Run};

    use super::*;

    fn state() -> Arc<AppState> {
        AppState::new(Config::default(), 8787)
    }

    fn comment(id: &str, text: &str, author_id: &str, received_at: i64) -> ChatComment {
        ChatComment {
            id: id.into(),
            received_at,
            author: Author {
                id: author_id.into(),
                name: "Viewer".into(),
                name_color: None,
                is_owner: false,
                is_moderator: false,
                is_member: false,
                member_months: None,
            },
            runs: vec![Run::Text { text: text.into() }],
            text: text.into(),
            superchat: None,
            membership: None,
            kind: MessageKind::Text,
        }
    }

    #[test]
    fn tombstoned_chat_is_dropped() {
        let app = state();
        app.tombs.lock().insert("yt:one".into());
        assert!(process(Event::Chat(comment("yt:one", "草", "yt:user", 1)), &app).is_none());
        assert_eq!(app.counters.received.load(Ordering::Relaxed), 1);
        assert_eq!(app.counters.filtered.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn delete_records_tombstone_and_delete_author_records_ban() {
        let app = state();
        assert!(matches!(
            process(
                Event::Delete {
                    id: "yt:one".into()
                },
                &app
            ),
            Some(Event::Delete { .. })
        ));
        assert!(app.tombs.lock().contains("yt:one"));
        assert!(matches!(
            process(
                Event::DeleteAuthor {
                    author_id: "yt:user".into()
                },
                &app
            ),
            Some(Event::DeleteAuthor { .. })
        ));
        assert!(app.banned.lock().contains("yt:user"));
    }

    #[test]
    fn membership_is_dropped_by_default() {
        let app = state();
        let mut value = comment("member", "joined", "yt:member", 1);
        value.kind = MessageKind::Membership;
        assert!(process(Event::Chat(value), &app).is_none());
    }

    #[test]
    fn ng_words_and_users_are_dropped() {
        let app = state();
        let mut next = (*app.config()).clone();
        next.filter.ng_words = vec!["NG".into()];
        next.filter.ng_users = vec!["blocked".into()];
        app.set_config(next);

        assert!(process(
            Event::Chat(comment("yt:one", "ng word", "yt:user", 1)),
            &app
        )
        .is_none());
        assert!(process(Event::Chat(comment("yt:two", "ok", "blocked", 2)), &app).is_none());
        assert!(process(Event::Chat(comment("yt:three", "ok", "yt:user", 3)), &app).is_some());
    }

    #[test]
    fn cooldown_uses_last_accepted_time_per_author() {
        let app = state();
        let mut next = (*app.config()).clone();
        next.filter.same_user_cooldown_ms = 3_000;
        app.set_config(next);

        assert!(process(
            Event::Chat(comment("yt:one", "first", "yt:user", 1_000)),
            &app
        )
        .is_some());
        assert!(process(
            Event::Chat(comment("yt:two", "second", "yt:user", 3_999)),
            &app
        )
        .is_none());
        assert!(process(
            Event::Chat(comment("yt:three", "third", "yt:user", 4_000)),
            &app
        )
        .is_some());
    }

    #[test]
    fn command_only_comment_is_dropped_but_regular_command_passes() {
        let app = state();
        let mut next = (*app.config()).clone();
        next.commands.enabled = true;
        app.set_config(next);

        assert!(process(
            Event::Chat(comment("yt:one", "/big /red", "yt:user", 1)),
            &app
        )
        .is_none());
        assert!(process(
            Event::Chat(comment("yt:two", "/big 草", "yt:user", 2)),
            &app
        )
        .is_some());
    }

    #[test]
    fn native_and_custom_emoji_only_comments_are_accepted() {
        let app = state();
        let mut next = (*app.config()).clone();
        next.commands.enabled = true;
        app.set_config(next);

        assert!(process(
            Event::Chat(comment("yt:native", "😀👍🏽", "yt:user-1", 1)),
            &app
        )
        .is_some());

        let mut custom = comment("yt:custom", ":nico:", "yt:user-2", 2);
        custom.runs = vec![Run::Emoji {
            url: "https://yt3.ggpht.com/nico.png".into(),
            label: ":nico:".into(),
        }];
        assert!(process(Event::Chat(custom), &app).is_some());
    }

    #[test]
    fn untouched_events_pass_through() {
        let app = state();
        assert!(matches!(process(Event::Clear, &app), Some(Event::Clear)));
    }
}
