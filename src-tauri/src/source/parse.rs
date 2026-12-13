use serde_json::Value;
use thiserror::Error;

use crate::state::{
    now_ms, Author, ChatComment, CommentId, Membership, MessageKind, Run, Superchat,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("marker not found: {0}")]
    Marker(String),
    #[error("JSON object is incomplete")]
    IncompleteJson,
    #[error("invalid JSON: {0}")]
    Json(String),
    #[error("missing Innertube field: {0}")]
    Missing(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum ParsedAction {
    Chat(ChatComment),
    Delete(CommentId),
    DeleteAuthor(crate::state::AuthorId),
}

pub fn extract_json_after<'a>(html: &'a str, marker: &str) -> Option<&'a str> {
    let marker_index = html.find(marker)?;
    let suffix = &html[marker_index + marker.len()..];
    let start = suffix.find('{')?;
    let candidate = &suffix[start..];
    let end = matched_brace_end(candidate)?;
    Some(&candidate[..=end])
}

fn extract_json_object_after_call<'a>(html: &'a str, marker: &str) -> Option<&'a str> {
    let mut cursor = 0;
    while let Some(relative) = html[cursor..].find(marker) {
        let argument_start = cursor + relative + marker.len();
        let suffix = &html[argument_start..];
        let object_start = suffix.find(|character: char| !character.is_whitespace())?;
        if suffix[object_start..].starts_with('{') {
            let candidate = &suffix[object_start..];
            let end = matched_brace_end(candidate)?;
            return Some(&candidate[..=end]);
        }
        cursor = argument_start;
    }
    None
}

fn matched_brace_end(value: &str) -> Option<usize> {
    let mut depth = 0_u32;
    let mut in_string = false;
    let mut escaped = false;

    for (index, character) in value.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
            continue;
        }

        match character {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn innertube_params(html: &str) -> Result<(String, String), ParseError> {
    let value = innertube_config(html)?;
    let api_key = find_string_by_key(&value, "INNERTUBE_API_KEY")
        .ok_or(ParseError::Missing("INNERTUBE_API_KEY"))?;
    let client_version = find_string_by_key(&value, "INNERTUBE_CLIENT_VERSION")
        .or_else(|| find_string_by_key(&value, "INNERTUBE_CONTEXT_CLIENT_VERSION"))
        .ok_or(ParseError::Missing("INNERTUBE_CLIENT_VERSION"))?;
    Ok((api_key.to_owned(), client_version.to_owned()))
}

pub fn innertube_context(html: &str) -> Result<Value, ParseError> {
    let value = innertube_config(html)?;
    find_value_by_key(&value, "INNERTUBE_CONTEXT")
        .cloned()
        .ok_or(ParseError::Missing("INNERTUBE_CONTEXT"))
}

fn innertube_config(html: &str) -> Result<Value, ParseError> {
    let config = extract_json_object_after_call(html, "ytcfg.set(")
        .ok_or_else(|| ParseError::Marker("ytcfg.set(".into()))?;
    serde_json::from_str::<Value>(config).map_err(|error| ParseError::Json(error.to_string()))
}

pub fn live_continuation(initial: &Value) -> Option<String> {
    find_object_by_key(initial, "liveChatRenderer")
        .and_then(continuation_from_object)
        .or_else(|| continuation_from_object(initial))
}

pub fn next_continuation(chat: &Value) -> Option<(String, u64)> {
    let continuation = find_array_by_key(chat, "continuations")?;
    for item in continuation {
        let Some((token, timeout)) = continuation_item(item) else {
            continue;
        };
        return Some((token, timeout.unwrap_or(2000)));
    }
    None
}

pub fn is_live(watch: &Value) -> Option<bool> {
    watch
        .get("videoDetails")
        .and_then(|details| details.get("isLive"))
        .and_then(Value::as_bool)
}

pub fn parse_actions(body: &Value) -> Vec<ParsedAction> {
    let mut actions = Vec::new();
    collect_actions(body, &mut actions);
    actions
}

fn collect_actions(value: &Value, actions: &mut Vec<ParsedAction>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_actions(item, actions);
            }
        }
        Value::Object(object) => {
            if let Some(renderer) = object.get("liveChatTextMessageRenderer") {
                if let Some(comment) = parse_text_renderer(renderer) {
                    actions.push(ParsedAction::Chat(comment));
                }
                return;
            }
            if let Some(renderer) = object.get("liveChatPaidMessageRenderer") {
                if let Some(comment) = parse_paid_renderer(renderer, false) {
                    actions.push(ParsedAction::Chat(comment));
                }
                return;
            }
            if let Some(renderer) = object.get("liveChatPaidStickerRenderer") {
                if let Some(comment) = parse_paid_renderer(renderer, true) {
                    actions.push(ParsedAction::Chat(comment));
                }
                return;
            }
            if let Some(renderer) = object.get("liveChatMembershipItemRenderer") {
                if let Some(comment) = parse_membership_renderer(renderer) {
                    actions.push(ParsedAction::Chat(comment));
                }
                return;
            }
            if let Some(renderer) = object.get("markChatItemAsDeletedAction") {
                if let Some(id) = renderer.get("targetItemId").and_then(Value::as_str) {
                    actions.push(ParsedAction::Delete(prefixed("yt", id)));
                }
                return;
            }
            if let Some(renderer) = object.get("markChatItemsByAuthorAsDeletedAction") {
                if let Some(id) = renderer.get("targetChannelId").and_then(Value::as_str) {
                    actions.push(ParsedAction::DeleteAuthor(prefixed("yt", id)));
                }
                return;
            }
            for child in object.values() {
                collect_actions(child, actions);
            }
        }
        _ => {}
    }
}

