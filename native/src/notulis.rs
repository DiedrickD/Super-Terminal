//! Per-tab completion inboxes and one serialized, cancellable Codex worker.
pub mod hooks;
#[cfg(test)]
mod tests;
mod worker;
use crate::{
    codex::{self, Cancel},
    core::Event,
    desktop::Sink,
    launcher::Kind,
    pty,
    store::{self, Store},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct Config {
    account: String,
    model: String,
    effort: String,
    desktop: bool,
    claude: bool,
    agy: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Turn {
    session: String,
    id: String,
    prompt: String,
    answer: String,
}
fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.into();
    }
    let start: String = text.chars().take(max / 2).collect();
    let tail: String = text.chars().rev().take(max / 2).collect();
    format!("{start}\n[…]\n{}", tail.chars().rev().collect::<String>())
}
impl Turn {
    fn new(session: &str, id: &str, prompt: &str, answer: &str) -> Option<Self> {
        if session.is_empty()
            || id.is_empty()
            || session.len() > 160
            || id.len() > 160
            || prompt.trim().is_empty()
            || answer.trim().is_empty()
        {
            return None;
        }
        Some(Self {
            session: session.into(),
            id: id.into(),
            prompt: clip(prompt, 8000),
            answer: clip(answer, 20000),
        })
    }
}

#[derive(Serialize, Deserialize)]
struct Note {
    topic: String,
    turn: String,
    source: String,
    tab: String,
    at: u64,
    prompt: String,
    summary: String,
    fallback: bool,
}
#[derive(Serialize, Deserialize, Default)]
struct Book {
    config: Config,
    owner: String,
    notes: VecDeque<Note>,
}
struct Inbox {
    tab: String,
    profile: String,
    source: &'static str,
    dir: PathBuf,
}
impl Drop for Inbox {
    fn drop(&mut self) {
        clean(&self.dir)
    }
}
fn clean(dir: &Path) {
    if store::check_dir(dir).is_err() {
        return;
    }
    if let Ok(files) = fs::read_dir(dir) {
        for f in files.flatten() {
            if matches!(
                f.path().extension().and_then(|s| s.to_str()),
                Some("json" | "prompt" | "tmp")
            ) {
                let _ = fs::remove_file(f.path());
            }
        }
        let _ = fs::remove_dir(dir);
    }
}
struct Task {
    topic: String,
    tab: String,
    source: String,
    turn: Turn,
    at: u64,
}
struct Running {
    key: Uuid,
    task: Task,
    cancel: Cancel,
}

