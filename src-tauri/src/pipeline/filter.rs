use crate::config::FilterConfig;
use crate::state::ChatComment;

pub fn exceeds_max_length(comment: &ChatComment, config: &FilterConfig) -> bool {
    comment.text.is_empty() || comment.text.chars().count() > config.max_length
}

pub fn matches_ng_word(comment: &ChatComment, config: &FilterConfig) -> bool {
    let text = comment.text.to_lowercase();
    config
        .ng_words
        .iter()
        .filter_map(|word| {
            let word = word.trim();
            (!word.is_empty()).then(|| word.to_lowercase())
        })
        .any(|word| text.contains(&word))
}

pub fn matches_ng_user(comment: &ChatComment, config: &FilterConfig) -> bool {
    let author_id = comment.author.id.to_lowercase();
    let author_name = comment.author.name.to_lowercase();
    config.ng_users.iter().any(|user| {
        let user = user.trim().to_lowercase();
        !user.is_empty() && (author_id == user || author_name == user)
    })
}

pub fn is_cooling_down(last_received_at: Option<i64>, received_at: i64, cooldown_ms: u64) -> bool {
    if cooldown_ms == 0 {
        return false;
    }
    match last_received_at {
        Some(last) => received_at.saturating_sub(last) < cooldown_ms as i64,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Author, MessageKind, Run};

    fn comment(text: &str, author_id: &str, received_at: i64) -> ChatComment {
        ChatComment {
            id: format!("yt:{received_at}"),
            received_at,
            author: Author {
                id: author_id.into(),
                name: "Name".into(),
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
    fn ng_word_is_a_case_insensitive_partial_match() {
        let comment = comment("これはNGです", "yt:user", 0);
        let config = FilterConfig {
            ng_words: vec!["ng".into()],
            ..FilterConfig::default()
        };
        assert!(matches_ng_word(&comment, &config));
    }

    #[test]
    fn different_kana_is_not_matched() {
        let comment = comment("シね", "yt:user", 0);
        let config = FilterConfig {
            ng_words: vec!["死ね".into()],
            ..FilterConfig::default()
        };
        assert!(!matches_ng_word(&comment, &config));
    }

    #[test]
    fn max_length_counts_characters() {
        let config = FilterConfig {
            max_length: 200,
            ..FilterConfig::default()
        };
        assert!(exceeds_max_length(
            &comment(&"あ".repeat(201), "yt:user", 0),
            &config
        ));
        assert!(!exceeds_max_length(
            &comment(&"あ".repeat(200), "yt:user", 0),
            &config
        ));
    }

    #[test]
    fn cooldown_blocks_a_second_message_inside_the_window() {
        assert!(is_cooling_down(Some(1_000), 3_999, 3_000));
        assert!(!is_cooling_down(Some(1_000), 4_000, 3_000));
    }
}
