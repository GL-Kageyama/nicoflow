use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::Sender;

use super::parse::{parse_actions, ParsedAction};
use super::{Source, SourceError};
use crate::state::{now_ms, CommentId, ConnStatus, Event};

pub struct Replay {
    path: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReplayRecord {
    offset_ms: u64,
    action: Value,
}

impl Replay {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[async_trait]
impl Source for Replay {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError> {
        send_status(&tx, ConnStatus::Resolving).await?;
        let file = tokio::fs::File::open(&self.path).await.map_err(|error| {
            SourceError::Replay(format!("open {}: {error}", self.path.display()))
        })?;
        send_status(&tx, ConnStatus::Connecting).await?;
        send_status(&tx, ConnStatus::Live { since: now_ms() }).await?;

        let started = Instant::now();
        let mut previous_offset = None;
        let mut lines = BufReader::new(file).lines();
        let mut line_number = 0_usize;
        while let Some(line) = lines.next_line().await.map_err(|error| {
            SourceError::Replay(format!("read line {}: {error}", line_number + 1))
        })? {
            line_number += 1;
            if cancel.load(Ordering::Relaxed) {
                return Err(SourceError::Cancelled);
            }
            let Some((offset_ms, actions)) = parse_record(&line, line_number)? else {
                continue;
            };
            if let Some(previous) = previous_offset {
                if offset_ms < previous {
                    return Err(SourceError::Replay(format!(
                        "line {line_number}: offsetMs must not decrease"
                    )));
                }
            }
            previous_offset = Some(offset_ms);
            wait_until(started, offset_ms, &cancel).await?;

            for action in actions {
                if cancel.load(Ordering::Relaxed) {
                    return Err(SourceError::Cancelled);
                }
                if tx.send(action_event(action)).await.is_err() {
                    return Err(SourceError::Cancelled);
                }
            }
        }

        if cancel.load(Ordering::Relaxed) {
            Err(SourceError::Cancelled)
        } else {
            Ok(())
        }
    }
}

fn parse_record(
    line: &str,
    line_number: usize,
) -> Result<Option<(u64, Vec<ParsedAction>)>, SourceError> {
    if line.trim().is_empty() {
        return Ok(None);
    }
    let record = serde_json::from_str::<ReplayRecord>(line).map_err(|error| {
        SourceError::Replay(format!("line {line_number}: invalid JSONL: {error}"))
    })?;
    let mut actions = parse_actions(&record.action);
    if actions.is_empty() {
        return Err(SourceError::Replay(format!(
            "line {line_number}: no supported Innertube action"
        )));
    }
    for action in &mut actions {
        scope_action(action);
    }
    Ok(Some((record.offset_ms, actions)))
}

fn scope_action(action: &mut ParsedAction) {
    match action {
        ParsedAction::Chat(comment) => {
            comment.id = scoped_id(&comment.id);
            comment.author.id = scoped_id(&comment.author.id);
            comment.received_at = now_ms();
        }
        ParsedAction::Delete(id) => *id = scoped_id(id),
        ParsedAction::DeleteAuthor(author_id) => *author_id = scoped_id(author_id),
    }
}

fn scoped_id(id: &CommentId) -> CommentId {
    if id.starts_with("replay:") {
        return id.clone();
    }
    let suffix = id.strip_prefix("yt:").unwrap_or(id);
    format!("replay:{suffix}")
}

fn action_event(action: ParsedAction) -> Event {
    match action {
        ParsedAction::Chat(mut comment) => {
            comment.received_at = now_ms();
            Event::Chat(comment)
        }
        ParsedAction::Delete(id) => Event::Delete { id },
        ParsedAction::DeleteAuthor(author_id) => Event::DeleteAuthor { author_id },
    }
}

async fn send_status(tx: &Sender<Event>, state: ConnStatus) -> Result<(), SourceError> {
    tx.send(Event::Status { state })
        .await
        .map_err(|_| SourceError::Cancelled)
}

async fn wait_until(
    started: Instant,
    offset_ms: u64,
    cancel: &AtomicBool,
) -> Result<(), SourceError> {
    let target = started
        .checked_add(Duration::from_millis(offset_ms))
        .ok_or_else(|| SourceError::Replay("offsetMs is too large".into()))?;
    let delay = target.saturating_duration_since(Instant::now());
    if delay.is_zero() {
        return if cancel.load(Ordering::Relaxed) {
            Err(SourceError::Cancelled)
        } else {
            Ok(())
        };
    }
    tokio::select! {
        _ = tokio::time::sleep(delay) => {}
        _ = wait_for_cancel(cancel) => return Err(SourceError::Cancelled),
    }
    Ok(())
}

async fn wait_for_cancel(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    use crate::state::MessageKind;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn fixture_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../testdata/replay_chat.jsonl")
            .canonicalize()
            .expect("fixture path")
    }

