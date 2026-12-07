use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc::Sender;

use super::{Source, SourceError};
use crate::state::{
    now_ms, Author, ChatComment, ConnStatus, Event, Membership, MessageKind, Run, Superchat,
};

const PHRASES: &[&str] = &[
    "こんにちは！",
    "www",
    "888888888888",
    "/big ここ見て",
    "初見です",
    "いいね",
    "うますぎる",
    "待ってた",
    "そのプレイ最高",
    "ゆっくりで大丈夫",
    "配信ありがとう",
    "今日も元気そう",
    "これ好き",
    "ナイス",
    "神プレイ",
    "固定コメントも見て",
    "草",
    "すごい",
    "応援してます",
    "おつかれさま",
];

const AUTHORS: &[(&str, &str)] = &[
    ("mock:user1", "みかん"),
    ("mock:user2", "そら"),
    ("mock:user3", "こまち"),
    ("mock:user4", "ゲスト42"),
    ("mock:user5", "ゆき"),
    ("mock:user6", "あお"),
    ("mock:user7", "なつ"),
    ("mock:user8", "通りすがり"),
    ("mock:user9", "ひかり"),
    ("mock:user10", "ぽん"),
    ("mock:user11", "くろ"),
    ("mock:user12", "まめ"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockKind {
    Fixed,
    Burst,
}

#[derive(Debug, Clone)]
pub struct MockItem {
    pub at_ms: u64,
    pub comment: ChatComment,
}

pub struct Mock {
    script: Vec<MockItem>,
    kind: MockKind,
}

impl Mock {
    pub fn demo() -> Self {
        Self {
            script: demo_script(),
            kind: MockKind::Burst,
        }
    }

    pub fn fixed(interval_ms: u64, count: usize) -> Self {
        let script = (0..count)
            .map(|index| {
                let text = PHRASES[index % PHRASES.len()];
                MockItem {
                    at_ms: index as u64 * interval_ms,
                    comment: make_comment(index, text, None, MessageKind::Text),
                }
            })
            .collect();
        Self {
            script,
            kind: MockKind::Fixed,
        }
    }

    pub fn kind(&self) -> MockKind {
        self.kind
    }

    pub fn script(&self) -> &[MockItem] {
        &self.script
    }
}

#[async_trait]
impl Source for Mock {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError> {
        send_status(&tx, ConnStatus::Connecting).await?;
        send_status(&tx, ConnStatus::Live { since: now_ms() }).await?;
        let started = std::time::Instant::now();

        for item in &self.script {
            let target = Duration::from_millis(item.at_ms);
            let elapsed = started.elapsed();
            if target > elapsed && !sleep_or_cancel(target.saturating_sub(elapsed), &cancel).await {
                return Err(SourceError::Cancelled);
            }
            let mut comment = item.comment.clone();
            comment.received_at = now_ms();
            if tx.send(Event::Chat(comment)).await.is_err() {
                return Err(SourceError::Cancelled);
            }
        }

        Ok(())
    }
}

pub fn demo_script() -> Vec<MockItem> {
    let first = [
        "こんにちは！",
        "www",
        "888888888888",
        "/big ここ見て",
        "初見です",
    ];
    (0..60)
        .map(|index| {
            let at_ms = if index < first.len() {
                index as u64 * 300
            } else {
                1_500 + (index as u64 - first.len() as u64) * 500
            };
            let text = if index < first.len() {
                first[index]
            } else {
                match index {
                    15 => "/ue 固定コメント",
                    39 => "/shita 下の固定",
                    53 => "/naka 中央だよ",
                    _ => PHRASES[index % PHRASES.len()],
                }
            };
            let (superchat, kind) = match index {
                8 => (
                    Some(Superchat {
                        amount_text: "¥500".into(),
                        tier: 1,
                        color: "#1565c0".into(),
                    }),
                    MessageKind::Superchat,
                ),
                27 => (
                    Some(Superchat {
                        amount_text: "¥5,000".into(),
                        tier: 4,
                        color: "#ffd600".into(),
                    }),
                    MessageKind::Superchat,
                ),
                49 => (
                    Some(Superchat {
                        amount_text: "¥10,000".into(),
                        tier: 7,
                        color: "#e62117".into(),
                    }),
                    MessageKind::Superchat,
                ),
                _ => (None, MessageKind::Text),
            };
            MockItem {
                at_ms,
                comment: make_comment(index, text, superchat, kind),
            }
        })
        .collect()
}

fn make_comment(
    index: usize,
    text: &str,
    superchat: Option<Superchat>,
    kind: MessageKind,
) -> ChatComment {
    let (author_id, author_name) = AUTHORS[index % AUTHORS.len()];
    let membership = (kind == MessageKind::Membership).then_some(Membership {
        months: 6 + index as u32,
        is_gift: false,
    });
    ChatComment {
        id: format!("mock:{}", index + 1),
        received_at: now_ms(),
        author: Author {
            id: author_id.into(),
            name: author_name.into(),
            name_color: None,
            is_owner: false,
            is_moderator: false,
            is_member: index % 5 == 0,
            member_months: (index % 5 == 0).then_some(6 + index as u32),
        },
        runs: vec![Run::Text { text: text.into() }],
        text: text.into(),
        superchat,
        membership,
        kind,
    }
}

async fn send_status(tx: &Sender<Event>, state: ConnStatus) -> Result<(), SourceError> {
    tx.send(Event::Status { state })
        .await
        .map_err(|_| SourceError::Cancelled)
}

async fn sleep_or_cancel(duration: Duration, cancel: &AtomicBool) -> bool {
    let mut remaining = duration;
    while !remaining.is_zero() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let step = remaining.min(Duration::from_millis(50));
        tokio::time::sleep(step).await;
        remaining = remaining.saturating_sub(step);
    }
    !cancel.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_sixty_unique_comments_over_thirty_seconds() {
        let script = demo_script();
        assert_eq!(script.len(), 60);
        assert_eq!(script.first().expect("first").at_ms, 0);
        assert_eq!(script.last().expect("last").at_ms, 28_500);
        assert_eq!(
            script
                .iter()
                .filter(|item| item.comment.superchat.is_some())
                .count(),
            3
        );
        let ids: std::collections::HashSet<_> =
            script.iter().map(|item| &item.comment.id).collect();
        assert_eq!(ids.len(), 60);
        assert!(script
            .iter()
            .all(|item| item.comment.id.starts_with("mock:")));
        assert!(script
            .iter()
            .all(|item| item.comment.author.id.starts_with("mock:")));
    }

    #[test]
    fn fixed_script_is_deterministic() {
        let mock = Mock::fixed(250, 4);
        assert_eq!(mock.kind(), MockKind::Fixed);
        assert_eq!(
            mock.script()
                .iter()
                .map(|item| item.at_ms)
                .collect::<Vec<_>>(),
            [0, 250, 500, 750]
        );
    }

    #[tokio::test]
    async fn source_emits_status_and_comments() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        let cancel = Arc::new(AtomicBool::new(false));
        let mut mock = Mock::fixed(0, 2);
        let task = tokio::spawn(async move { mock.run(tx, cancel).await });

        assert!(matches!(
            rx.recv().await,
            Some(Event::Status {
                state: ConnStatus::Connecting
            })
        ));
        assert!(matches!(
            rx.recv().await,
            Some(Event::Status {
                state: ConnStatus::Live { .. }
            })
        ));
        assert!(matches!(rx.recv().await, Some(Event::Chat(_))));
        assert!(matches!(rx.recv().await, Some(Event::Chat(_))));
        assert!(task.await.expect("join").is_ok());
    }
}