fn parse_text_renderer(renderer: &Value) -> Option<ChatComment> {
    let id = renderer.get("id").and_then(Value::as_str)?;
    let (author, runs, text) = parse_author_and_runs(renderer)?;
    Some(ChatComment {
        id: prefixed("yt", id),
        received_at: timestamp_ms(renderer).unwrap_or_else(now_ms),
        author,
        runs,
        text,
        superchat: None,
        membership: None,
        kind: MessageKind::Text,
    })
}

fn parse_paid_renderer(renderer: &Value, sticker: bool) -> Option<ChatComment> {
    let id = renderer.get("id").and_then(Value::as_str)?;
    let (author, mut runs, mut text) = parse_author_and_runs(renderer)?;
    if sticker {
        if let Some(sticker_url) = renderer.get("sticker").and_then(last_thumbnail_url) {
            runs = vec![Run::Emoji {
                url: sticker_url,
                label: ":sticker:".into(),
            }];
            text = ":sticker:".into();
        }
    }
    let amount_text = renderer
        .get("purchaseAmountText")
        .and_then(simple_text)
        .unwrap_or_default();
    let color = renderer
        .get("bodyBackgroundColor")
        .and_then(color_from_value)
        .unwrap_or_else(|| "#1565c0".into());
    let tier = tier_for_color(&color);
    Some(ChatComment {
        id: prefixed("yt", id),
        received_at: timestamp_ms(renderer).unwrap_or_else(now_ms),
        author,
        runs,
        text,
        superchat: Some(Superchat {
            amount_text,
            tier,
            color,
        }),
        membership: None,
        kind: if sticker {
            MessageKind::Sticker
        } else {
            MessageKind::Superchat
        },
    })
}

