use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use arc_swap::ArcSwap;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;

use crate::config::{Config, OverlayConfig};
use crate::output::obs::ObsOutput;
use crate::studio::StudioController;

pub type CommentId = String;
pub type AuthorId = String;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    Hello(Hello),
    Chat(ChatComment),
    Delete { id: CommentId },
    DeleteAuthor { author_id: AuthorId },
    Status { state: ConnStatus },
    Config { config: Config },
    Clear,
    Stats(ServerStats),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub config: Config,
    pub status: ConnStatus,
    pub tombstones: Vec<CommentId>,
    pub banned_authors: Vec<AuthorId>,
    pub clear: bool,
    pub server_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatComment {
    pub id: CommentId,
    pub received_at: i64,
    pub author: Author,
    pub runs: Vec<Run>,
    pub text: String,
    pub superchat: Option<Superchat>,
    pub membership: Option<Membership>,
    pub kind: MessageKind,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MessageKind {
    Text,
    Superchat,
    Sticker,
    Membership,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub id: AuthorId,
    pub name: String,
    pub name_color: Option<String>,
    pub is_owner: bool,
    pub is_moderator: bool,
    pub is_member: bool,
    pub member_months: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Run {
    Text { text: String },
    Emoji { url: String, label: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Superchat {
    pub amount_text: String,
    pub tier: u8,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    pub months: u32,
    pub is_gift: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ConnStatus {
    #[default]
    Idle,
    Resolving,
    WaitingForStart,
    Connecting,
    Live {
        since: i64,
    },
    Reconnecting {
        attempt: u32,
        next_in_ms: u64,
        reason: String,
    },
    Ended,
    Error {
        kind: ErrorKind,
        message: String,
        hint: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    InvalidUrl,
    NotFound,
    ChatDisabled,
    LoginRequired,
    Parse,
    Network,
    Obs,
    Config,
    Internal,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStats {
    pub received: u64,
    pub filtered: u64,
    pub sent: u64,
    pub dropped_channel: u64,
    pub clients: usize,
    pub queue_hint: u64,
    pub obs_clients_on_screen: u32,
}

#[derive(Debug, Default)]
pub struct Counters {
    pub received: AtomicU64,
    pub filtered: AtomicU64,
    pub sent: AtomicU64,
    pub dropped_channel: AtomicU64,
}

impl Counters {
    pub fn snapshot(&self, clients: usize) -> ServerStats {
        ServerStats {
            received: self.received.load(Ordering::Relaxed),
            filtered: self.filtered.load(Ordering::Relaxed),
            sent: self.sent.load(Ordering::Relaxed),
            dropped_channel: self.dropped_channel.load(Ordering::Relaxed),
            clients,
            queue_hint: 0,
            obs_clients_on_screen: 0,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientStat {
    pub client: String,
    pub on_screen: u32,
    pub queued: u32,
    pub dropped_local: u64,
    pub display_delay_ms: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientMetrics {
    pub on_screen: u32,
    pub queued: u32,
    pub dropped_local: u64,
    pub display_delay_ms: u64,
}

pub struct Session {
    pub cancel: Arc<AtomicBool>,
    pub join: JoinHandle<()>,
    pub video_id: String,
    pub url: String,
}

pub struct LruSet {
    cap: usize,
    map: HashSet<CommentId>,
    order: VecDeque<CommentId>,
}

impl LruSet {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            map: HashSet::with_capacity(cap),
            order: VecDeque::with_capacity(cap),
        }
    }

    pub fn insert(&mut self, id: CommentId) {
        if self.map.contains(&id) {
            if let Some(position) = self.order.iter().position(|item| item == &id) {
                self.order.remove(position);
            }
        }
        self.map.insert(id.clone());
        self.order.push_back(id);
        while self.order.len() > self.cap {
            if let Some(removed) = self.order.pop_front() {
                self.map.remove(&removed);
            }
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.map.contains(id)
    }

    pub fn snapshot(&self) -> Vec<CommentId> {
        self.order.iter().cloned().collect()
    }
}

pub struct AppState {
    pub config: Arc<ArcSwap<Config>>,
    pub status: watch::Sender<ConnStatus>,
    pub hub: broadcast::Sender<Event>,
    pub tombs: Mutex<LruSet>,
    pub banned: Mutex<HashSet<AuthorId>>,
    pub counters: Counters,
    pub session: Mutex<Option<Session>>,
    pub client_stats: Mutex<HashMap<u64, ClientStat>>,
    pub last_by_author: Mutex<HashMap<AuthorId, i64>>,
    pub port: AtomicU16,
    pub token: ArcSwap<String>,
    pub last_url: Mutex<String>,
    pub paused: AtomicBool,
    pub config_path: PathBuf,
    pub startup_warnings: Mutex<Vec<String>>,
    pub config_write_lock: Arc<Mutex<()>>,
    pub obs: Arc<ObsOutput>,
    pub studio: Arc<StudioController>,
}

impl AppState {
    pub fn new(config: Config, port: u16) -> Arc<Self> {
        Self::with_config_path(config, port, crate::config::path())
    }

    pub fn with_config_path(config: Config, port: u16, config_path: PathBuf) -> Arc<Self> {
        let token = uuid::Uuid::new_v4().simple().to_string();
        let last_url = config.source.url.clone();
        let obs_url = format!("http://127.0.0.1:{port}/overlay?token={token}",);
        let obs = Arc::new(ObsOutput::autodetect(config.obs.clone(), obs_url));
        let config_store = Arc::new(ArcSwap::from_pointee(config));
        let config_write_lock = Arc::new(Mutex::new(()));
        let studio = StudioController::with_config_store_and_lock(
            config_store.clone(),
            config_path.clone(),
            config_write_lock.clone(),
        );
        let (status, _) = watch::channel(ConnStatus::default());
        let (hub, _) = broadcast::channel(1024);
        Arc::new(Self {
            config: config_store,
            status,
            hub,
            tombs: Mutex::new(LruSet::new(4096)),
            banned: Mutex::new(HashSet::new()),
            counters: Counters::default(),
            session: Mutex::new(None),
            client_stats: Mutex::new(HashMap::new()),
            last_by_author: Mutex::new(HashMap::new()),
            port: AtomicU16::new(port),
            token: ArcSwap::from_pointee(token),
            last_url: Mutex::new(last_url),
            paused: AtomicBool::new(false),
            config_path,
            startup_warnings: Mutex::new(Vec::new()),
            config_write_lock,
            obs,
            studio,
        })
    }

    pub fn config(&self) -> Arc<Config> {
        self.config.load_full()
    }

    pub fn set_config(&self, config: Config) {
        self.config.store(Arc::new(config));
        self.studio.refresh_config();
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    pub fn token(&self) -> String {
        self.token.load().as_str().to_owned()
    }

    pub fn current_status(&self) -> ConnStatus {
        self.status.borrow().clone()
    }

    pub fn set_status(&self, status: ConnStatus) {
        self.status.send_replace(status.clone());
        let _ = self.hub.send(Event::Status { state: status });
    }

    pub fn hello(&self) -> Hello {
        Hello {
            config: (*self.config()).clone(),
            status: self.current_status(),
            tombstones: self.tombs.lock().snapshot(),
            banned_authors: self.banned.lock().iter().cloned().collect(),
            clear: true,
            server_version: env!("CARGO_PKG_VERSION").into(),
        }
    }

    pub fn stats(&self) -> ServerStats {
        let mut stats = self.counters.snapshot(self.client_stats.lock().len());
        let metrics = self.obs_client_metrics();
        stats.obs_clients_on_screen = metrics.on_screen;
        stats.queue_hint = metrics.queued as u64;
        stats
    }

    pub fn obs_client_metrics(&self) -> ClientMetrics {
        self.client_stats
            .lock()
            .values()
            .filter(|stat| stat.client == "overlay")
            .max_by_key(|stat| stat.on_screen)
            .map(|stat| ClientMetrics {
                on_screen: stat.on_screen,
                queued: stat.queued,
                dropped_local: stat.dropped_local,
                display_delay_ms: stat.display_delay_ms,
            })
            .unwrap_or_default()
    }

    pub fn overlay(&self) -> OverlayConfig {
        self.config().overlay.clone()
    }

    pub fn overlay_url(&self) -> String {
        format!(
            "http://127.0.0.1:{}/overlay?token={}",
            self.port(),
            self.token()
        )
    }

    pub fn preview_url(&self) -> String {
        format!("http://127.0.0.1:{}/preview", self.port())
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub config: Config,
    pub status: ConnStatus,
    pub obs: ObsSnapshot,
    pub last_url: String,
    pub paused: bool,
    pub preview_url: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSnapshot {
    pub state: String,
    pub source_name: String,
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_evicts_oldest_ids() {
        let mut set = LruSet::new(2);
        set.insert("a".into());
        set.insert("b".into());
        set.insert("a".into());
        set.insert("c".into());
        assert!(!set.contains("b"));
        assert!(set.contains("a"));
        assert!(set.contains("c"));
    }

    #[test]
    fn app_state_exposes_one_config_source() {
        let state = AppState::new(Config::default(), 8787);
        let mut config = (*state.config()).clone();
        config.overlay.duration_ms = 9000;
        state.set_config(config);
        assert_eq!(state.overlay().duration_ms, 9000);
    }

    #[test]
    fn hello_always_requests_clear() {
        let state = AppState::new(Config::default(), 8787);
        assert!(state.hello().clear);
    }

    #[test]
    fn overlay_token_is_ephemeral_and_preview_url_never_contains_it() {
        let state = AppState::new(Config::default(), 8787);
        assert_eq!(state.token().len(), 32);
        assert!(state.overlay_url().contains(&state.token()));
        assert_eq!(state.preview_url(), "http://127.0.0.1:8787/preview");
        assert!(!state.preview_url().contains("token"));
    }

    #[test]
    fn obs_client_metrics_reports_queue_delay_and_local_drops() {
        let state = AppState::new(Config::default(), 8787);
        state.client_stats.lock().extend([
            (
                1,
                ClientStat {
                    client: "preview".into(),
                    on_screen: 99,
                    queued: 99,
                    dropped_local: 99,
                    display_delay_ms: 99,
                },
            ),
            (
                2,
                ClientStat {
                    client: "overlay".into(),
                    on_screen: 12,
                    queued: 3,
                    dropped_local: 4,
                    display_delay_ms: 1250,
                },
            ),
        ]);

        let metrics = state.obs_client_metrics();
        assert_eq!(
            metrics,
            ClientMetrics {
                on_screen: 12,
                queued: 3,
                dropped_local: 4,
                display_delay_ms: 1250,
            }
        );
        assert_eq!(state.stats().queue_hint, 3);
    }
}