    fn temp_replay(contents: &str) -> PathBuf {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nicoflow-replay-{}-{sequence}.jsonl",
            std::process::id()
        ));
        std::fs::write(&path, contents).expect("write replay fixture");
        path
    }

    #[test]
    fn parses_and_scopes_one_jsonl_action() {
        let line = r#"{"offsetMs":17,"action":{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"id":"17","authorExternalChannelId":"viewer","authorName":{"simpleText":"Viewer"},"message":{"runs":[{"text":"hello"}]}}}}}}"#;
        let (offset, actions) = parse_record(line, 1).expect("record").expect("action");
        assert_eq!(offset, 17);
        match &actions[0] {
            ParsedAction::Chat(comment) => {
                assert_eq!(comment.id, "replay:17");
                assert_eq!(comment.author.id, "replay:viewer");
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn malformed_and_empty_actions_are_rejected_without_echoing_content() {
        let error = parse_record("not json", 4).expect_err("malformed");
        assert!(error.to_string().contains("line 4"));
        assert!(!error.to_string().contains("not json"));

        let error = parse_record(r#"{"offsetMs":0,"action":{}}"#, 9).expect_err("empty");
        assert!(error.to_string().contains("line 9"));
    }

    #[tokio::test]
    async fn fixture_plays_statuses_and_actions_in_order() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(32);
        let mut replay = Replay::new(fixture_path());
        let cancel = Arc::new(AtomicBool::new(false));
        let task = tokio::spawn(async move { replay.run(tx, cancel).await });

        let mut events = Vec::new();
        while let Some(event) = rx.recv().await {
            events.push(event);
        }
        task.await.expect("join").expect("replay result");

        assert!(matches!(
            events.first(),
            Some(Event::Status {
                state: ConnStatus::Resolving
            })
        ));
        assert!(matches!(
            events.get(1),
            Some(Event::Status {
                state: ConnStatus::Connecting
            })
        ));
        assert!(matches!(
            events.get(2),
            Some(Event::Status {
                state: ConnStatus::Live { .. }
            })
        ));
        assert!(matches!(
            events.get(3),
            Some(Event::Chat(comment)) if comment.id == "replay:message-1"
        ));
        assert!(matches!(
            events.get(4),
            Some(Event::Chat(comment))
                if comment.id == "replay:paid-1"
                    && comment.kind == MessageKind::Superchat
        ));
        assert!(matches!(
            events.get(5),
            Some(Event::Delete { id }) if id == "replay:message-1"
        ));
        assert!(matches!(
            events.get(6),
            Some(Event::Chat(comment)) if comment.id == "replay:message-2"
        ));
    }

    #[tokio::test]
    async fn cancellation_interrupts_a_long_replay_wait() {
        let path = temp_replay(
            r#"{"offsetMs":60000,"action":{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"id":"later","authorExternalChannelId":"viewer","authorName":{"simpleText":"Viewer"},"message":{"runs":[{"text":"later"}]}}}}}}"#,
        );
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_task = cancel.clone();
        let mut replay = Replay::new(path.clone());
        let task = tokio::spawn(async move { replay.run(tx, cancel_task).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        cancel.store(true, Ordering::Relaxed);
        let result = tokio::time::timeout(Duration::from_millis(500), task)
            .await
            .expect("cancel timeout")
            .expect("join");
        assert!(matches!(result, Err(SourceError::Cancelled)));
        std::fs::remove_file(path).ok();
    }

    #[tokio::test]
    async fn decreasing_offsets_are_rejected() {
        let path = temp_replay(
            "{\"offsetMs\":50,\"action\":{\"addChatItemAction\":{\"item\":{\"liveChatTextMessageRenderer\":{\"id\":\"one\",\"authorExternalChannelId\":\"viewer\",\"authorName\":{\"simpleText\":\"Viewer\"},\"message\":{\"runs\":[{\"text\":\"one\"}]}}}}}}\n{\"offsetMs\":10,\"action\":{\"addChatItemAction\":{\"item\":{\"liveChatTextMessageRenderer\":{\"id\":\"two\",\"authorExternalChannelId\":\"viewer\",\"authorName\":{\"simpleText\":\"Viewer\"},\"message\":{\"runs\":[{\"text\":\"two\"}]}}}}}}\n",
        );
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let mut replay = Replay::new(path.clone());
        let result = replay.run(tx, Arc::new(AtomicBool::new(false))).await;
        assert!(matches!(
            result,
            Err(SourceError::Replay(message)) if message.contains("line 2")
        ));
        std::fs::remove_file(path).ok();
    }
}