pub struct Notulis {
    book: Book,
    file: PathBuf,
    inboxes: Vec<Inbox>,
    queue: VecDeque<Task>,
    active: Option<Running>,
    next: Instant,
    smoke: bool,
}
impl Drop for Notulis {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Notulis {
    pub fn load(base: &Path, smoke: bool) -> Self {
        let file = base.join("notulis.json");
        let book = fs::read(&file)
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or_default();
        let root = base.join("notulis-inbox");
        if store::check_dir(&root).is_ok()
            && let Ok(entries) = fs::read_dir(root)
        {
            for f in entries.flatten() {
                if store::valid_id(&f.file_name().to_string_lossy()) {
                    clean(&f.path())
                }
            }
        }
        Self {
            book,
            file,
            inboxes: vec![],
            queue: VecDeque::new(),
            active: None,
            next: Instant::now(),
            smoke,
        }
    }
    fn cancel(&mut self) {
        if let Some(active) = self.active.take() {
            active.cancel.stop()
        }
        self.queue.clear();
    }
    pub fn deadline(&self, deadline: Instant) -> Instant {
        if self.inboxes.is_empty() && self.queue.is_empty() {
            deadline
        } else {
            deadline.min(self.next)
        }
    }
    pub fn state(&self, full: bool) -> Value {
        let busy = self
            .active
            .as_ref()
            .map(|a| json!({"source":a.task.source,"prompt":clip(&a.task.turn.prompt,180)}));
        let mut state = json!({"config":self.book.config,"last":self.book.notes.front().map(|n| n.at),"busy":busy,
            "queued":self.queue.len(),"watching":self.inboxes.len()});
        if full {
            state["notes"] = json!(self.book.notes);
        }
        state
    }
    fn send(&self, sink: &Sink) {
        sink.event("notulis", self.state(false));
    }
    fn save(&self) -> Result<()> {
        store::write_file(&self.file, &self.book).context("Catatan Notulis tidak dapat disimpan.")
    }
    pub fn configure(
        &mut self,
        data: &Value,
        news: &HashMap<String, Value>,
        sink: &Sink,
    ) -> Result<()> {
        let mut cfg: Config = serde_json::from_value(data.clone())?;
        let mut owner = String::new();
        if !cfg.account.is_empty() {
            let p = news
                .get(&cfg.account)
                .filter(|p| p["status"] == "ready")
                .context("Pilih akun Codex yang sudah masuk.")?;
            owner = codex::owner(p["email"].as_str().unwrap_or_default());
            ensure!(!owner.is_empty(), "Identitas akun belum tersedia.");
            cfg.model = cfg.model.trim().into();
            ensure!(
                cfg.model.len() <= 100
                    && !cfg.model.starts_with('-')
                    && cfg
                        .model
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._/".contains(&b)),
                "Nama model tidak valid."
            );
            ensure!(
                matches!(
                    cfg.effort.as_str(),
                    "" | "low" | "medium" | "high" | "xhigh"
                ),
                "Tingkat penalaran tidak valid."
            );
        } else {
            cfg.agy = false;
        }
        if self.smoke {
            ensure!(!cfg.agy, "Hook global dimatikan dalam pengujian.")
        }
        let old = self.book.config.clone();
        let hook_changed = old.agy != cfg.agy;
        if hook_changed {
            hooks::agy_hook(cfg.agy)
                .context("Periksa izin dan format ~/.gemini/config/hooks.json.")?;
        }
        let reset = old.account != cfg.account
            || self.book.owner != owner
            || old.agy != cfg.agy
            || old.claude != cfg.claude;
        self.book.config = cfg;
        let previous = std::mem::replace(&mut self.book.owner, owner);
        if let Err(e) = self.save() {
            if hook_changed {
                let _ = hooks::agy_hook(old.agy);
            }
            self.book.config = old;
            self.book.owner = previous;
            return Err(e);
        }
        if reset {
            self.cancel();
            self.inboxes.clear();
        }
        self.send(sink);
        Ok(())
    }
    pub fn clear(&mut self, sink: &Sink) -> Result<()> {
        self.cancel();
        self.book.notes.clear();
        for i in &self.inboxes {
            clean(&i.dir);
            fs::create_dir_all(&i.dir)?;
        }
        self.save()?;
        self.send(sink);
        Ok(())
    }
    pub fn before_remove(&mut self, id: &str, sink: &Sink) -> Result<()> {
        if self.book.config.account == id {
            self.configure(&json!({}), &HashMap::new(), sink)?;
        }
        Ok(())
    }
    pub fn register(&mut self, kind: Kind, id: &str, profile: &str) -> Result<Option<String>> {
        let cfg = &self.book.config;
        let Some(source) = hooks::source(kind) else {
            return Ok(None);
        };
        if cfg.account.is_empty()
            || (source == "Claude Code" && !cfg.claude)
            || (source == "Antigravity" && !cfg.agy)
        {
            return Ok(None);
        }
        let root = self.file.with_file_name("notulis-inbox");
        store::check_dir(&root)?;
        fs::create_dir_all(&root)?;
        let token = Uuid::new_v4().to_string();
        let dir = root.join(&token);
        fs::create_dir(&dir)?;
        self.inboxes.push(Inbox {
            dir,
            source,
            tab: id.into(),
            profile: profile.into(),
        });
        self.next = Instant::now();
        Ok(Some(token))
    }
    fn enqueue(&mut self, task: Task) -> bool {
        let duplicate = |t: &Task| t.topic == task.topic && t.turn.id == task.turn.id;
        if self
            .book
            .notes
            .iter()
            .any(|n| n.topic == task.topic && n.turn == task.turn.id)
            || self.active.as_ref().is_some_and(|r| duplicate(&r.task))
            || self.queue.iter().any(duplicate)
        {
            return false;
        }
        self.queue.push_back(task);
        true
    }
    fn collect(&mut self, store: &Store, tabs: &HashMap<String, pty::Tab>) -> bool {
        let mut tasks = vec![];
        let count = self.inboxes.len();
        self.inboxes.retain(|i| {
            if store::check_dir(&i.dir).is_err() {
                return false;
            }
            if let Ok(files) = fs::read_dir(&i.dir) {
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().is_none_or(|s| s != "json") {
                        continue;
                    }
                    if file.file_type().is_ok_and(|ty| ty.is_file())
                        && file.metadata().is_ok_and(|m| m.len() < 200000)
                        && let Ok(bytes) = fs::read(&path)
                        && let Ok(turn) = serde_json::from_slice::<Turn>(&bytes)
                        && let Ok(idx) = store.index(&i.profile)
                    {
                        let at = file
                            .file_name()
                            .to_string_lossy()
                            .split('-')
                            .next()
                            .and_then(|s| s.parse().ok())
                            .unwrap_or_else(codex::now);
                        tasks.push(Task {
                            topic: format!("{}:{}:{}", i.profile, i.source, turn.session),
                            tab: i.tab.clone(),
                            source: format!("{} · {}", i.source, store.config.profiles[idx].name),
                            turn,
                            at,
                        });
                    }
                    let _ = fs::remove_file(path);
                }
            }
            tabs.contains_key(&i.tab)
        });
        tasks.sort_by_key(|t| t.at);
        let mut changed = count != self.inboxes.len();
        for task in tasks {
            changed |= self.enqueue(task)
        }
        changed
    }
    fn context(&self, topic: &str) -> String {
        let mut prior = Vec::new();
        for row in self.book.notes.iter().filter(|n| n.topic == topic).take(3) {
            prior.push(row.summary.as_str());
            if !row.fallback {
                break;
            }
        }
        prior.reverse();
        prior.join("\n")
    }
    pub fn tick(
        &mut self,
        store: &Store,
        tabs: &HashMap<String, pty::Tab>,
        news: &HashMap<String, Value>,
        bin: Option<&Path>,
        tx: &Sender<Event>,
        sink: &Sink,
    ) {
        if Instant::now() < self.next || (self.inboxes.is_empty() && self.queue.is_empty()) {
            return;
        }
        self.next = Instant::now() + Duration::from_millis(750);
        let changed = self.collect(store, tabs);
        if self.active.is_some() || self.queue.is_empty() {
            if changed {
                self.send(sink)
            }
            return;
        }
        let task = self.queue.pop_front().unwrap();
        let cfg = self.book.config.clone();
        let ready = news.get(&cfg.account).is_some_and(|p| {
            p["status"] == "ready"
                && !self.book.owner.is_empty()
                && codex::owner(p["email"].as_str().unwrap_or_default()) == self.book.owner
        });
        let prior = self.context(&task.topic);
        let key = Uuid::new_v4();
        let cancel = Cancel::default();
        let turn = task.turn.clone();
        self.active = Some(Running {
            key,
            task,
            cancel: cancel.clone(),
        });
        self.send(sink);
        let (Some(bin), Ok(home)) = (bin.map(Path::to_owned), store.home(&cfg.account)) else {
            self.finish(key, None, sink);
            return;
        };
        if !ready || self.smoke {
            self.finish(key, None, sink);
            return;
        }
        let tx = tx.clone();
        thread::spawn(move || {
            let result = worker::run(&bin, &home, &cfg, &turn, &prior, &cancel).ok();
            let _ = tx.send(Event::Noted(key, result));
        });
    }
    pub fn finish(&mut self, key: Uuid, summary: Option<String>, sink: &Sink) {
        if self.active.as_ref().is_none_or(|r| r.key != key) {
            return;
        }
        let task = self.active.take().unwrap().task;
        let note = Note {
            topic: task.topic,
            turn: task.turn.id,
            source: task.source,
            tab: task.tab,
            at: task.at,
            prompt: task.turn.prompt,
            fallback: summary.is_none(),
            summary: summary.unwrap_or_else(|| clip(&task.turn.answer, 700)),
        };
        let preview = if note.fallback {
            format!("Cuplikan · {}", note.summary)
        } else {
            note.summary.clone()
        };
        if self.book.config.desktop
            && !self.smoke
            && !sink.notify(&note.source, &note.prompt, &preview)
        {
            sink.event(
                "notice",
                json!("Notifikasi Windows gagal. Buka Notulis untuk melihat hasil."),
            );
        }
        self.book.notes.push_front(note);
        self.book.notes.truncate(100);
        if self.save().is_err() {
            sink.event("notice", json!("Catatan Notulis belum tersimpan di disk."));
        }
        self.next = Instant::now();
        self.send(sink);
    }
}
