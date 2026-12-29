use crate::{
    accounts,
    codex::{self, Cancel},
    desktop::Sink,
    digest::{self, Digest},
    handoff, journal,
    launcher::{Action, Agent, Kind, Provider},
    mobile::{self, Mobile},
    phone::{self, Phone, Status},
    projects::{self, Work},
    proof::{self, Proof},
    pty,
    sessions::{self, Session},
    signals::Signals,
    storage,
    store::{self, Profile, Store},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct Call {
    #[serde(default)]
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub data: Value,
}
pub enum Event {
    Mobile(Uuid, Value),
    Call(Call),
    Version(String),
    Identity(String, Value),
    Checked(String, Result<Value>),
    LoggedIn(String, Result<()>),
    LoggedOut(String, Result<()>),
    Prepared(String, u64, Result<Ready>),
    Exited(String, u32),
    Refresh,
    Scanned(Vec<Session>),
    Answer(u64, Result<Value>),
    KeyLogin(String, Result<()>),
    Digested(Result<String>),
    /// A report was checked. The number answers a request from the interface.
    Proved(Box<proof::Done>, Option<u64>),
    /// Codex tools read ahead of time, so the next terminal opens at once.
    Warmed((String, PathBuf), u64, Result<Vec<codex::LocalTool>>),
    /// The Windows notification was clicked.
    Clicked,
    Stop,
}
/// Read in the background before a terminal opens.
#[derive(Default)]
pub struct Ready {
    skip: Vec<codex::LocalTool>,
    packet: Option<String>,
    notice: String,
}
struct Login {
    id: String,
    draft: Option<Profile>,
    cancel: Cancel,
    cancel_reply: Option<u64>,
}
/// Sent when the user reports that a blocker is gone. The interface sends the same text to an open terminal.
const UNBLOCKED: &str = "Penghalang yang terakhir kamu sebut sudah saya bereskan. Cek lagi aksesnya, lalu lanjutkan pekerjaan yang tertahan. Kalau masih terhalang, sebutkan persisnya apa yang kurang.";
/// Sent to conversations that are opened again after the app was restarted.
const RESTARTED: &str = "Super Terminal baru saja dimulai ulang, jadi perintah yang tadi berjalan di sini terputus. Lanjutkan pekerjaan yang belum selesai. Cek dulu hasil yang sudah tersimpan dan ulangi hanya bagian yang belum selesai.";
/// Conversations to open again, as a list of keys. The list is used once.
fn again(base: &Path) -> Vec<String> {
    let file = base.join("lanjut.json");
    let Ok(text) = fs::read(&file) else {
        return vec![];
    };
    // A list that stays would send the same request at every start.
    if fs::remove_file(&file).is_err() {
        return vec![];
    }
    serde_json::from_slice(&text).unwrap_or_default()
}
struct Opening {
    data: Value,
    account: String,
    dir: PathBuf,
    reply: u64,
    cancel: Cancel,
}
pub struct Engine {
    signals: Signals,
    journal: Arc<Mutex<journal::Cache>>,
    proof: Proof,
    /// Folders opened since the start, so their terminals can be reopened.
    used: HashSet<PathBuf>,
    /// Scan again right after the current scan.
    again: bool,
    /// Accounts to check again when their current check ends.
    recheck: HashSet<String>,
    /// Blockers already announced: conversation and content.
    told: HashSet<(String, String)>,
    /// Source conversation, new terminal and note, until the new agent answers.
    handoffs: Vec<(String, String, String)>,
    reminder: Instant,
    /// Last prompt seen in each terminal, so a request to change accounts is followed once.
    /// True when a new turn began, because the same request can be typed again.
    asked: HashMap<String, (String, bool)>,
    /// Codex tools for an account and folder, valid while the stamp matches.
    tools: HashMap<(String, PathBuf), (u64, Vec<codex::LocalTool>)>,
    warming: bool,
    digest: Digest,
    job: Option<digest::Job>,
    store: Store,
    bin: Option<PathBuf>,
    sink: Sink,
    tx: Sender<Event>,
    smoke: bool,
    version: String,
    news: HashMap<String, Value>,
    /// Claude's allowance per account, as last reported by its own terminals.
    quota: HashMap<String, Value>,
    attempts: HashMap<String, Instant>,
    tabs: HashMap<String, pty::Tab>,
    opening: HashMap<String, Opening>,
    login: Option<Login>,
    removing: HashMap<String, u64>,
    /// Accounts that only sign out. Their profile and history stay.
    keep: HashSet<String>,
    refreshing: HashMap<String, Cancel>,
    queue: VecDeque<String>,
    dirty: Option<Instant>,
    auto_check: Instant,
    connected: bool,
    work: Work,
    shown: Value,
    cache: Arc<Mutex<sessions::Cache>>,
    scanning: bool,
    next_scan: Instant,
    /// Tab states waiting for a scan, so the notification can show the latest prompt.
    alerts: Vec<(String, String)>,
    phone: Phone,
    mobile: Mobile,
    visible: String,
    /// Tab to open when the last Windows notification is clicked.
    target: Option<String>,
    /// Conversation whose evidence the last notification was about.
    found: Option<String>,
    /// Accounts to select once their first sign-in succeeds.
    fresh: HashSet<String>,
}
struct Plan {
    kind: Kind,
    account: String,
    dir: PathBuf,
    session: Option<String>,
    /// Conversation that continues here with another account.
    source: Option<Session>,
    model: String,
}
/// Changes whenever a configuration file that Codex reads for this folder changes.
fn stamp(home: &Path, dir: &Path) -> u64 {
    let time = |p: PathBuf| {
        let time = fs::metadata(p).and_then(|m| m.modified()).ok()?;
        let time = time.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(time.as_millis() as u64)
    };
    dir.ancestors()
        .map(|d| d.join(".codex").join("config.toml"))
        .chain([home.join("config.toml")])
        .filter_map(time)
        .fold(1, |a, b| a.wrapping_mul(31).wrapping_add(b))
}
fn field(v: &Value, name: &str) -> Result<String> {
    v[name]
        .as_str()
        .map(str::to_owned)
        .context("Data tidak lengkap.")
}
fn count(v: &Value, name: &str, default: u64) -> u64 {
    v[name].as_u64().unwrap_or(default)
}
fn id_of(v: &Value) -> Result<String> {
    v.as_str()
        .map(str::to_owned)
        .or_else(|| v["id"].as_str().map(str::to_owned))
        .context("ID akun tidak valid.")
}

fn codex_config(home: &Path, api: bool) -> Result<()> {
    let config = home.join("config.toml");
    if !config.try_exists()? {
        let method = if api { "api" } else { "chatgpt" };
        write!(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(config)?,
            "forced_login_method = \"{method}\"\ncli_auth_credentials_store = \"file\"\n"
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod tests;

impl Engine {
    pub fn run(
        store: Store,
        bin: Option<PathBuf>,
        sink: Sink,
        smoke: bool,
        tx: Sender<Event>,
        rx: mpsc::Receiver<Event>,
    ) {
        if let Some(path) = bin.clone() {
            let version_tx = tx.clone();
            thread::spawn(move || {
                if let Some(v) = codex::version(&path) {
                    let _ = version_tx.send(Event::Version(v));
                }
            });
        }
        let quota = fs::read(store.base.join("claude-quota.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut work = Work::load(&store.base, &store.user);
        work.since = store::day_start(&store.config.blocked_since);
        let mut app = Self {
            signals: Signals::load(&store.base),
            proof: Proof::load(&store.base),
            journal: Arc::default(),
            used: HashSet::new(),
            again: false,
            recheck: HashSet::new(),
            told: HashSet::new(),
            handoffs: vec![],
            reminder: Instant::now() + Duration::from_secs(300),
            asked: HashMap::new(),
            tools: HashMap::new(),
            warming: false,
            digest: Digest::load(&store.base),
            job: None,
            work,
            shown: Value::Null,
            cache: Arc::default(),
            scanning: false,
            next_scan: Instant::now(),
            alerts: vec![],
            phone: Phone::new(),
            mobile: Mobile::load(&store.base),
            visible: String::new(),
            target: None,
            found: None,
            fresh: HashSet::new(),
            store,
            bin,
            sink,
            tx,
            smoke,
            version: String::new(),
            news: HashMap::new(),
            quota,
            attempts: HashMap::new(),
            tabs: HashMap::new(),
            opening: HashMap::new(),
            login: None,
            removing: HashMap::new(),
            keep: HashSet::new(),
            refreshing: HashMap::new(),
            queue: VecDeque::new(),
            dirty: None,
            auto_check: Instant::now(),
            connected: false,
        };
        app.refresh_all();
        if !smoke {
            let (base, known) = (app.store.base.clone(), app.known_accounts());
            thread::spawn(move || {
                // Starting the app comes first.
                thread::sleep(Duration::from_secs(60));
                storage::tidy(&base, &known);
            });
        }
        loop {
            let deadline = app.dirty.unwrap_or(app.auto_check).min(app.auto_check);
            let deadline = app.signals.deadline(deadline);
            let deadline = app.digest.deadline(deadline);
            let deadline = app.proof.deadline(deadline);
            let deadline = if app.scanning {
                deadline
            } else {
                deadline.min(app.next_scan)
            };
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Event::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(event) => app.handle(event),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
            if !app.smoke && app.connected && app.mobile.resume(&app.tx) {
                app.publish_mobile();
            }
            for (id, signal) in app.signals.poll(&app.tabs) {
                if signal.limits.is_object() {
                    app.claude_quota(&id, signal.limits);
                    continue;
                }
                app.follow(&id, &signal.session);
                if signal.state == "handoff" {
                    app.hand_over(&id, &signal.why);
                    continue;
                }
                app.activity(&id, &signal.state, &signal.why, true);
            }
            app.write_recaps();
            app.prove();
            if !app.scanning && Instant::now() >= app.next_scan {
                app.scan();
            }
            if app.dirty.is_some_and(|t| Instant::now() >= t) {
                app.flush()
            }
            if Instant::now() >= app.auto_check {
                app.refresh_due();
                app.publish();
            }
        }
        for c in app.refreshing.values() {
            c.stop()
        }
        for request in app.opening.values() {
            request.cancel.stop()
        }
        if let Some(a) = &app.login {
            a.cancel.stop()
        }
        if let Some(c) = &app.digest.busy {
            c.stop()
        }
        for tab in std::mem::take(&mut app.tabs).into_values() {
            app.interrupted(&tab);
        }
        if app.dirty.is_some() {
            app.flush();
        }
    }
    fn known_accounts(&self) -> HashSet<String> {
        let list = self.store.config.profiles.iter();
        list.map(|p| p.id.clone()).collect()
    }
    /// A terminal that ended in the middle of its work.
    fn interrupted(&mut self, tab: &pty::Tab) {
        // Antigravity reports nothing, so its transcript has to tell.
        let silent = |key: &str| {
            let s = self.work.session(key).ok();
            tab.kind.provider() == Provider::Antigravity
                && s.is_some_and(|s| !s.answered && s.at >= tab.started)
        };
        if let Some(key) = &tab.session
            && (matches!(tab.state.as_str(), "running" | "waiting") || silent(key))
        {
            self.work.stopped(key);
        }
    }
    /// Continue a terminal's conversation with the account the user named in its prompt.
    fn hand_over(&self, id: &str, name: &str) -> bool {
        let Some(tab) = self.tabs.get(id) else {
            return false;
        };
        let targets = self.store.config.targets();
        let mut found = handoff::find(name, &targets);
        found.retain(|a| *a != tab.profile);
        if found.is_empty() {
            self.notice("Percakapan ini sudah memakai akun itu.");
            return false;
        }
        found.retain(|a| self.news.get(*a).is_some_and(|v| v["status"] == "ready"));
        // Most remaining allowance first. An unknown allowance ranks just above an empty one.
        let left = |a: &&str| {
            let mut info = self.news[*a].clone();
            if self.store.provider(a).ok() == Some(Provider::Claude) {
                info["limits"] = self.known_quota(a, &info);
            }
            let l = &info["limits"];
            let part = |n: &str| l[n]["remaining"].as_f64().unwrap_or(5.0);
            match l["blocked"] == true {
                true => 0,
                false => 1 + part("five").min(part("week")) as u32,
            }
        };
        let Some(account) = found.into_iter().max_by_key(left) else {
            self.notice("Akun itu belum masuk. Klik + di samping Akun untuk masuk.");
            return false;
        };
        self.sink
            .event("handoff", json!({"id":id,"account":account}))
    }
    /// Claude reports prompts through its hook. For the others the transcript has them.
    fn read_requests(&mut self) {
        self.asked.retain(|id, _| self.tabs.contains_key(id));
        let mut moves = Vec::new();
        for (id, tab) in &self.tabs {
            if tab.kind.provider() == Provider::Claude {
                continue;
            }
            let Some(s) = tab.session.as_ref().and_then(|k| self.work.session(k).ok()) else {
                continue;
            };
            let now = self.work.typed(&s);
            // The first look only shows what was there before this terminal.
            let old = self.asked.get(id).cloned();
            let new = old
                .as_ref()
                .is_some_and(|(text, turn)| *text != now || *turn && !s.answered);
            if old.is_none() || new {
                self.asked.insert(id.clone(), (now.clone(), false));
            }
            if new
                && let Some(name) = handoff::account(&now)
                && !handoff::find(&name, &self.store.config.targets()).is_empty()
            {
                let silent = tab.kind.provider() == Provider::Antigravity;
                let busy = tab.state == "running" || silent && !s.answered;
                moves.push((id.clone(), name, busy));
            }
        }
        for (id, name, busy) in moves {
            // The old agent stops only when another one really takes over.
            if self.hand_over(&id, &name)
                && busy
                && let Some(tab) = self.tabs.get(&id)
            {
                tab.input("\x1b".into());
            }
        }
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now() + Duration::from_millis(220))
    }
    fn flush(&mut self) {
        self.dirty = None;
        if self.store.save().is_err() {
            self.notice("Perubahan profil belum tersimpan. Periksa izin folder aplikasi.")
        }
    }
    fn has_login(&self, id: &str) -> bool {
        self.login.as_ref().is_some_and(|a| a.id == id)
    }
    fn running(&self, id: &str) -> usize {
        self.tabs.values().filter(|t| t.profile == id).count()
    }
    fn snapshot(&self) -> Value {
        let draft = self.login.as_ref().and_then(|l| l.draft.as_ref());
        let profiles: Vec<_> = self
            .store
            .config
            .profiles
            .iter()
            .chain(draft)
            .map(|p| {
                let id = &p.id;
                let mut info = self.news.get(id).cloned().unwrap_or_else(
                    || json!({"status":if self.bin.is_some() {"checking"} else {"missing"}}),
                );
                info["id"] = json!(id);
                info["name"] = json!(p.name);
                info["provider"] = json!(p.provider().name());
                info["api"] = json!(p.api);
                info["manualDate"] = json!(p.manual_date);
                if p.provider() == Provider::Claude {
                    info["limits"] = self.known_quota(id, &info);
                }
                info["draft"] = json!(draft.is_some_and(|d| d.id == *id));
                info["running"] = json!(self.running(id));
                info["removing"] = json!(self.removing.contains_key(id));
                info["busy"] = json!(
                    self.refreshing.contains_key(id)
                        || self.removing.contains_key(id)
                        || self.has_login(id)
                );
                info
            })
            .collect();
        let shared = [Provider::Claude, Provider::Antigravity].map(|p| {
            let id = p.builtin();
            let mut info = self
                .news
                .get(id)
                .cloned()
                .unwrap_or_else(|| json!({"status":"checking"}));
            info["id"] = json!(id);
            info["name"] = json!("Utama");
            if p == Provider::Claude {
                info["limits"] = self.known_quota(id, &info);
            }
            info["provider"] = json!(p.name());
            info["running"] = json!(self.running(id));
            info["removing"] = json!(self.removing.contains_key(id));
            info["busy"] =
                json!(self.refreshing.contains_key(id) || self.removing.contains_key(id));
            info
        });
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|(id, t)| {
                json!({"id":id,"project":t.project,"session":t.session,"state":t.state,
                "provider":t.kind.provider().name(),"account":t.profile,"dir":t.dir})
            })
            .collect();
        let login = self.login.as_ref().and_then(|l| {
            profiles
                .iter()
                .find(|p| p["id"] == l.id)
                .map(|p| json!({"id":l.id,"name":p["name"],"draft":p["draft"]}))
        });
        let c = &self.store.config;
        let accounts: Vec<_> = profiles.iter().chain(&shared).collect();
        json!({"accounts":accounts,"tabs":tabs,"login":login,"folder":c.folder,
            "alerts":c.alerts,"blockedSince":c.blocked_since,"writer":c.writer,"writerModel":c.writer_model,"tools":c.tools,"motion":c.motion,
            "last":c.last,"models":c.models,"version":self.version})
    }
    fn publish(&self) {
        self.sink
            .busy(!self.tabs.is_empty() || self.login.is_some() || !self.removing.is_empty());
        if self.connected {
            self.sink.event("state", self.snapshot());
        }
    }
    fn notice(&self, s: &str) {
        self.sink.event("notice", json!(s));
    }
    fn reply(&self, id: u64, r: Result<Value>) {
        if id != 0 {
            self.sink.send(match r {
                Ok(v) => json!({"id":id,"value":v}),
                Err(e) => json!({"id":id,"error":format!("{e:#}")}),
            });
        }
    }
    /// After a login, the answer of a check that is already running is out of date.
    fn check_login(&mut self, id: String) {
        if let Some(check) = self.refreshing.get(&id) {
            check.stop();
            self.recheck.insert(id);
        } else {
            self.enqueue(id, true);
        }
    }
    fn enqueue(&mut self, id: String, priority: bool) {
        let codex = self.store.provider(&id).unwrap_or(Provider::Codex) == Provider::Codex;
        if (codex && self.bin.is_none())
            || self.has_login(&id)
            || self.removing.contains_key(&id)
            || self.refreshing.contains_key(&id)
        {
            return;
        }
        if priority {
            self.queue.retain(|item| item != &id);
            self.queue.push_front(id)
        } else if !self.queue.contains(&id) {
            self.queue.push_back(id)
        }
    }
    fn refresh_all(&mut self) {
        for (_, id, _) in self.store.homes() {
            self.enqueue(id, false)
        }
        self.enqueue(self.store.config.active.clone(), true);
        self.auto_check = Instant::now() + Duration::from_secs(180);
        self.pump();
    }
    /// Accounts in use stay current. The others are checked less often to stay light.
    fn refresh_due(&mut self) {
        self.auto_check = Instant::now() + Duration::from_secs(180);
        for (provider, id, _) in self.store.homes() {
            let codex = provider == Provider::Codex;
            let used = codex && (id == self.store.config.active || self.running(&id) > 0);
            let pause = if used {
                170
            } else if codex {
                900
            } else {
                1800
            };
            let old = |t: &Instant| t.elapsed() > Duration::from_secs(pause);
            if self.attempts.get(&id).is_none_or(old) {
                self.enqueue(id, used);
            }
        }
        self.pump();
    }
    fn pump(&mut self) {
        while self.refreshing.len() < 2 {
            let Some(id) = self.queue.pop_front() else {
                break;
            };
            let Ok(provider) = self.store.provider(&id) else {
                continue;
            };
            if self.has_login(&id) || self.removing.contains_key(&id) {
                continue;
            }
            let home = self.store.home(&id);
            let (tx, cancel) = (self.tx.clone(), Cancel::default());
            let agent = match provider {
                Provider::Codex => None,
                Provider::Claude => Some(Agent::Claude),
                Provider::Antigravity => Some(Agent::Antigravity),
            };
            if let Some(agent) = agent {
                if self.smoke {
                    // Tests never touch the real sign-in shared with other windows.
                    self.news.insert(id, json!({"status":"signedOut"}));
                    continue;
                }
                let own = id != provider.builtin();
                self.refreshing.insert(id.clone(), cancel.clone());
                thread::spawn(move || {
                    let result = home.and_then(|home| accounts::check(agent, &home, own, cancel));
                    let _ = tx.send(Event::Checked(id, result));
                });
                continue;
            }
            let Some(bin) = self.bin.clone() else {
                continue;
            };
            self.refreshing.insert(id.clone(), cancel.clone());
            thread::spawn(move || {
                let result = home.and_then(|home| {
                    codex::check(&bin, &home, cancel, |a| {
                        let _ = tx.send(Event::Identity(id.clone(), a));
                    })
                });
                let _ = tx.send(Event::Checked(id, result));
            });
        }
    }
    fn identity(&mut self, id: &str, info: Value) {
        if self.removing.contains_key(id) {
            return;
        }
        let Ok(ix) = self.store.index(id) else { return };
        let p = &mut self.store.config.profiles[ix];
        let owner = codex::owner(info["email"].as_str().unwrap_or_default());
        if !owner.is_empty() && p.owner != owner {
            if !p.owner.is_empty() {
                p.manual_date.clear();
            }
            p.owner = owner;
            self.changed();
        }
        if self
            .news
            .get(id)
            .is_some_and(|old| old["email"] == info["email"] && old["status"] == "ready")
        {
            return;
        }
        self.news.insert(id.to_owned(), info);
        self.publish();
    }
    fn checked(&mut self, id: String, result: Result<Value>) {
        self.refreshing.remove(&id);
        self.attempts.insert(id.clone(), Instant::now());
        if self.removing.contains_key(&id) {
            self.logout(id)
        } else if let Ok(provider) = self.store.provider(&id) {
            let info = result.unwrap_or_else(|_| {
                let mut prev = self
                    .news
                    .remove(&id)
                    .filter(|v| v["status"] == "ready" || v["status"] == "signedOut")
                    .unwrap_or_else(|| json!({"status":"offline"}));
                prev["error"] = json!(if provider == Provider::Codex {
                    "Kuota gagal diperbarui. Periksa koneksi."
                } else {
                    "Status akun belum terbaca."
                });
                prev
            });
            if info["status"] == "ready" && self.fresh.remove(&id) {
                self.select(&id);
                self.notice("Akun terhubung.");
            }
            let mut info = info;
            if provider == Provider::Claude && info["limits"].is_object() {
                let limits = info["limits"].take();
                self.keep_quota(id.clone(), info["email"].clone(), limits);
            }
            if provider == Provider::Codex
                && let Ok(home) = self.store.home(&id)
            {
                info["models"] = json!(accounts::codex_models(&home));
            }
            self.news.insert(id.clone(), info);
            if self.recheck.remove(&id) {
                self.enqueue(id, true);
            }
            self.warm();
        }
        self.pump();
        self.publish();
    }
    fn warm(&mut self) {
        let id = self.store.config.last.clone();
        let dir = self.store.config.folder.clone();
        let ready = self.news.get(&id).is_some_and(|v| v["status"] == "ready");
        if self.warming || self.smoke || self.store.config.tools || !ready {
            return;
        }
        let (Ok(Provider::Codex), Ok(home), Some(bin)) = (
            self.store.provider(&id),
            self.store.home(&id),
            self.bin.clone(),
        ) else {
            return;
        };
        let (key, now) = ((id, dir), stamp(&home, &self.store.config.folder));
        if self.tools.get(&key).is_some_and(|t| t.0 == now) {
            return;
        }
        self.warming = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let tools = codex::local_tools(&bin, &home, &key.1, Cancel::default());
            let _ = tx.send(Event::Warmed(key, now, tools));
        });
    }
    fn select(&mut self, id: &str) {
        match self.store.provider(id) {
            Ok(Provider::Codex) => self.store.config.active = id.into(),
            Ok(Provider::Claude) => self.store.config.claude = id.into(),
            _ => (),
        }
        self.store.config.last = id.into();
        self.changed();
    }
    /// Create a profile whose sign-in happens in a terminal tab or with a key.
    fn add_account(&mut self, data: &Value) -> Result<String> {
        let provider = Provider::parse(&field(data, "provider")?)?;
        ensure!(
            provider != Provider::Antigravity,
            "Antigravity menyimpan satu akun untuk setiap pengguna Windows."
        );
        let api = provider == Provider::Codex && data["api"] == true;
        let id = Uuid::new_v4().to_string();
        let mut name = store::label(data["name"].as_str().unwrap_or_default());
        if name.is_empty() {
            let same = |p: &&Profile| p.provider() == provider;
            let count = self.store.config.profiles.iter().filter(same).count();
            name = format!("{} {}", provider.title(), count + 1);
        }
        let home = self.store.home(&id)?;
        fs::create_dir_all(&home).context("Folder profil tidak bisa dibuat.")?;
        if provider == Provider::Codex {
            codex_config(&home, api)?;
        }
        let mut next = self.store.config.clone();
        next.profiles.push(Profile {
            id: id.clone(),
            name,
            provider: provider.name().into(),
            api,
            ..Default::default()
        });
        self.store.commit(next)?;
        self.news.insert(id.clone(), json!({"status":"signedOut"}));
        self.fresh.insert(id.clone());
        Ok(id)
    }
    fn key_login(&mut self, data: &Value, reply: u64) -> Result<()> {
        let bin = self.bin.clone().context("Codex CLI tidak ditemukan.")?;
        let key = field(data, "key")?;
        let token = data["token"] == true;
        let id = match data["id"].as_str() {
            Some(id) => {
                ensure!(self.store.api(id), "Akun ini tidak memakai kunci API.");
                ensure!(
                    self.running(id) == 0,
                    "Tutup terminal akun ini terlebih dahulu."
                );
                id.to_owned()
            }
            None => {
                self.add_account(&json!({"provider":"codex","api":true,"name":data["name"]}))?
            }
        };
        self.publish();
        let (home, tx, draft) = (self.store.home(&id)?, self.tx.clone(), data["id"].is_null());
        thread::spawn(move || {
            let result = accounts::codex_key(&bin, &home, token, &key);
            let failed = draft && result.is_err();
            let _ = tx.send(Event::Answer(reply, result.map(|()| Value::Null)));
            let done = if failed {
                Err(anyhow::anyhow!("batal"))
            } else {
                Ok(())
            };
            let _ = tx.send(Event::KeyLogin(id, done));
        });
        Ok(())
    }
    fn scan(&mut self) {
        self.scanning = true;
        let (homes, cache, tx) = (self.store.homes(), self.cache.clone(), self.tx.clone());
        let user = self.store.user.clone();
        thread::spawn(move || {
            let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
            let _ = tx.send(Event::Scanned(sessions::scan(
                &homes,
                &user,
                &mut cache,
                codex::now(),
            )));
        });
    }
    fn soon(&mut self) {
        // A scan already under way may have read the files too early.
        self.again |= self.scanning;
        self.next_scan = self
            .next_scan
            .min(Instant::now() + Duration::from_millis(900));
    }
    fn scanned(&mut self, list: Vec<Session>) {
        self.scanning = false;
        let pause = if self.tabs.is_empty() { 120 } else { 30 };
        self.next_scan = Instant::now() + Duration::from_secs(pause);
        let again = std::mem::take(&mut self.again);
        if again {
            self.soon();
        }
        let before: HashMap<_, _> = self
            .work
            .sessions
            .iter()
            .filter(|s| !s.answered)
            .map(|s| (s.key(), s.at))
            .collect();
        self.work.update(list);
        self.match_tabs();
        self.link_proof();
        self.digest.wake();
        self.publish();
        self.publish_work();
        self.remind();
        self.settle_handoffs();
        self.read_requests();
        // After an early scan the alerts wait for the one that has the answer.
        if !again {
            for (id, state) in std::mem::take(&mut self.alerts) {
                self.alert(&id, &state);
            }
        }
        // Work in other windows, and Antigravity, which reports nothing itself.
        let now = codex::now();
        let done = self.work.sessions.iter().filter(|s| {
            s.answered && now.saturating_sub(s.at) < 300_000 && before.contains_key(&s.key())
        });
        for s in done.cloned().collect::<Vec<_>>() {
            let key = Some(s.key());
            let tab = self.tabs.iter().find(|(_, t)| t.session == key);
            let tab = tab.map(|(id, _)| id.clone());
            let seen = tab.as_ref() == Some(&self.visible) && self.sink.focused();
            let reported = tab.is_some() && s.provider != Provider::Antigravity;
            if !self.smoke && tab.is_some() && !reported {
                let status = if self.work.blocker(&s).is_some() {
                    Status::Blocked
                } else {
                    Status::Done
                };
                self.phone.send(&self.store.base, status, s.provider);
            }
            if reported || seen || !self.store.config.alerts || self.smoke {
                continue;
            }
            if let Some(blocker) = self.work.blocker(&s) {
                self.target = tab;
                self.found = None;
                self.announce_blocker(&s, &blocker, "", "");
                continue;
            }
            let title = match tab {
                Some(_) => "Selesai",
                None => "Selesai di jendela lain",
            };
            self.target = tab;
            self.found = None;
            self.announce(title, s.provider, Some(&s), "");
        }
    }
    /// Codex and Antigravity choose their own session ID after the first prompt.
    fn match_tabs(&mut self) {
        let mut taken: HashSet<_> = self
            .tabs
            .values()
            .filter_map(|t| t.session.clone())
            .collect();
        // Codex reports its turns, so a terminal without one cannot own a conversation yet.
        let open: Vec<_> = self
            .tabs
            .iter()
            .filter(|(_, t)| t.session.is_none() && t.kind.is_agent())
            .filter(|(_, t)| {
                t.kind != Kind::Codex || !matches!(t.state.as_str(), "" | "open" | "ready")
            })
            .map(|(id, t)| {
                (
                    id.clone(),
                    t.kind.provider(),
                    t.profile.clone(),
                    t.dir.clone(),
                )
            })
            .collect();
        let mut linked = Vec::new();
        for (id, provider, account, dir) in &open {
            // With two terminals or two conversations the owner is uncertain.
            let same = |t: &&(String, Provider, String, PathBuf)| {
                (t.1, &t.2, &t.3) == (*provider, account, dir)
            };
            if open.iter().filter(same).count() != 1 {
                continue;
            }
            let tab = self.tabs.get_mut(id).unwrap();
            let mut found = self.work.sessions.iter().filter(|s| {
                s.provider == *provider
                    && s.account == *account
                    && s.at >= tab.started
                    && s.cwd == *dir
                    && !taken.contains(&s.key())
            });
            if let (Some(s), None) = (found.next(), found.next()) {
                taken.insert(s.key());
                tab.session = Some(s.key());
                linked.push((s.key(), tab.project.clone()));
            }
        }
        for (key, project) in linked {
            self.work.inherit(&key, &project);
        }
    }
    /// Check reports that agents wrote for chats with evidence.
    fn prove(&mut self) {
        let Some(job) = self.proof.job() else {
            return;
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Event::Proved(Box::new(proof::run(job)), None));
        });
    }
    fn link_proof(&mut self) {
        for (id, tab) in &self.tabs {
            if let Some(key) = &tab.session {
                self.proof.link(id, key);
            }
        }
        // Agents that choose their own conversation ID name their evidence in the answer.
        for s in &self.work.sessions {
            self.proof.claim(&s.key(), &s.answer);
        }
        self.proof.close(|id| self.tabs.contains_key(id));
        self.publish_proof();
    }
    fn publish_proof(&self) {
        if self.connected {
            self.sink.event("proof", self.proof.state());
        }
    }
    fn proved(&mut self, done: proof::Done, reply: Option<u64>) {
        let (id, key) = (done.id.clone(), done.key.clone());
        let result = self.proof.finish(done);
        self.link_proof();
        if let Some(reply) = reply {
            let answer = match &result {
                Some((_, problem)) if problem.is_empty() => self
                    .proof
                    .pdf(&key)
                    .context("PDF belum tersedia.")
                    .and_then(|p| crate::desktop::browse(&p.to_string_lossy()))
                    .map(|()| Value::Null),
                Some((_, problem)) => Err(anyhow::anyhow!("{problem}")),
                None => Err(anyhow::anyhow!("Laporan bukti belum bisa dibaca.")),
            };
            return self.reply(reply, answer);
        }
        let Some((title, problem)) = result else {
            return;
        };
        let text = match problem.as_str() {
            "" => "Klik untuk memeriksa hasilnya.",
            text => text,
        };
        let key = match key.as_str() {
            "" => self.tabs.get(&id).and_then(|t| t.session.clone()),
            _ => Some(key),
        };
        if self.sink.focused() {
            let value = json!({"key":key,"title":title,"problem":problem});
            self.sink.event("proofReady", value);
        } else if self.store.config.alerts && !self.smoke {
            self.target = None;
            self.found = key;
            self.sink.notify("Bukti siap", &title, text, false);
        }
    }
    fn publish_work(&mut self) {
        if self.connected {
            let state = self.work.state(&self.digest);
            if state != self.shown {
                self.sink.event("work", state.clone());
                self.shown = state;
            }
        }
    }
    /// `/clear` in Claude starts a new conversation in the same terminal.
    fn claude_quota(&mut self, id: &str, limits: Value) {
        if let Some(tab) = self.tabs.get(id) {
            let (id, email) = (tab.profile.clone(), self.news.get(&tab.profile));
            let email = email.map_or(Value::Null, |v| v["email"].clone());
            self.keep_quota(id, email, limits);
        }
    }
    fn keep_quota(&mut self, id: String, email: Value, limits: Value) {
        let entry = json!({"email":email,"limits":limits});
        if entry["email"].as_str().is_none_or(str::is_empty) || self.quota.get(&id) == Some(&entry)
        {
            return;
        }
        self.quota.insert(id, entry);
        let _ = store::write_file(&self.store.base.join("claude-quota.json"), &self.quota);
        self.publish();
    }
    /// A window that has passed its reset is full again.
    fn known_quota(&self, id: &str, info: &Value) -> Value {
        let Some(q) = self.quota.get(id).filter(|q| q["email"] == info["email"]) else {
            return Value::Null;
        };
        let mut limits = q["limits"].clone();
        let mut blocked = false;
        for name in ["five", "week"] {
            let w = &mut limits[name];
            if w["reset"].as_u64().is_some_and(|t| t <= codex::now()) {
                *w = json!({"remaining":100.0,"reset":null});
            }
            blocked |= w["remaining"].as_f64() == Some(0.0);
        }
        limits["blocked"] = json!(blocked);
        limits
    }
    fn follow(&mut self, id: &str, session: &str) {
        let key = format!("claude:{session}");
        let used = self.tabs.values().any(|t| t.session.as_ref() == Some(&key));
        if !session.is_empty()
            && !used
            && let Some(tab) = self.tabs.get_mut(id)
        {
            tab.session = Some(key);
            self.publish();
        }
    }
    fn activity(&mut self, id: &str, state: &str, why: &str, hook: bool) {
        if !matches!(
            state,
            "running" | "waiting" | "error" | "done" | "ready" | "open"
        ) {
            return;
        }
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        if hook {
            self.sink
                .event("activity", json!({"id":id,"state":state,"why":why}));
        }
        if state != "waiting" || !why.is_empty() {
            tab.why = crate::sessions::clip(why, 160);
        }
        if tab.state == state {
            return;
        }
        let worked = tab.busy_since > 0;
        let old = std::mem::replace(&mut tab.state, state.into());
        let key = tab.session.clone();
        match state {
            "running" => {
                if tab.busy_since == 0 {
                    tab.busy_since = codex::now()
                }
            }
            "waiting" => self.alerts.push((id.into(), state.into())),
            "done" | "error" => {
                tab.busy_since = 0;
                if worked || state == "error" {
                    self.alerts.push((id.into(), state.into()));
                }
            }
            _ => (),
        }
        let busy = matches!(old.as_str(), "running" | "waiting");
        if state == "running"
            && !busy
            && let Some(asked) = self.asked.get_mut(id)
        {
            asked.1 = true;
        }
        if let Some(key) = key {
            match state {
                "running" if !busy => self.work.resumed(&key),
                // Agents go back to ready without an answer only when they are interrupted.
                "ready" if busy => self.work.stopped(&key),
                "done" => self.work.finished(&key),
                _ => (),
            }
            self.publish_work();
        }
        self.soon();
        self.publish();
    }
    /// A focused window can still be unattended. Only silence the Windows balloon.
    fn alert(&mut self, id: &str, state: &str) {
        let Some(tab) = self.tabs.get(id) else { return };
        if tab.state != state || self.smoke {
            return;
        }
        let provider = tab.kind.provider();
        let session = tab.session.as_ref();
        let session = session.and_then(|s| self.work.session(s).ok());
        if tab.kind.is_agent() && (provider != Provider::Antigravity || state != "done") {
            let status = match state {
                "waiting" => Status::Waiting,
                "error" => Status::Error,
                _ if session
                    .as_ref()
                    .is_some_and(|s| self.work.blocker(s).is_some()) =>
                {
                    Status::Blocked
                }
                _ => Status::Done,
            };
            self.phone.send(&self.store.base, status, provider);
        }
        if !self.store.config.alerts || (self.visible == id && self.sink.focused()) {
            return;
        }
        let (title, fallback) = match state {
            "waiting" if !tab.why.is_empty() => ("Butuh kamu", tab.why.as_str()),
            "waiting" => ("Butuh kamu", "Agen menunggu jawabanmu."),
            "error" => (
                "Berhenti karena error",
                "Buka terminalnya untuk melihat sebabnya.",
            ),
            _ => ("Selesai", "Agen selesai menjawab."),
        };
        self.target = Some(id.into());
        if state == "done"
            && let Some(s) = &session
            && let Some(blocker) = self.work.blocker(s)
        {
            return self.announce_blocker(s, &blocker, "", "");
        }
        self.announce(title, provider, session.as_ref(), fallback);
    }
    /// A recap found something only the user can do. Old work stays silent.
    fn ask(&mut self, keys: Vec<String>) {
        if self.smoke {
            return;
        }
        let found: Vec<_> = keys
            .iter()
            .filter_map(|k| self.work.session(k).ok())
            .collect();
        for s in found {
            let key = s.key();
            let tab = self.tabs.iter();
            let tab = tab.filter(|(_, t)| t.session.as_deref() == Some(&key));
            let tab = tab.map(|(id, _)| id.clone()).next();
            let seen = tab.as_ref() == Some(&self.visible) && self.sink.focused();
            // The user may have replied while the recap was being written.
            let replied = self
                .digest
                .get(&key)
                .is_none_or(|e| e.print != digest::print(&s))
                || tab
                    .as_ref()
                    .is_some_and(|id| self.tabs[id].state == "running");
            if replied || codex::now().saturating_sub(s.at) > 3_600_000 {
                continue;
            }
            let entry = self.digest.get(&key).cloned().unwrap_or_default();
            if let Some(id) = &tab
                && self.tabs[id].state != "waiting"
            {
                if entry.blocker.is_empty() {
                    self.phone
                        .send(&self.store.base, Status::Waiting, s.provider);
                } else if self.work.counts(&s) && self.work.blocker(&s).is_none() {
                    self.phone
                        .send(&self.store.base, Status::Blocked, s.provider);
                }
            }
            if seen || !self.store.config.alerts {
                continue;
            }
            self.target = tab;
            self.found = None;
            if !entry.blocker.is_empty() {
                if !self.work.counts(&s) {
                    continue;
                }
                self.announce_blocker(&s, &entry.blocker, &entry.ask, &entry.level);
                continue;
            }
            let ask = entry.ask;
            self.announce("Butuh kamu", s.provider, Some(&s), &ask);
        }
    }
    /// Work given to another account counts as handled once the new agent has answered.
    fn settle_handoffs(&mut self) {
        let mut wait = Vec::new();
        for (source, tab, note) in std::mem::take(&mut self.handoffs) {
            let open = self.tabs.get(&tab);
            let session = open.and_then(|t| t.session.clone());
            let next = session.and_then(|key| self.work.session(&key).ok());
            if next.is_some_and(|s| s.answered) {
                let _ = self.work.mark(&source, "done", &note);
                self.publish_work();
            } else if open.is_some() {
                wait.push((source, tab, note));
            }
        }
        self.handoffs = wait;
    }
    fn announce_blocker(&mut self, s: &Session, blocker: &str, ask: &str, level: &str) {
        // The quick check and the recap can both find the same one.
        if !self.told.insert((s.key(), digest::print(s))) {
            return;
        }
        let project = self.work.project(s, &self.digest);
        let name = match project.as_str() {
            "" | "Lainnya" => self.work.title(s, &self.digest),
            _ => project,
        };
        let title = match level {
            "tinggi" => format!("Terblokir, penting · {name}"),
            _ => format!("Terblokir · {name}"),
        };
        let action = match ask {
            "" => String::new(),
            _ => format!("Kamu: {ask}"),
        };
        self.sink.notify(&title, blocker, &action, true);
    }
    /// Blocked and postponed work is easy to forget, so it is repeated every four hours.
    fn remind(&mut self) {
        if Instant::now() < self.reminder || !self.store.config.alerts || self.smoke {
            return;
        }
        if self.sink.focused() {
            self.reminder = Instant::now() + Duration::from_secs(600);
            return;
        }
        let rows = self.work.blocked(&self.digest);
        let line = |r: &(String, String)| format!("{}: {}", r.0, r.1);
        if let Some(first) = rows.first() {
            self.target = None;
            self.sink.notify(
                &format!("{} pekerjaan masih terblokir", rows.len()),
                &line(first),
                &rows.get(1).map(line).unwrap_or_default(),
                true,
            );
        } else if let [first, rest @ ..] = self.work.waiting(&self.digest).as_slice() {
            self.target = None;
            self.sink.notify(
                &format!("{} pekerjaan mau kamu lanjutkan", rest.len() + 1),
                first,
                rest.first().map_or("", String::as_str),
                false,
            );
        }
        self.reminder = Instant::now() + Duration::from_secs(4 * 3600);
    }
    /// The notification carries both the last prompt and its result.
    fn announce(&self, title: &str, provider: Provider, s: Option<&Session>, fallback: &str) {
        let name = s.map_or(provider.title().to_owned(), |s| {
            let project = self.work.project(s, &self.digest);
            let title = self.work.title(s, &self.digest);
            match project.as_str() {
                "" | "Lainnya" => title,
                _ => format!("{project}: {title}"),
            }
        });
        let result = s
            .filter(|s| s.answered && !title.starts_with("Butuh"))
            .map(|s| crate::recap::build(s).now)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| fallback.to_owned());
        let prompt = s.map_or("", |s| s.prompt());
        self.sink
            .notify(&format!("{title} · {name}"), prompt, &result, false);
    }
    fn writer(&self) -> Option<digest::Writer> {
        let id = self
            .store
            .config
            .writer
            .clone()
            .filter(|id| !id.is_empty())?;
        let provider = self.store.provider(&id).ok()?;
        let bin = match provider {
            Provider::Codex => self.bin.clone()?,
            Provider::Claude => Agent::Claude.find().ok()?,
            Provider::Antigravity => return None,
        };
        (!self.has_login(&id) && !self.removing.contains_key(&id)).then_some(digest::Writer {
            bin,
            home: self.store.home(&id).ok()?,
            provider,
            own_login: id != provider.builtin(),
            model: self.store.config.writer_model.clone(),
        })
    }
    fn write_recaps(&mut self) {
        if self.smoke || !self.digest.due() {
            return;
        }
        let Some(writer) = self.writer() else {
            self.digest.rest();
            return;
        };
        let Some(job) = self.digest.job(&self.work.sessions, codex::now()) else {
            return;
        };
        let (tx, cancel, text) = (self.tx.clone(), Cancel::default(), job.text.clone());
        self.digest.busy = Some(cancel.clone());
        self.job = Some(job);
        self.publish_work();
        thread::spawn(move || {
            let _ = tx.send(Event::Digested(digest::run(&writer, &text, &cancel)));
        });
    }
    /// Every prompt with its result, for one conversation or for a period.
    fn history(&self, d: &Value, reply: u64) -> Result<()> {
        let (from, to) = (count(d, "from", 0), count(d, "to", u64::MAX));
        let list = match d["id"].as_str() {
            Some(key) => vec![self.work.session(key)?],
            None => self.work.sessions.clone(),
        };
        let names: HashMap<_, _> = list
            .iter()
            .map(|s| {
                let title = self.work.title(s, &self.digest);
                (s.key(), (title, self.work.project(s, &self.digest)))
            })
            .collect();
        let (cache, tx) = (self.journal.clone(), self.tx.clone());
        thread::spawn(move || {
            let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
            let rows: Vec<_> = journal::range(&list, from, to, &mut cache)
                .into_iter()
                .map(|(key, turn)| {
                    let (title, project) = &names[&key];
                    json!({"key":key,"title":title,"project":project,"turn":turn})
                })
                .collect();
            let _ = tx.send(Event::Answer(reply, Ok(json!(rows))));
        });
        Ok(())
    }
    /// Facts for another agent: position, latest prompts, and the state of the folder.
    fn packet(&self, s: &Session, dir: &Path) -> impl FnOnce() -> String + Send + 'static {
        let mut name = self.work.title(s, &self.digest);
        let project = self.work.project(s, &self.digest);
        if !project.is_empty() {
            name = format!("{project}, {name}");
        }
        let (_, now, next, _) = self.work.position(s, &self.digest);
        let mut others: Vec<_> = self
            .tabs
            .values()
            .filter(|t| t.dir == dir && t.kind.is_agent())
            .map(|t| t.kind.provider().title().to_owned())
            .collect();
        others.sort();
        others.dedup();
        let (s, dir, user) = (s.clone(), dir.to_owned(), self.store.user.clone());
        move || {
            let git = projects::root(&dir, &user).and_then(|root| projects::git(&root, &user));
            projects::packet(&projects::Handoff {
                name: &name,
                path: &dir,
                source: Some(&s),
                summary: &now,
                next: &next,
                git: git.as_ref(),
                others: &others,
                now: codex::now(),
            })
        }
    }
    fn start_login(&mut self, data: &Value) -> Result<()> {
        let bin = self
            .bin
            .clone()
            .context("Pasang Codex CLI lalu buka ulang Super Terminal.")?;
        ensure!(
            self.login.is_none(),
            "Selesaikan login yang sedang berjalan."
        );
        let mut draft = None;
        let id = if let Some(id) = data["id"].as_str() {
            self.store.index(id)?;
            ensure!(
                self.store.provider(id)? == Provider::Codex && !self.store.api(id),
                "Akun ini memakai cara login lain."
            );
            ensure!(
                !self.removing.contains_key(id),
                "Akun ini sedang dikeluarkan."
            );
            // Signing in replaces whatever a check would find.
            if let Some(check) = self.refreshing.get(id) {
                check.stop();
            }
            ensure!(
                self.running(id) == 0,
                "Tutup terminal akun ini sebelum login ulang."
            );
            id.to_owned()
        } else {
            let id = Uuid::new_v4().to_string();
            let mut name = store::label(data["name"].as_str().unwrap_or_default());
            if name.is_empty() {
                name = format!("Akun {}", self.store.config.profiles.len() + 1)
            }
            draft = Some(Profile {
                id: id.clone(),
                name,
                ..Default::default()
            });
            id
        };
        let home = self.store.home(&id)?;
        fs::create_dir_all(&home).context("Folder profil tidak bisa dibuat.")?;
        if id != "default" {
            codex_config(&home, false)?;
        }
        self.queue.retain(|x| x != &id);
        let (tx, cancel, smoke) = (self.tx.clone(), Cancel::default(), self.smoke);
        let private = data["privateWindow"] == true;
        self.login = Some(Login {
            id: id.clone(),
            draft,
            cancel: cancel.clone(),
            cancel_reply: None,
        });
        self.publish();
        thread::spawn(move || {
            let r = codex::login(&bin, &home, cancel, private, smoke);
            let _ = tx.send(Event::LoggedIn(id, r));
        });
        Ok(())
    }
    fn finish_login(&mut self, id: String, result: Result<()>) {
        if !self.has_login(&id) {
            return;
        }
        let login = self.login.take().unwrap();
        let saved = self
            .store
            .home(&id)
            .ok()
            .is_some_and(|p| p.join("auth.json").is_file());
        let removing = self.removing.contains_key(&id);
        if let Some(draft) = login.draft
            && (saved || result.is_ok())
        {
            self.store.config.profiles.push(draft);
            self.changed();
        }
        if removing {
            if self.store.index(&id).is_ok() {
                self.logout(id.clone());
            } else if let Some(reply) = self.removing.remove(&id) {
                self.reply(reply, Ok(Value::Null));
            }
        } else if self.store.index(&id).is_ok() {
            if result.is_ok() && !login.cancel.stopped() {
                self.select(&id);
                self.notice("Akun terhubung.");
            }
            self.check_login(id);
            self.pump();
        }
        if let Err(e) = result
            && !login.cancel.stopped()
        {
            self.notice(&e.to_string());
        }
        if let Some(reply) = login.cancel_reply {
            self.reply(reply, Ok(Value::Null));
        }
        self.publish();
    }
    fn remove(&mut self, id: String, reply: u64, close: bool, keep: bool) -> Result<()> {
        ensure!(
            keep || !Provider::ALL.iter().any(|p| p.builtin() == id),
            "Profil bawaan juga digunakan oleh CLI utama."
        );
        ensure!(
            self.bin.is_some() || self.store.provider(&id).ok() != Some(Provider::Codex),
            "Codex CLI diperlukan untuk mengeluarkan akun."
        );
        ensure!(!self.removing.contains_key(&id), "Akun sedang dikeluarkan.");
        if !self.has_login(&id) {
            self.store.provider(&id)?;
        }
        self.store.home(&id)?;
        ensure!(
            self.running(&id) == 0 || close,
            "Konfirmasi penutupan terminal akun ini terlebih dahulu."
        );
        if self.store.config.writer.as_deref() == Some(id.as_str()) {
            if let Some(c) = &self.digest.busy {
                c.stop()
            }
            self.store.config.writer = Some(String::new());
            self.changed();
        }
        let pending: Vec<_> = self
            .opening
            .iter()
            .filter(|(_, r)| r.account == id)
            .map(|(k, _)| k.clone())
            .collect();
        for key in pending {
            self.cancel_open(&key);
        }
        let ending: Vec<_> = self
            .tabs
            .iter()
            .filter(|(_, t)| t.profile == id)
            .map(|(k, _)| k.clone())
            .collect();
        for key in ending {
            if let Some(tab) = self.tabs.remove(&key) {
                self.interrupted(&tab);
                self.sink.event("exit", json!({"id":key,"exitCode":null}));
            }
        }
        self.queue.retain(|x| x != &id);
        self.removing.insert(id.clone(), reply);
        if keep {
            self.keep.insert(id.clone());
        }
        if let Some(login) = self.login.as_ref().filter(|a| a.id == id) {
            login.cancel.stop()
        } else if let Some(check) = self.refreshing.get(&id) {
            check.stop()
        } else {
            self.logout(id)
        }
        self.publish();
        Ok(())
    }
    fn logout(&self, id: String) {
        let (tx, bin, home) = (self.tx.clone(), self.bin.clone(), self.store.home(&id));
        let provider = self.store.provider(&id).unwrap_or(Provider::Codex);
        thread::spawn(move || {
            let result = home.and_then(|path| {
                match provider {
                    Provider::Claude => {
                        return accounts::claude_logout(&path, id != provider.builtin());
                    }
                    Provider::Antigravity => return accounts::antigravity_logout(&path),
                    Provider::Codex => (),
                }
                if let Ok(meta) = fs::symlink_metadata(path.join("auth.json")) {
                    ensure!(
                        meta.file_attributes() & 0x400 == 0,
                        "Berkas akun tidak aman."
                    );
                }
                codex::logout(
                    bin.as_deref().context("Codex CLI tidak ditemukan.")?,
                    &path,
                    Cancel::default(),
                )
            });
            let _ = tx.send(Event::LoggedOut(id, result));
        });
    }
    fn finish_logout(&mut self, id: String, result: Result<()>) {
        let Some(reply) = self.removing.remove(&id) else {
            return;
        };
        let keep = self.keep.remove(&id);
        let result = result.and_then(|()| {
            self.fresh.remove(&id);
            self.recheck.remove(&id);
            if self.quota.remove(&id).is_some() {
                let _ = store::write_file(&self.store.base.join("claude-quota.json"), &self.quota);
            }
            if keep {
                self.news.insert(id.clone(), json!({"status":"signedOut"}));
                self.attempts.insert(id.clone(), Instant::now());
                return Ok(Value::Null);
            }
            let mut next = self.store.config.clone();
            next.profiles.retain(|p| p.id != id);
            if next.active == id {
                next.active = "default".into()
            }
            if next.claude == id {
                next.claude = Provider::Claude.builtin().into()
            }
            self.store.commit(next)?;
            self.news.remove(&id);
            self.attempts.remove(&id);
            Ok(Value::Null)
        });
        if result.is_err() {
            self.enqueue(id, true);
            self.pump()
        }
        self.publish();
        self.reply(reply, result);
    }
    /// Only folders this app already knows are accepted from the interface.
    fn known(&self, path: &str) -> Result<PathBuf> {
        let wanted = projects::plain(Path::new(path));
        [self.store.config.folder.clone(), self.store.user.clone()]
            .into_iter()
            .chain(self.work.folders())
            .chain(self.used.iter().cloned())
            .find(|p| projects::plain(p) == wanted && p.is_dir())
            .context("Folder ini sudah tidak ada. Pilih folder lain di panel kiri.")
    }
    /// Resolve identifiers from the interface. Folders must already be known here.
    fn plan(&mut self, d: &Value) -> Result<Plan> {
        let account = field(d, "account")?;
        let provider = self.store.provider(&account)?;
        let raw = field(d, "kind")?;
        let mut kind = Kind::parse(if raw == "agent" {
            provider.name()
        } else {
            &raw
        })?;
        ensure!(
            kind == Kind::Shell || kind.provider() == provider,
            "Akun ini milik layanan lain."
        );
        let model = d["model"].as_str().unwrap_or_default().trim().to_owned();
        ensure!(
            pty::valid_model(&model),
            "Nama model tidak valid. Periksa ejaannya atau pilih Bawaan."
        );
        let mut dir = match d["folder"].as_str() {
            Some(path) => self.known(path)?,
            None => self.store.config.folder.clone(),
        };
        let (mut session, mut source) = (None, None);
        if let Some(key) = d["session"].as_str() {
            let s = self.work.session(key)?;
            kind = Kind::parse(provider.name())?;
            // Claude finds a conversation only from the folder it started in.
            if s.account == account && s.provider == provider && s.start.is_dir() {
                ensure!(
                    !self
                        .tabs
                        .values()
                        .any(|t| t.session.as_deref() == Some(key)),
                    "Percakapan ini sudah terbuka."
                );
                dir = s.start;
                session = Some(s.id);
            } else {
                dir = self.work.folder(&s);
                source = Some(s);
            }
        }
        ensure!(
            !self.has_login(&account) && !self.removing.contains_key(&account),
            "Akun ini sedang masuk atau keluar. Tunggu sebentar, lalu coba lagi."
        );
        ensure!(
            !kind.is_codex() || self.bin.is_some(),
            "Codex CLI belum terpasang."
        );
        // An unfinished or failed check is no reason to refuse. Codex reports its own problems.
        let status = self.news.get(&account).and_then(|v| v["status"].as_str());
        ensure!(
            !kind.is_codex() || !matches!(status, Some("signedOut" | "other")),
            "Akun ini belum masuk. Klik + di samping Akun lalu pilih profil ini."
        );
        ensure!(
            !kind.is_login() || self.running(&account) == 0,
            "Tutup terminal akun ini sebelum login."
        );
        let id = field(d, "id")?;
        ensure!(
            store::valid_id(&id) && !self.tabs.contains_key(&id) && !self.opening.contains_key(&id),
            "ID terminal tidak valid."
        );
        Ok(Plan {
            kind,
            account,
            dir,
            session,
            source,
            model,
        })
    }
    /// Read Codex tools and build the packet without blocking other terminals.
    fn prepare_open(&mut self, plan: Plan, d: &Value, reply: u64) -> Result<()> {
        let id = field(d, "id")?;
        let home = self.store.home(&plan.account)?;
        let dir = plan.dir;
        let light = plan.kind.is_codex() && !self.store.config.tools;
        let bin = self.bin.clone().filter(|_| light);
        let packet = plan.source.as_ref().map(|s| self.packet(s, &dir));
        let tx = self.tx.clone();
        let cancel = Cancel::default();
        self.opening.insert(
            id.clone(),
            Opening {
                data: d.clone(),
                account: plan.account,
                dir: dir.clone(),
                reply,
                cancel: cancel.clone(),
            },
        );
        thread::spawn(move || {
            let mut notice = String::new();
            let mut skip = vec![];
            if let Some(bin) = bin {
                // Opening with every tool is slower but always better than not opening.
                match codex::local_tools(&bin, &home, &dir, cancel) {
                    Ok(tools) => skip = tools,
                    Err(_) => notice =
                        "Codex dibuka dengan semua alat MCP karena daftar alatnya belum terbaca."
                            .into(),
                }
            }
            let result = Ok(Ready {
                skip,
                packet: packet.map(|build| build()),
                notice,
            });
            let _ = tx.send(Event::Prepared(id, reply, result));
        });
        Ok(())
    }
    fn cancel_open(&mut self, id: &str) {
        if let Some(request) = self.opening.remove(id) {
            request.cancel.stop();
            self.reply(
                request.reply,
                Err(anyhow::anyhow!("Pembukaan terminal dibatalkan.")),
            );
        }
    }
    fn finish_open(&mut self, id: String, reply: u64, result: Result<Ready>) {
        if self
            .opening
            .get(&id)
            .is_none_or(|request| request.reply != reply)
        {
            return;
        }
        let request = self.opening.remove(&id).unwrap();
        let result = result.and_then(|ready| {
            let mut plan = self.plan(&request.data)?;
            ensure!(
                request.account == plan.account,
                "Akun berubah. Buka terminal lagi."
            );
            // The folder chosen at the click counts, even if another terminal changed it since.
            plan.dir = request.dir;
            self.launch(plan, &request.data, ready)
        });
        self.reply(reply, result);
    }
    fn launch(&mut self, plan: Plan, d: &Value, ready: Ready) -> Result<Value> {
        let Plan {
            kind,
            account,
            dir,
            mut session,
            source,
            model,
        } = plan;
        let id = field(d, "id")?;
        ensure!(dir.is_dir(), "Pilih folder kerja yang masih tersedia.");
        self.used.insert(dir.clone());
        let home = self.store.home(&account)?;
        let agent = kind.is_agent();
        let packet = match &ready.packet {
            Some(text) => Some(projects::write_packet(
                &self.store.base,
                &projects::key(&dir),
                text,
                codex::now(),
            )?),
            None => None,
        };
        let project = match (&source, &session) {
            (Some(s), _) => self.work.project(s, &self.digest),
            _ => String::new(),
        };
        let mut prompt = packet
            .as_ref()
            .map(|f| projects::opening_prompt(&project, f));
        let note = match (&d["unblocked"], &d["restarted"]) {
            (Value::Bool(true), _) => Some(UNBLOCKED),
            (_, Value::Bool(true)) => Some(RESTARTED),
            _ => None,
        };
        if let Some(note) = note.filter(|_| session.is_some() || prompt.is_some()) {
            let text = prompt.get_or_insert_default();
            text.push_str(if text.is_empty() { "" } else { " " });
            text.push_str(note);
        }
        // Written on a phone. It follows the summary when another account takes over.
        if agent && let Some(text) = d["say"].as_str().and_then(mobile::prompt) {
            prompt = Some(match prompt {
                Some(first) => format!("{first}{text}"),
                None => text,
            });
        }
        let want = (agent && source.is_none() && d["proof"] == true).then(|| d["pdf"] == true);
        let known = session.as_ref();
        let known = known.map(|s| format!("{}:{s}", kind.provider().name()));
        let (extra, ask) = if agent {
            let key = known.unwrap_or_default();
            self.proof.start(&id, &key, want, kind, &home, &dir)?
        } else {
            Default::default()
        };
        if !ask.is_empty() && prompt.is_none() {
            prompt = Some(ask);
        }
        let fresh = session.is_none() && kind == Kind::Agent(Agent::Claude, Action::Start);
        if fresh {
            session = Some(Uuid::new_v4().to_string());
        }
        let token = self.signals.register(kind, &id)?;
        let tab = pty::open(
            pty::Request {
                own_login: account != kind.provider().builtin(),
                api: self.store.api(&account),
                profile: account.clone(),
                id: id.clone(),
                dir: &dir,
                home: &home,
                bin: self.bin.as_deref(),
                kind,
                token: token.as_deref(),
                project: project.clone(),
                model: if agent { &model } else { "" },
                session: session.as_deref(),
                fresh,
                prompt: prompt.as_deref(),
                packets: packet.as_deref().and_then(Path::parent),
                extra: &extra,
                skip: &ready.skip,
                cols: count(d, "cols", 80),
                rows: count(d, "rows", 24),
            },
            self.tx.clone(),
            self.sink.clone(),
        )?;
        self.tabs.insert(id.clone(), tab);
        if agent {
            if fresh && let Some(new) = &session {
                self.work
                    .inherit(&format!("{}:{new}", kind.provider().name()), &project);
            }
            if let Some(s) = source {
                let note = format!("Dilanjutkan di {}", kind.provider().title());
                self.handoffs.push((s.key(), id, note));
            }
            if dir != self.store.user {
                self.work.touch(&dir);
            }
            self.select(&account);
            self.store.config.models.insert(account.clone(), model);
            self.store.config.folder = dir.clone();
            self.changed();
        }
        self.publish();
        self.publish_work();
        self.soon();
        Ok(json!({"dir":dir,"account":account,"notice":ready.notice}))
    }
    fn call(&mut self, c: Call) -> Result<Option<Value>> {
        let d = &c.data;
        match c.method.as_str() {
            "state" => {
                self.connected = true;
                return Ok(Some(json!({
                    "state":self.snapshot(), "edge":codex::edge().is_some(), "version":self.version,
                    "smoke":self.smoke, "app":env!("CARGO_PKG_VERSION"), "work":self.work.state(&self.digest),
                    "proof":self.proof.state(), "again":again(&self.store.base),
                    "smokeAgents":self.smoke && std::env::var_os("ST_TEST_AGENTS").is_some()
                })));
            }
            "work" => {
                self.next_scan = Instant::now();
                self.shown = Value::Null;
            }
            "history" => {
                self.history(d, c.id)?;
                return Ok(None);
            }
            "proof" => {
                let key = id_of(d)?;
                if let Some(name) = d["image"].as_str() {
                    let (dir, name) = (self.proof.folder(&key)?, name.to_owned());
                    let (tx, reply) = (self.tx.clone(), c.id);
                    thread::spawn(move || {
                        let result = proof::data_url(&dir, &name).map(Value::from);
                        let _ = tx.send(Event::Answer(reply, result));
                    });
                    return Ok(None);
                }
                return Ok(Some(json!(self.proof.report(&key)?)));
            }
            "proofFolder" => {
                let dir = self.proof.folder(&id_of(d)?)?;
                crate::desktop::browse(&dir.to_string_lossy())?;
            }
            "proofPdf" => {
                let key = id_of(d)?;
                if let Some(file) = self.proof.pdf(&key) {
                    crate::desktop::browse(&file.to_string_lossy())?;
                } else {
                    let (job, tx, reply) = (self.proof.print(&key)?, self.tx.clone(), c.id);
                    thread::spawn(move || {
                        let done = Box::new(proof::run(job));
                        let _ = tx.send(Event::Proved(done, Some(reply)));
                    });
                    return Ok(None);
                }
            }
            "choose" => {
                let id = id_of(d)?;
                self.store.provider(&id)?;
                ensure!(!self.removing.contains_key(&id), "Akun sedang dikeluarkan.");
                self.select(&id);
                let old = |t: &Instant| t.elapsed() > Duration::from_secs(30);
                if self.attempts.get(&id).is_none_or(old) {
                    self.enqueue(id, true);
                    self.pump();
                }
                self.warm();
                self.publish();
            }
            "useFolder" => {
                self.store.config.folder = self.known(d.as_str().unwrap_or_default())?;
                self.changed();
                self.warm();
                self.publish();
            }
            "mark" => {
                self.work.mark(&field(d, "id")?, &field(d, "status")?, "")?;
                self.publish_work();
            }
            "seen" => {
                self.work.seen(&field(d, "id")?, d["fresh"] == true)?;
                self.publish_work();
            }
            "later" => {
                self.work.later(&field(d, "id")?, d["on"] == true)?;
                self.publish_work();
            }
            "storage" => {
                let (base, known) = (self.store.base.clone(), self.known_accounts());
                let clean = d["clean"] == true;
                let mut busy: HashSet<_> = self.tabs.values().map(|t| t.profile.clone()).collect();
                busy.extend(self.opening.values().map(|o| o.account.clone()));
                busy.extend(self.refreshing.keys().chain(self.removing.keys()).cloned());
                busy.extend(self.login.iter().map(|l| l.id.clone()));
                if self.digest.busy.is_some() {
                    busy.extend(self.store.config.writer.clone());
                }
                let (tx, reply) = (self.tx.clone(), c.id);
                thread::spawn(move || {
                    let result = match clean {
                        true => storage::clean(&base, &known, &busy).map(Some),
                        false => Ok(None),
                    };
                    let result = result.map(|freed| {
                        let mut info = storage::measure(&base, &known);
                        info["freed"] = json!(freed);
                        info
                    });
                    let _ = tx.send(Event::Answer(reply, result));
                });
                return Ok(None);
            }
            "rename" => {
                let (id, name) = (field(d, "id")?, field(d, "name")?);
                self.work
                    .rename(&id, &name, d["all"] == true, &self.digest)?;
                self.publish_work();
            }
            "mobile" => {
                ensure!(
                    !self.smoke || d["action"] == "state",
                    "Akses HP tidak tersedia saat pengujian."
                );
                let state = self.mobile.control(d, &self.tx);
                self.publish_mobile();
                return state.map(Some);
            }
            "mobileBoard" => self.mobile.send("board", d),
            "mobileLive" => self.mobile.send("live", &json!({"data":d})),
            "mobileDone" => self.mobile.send("done", d),
            "phone" => {
                let action = d.as_str().context("Pilih tindakan untuk HP.")?;
                match action {
                    "test" if !self.smoke => {
                        let (base, tx, reply) = (self.store.base.clone(), self.tx.clone(), c.id);
                        thread::spawn(move || {
                            let _ = tx.send(Event::Answer(reply, phone::test(&base)));
                        });
                        return Ok(None);
                    }
                    _ => return phone::settings(&self.store.base, action).map(Some),
                }
            }
            "configure" => {
                let (writer, model) = (field(d, "writer")?, field(d, "model")?);
                ensure!(
                    writer.is_empty() || self.store.provider(&writer)? != Provider::Antigravity,
                    "Antigravity belum bisa menulis rekap."
                );
                ensure!(
                    pty::valid_model(&model),
                    "Nama model tidak valid. Periksa ejaannya atau pilih Bawaan."
                );
                let mut next = self.store.config.clone();
                next.writer = Some(writer);
                next.writer_model = model;
                let since = field(d, "blockedSince")?;
                ensure!(store::valid_date(&since), "Tanggal blocker tidak valid.");
                let day = store::day_start(&since);
                next.blocked_since = since;
                next.alerts = d["alerts"] == true;
                next.tools = d["tools"] == true;
                next.motion = d["motion"] != false;
                self.store.commit(next)?;
                self.work.since = day;
                self.digest.retry();
                self.publish();
                self.publish_work();
            }
            "activity" => self.activity(
                &field(d, "id")?,
                &field(d, "state")?,
                d["why"].as_str().unwrap_or_default(),
                false,
            ),
            // Seen on screen by the interface, not reported by the agent.
            "attention" => {
                let id = field(d, "id")?;
                let why = crate::sessions::clip(&field(d, "why")?, 160);
                let seen = self.visible == id && self.sink.focused();
                let tab = self.tabs.get(&id).filter(|t| t.state != "waiting");
                if let Some(tab) = tab
                    && tab.kind.is_agent()
                    && !self.smoke
                {
                    self.phone
                        .send(&self.store.base, Status::Waiting, tab.kind.provider());
                }
                if let Some(tab) = tab
                    && self.store.config.alerts
                    && !self.smoke
                    && !seen
                {
                    let s = tab.session.as_ref();
                    let s = s.and_then(|s| self.work.session(s).ok());
                    let provider = tab.kind.provider();
                    self.target = Some(id);
                    self.announce("Butuh kamu", provider, s.as_ref(), &why);
                }
            }
            "visible" => self.visible = d.as_str().unwrap_or_default().into(),
            "addAccount" => {
                let id = self.add_account(d)?;
                self.publish();
                return Ok(Some(json!(id)));
            }
            "keyLogin" => {
                self.key_login(d, c.id)?;
                return Ok(None);
            }
            "edit" => {
                let id = field(d, "id")?;
                let i = self.store.index(&id)?;
                let mut next = self.store.config.clone();
                let row = &mut next.profiles[i];
                row.name = store::label(&field(d, "name")?);
                row.manual_date = field(d, "date")?;
                ensure!(!row.name.is_empty(), "Isi nama akunnya dulu.");
                ensure!(store::valid_date(&row.manual_date), "Tanggal tidak valid.");
                self.store.commit(next)?;
                self.publish();
            }
            "refresh" => {
                if d.is_null() {
                    self.refresh_all()
                } else {
                    let id = id_of(d)?;
                    self.store.provider(&id)?;
                    self.enqueue(id, true);
                    self.pump();
                }
                self.publish();
            }
            "login" => self.start_login(d)?,
            "cancel" => {
                if let Some(l) = &mut self.login {
                    ensure!(l.cancel_reply.is_none(), "Login sedang dibatalkan.");
                    ensure!(d.as_str() == Some(&l.id), "Login telah berubah.");
                    l.cancel_reply = Some(c.id);
                    l.cancel.stop();
                    return Ok(None);
                }
            }
            "remove" => {
                self.remove(id_of(d)?, c.id, d["closeTabs"] == true, d["keep"] == true)?;
                return Ok(None);
            }
            "folder" => {
                if let Some(path) = d.as_str() {
                    let path = PathBuf::from(path);
                    ensure!(
                        path.is_absolute() && path.is_dir(),
                        "Folder tidak tersedia."
                    );
                    self.work.touch(&path);
                    self.store.config.folder = path.clone();
                    self.changed();
                    self.warm();
                    self.publish();
                    self.publish_work();
                    return Ok(Some(json!(path)));
                }
            }
            "open" => {
                let plan = self.plan(d)?;
                let mut ready = Ready::default();
                let cached = self.tools.get(&(plan.account.clone(), plan.dir.clone()));
                let cached = cached.filter(|t| {
                    let home = self.store.home(&plan.account);
                    home.is_ok_and(|home| stamp(&home, &plan.dir) == t.0)
                });
                let light = plan.kind.is_codex() && !self.store.config.tools;
                if light && let Some((_, skip)) = cached {
                    ready.skip = skip.clone();
                }
                if plan.source.is_none() && (!light || cached.is_some()) {
                    return self.launch(plan, d, ready).map(Some);
                }
                self.prepare_open(plan, d, c.id)?;
                return Ok(None);
            }
            "paste" => {
                let id = field(d, "id")?;
                ensure!(
                    !self.smoke && self.tabs.contains_key(&id),
                    "Pilih terminal aktif."
                );
                let (dir, tx, reply) = (self.store.base.join("tempel"), self.tx.clone(), c.id);
                // Saving a large screenshot must not hold up the terminals.
                thread::spawn(move || {
                    let result = crate::clipboard::read(&dir).map(|v| json!(v));
                    let _ = tx.send(Event::Answer(reply, result));
                });
                return Ok(None);
            }
            "terminalMemory" => {
                let id = field(d, "id")?;
                let Some(tab) = self.tabs.get(&id) else {
                    return Ok(Some(Value::Null));
                };
                let (ram, disk) = (tab.memory(), tab.traffic());
                return Ok(Some(
                    json!({"bytes":ram.map(|r| r.0),"processes":ram.map(|r| r.1),
                    "read":disk.map(|d| d.0),"written":disk.map(|d| d.1),"at":codex::now()}),
                ));
            }
            "input" | "resize" | "ack" => {
                let id = field(d, "id")?;
                if let Some(t) = self.tabs.get(&id) {
                    if c.method == "ack" {
                        let _ = t.ack.try_send(());
                    } else if c.method == "resize" {
                        t.resize(count(d, "cols", 80), count(d, "rows", 24))
                    } else if let Some(s) = d["chunk"].as_str().filter(|v| v.len() <= 1048576) {
                        t.input(s.to_owned())
                    }
                }
            }
            "close" => {
                let id = id_of(d)?;
                self.cancel_open(&id);
                if let Some(tab) = self.tabs.remove(&id) {
                    self.interrupted(&tab);
                    if tab.kind.is_login() {
                        self.check_login(tab.profile);
                        self.pump();
                    }
                    self.soon();
                    self.publish();
                }
            }
            "billing" => crate::desktop::browse("https://chatgpt.com/#settings/Subscription")?,
            "usage" => crate::desktop::browse("https://chatgpt.com/codex/settings/usage")?,
            _ => bail!("Perintah tidak dikenali."),
        }
        Ok(Some(Value::Null))
    }
    fn publish_mobile(&self) {
        self.sink.event("mobile", self.mobile.state());
    }
    fn on_mobile(&mut self, id: Uuid, data: Value) {
        match self.mobile.receive(id, &data) {
            Some(ask) => {
                self.sink.event("phone", ask);
            }
            None if data["type"] != "do" => self.publish_mobile(),
            None => (),
        }
    }
    fn handle(&mut self, event: Event) {
        match event {
            Event::Mobile(id, data) => self.on_mobile(id, data),
            Event::Call(c) => {
                let id = c.id;
                match self.call(c) {
                    Ok(Some(v)) => self.reply(id, Ok(v)),
                    Err(e) => self.reply(id, Err(e)),
                    Ok(None) => (),
                }
            }
            Event::Identity(id, info) => self.identity(&id, info),
            Event::Checked(id, r) => self.checked(id, r),
            Event::LoggedIn(id, r) => self.finish_login(id, r),
            Event::LoggedOut(id, r) => self.finish_logout(id, r),
            Event::Prepared(id, reply, r) => self.finish_open(id, reply, r),
            Event::Version(v) => {
                self.version = v;
                self.publish()
            }
            Event::Exited(id, code) => {
                if let Some(tab) = self.tabs.remove(&id) {
                    self.interrupted(&tab);
                    self.sink.event("exit", json!({"id":id,"exitCode":code}));
                    if tab.kind.is_codex() || tab.kind.is_login() || tab.kind == Kind::Shell {
                        self.check_login(tab.profile);
                        self.pump();
                    }
                    self.soon();
                    self.publish();
                }
            }
            Event::Warmed(key, stamp, result) => {
                self.warming = false;
                if let Ok(tools) = result {
                    self.tools.insert(key, (stamp, tools));
                }
            }
            Event::Digested(result) => {
                if let Some(job) = self.job.take() {
                    let asks = self.digest.finish(&job, result);
                    self.ask(asks);
                }
                self.publish_work();
            }
            Event::Proved(done, reply) => self.proved(*done, reply),
            Event::Scanned(list) => self.scanned(list),
            Event::Answer(id, result) => self.reply(id, result),
            Event::KeyLogin(id, result) => {
                if result.is_err() {
                    // Nothing was stored for a rejected key, so the draft can go.
                    let mut next = self.store.config.clone();
                    next.profiles.retain(|p| p.id != id);
                    if self.store.commit(next).is_ok() {
                        self.news.remove(&id);
                        self.fresh.remove(&id);
                    }
                } else {
                    self.check_login(id);
                    self.pump();
                }
                self.publish();
            }
            Event::Clicked => {
                let tab = self.target.take().filter(|id| self.tabs.contains_key(id));
                match self.found.take().filter(|_| tab.is_none()) {
                    Some(key) => self
                        .sink
                        .event("proofReady", json!({"key":key,"show":true})),
                    None => self.sink.event("reveal", json!(tab)),
                };
            }
            Event::Refresh => {
                self.refresh_all();
                self.publish()
            }
            Event::Stop => (),
        }
    }
}
