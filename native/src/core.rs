use crate::{
    codex::{self, Cancel},
    desktop::Sink,
    launcher::Kind,
    pty,
    store::{self, Profile, Store},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::MetadataExt,
    path::PathBuf,
    sync::mpsc::{self, Sender},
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
    Call(Call),
    Version(String),
    Identity(String, Value),
    Checked(String, Result<Value>),
    LoggedIn(String, Result<()>),
    LoggedOut(String, Result<()>),
    Prepared(String, u64, Result<Vec<codex::LocalTool>>),
    Exited(String, u32),
    Refresh,
    Noted(Uuid, Option<String>),
    OpenNotes,
    Stop,
}
struct Login {
    id: String,
    draft: Option<Profile>,
    cancel: Cancel,
    cancel_reply: Option<u64>,
}
struct Opening {
    data: Value,
    dir: PathBuf,
    reply: u64,
    cancel: Cancel,
}
pub struct Engine {
    notulis: crate::notulis::Notulis,
    store: Store,
    bin: Option<PathBuf>,
    sink: Sink,
    tx: Sender<Event>,
    smoke: bool,
    version: String,
    news: HashMap<String, Value>,
    attempts: HashMap<String, Instant>,
    tabs: HashMap<String, pty::Tab>,
    opening: HashMap<String, Opening>,
    login: Option<Login>,
    removing: HashMap<String, u64>,
    refreshing: HashMap<String, Cancel>,
    queue: VecDeque<String>,
    dirty: Option<Instant>,
    auto_check: Instant,
    connected: bool,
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
        let mut app = Self {
            notulis: crate::notulis::Notulis::load(&store.base, smoke),
            store,
            bin,
            sink,
            tx,
            smoke,
            version: String::new(),
            news: HashMap::new(),
            attempts: HashMap::new(),
            tabs: HashMap::new(),
            opening: HashMap::new(),
            login: None,
            removing: HashMap::new(),
            refreshing: HashMap::new(),
            queue: VecDeque::new(),
            dirty: None,
            auto_check: Instant::now(),
            connected: false,
        };
        app.refresh_all();
        loop {
            let deadline = app.dirty.unwrap_or(app.auto_check).min(app.auto_check);
            let deadline = app.notulis.deadline(deadline);
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Event::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(event) => app.handle(event),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
            app.notulis.tick(
                &app.store,
                &app.tabs,
                &app.news,
                app.bin.as_deref(),
                &app.tx,
                &app.sink,
            );
            if app.dirty.is_some_and(|t| Instant::now() >= t) {
                app.flush()
            }
            if Instant::now() >= app.auto_check {
                app.refresh_all();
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
        app.tabs.clear();
        if app.dirty.is_some() {
            app.flush();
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
                info["manualDate"] = json!(p.manual_date);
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
        let login = self.login.as_ref().and_then(|l| {
            profiles
                .iter()
                .find(|p| p["id"] == l.id)
                .map(|p| json!({"id":l.id,"name":p["name"],"draft":p["draft"]}))
        });
        json!({"active":self.store.config.active,"folder":self.store.config.folder,"profiles":profiles,"login":login,"version":self.version})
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
                Err(e) => json!({"id":id,"error":e.to_string()}),
            });
        }
    }
    fn enqueue(&mut self, id: String, priority: bool) {
        if self.bin.is_none()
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
        self.auto_check = Instant::now() + Duration::from_secs(180);
        self.enqueue(self.store.config.active.clone(), true);
        for p in self.store.config.profiles.clone() {
            self.enqueue(p.id, false)
        }
        self.pump();
    }
    fn pump(&mut self) {
        let Some(bin) = &self.bin else { return };
        while self.refreshing.len() < 2 {
            let Some(id) = self.queue.pop_front() else {
                break;
            };
            if self.store.index(&id).is_err()
                || self.has_login(&id)
                || self.removing.contains_key(&id)
            {
                continue;
            }
            let home = self.store.home(&id);
            let (tx, bin, cancel) = (self.tx.clone(), bin.clone(), Cancel::default());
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
        } else if self.store.index(&id).is_ok() {
            let info = result.unwrap_or_else(|_| {
                let mut prev = self
                    .news
                    .remove(&id)
                    .filter(|v| v["status"] == "ready")
                    .unwrap_or_else(|| json!({"status":"offline"}));
                prev["error"] = json!("Kuota gagal diperbarui. Periksa koneksi.");
                prev
            });
            self.news.insert(id, info);
        }
        self.pump();
        self.publish();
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
                !self.refreshing.contains_key(id) && !self.removing.contains_key(id),
                "Tunggu sampai pemeriksaan selesai."
            );
            ensure!(
                self.running(id) == 0,
                "Tutup terminal akun ini sebelum login ulang."
            );
            let status = self.news.get(id).and_then(|v| v["status"].as_str());
            ensure!(
                status == Some("signedOut")
                    || (id != "default" && matches!(status, Some("other" | "offline"))),
                "Gunakan Tambah akun untuk login lain."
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
            let config = home.join("config.toml");
            if !config.try_exists()? {
                OpenOptions::new().write(true).create_new(true).open(config)?.write_all(b"forced_login_method = \"chatgpt\"\ncli_auth_credentials_store = \"file\"\n")?;
            }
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
                self.store.config.active = id.clone();
                self.changed();
                self.notice("Akun terhubung.");
            }
            self.enqueue(id, true);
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
    fn remove(&mut self, id: String, reply: u64, close: bool) -> Result<()> {
        ensure!(
            self.bin.is_some(),
            "Codex CLI diperlukan untuk mengeluarkan akun."
        );
        ensure!(
            id != "default",
            "Profil bawaan juga digunakan oleh Codex utama."
        );
        ensure!(!self.removing.contains_key(&id), "Akun sedang dikeluarkan.");
        if !self.has_login(&id) {
            self.store.index(&id)?;
        }
        self.store.home(&id)?;
        ensure!(
            self.running(&id) == 0 || close,
            "Konfirmasi penutupan terminal akun ini terlebih dahulu."
        );
        self.notulis.before_remove(&id, &self.sink)?;
        let pending: Vec<_> = self
            .opening
            .iter()
            .filter(|(_, r)| r.data["profile"] == id)
            .map(|(k, _)| k.clone())
            .collect();
        for key in pending {
            self.cancel_open(&key);
        }
        self.tabs.retain(|tab_id, t| {
            if t.profile != id {
                return true;
            }
            self.sink
                .event("exit", json!({"id":tab_id,"exitCode":null}));
            false
        });
        self.queue.retain(|x| x != &id);
        self.removing.insert(id.clone(), reply);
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
        thread::spawn(move || {
            let result = home.and_then(|path| {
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
        let result = result.and_then(|()| {
            let mut next = self.store.config.clone();
            next.profiles.retain(|p| p.id != id);
            if next.active == id {
                next.active = "default".into()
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
    fn validate_open(&self, d: &Value) -> Result<Kind> {
        let profile = field(d, "profile")?;
        self.store.index(&profile)?;
        ensure!(
            self.store.config.active == profile,
            "Pilih akun ini terlebih dahulu."
        );
        ensure!(
            !self.has_login(&profile) && !self.removing.contains_key(&profile),
            "Profil sedang diubah."
        );
        let kind = Kind::parse(&field(d, "kind")?)?;
        ensure!(
            !kind.is_codex()
                || self.bin.is_some()
                    && self
                        .news
                        .get(&profile)
                        .is_some_and(|v| v["status"] == "ready"),
            "Masuk dengan akun Plus terlebih dahulu."
        );
        let id = field(d, "id")?;
        ensure!(
            store::valid_id(&id) && !self.tabs.contains_key(&id) && !self.opening.contains_key(&id),
            "ID terminal tidak valid."
        );
        Ok(kind)
    }
    fn prepare_open(&mut self, d: &Value, reply: u64) -> Result<()> {
        self.validate_open(d)?;
        let id = field(d, "id")?;
        let home = self.store.home(&field(d, "profile")?)?;
        let dir = self.store.config.folder.clone();
        let bin = self.bin.clone().context("Codex CLI tidak ditemukan.")?;
        let tx = self.tx.clone();
        let cancel = Cancel::default();
        self.opening.insert(
            id.clone(),
            Opening {
                data: d.clone(),
                dir: dir.clone(),
                reply,
                cancel: cancel.clone(),
            },
        );
        thread::spawn(move || {
            let result = codex::local_tools(&bin, &home, &dir, cancel)
                .context("Daftar alat belum bisa dibaca. Coba lagi atau pilih Codex lengkap.");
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
    fn finish_open(&mut self, id: String, reply: u64, result: Result<Vec<codex::LocalTool>>) {
        if self
            .opening
            .get(&id)
            .is_none_or(|request| request.reply != reply)
        {
            return;
        }
        let request = self.opening.remove(&id).unwrap();
        let result = result.and_then(|skip| {
            ensure!(
                request.dir == self.store.config.folder,
                "Folder berubah. Buka terminal lagi."
            );
            self.open(&request.data, &skip)
        });
        self.reply(reply, result);
    }
    fn open(&mut self, d: &Value, skip: &[codex::LocalTool]) -> Result<Value> {
        let kind = self.validate_open(d)?;
        let profile = field(d, "profile")?;
        let id = field(d, "id")?;
        let dir = &self.store.config.folder;
        ensure!(dir.is_dir(), "Pilih folder kerja yang masih tersedia.");
        let home = self.store.home(&profile)?;
        let token = self.notulis.register(kind, &id, &profile)?;
        let tab = pty::open(
            pty::Request {
                profile,
                id: id.clone(),
                dir,
                home: &home,
                bin: self.bin.as_deref(),
                kind,
                token: token.as_deref(),
                skip,
                cols: count(d, "cols", 80),
                rows: count(d, "rows", 24),
            },
            self.tx.clone(),
            self.sink.clone(),
        )?;
        self.tabs.insert(id, tab);
        self.publish();
        Ok(json!(dir))
    }
    fn call(&mut self, c: Call) -> Result<Option<Value>> {
        let d = &c.data;
        match c.method.as_str() {
            "state" => {
                self.connected = true;
                return Ok(Some(json!({
                    "state":self.snapshot(), "edge":codex::edge().is_some(), "version":self.version,
                    "smoke":self.smoke,
                    "smokeNotify":self.smoke && std::env::var_os("ST_TEST_NOTIFICATION").is_some(),
                    "smokeAgents":self.smoke && std::env::var_os("ST_TEST_AGENTS").is_some()
                })));
            }
            "notes" => return Ok(Some(self.notulis.state(d != "status"))),
            "configureNotes" => self.notulis.configure(d, &self.news, &self.sink)?,
            "clearNotes" => self.notulis.clear(&self.sink)?,
            "testNotes" => {
                ensure!(
                    (!self.smoke || std::env::var_os("ST_TEST_NOTIFICATION").is_some())
                        && self.sink.notify(
                            "Uji Notulis",
                            "Periksa tampilan notifikasi",
                            "Notifikasi desktop siap."
                        ),
                    "Notifikasi Windows tidak tersedia."
                );
            }
            "choose" => {
                let id = id_of(d)?;
                self.store.index(&id)?;
                ensure!(!self.removing.contains_key(&id), "Akun sedang dikeluarkan.");
                self.store.config.active = id.clone();
                self.changed();
                if self
                    .attempts
                    .get(&id)
                    .is_none_or(|t| t.elapsed() > Duration::from_secs(30))
                {
                    self.enqueue(id, true);
                    self.pump();
                }
                self.publish();
            }
            "edit" => {
                let id = field(d, "id")?;
                let i = self.store.index(&id)?;
                let mut next = self.store.config.clone();
                let row = &mut next.profiles[i];
                row.name = store::label(&field(d, "name")?);
                row.manual_date = field(d, "date")?;
                ensure!(!row.name.is_empty(), "Nama profil harus diisi.");
                ensure!(store::valid_date(&row.manual_date), "Tanggal tidak valid.");
                self.store.commit(next)?;
                self.publish();
            }
            "refresh" => {
                if d.is_null() {
                    self.refresh_all()
                } else {
                    let id = id_of(d)?;
                    self.store.index(&id)?;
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
                self.remove(id_of(d)?, c.id, d["closeTabs"] == true)?;
                return Ok(None);
            }
            "folder" => {
                if let Some(path) = d.as_str() {
                    let path = PathBuf::from(path);
                    ensure!(
                        path.is_absolute() && path.is_dir(),
                        "Folder tidak tersedia."
                    );
                    self.store.config.folder = path;
                    self.changed();
                    self.publish();
                    return Ok(Some(json!(true)));
                }
            }
            "open"
                if d["light"] == true && matches!(d["kind"].as_str(), Some("codex" | "resume")) =>
            {
                self.prepare_open(d, c.id)?;
                return Ok(None);
            }
            "open" => return self.open(d, &[]).map(Some),
            "paste" => {
                let id = field(d, "id")?;
                ensure!(
                    !self.smoke
                        && self
                            .tabs
                            .get(&id)
                            .is_some_and(|tab| tab.profile == self.store.config.active),
                    "Pilih terminal aktif."
                );
                return Ok(Some(json!(crate::desktop::clipboard_text()?)));
            }
            "input" | "resize" | "ack" => {
                let id = field(d, "id")?;
                if let Some(t) = self.tabs.get(&id) {
                    if c.method == "ack" {
                        let _ = t.ack.try_send(());
                    } else if t.profile == self.store.config.active {
                        if c.method == "resize" {
                            t.resize(count(d, "cols", 80), count(d, "rows", 24))
                        } else if let Some(s) = d["chunk"].as_str().filter(|v| v.len() <= 1048576) {
                            t.input(s.to_owned())
                        }
                    }
                }
            }
            "close" => {
                let id = id_of(d)?;
                if self
                    .opening
                    .get(&id)
                    .is_some_and(|o| o.data["profile"] == self.store.config.active)
                {
                    self.cancel_open(&id);
                }
                if let Some(tab) = self.tabs.get(&id) {
                    ensure!(
                        tab.profile == self.store.config.active,
                        "Pilih akun ini terlebih dahulu."
                    );
                    self.tabs.remove(&id);
                    self.publish();
                }
            }
            "billing" => crate::desktop::browse("https://chatgpt.com/#settings/Subscription")?,
            "usage" => crate::desktop::browse("https://chatgpt.com/codex/settings/usage")?,
            _ => bail!("Perintah tidak dikenali."),
        }
        Ok(Some(Value::Null))
    }
    fn handle(&mut self, event: Event) {
        match event {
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
                    self.sink.event("exit", json!({"id":id,"exitCode":code}));
                    if tab.kind.is_codex() || tab.kind == Kind::Shell {
                        self.enqueue(tab.profile, true);
                        self.pump();
                    }
                    self.publish();
                }
            }
            Event::Noted(key, result) => self.notulis.finish(key, result, &self.sink),
            Event::OpenNotes => {
                self.sink.event("openNotes", Value::Null);
            }
            Event::Refresh => {
                self.refresh_all();
                self.publish()
            }
            Event::Stop => (),
        }
    }
}