fn parse_membership_renderer(renderer: &Value) -> Option<ChatComment> {
    let id = renderer.get("id").and_then(Value::as_str)?;
    let (author, mut runs, mut text) = parse_author_and_runs(renderer)?;
    if runs.is_empty() {
        if let Some(header) = renderer.get("headerSubtext") {
            let (header_runs, header_text) = parse_runs(header);
            runs = header_runs;
            text = header_text;
        }
    }
    let months = author
        .member_months
        .unwrap_or_else(|| months_from_value(renderer));
    Some(ChatComment {
        id: prefixed("yt", id),
        received_at: timestamp_ms(renderer).unwrap_or_else(now_ms),
        author,
        runs,
        text,
        superchat: None,
        membership: Some(Membership {
            months,
            is_gift: renderer
                .get("isGift")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        kind: MessageKind::Membership,
    })
}

fn parse_author_and_runs(renderer: &Value) -> Option<(Author, Vec<Run>, String)> {
    let author_id = renderer
        .get("authorExternalChannelId")
        .and_then(Value::as_str)?;
    let name = renderer
        .get("authorName")
        .and_then(simple_text)
        .unwrap_or_else(|| "匿名".into());
    let badges = renderer
        .get("authorBadges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let badge_text = badges
        .iter()
        .filter_map(|badge| {
            let renderer = badge.get("liveChatAuthorBadgeRenderer")?;
            renderer.get("tooltip").and_then(Value::as_str).or_else(|| {
                renderer
                    .get("accessibility")
                    .and_then(|value| value.get("label"))
                    .and_then(Value::as_str)
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let is_member = badge_text.contains("member")
        || badge_text.contains("メンバー")
        || badges.iter().any(|badge| {
            badge
                .get("liveChatAuthorBadgeRenderer")
                .and_then(|value| value.get("customThumbnail"))
                .is_some()
        });
    let author = Author {
        id: prefixed("yt", author_id),
        name,
        name_color: renderer
            .get("authorNameTextColor")
            .and_then(color_from_value),
        is_owner: badge_text.contains("owner") || badge_text.contains("オーナー"),
        is_moderator: badge_text.contains("moderator") || badge_text.contains("モデレーター"),
        is_member,
        member_months: if is_member {
            Some(months_from_value(renderer))
        } else {
            None
        },
    };
    let message = renderer
        .get("message")
        .or_else(|| renderer.get("headerSubtext"));
    let Some(message) = message else {
        return Some((author, Vec::new(), String::new()));
    };
    let (runs, text) = parse_runs(message);
    Some((author, runs, text))
}

fn parse_runs(message: &Value) -> (Vec<Run>, String) {
    let mut runs = Vec::new();
    let mut text = String::new();
    if let Some(items) = message.get("runs").and_then(Value::as_array) {
        for item in items {
            if let Some(value) = item.get("text").and_then(Value::as_str) {
                runs.push(Run::Text {
                    text: value.to_owned(),
                });
                text.push_str(value);
                continue;
            }
            let Some(emoji) = item.get("emoji") else {
                continue;
            };
            let label = emoji_label(emoji);
            let url = last_thumbnail_url(emoji).unwrap_or_default();
            runs.push(Run::Emoji {
                url,
                label: label.clone(),
            });
            text.push_str(&label);
        }
    } else if let Some(value) = simple_text(message) {
        runs.push(Run::Text {
            text: value.clone(),
        });
        text = value;
    }
    (runs, text)
}

fn emoji_label(emoji: &Value) -> String {
    let shortcuts = emoji
        .get("shortcuts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let emoji_id = emoji.get("emojiId").and_then(Value::as_str);

    shortcuts
        .iter()
        .copied()
        .find(|value| contains_emoji_glyph(value))
        .map(str::to_owned)
        .or_else(|| {
            emoji_id
                .filter(|value| contains_emoji_glyph(value))
                .map(str::to_owned)
        })
        .or_else(|| emoji_id.and_then(decode_emoji_id))
        .or_else(|| shortcuts.first().map(|value| (*value).to_owned()))
        .or_else(|| emoji_id.map(str::to_owned))
        .unwrap_or_else(|| ":emoji:".into())
}

fn contains_emoji_glyph(value: &str) -> bool {
    value.chars().any(|character| {
        matches!(
            character as u32,
            0x1f000..=0x1faff | 0x2600..=0x27bf | 0x2300..=0x23ff
        ) || matches!(character, '\u{20e3}' | '\u{fe0f}')
    })
}

fn decode_emoji_id(value: &str) -> Option<String> {
    let prefixed = value.starts_with("emoji_") || value.starts_with("emoji-");
    let encoded = value
        .strip_prefix("emoji_")
        .or_else(|| value.strip_prefix("emoji-"))
        .unwrap_or(value);
    let tokens = encoded.split('_').collect::<Vec<_>>();
    if tokens.len() < 2
        && !prefixed
        && !tokens
            .first()
            .is_some_and(|token| token.starts_with('u') || token.starts_with('U'))
    {
        return None;
    }

    let mut decoded = String::new();
    for token in tokens {
        let hex = token
            .strip_prefix('u')
            .or_else(|| token.strip_prefix('U'))
            .unwrap_or(token);
        if hex.len() < 4 || hex.len() > 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let codepoint = u32::from_str_radix(hex, 16).ok()?;
        decoded.push(char::from_u32(codepoint)?);
    }
    (!decoded.is_empty()).then_some(decoded)
}

fn continuation_from_object(value: &Value) -> Option<String> {
    let continuations = value.get("continuations")?.as_array()?;
    continuations
        .iter()
        .find_map(|item| continuation_item(item).map(|(token, _)| token))
}

fn continuation_item(value: &Value) -> Option<(String, Option<u64>)> {
    let object = value.as_object()?;
    for key in [
        "reloadContinuationData",
        "invalidationContinuationData",
        "timedContinuationData",
    ] {
        let Some(data) = object.get(key).and_then(Value::as_object) else {
            continue;
        };
        let Some(token) = data.get("continuation").and_then(Value::as_str) else {
            continue;
        };
        let timeout = data
            .get("timeoutMs")
            .or_else(|| object.get("timeoutMs"))
            .and_then(Value::as_u64);
        return Some((token.to_owned(), timeout));
    }
    for child in object.values() {
        if let Some(found) = continuation_item(child) {
            return Some(found);
        }
    }
    None
}

fn find_object_by_key<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(object) => {
            if let Some(found) = object.get(key) {
                return Some(found);
            }
            object
                .values()
                .find_map(|child| find_object_by_key(child, key))
        }
        Value::Array(items) => items
            .iter()
            .find_map(|child| find_object_by_key(child, key)),
        _ => None,
    }
}

fn find_string_by_key<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    find_value_by_key(value, key).and_then(Value::as_str)
}

fn find_value_by_key<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(object) => {
            if let Some(found) = object.get(key) {
                return Some(found);
            }
            object
                .values()
                .find_map(|child| find_value_by_key(child, key))
        }
        Value::Array(items) => items.iter().find_map(|child| find_value_by_key(child, key)),
        _ => None,
    }
}

fn find_array_by_key<'a>(value: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    find_value_by_key(value, key).and_then(Value::as_array)
}

fn simple_text(value: &Value) -> Option<String> {
    let text = value.get("simpleText")?.as_str()?;
    Some(text.to_owned())
}

fn timestamp_ms(renderer: &Value) -> Option<i64> {
    let microseconds = renderer.get("timestampUsec").and_then(|value| {
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
    })?;
    Some((microseconds / 1_000).min(i64::MAX as u64) as i64)
}

fn last_thumbnail_url(value: &Value) -> Option<String> {
    let thumbnails = value.get("image")?.get("thumbnails")?.as_array()?;
    let selected = thumbnails.last()?;
    selected
        .get("url")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn color_from_value(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        if text.starts_with('#') && text.len() == 7 {
            return Some(text.to_ascii_lowercase());
        }
    }
    let argb = value.as_i64()?;
    let rgb = argb & 0x00ff_ffff;
    Some(format!("#{rgb:06x}"))
}

fn tier_for_color(color: &str) -> u8 {
    match color.to_ascii_lowercase().as_str() {
        "#1565c0" => 1,
        "#00b8d4" => 2,
        "#00c853" => 3,
        "#ffd600" => 4,
        "#ff6d00" => 5,
        "#d500f9" => 6,
        "#e62117" => 7,
        _ => 2,
    }
}

fn months_from_value(value: &Value) -> u32 {
    let mut digits = String::new();
    visit_strings(value, &mut |text| {
        if digits.is_empty() && (text.contains("month") || text.contains("ヶ月")) {
            digits.extend(text.chars().filter(char::is_ascii_digit));
        }
    });
    digits.parse().unwrap_or(1)
}

fn visit_strings(value: &Value, visitor: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) => visitor(text),
        Value::Array(items) => {
            for item in items {
                visit_strings(item, visitor);
            }
        }
        Value::Object(object) => {
            for item in object.values() {
                visit_strings(item, visitor);
            }
        }
        _ => {}
    }
}

