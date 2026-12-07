use std::borrow::Cow;

use crate::config::CommandConfig;

const COLORS: &[&str] = &[
    "red", "blue", "green", "yellow", "purple", "cyan", "white", "black",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSize {
    Small,
    Big,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandPosition {
    Ue,
    Shita,
    Naka,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandSpec {
    pub size: Option<CommandSize>,
    pub position: Option<CommandPosition>,
    pub color: Option<String>,
    pub duration_ms: Option<u64>,
}

pub fn parse<'a>(text: &'a str, config: &CommandConfig) -> (CommandSpec, Cow<'a, str>) {
    let mut spec = CommandSpec::default();
    if !config.enabled {
        return (spec, Cow::Borrowed(text));
    }

    let prefix = if config.prefix.is_empty() {
        "/"
    } else {
        config.prefix.as_str()
    };
    let allowed = |command: &str| config.allow.iter().any(|item| item == command);
    let mut rest = text;
    let mut consumed = false;

    while let Some((token, remaining)) = next_token(rest, prefix) {
        let command = token.to_ascii_lowercase();
        if !is_known(&command) || !allowed(&command) {
            break;
        }

        if command == "@" {
            break;
        }
        if command == "color" {
            let Some((candidate, after_color)) = next_plain_token(remaining) else {
                break;
            };
            if !is_hex_color(candidate) {
                break;
            }
            spec.color = Some(candidate.to_ascii_lowercase());
            rest = after_color;
        } else {
            match command.as_str() {
                "big" => spec.size = Some(CommandSize::Big),
                "small" => spec.size = Some(CommandSize::Small),
                "ue" => spec.position = Some(CommandPosition::Ue),
                "shita" => spec.position = Some(CommandPosition::Shita),
                "naka" => spec.position = Some(CommandPosition::Naka),
                color if COLORS.contains(&color) => spec.color = Some(color.into()),
                _ => {}
            }
            rest = remaining;
        }
        consumed = true;
    }

    if let Some(seconds) = parse_duration(rest, prefix, &allowed) {
        spec.duration_ms = Some(seconds * 1000);
        rest = after_duration(rest, prefix);
        consumed = true;
    }

    (spec, Cow::Borrowed(if consumed { rest } else { text }))
}

fn next_token<'a>(input: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let after_prefix = input.strip_prefix(prefix)?;
    let end = after_prefix
        .char_indices()
        .find_map(|(index, character)| character.is_whitespace().then_some(index))
        .unwrap_or(after_prefix.len());
    let token = &after_prefix[..end];
    (!token.is_empty()).then(|| (token, trim_whitespace(&after_prefix[end..])))
}

fn next_plain_token(input: &str) -> Option<(&str, &str)> {
    let input = input.trim_start();
    if input.is_empty() {
        return None;
    }
    let end = input
        .char_indices()
        .find_map(|(index, character)| character.is_whitespace().then_some(index))
        .unwrap_or(input.len());
    Some((&input[..end], input[end..].trim_start()))
}

fn trim_whitespace(input: &str) -> &str {
    input.trim_start()
}

fn is_known(command: &str) -> bool {
    matches!(
        command,
        "big" | "small" | "ue" | "shita" | "naka" | "color" | "@"
    ) || COLORS.contains(&command)
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_duration(input: &str, prefix: &str, allowed: &impl Fn(&str) -> bool) -> Option<u64> {
    if !allowed("@") {
        return None;
    }
    let after_prefix = input.strip_prefix(prefix)?;
    let after_at = after_prefix.strip_prefix('@')?;
    let end = after_at
        .char_indices()
        .find_map(|(index, character)| character.is_whitespace().then_some(index))
        .unwrap_or(after_at.len());
    let raw = &after_at[..end];
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds = raw.parse::<u64>().ok()?;
    (1..=60).contains(&seconds).then_some(seconds)
}

fn after_duration<'a>(input: &'a str, prefix: &str) -> &'a str {
    let Some(after_prefix) = input.strip_prefix(prefix) else {
        return input;
    };
    let Some(after_at) = after_prefix.strip_prefix('@') else {
        return input;
    };
    let end = after_at
        .char_indices()
        .find_map(|(index, character)| character.is_whitespace().then_some(index))
        .unwrap_or(after_at.len());
    trim_whitespace(&after_at[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled() -> CommandConfig {
        CommandConfig {
            enabled: true,
            ..CommandConfig::default()
        }
    }

    #[test]
    fn disabled_commands_leave_the_text_untouched() {
        let (spec, text) = parse("/big 草", &CommandConfig::default());
        assert_eq!(spec, CommandSpec::default());
        assert_eq!(text, "/big 草");
    }

    #[test]
    fn parses_multiple_commands_in_order() {
        let (spec, text) = parse("/big /red /@8 草", &enabled());
        assert_eq!(spec.size, Some(CommandSize::Big));
        assert_eq!(spec.color.as_deref(), Some("red"));
        assert_eq!(spec.duration_ms, Some(8000));
        assert_eq!(text, "草");
    }

    #[test]
    fn unknown_commands_remain_in_the_body() {
        let (spec, text) = parse("/big /unknown 草", &enabled());
        assert_eq!(spec.size, Some(CommandSize::Big));
        assert_eq!(text, "/unknown 草");
    }

    #[test]
    fn fixed_position_and_hex_color_are_supported() {
        let mut config = enabled();
        config.allow.push("color".into());
        let (spec, text) = parse("/ue /color #12AbEf 上", &config);
        assert_eq!(spec.position, Some(CommandPosition::Ue));
        assert_eq!(spec.color.as_deref(), Some("#12abef"));
        assert_eq!(text, "上");
    }

    #[test]
    fn command_only_comment_has_empty_body() {
        let (_, text) = parse("/big /@3", &enabled());
        assert_eq!(text, "");
    }

    #[test]
    fn url_like_text_is_not_treated_as_a_command() {
        let (_, text) = parse("https://example.com/big", &enabled());
        assert_eq!(text, "https://example.com/big");
    }
}