fn prefixed(prefix: &str, value: &str) -> String {
    if value.starts_with(&format!("{prefix}:")) {
        value.to_owned()
    } else {
        format!("{prefix}:{value}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC: &str = include_str!("../../../testdata/live_chat_basic.json");
    const EMOJI: &str = include_str!("../../../testdata/live_chat_emoji.json");
    const SUPERCHAT: &str = include_str!("../../../testdata/live_chat_superchat.json");
    const DELETE: &str = include_str!("../../../testdata/live_chat_delete.json");
    const UNKNOWN: &str = include_str!("../../../testdata/live_chat_unknown.json");
    const NOCONT: &str = include_str!("../../../testdata/live_chat_nocont.json");

    #[test]
    fn extracts_json_objects_and_handles_braces_in_strings() {
        let html = r#"prefix {"a":"}","nested":{"b":1}} suffix"#;
        assert_eq!(
            extract_json_after(html, "prefix"),
            Some(r#"{"a":"}","nested":{"b":1}}"#)
        );
    }

    #[test]
    fn skips_non_object_ytcfg_calls_before_configuration() {
        let html = r#"
            ytcfg.set('EMERGENCY_BASE_URL', '/error_204');
            function initialize() { return {not: 'configuration'}; }
            ytcfg.set({"INNERTUBE_API_KEY":"test-key","INNERTUBE_CLIENT_VERSION":"1.2.3"});
        "#;
        let (key, version) = innertube_params(html).expect("params");
        assert_eq!(key, "test-key");
        assert_eq!(version, "1.2.3");
    }

    #[test]
    fn parses_watch_parameters_and_continuation() {
        let html = include_str!("../../../testdata/watch_basic.html");
        let (key, version) = innertube_params(html).expect("params");
        assert_eq!(key, "test-api-key");
        assert_eq!(version, "2.20261208.00.00");
        let context = innertube_context(html).expect("context");
        assert_eq!(context["client"]["visitorData"], "test-visitor");
        let initial = extract_json_after(html, "ytInitialData").expect("initial");
        let value = serde_json::from_str::<Value>(initial).expect("json");
        assert_eq!(live_continuation(&value).as_deref(), Some("basic-token"));
    }

    #[test]
    fn broken_watch_returns_parse_error() {
        let html = include_str!("../../../testdata/watch_broken.html");
        assert!(innertube_params(html).is_err());
    }

    #[test]
    fn basic_fixture_has_three_comments_with_author_and_emoji() {
        let value = serde_json::from_str::<Value>(BASIC).expect("fixture");
        let actions = parse_actions(&value);
        let comments = actions
            .iter()
            .filter_map(|action| match action {
                ParsedAction::Chat(comment) => Some(comment),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(comments.len(), 3);
        assert_eq!(comments[0].id, "yt:message-1");
        assert_eq!(comments[0].author.id, "yt:UC-author-1");
        assert_eq!(comments[0].author.name, "配信者");
        assert!(comments[0].author.is_owner);
        assert!(comments.iter().any(|comment| {
            comment
                .runs
                .iter()
                .any(|run| matches!(run, Run::Emoji { label, .. } if label == ":nico:"))
        }));
        assert_eq!(next_continuation(&value), Some(("next-token".into(), 3000)));
    }

    #[test]
    fn chat_renderer_uses_youtube_timestamp_instead_of_parse_time() {
        let value = serde_json::json!({
            "liveChatTextMessageRenderer": {
                "id": "timestamped-message",
                "timestampUsec": "1797147493673537",
                "authorExternalChannelId": "author",
                "authorName": {"simpleText": "Viewer"},
                "message": {"runs": [{"text": "hello"}]}
            }
        });
        let actions = parse_actions(&value);
        assert!(matches!(
            actions.as_slice(),
            [ParsedAction::Chat(comment)]
                if comment.received_at == 1_797_147_493_673
        ));
    }

    #[test]
    fn chat_renderer_accepts_numeric_youtube_timestamps() {
        let value = serde_json::json!({
            "liveChatTextMessageRenderer": {
                "id": "numeric-message",
                "timestampUsec": 1_797_147_494_678_914_u64,
                "authorExternalChannelId": "author",
                "authorName": {"simpleText": "Viewer"},
                "message": {"runs": [{"text": "hello"}]}
            }
        });
        let actions = parse_actions(&value);
        assert!(matches!(
            actions.as_slice(),
            [ParsedAction::Chat(comment)]
                if comment.received_at == 1_797_147_494_678
        ));
    }

    #[test]
    fn emoji_fixture_prefers_unicode_over_youtube_shortcuts() {
        let value = serde_json::from_str::<Value>(EMOJI).expect("fixture");
        let comments = parse_actions(&value)
            .into_iter()
            .filter_map(|action| match action {
                ParsedAction::Chat(comment) => Some(comment),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(comments.len(), 4);
        assert_eq!(comments[0].text, "ナイス😀👍🏽");
        assert!(matches!(
            comments[0].runs.as_slice(),
            [Run::Text { text }] if text == "ナイス😀👍🏽"
        ));
        assert_eq!(comments[1].text, "👍🏽");
        assert!(matches!(
            comments[1].runs.as_slice(),
            [Run::Emoji { url, label }]
                if url == "https://fonts.gstatic.com/s/e/notoemoji/latest/1f44d_1f3fd/512.png"
                    && label == "👍🏽"
        ));
        assert_eq!(comments[2].text, "😀");
        assert!(matches!(
            comments[2].runs.as_slice(),
            [Run::Emoji { url, label }] if url.is_empty() && label == "😀"
        ));
        assert_eq!(comments[3].text, "🔥");
    }

    #[test]
    fn decodes_encoded_native_emoji_ids_with_sequences() {
        assert_eq!(decode_emoji_id("emoji_u1f44d"), Some("👍".into()));
        assert_eq!(decode_emoji_id("emoji_1f44d"), Some("👍".into()));
        assert_eq!(decode_emoji_id("emoji_u1f44d_u1f3fd"), Some("👍🏽".into()));
        assert_eq!(
            decode_emoji_id("emoji_u1f469_u200d_u1f4bb"),
            Some("👩‍💻".into())
        );
        assert_eq!(decode_emoji_id("custom-nico-emoji"), None);
    }

    #[test]
    fn superchat_fixture_estimates_tiers_from_colors() {
        let value = serde_json::from_str::<Value>(SUPERCHAT).expect("fixture");
        let tiers = parse_actions(&value)
            .into_iter()
            .filter_map(|action| match action {
                ParsedAction::Chat(comment) => comment.superchat.map(|chat| chat.tier),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(tiers, [1, 3, 7]);
    }

    #[test]
    fn delete_fixture_emits_both_deletion_types() {
        let value = serde_json::from_str::<Value>(DELETE).expect("fixture");
        assert_eq!(
            parse_actions(&value),
            [
                ParsedAction::Delete("yt:message-1".into()),
                ParsedAction::DeleteAuthor("yt:UC-author-2".into()),
            ]
        );
    }

    #[test]
    fn unknown_fixture_does_not_panic_or_emit_actions() {
        let value = serde_json::from_str::<Value>(UNKNOWN).expect("fixture");
        assert!(parse_actions(&value).is_empty());
    }

    #[test]
    fn missing_continuation_returns_none() {
        let value = serde_json::from_str::<Value>(NOCONT).expect("fixture");
        assert_eq!(next_continuation(&value), None);
    }
}
