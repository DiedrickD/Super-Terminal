//! Keeps the relay for paired phones running. A phone can only ask for a few named actions,
//! and the interface carries them out the same way as a click on the PC.
use crate::{codex, core::Event, phone, pty, store};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    env,
    io::{BufRead, BufReader, Write},
    os::windows::{io::OwnedHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Sender, SyncSender},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;
use windows::{
    Win32::System::{
        Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState},
        Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
        Threading::CREATE_NO_WINDOW,
    },
    core::{HSTRING, PCWSTR, w},
};

/// Everything a phone may ask for. Accounts, logins, settings and PowerShell are not on the list.
const ACTIONS: &[&str] = &[
    "reply", "start", "key", "mark", "later", "seen", "history", "view", "tick",
];
const LIMIT: usize = 5;
/// Programs that Windows opens after the user signs in.
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: &str = "Super Terminal Rust";

#[derive(Clone, Serialize, Deserialize)]
struct Device {
    id: String,
    name: String,
    /// Shared with this phone only. Whoever holds it can reach the agents.
    key: String,
    #[serde(default)]
    at: u64,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    devices: Vec<Device>,
    /// Keep the PC from going to sleep while a phone is paired.
    awake: bool,
}
struct Relay {
    _job: OwnedHandle,
    id: Uuid,
    channel: SyncSender<Value>,
}
pub struct Mobile {
    file: PathBuf,
    book: Book,
    broken: bool,
    relay: Option<Relay>,
    online: bool,
    error: String,
    linked: HashSet<String>,
    offer: Value,
    /// The user asked for a code before the tunnel was ready.
    wanted: bool,
    retry: Option<Instant>,
}

impl Mobile {
    pub fn load(base: &Path) -> Self {
        let file = base.join("mobile.json");
        let (data, locked) = store::read_file(&file);
        let book = data.as_ref().map(|b| serde_json::from_slice(b));
        Self {
            broken: locked || matches!(book, Some(Err(_))),
            book: book.and_then(Result::ok).unwrap_or_default(),
            file,
            relay: None,
            online: false,
            error: String::new(),
            linked: HashSet::new(),
            offer: Value::Null,
            wanted: false,
            retry: None,
        }
    }
    fn save(&self) -> Result<()> {
        ensure!(
            !self.broken,
            "mobile.json rusak. Berkas asli tetap disimpan."
        );
        store::write_file(&self.file, &self.book).context("Pengaturan HP tidak bisa disimpan.")
    }
    pub fn state(&self) -> Value {
        let devices: Vec<_> = self
            .book
            .devices
            .iter()
            .map(|d| json!({"id":d.id,"name":d.name,"at":d.at,"linked":self.linked.contains(&d.id)}))
            .collect();
        json!({"on":self.relay.is_some(),"online":self.online,"error":self.error,"offer":self.offer,
            "waiting":self.wanted,"awake":self.book.awake,"startup":starts(RUN_NAME),"devices":devices})
    }
    /// Start with the app once a phone was paired, and again after the relay stopped.
    pub fn resume(&mut self, tx: &Sender<Event>) -> bool {
        if self.relay.is_some()
            || self.book.devices.is_empty()
            || self.retry.is_some_and(|t| Instant::now() < t)
        {
            return false;
        }
        if let Err(e) = self.open(tx) {
            self.error = format!("{e:#}");
            self.retry = Some(Instant::now() + Duration::from_secs(300));
        }
        self.stay_awake();
        true
    }
    fn open(&mut self, tx: &Sender<Event>) -> Result<()> {
        if self.relay.is_some() {
            return Ok(());
        }
        let dir = env::current_exe()?
            .parent()
            .context("Lokasi aplikasi tidak ditemukan.")?
            .join("mobile");
        let node = PathBuf::from(env::var_os("ProgramFiles").context("Windows tidak ditemukan.")?)
            .join(r"nodejs\node.exe");
        ensure!(
            dir.join("server.cjs").is_file() && node.is_file(),
            "Pasang Node.js dan instal ulang Super Terminal untuk memakai akses HP."
        );
        let mut child = Command::new(node)
            .arg("server.cjs")
            .current_dir(&dir)
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()?;
        let job = pty::track_process(&child).inspect_err(|_| {
            let _ = child.kill();
        })?;
        let id = Uuid::new_v4();
        let mut input = child.stdin.take().context("Penghubung HP gagal dibuka.")?;
        let output = child.stdout.take().context("Penghubung HP gagal dibuka.")?;
        let (channel, rx) = mpsc::sync_channel::<Value>(64);
        thread::spawn(move || {
            for data in rx {
                if writeln!(input, "{data}").is_err() {
                    break;
                }
            }
        });
        let tx = tx.clone();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    break;
                };
                if tx.send(Event::Mobile(id, v)).is_err() {
                    break;
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = tx.send(Event::Mobile(id, Value::Null));
        });
        let pc = env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into());
        channel.try_send(json!({"type":"start","pc":pc,"version":env!("CARGO_PKG_VERSION"),
            "devices":self.book.devices}))?;
        self.relay = Some(Relay {
            _job: job,
            id,
            channel,
        });
        self.error.clear();
        self.retry = None;
        Ok(())
    }
    fn close(&mut self) {
        self.relay = None;
        self.online = false;
        self.wanted = false;
        self.offer = Value::Null;
        self.linked.clear();
    }
    /// Must run on the engine thread: Windows ties the request to the thread that made it.
    fn stay_awake(&self) {
        let on = self.book.awake && self.relay.is_some();
        unsafe {
            SetThreadExecutionState(if on {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED
            } else {
                ES_CONTINUOUS
            });
        }
    }
    pub fn send(&self, kind: &str, data: &Value) {
        if let Some(r) = &self.relay {
            let mut v = data.clone();
            v["type"] = json!(kind);
            let _ = r.channel.try_send(v);
        }
    }
    /// Buttons in the settings of the PC.
    pub fn control(&mut self, d: &Value, tx: &Sender<Event>) -> Result<Value> {
        match d["action"].as_str().unwrap_or_default() {
            "state" => (),
            "pair" => {
                ensure!(
                    self.book.devices.len() < LIMIT,
                    "Sudah ada {LIMIT} HP. Putuskan salah satu dulu."
                );
                // Fail here, before a phone is paired that could not be remembered.
                self.save()?;
                self.open(tx)?;
                self.wanted = !self.online;
                if self.online {
                    self.send("offer", &json!({}));
                }
            }
            "cancel" => {
                self.wanted = false;
                self.offer = Value::Null;
                self.send("cancel", &json!({}));
                if self.book.devices.is_empty() {
                    self.close();
                }
            }
            "revoke" => {
                let id = d["id"].as_str().unwrap_or_default();
                self.book.devices.retain(|x| x.id != id);
                self.linked.remove(id);
                self.send("revoke", &json!({"id":id}));
                // Refuse the phone now, even if the file cannot be written.
                if self.book.devices.is_empty() {
                    self.close();
                }
                self.save()?;
            }
            "awake" => {
                self.book.awake = d["on"] == true;
                self.save()?;
            }
            "startup" => start_with_windows(RUN_NAME, d["on"] == true)?,
            _ => anyhow::bail!("Pilihan HP tidak dikenal."),
        }
        self.stay_awake();
        Ok(self.state())
    }
    /// A message from the relay. Returns what the interface has to do, if anything.
    pub fn receive(&mut self, id: Uuid, data: &Value) -> Option<Value> {
        if self.relay.as_ref().is_none_or(|r| r.id != id) {
            return None;
        }
        match data["type"].as_str() {
            Some("online") => {
                self.online = true;
                self.error.clear();
                if std::mem::take(&mut self.wanted) {
                    self.send("offer", &json!({}));
                }
            }
            Some("offline") => {
                self.online = false;
                self.linked.clear();
                self.error = match data["reason"].as_str().unwrap_or_default() {
                    "" => "Belum tersambung ke internet. Mencoba lagi…".into(),
                    text => text.into(),
                };
            }
            Some("offer") => {
                let url = data["url"].as_str().filter(|u| u.starts_with("https://"));
                match url.map(phone::pixels) {
                    Some(Ok(pixels)) => self.offer = json!({"pixels":pixels,"pin":data["pin"]}),
                    _ => self.error = "QR tidak dapat dibuat.".into(),
                }
            }
            Some("offerEnd") => {
                self.offer = Value::Null;
                self.wanted = false;
                self.error = data["reason"].as_str().unwrap_or_default().into();
            }
            Some("paired") => {
                self.offer = Value::Null;
                if let Ok(mut device) = serde_json::from_value::<Device>(data["device"].clone()) {
                    device.at = codex::now();
                    // A sleeping PC cannot be reached, so the first phone keeps it awake.
                    self.book.awake |= self.book.devices.is_empty();
                    self.book.devices.push(device);
                    if let Err(e) = self.save() {
                        self.error = format!("{e:#}");
                    }
                }
            }
            Some("link") => {
                let device = data["id"].as_str().unwrap_or_default();
                if data["on"] == true {
                    self.linked.insert(device.into());
                } else {
                    self.linked.remove(device);
                }
            }
            Some("do") => {
                let op = data["op"].as_str().unwrap_or_default();
                if !ACTIONS.contains(&op) {
                    self.send("done", &json!({"id":data["id"],"error":"Perbarui Super Terminal di PC untuk memakai fitur ini."}));
                    return None;
                }
                return Some(json!({"id":data["id"],"op":op,"data":data["data"]}));
            }
            _ => {
                self.close();
                self.error = "Penghubung HP berhenti. Mencoba lagi…".into();
                self.retry = Some(Instant::now() + Duration::from_secs(20));
            }
        }
        None
    }
}

fn starts(name: &str) -> bool {
    let name = HSTRING::from(name);
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, &name, RRF_RT_REG_SZ, None, None, None).is_ok()
    }
}
/// After a restart phones can only get in once the app is open again.
fn start_with_windows(name: &str, on: bool) -> Result<()> {
    let name = HSTRING::from(name);
    let done = if on {
        let exe = env::current_exe()?;
        let line = format!("\"{}\" --startup", exe.display());
        let data: Vec<u16> = line.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                &name,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name) }
    };
    done.ok()
        .context("Windows menolak perubahan ini. Cek Aplikasi startup di Pengaturan Windows.")
}

/// Text typed on a phone, as the first prompt of an agent. The added spaces keep it from being
/// read as an option or a subcommand such as "login".
pub fn prompt(text: &str) -> Option<String> {
    let clean: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let clean = clean.trim();
    (!clean.is_empty() && clean.chars().count() <= 6000).then(|| format!(" {clean} "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;

    fn linked(m: &mut Mobile) -> (Uuid, mpsc::Receiver<Value>) {
        let (channel, rx) = mpsc::sync_channel(8);
        let id = Uuid::new_v4();
        let child = Command::new("cmd.exe")
            .args(["/c", "exit"])
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .unwrap();
        m.relay = Some(Relay {
            _job: pty::track_process(&child).unwrap(),
            id,
            channel,
        });
        (id, rx)
    }
    #[test]
    fn phones_are_remembered_until_revoked() {
        let tmp = Scratch::new();
        let mut m = Mobile::load(&tmp.0);
        let (id, sent) = linked(&mut m);
        m.wanted = true;
        m.receive(id, &json!({"type":"online"}));
        assert_eq!(sent.try_recv().unwrap()["type"], "offer");
        m.receive(id, &json!({"type":"offer","url":"https://x.test/#a","pin":"012345"}));
        assert_eq!(m.state()["offer"]["pin"], "012345");
        let device = json!({"id":"a","name":"HP Uji","key":"rahasia"});
        m.receive(id, &json!({"type":"paired","device":device}));
        m.receive(id, &json!({"type":"link","id":"a","on":true}));
        let state = m.state();
        assert_eq!(state["awake"], true);
        assert_eq!(state["offer"], Value::Null);
        assert_eq!(state["devices"][0]["linked"], true);
        assert!(!state.to_string().contains("rahasia"));

        let mut again = Mobile::load(&tmp.0);
        assert_eq!(again.state()["devices"][0]["name"], "HP Uji");
        let tx = mpsc::channel().0;
        again
            .control(&json!({"action":"revoke","id":"a"}), &tx)
            .unwrap();
        assert_eq!(Mobile::load(&tmp.0).state()["devices"], json!([]));
    }
    #[test]
    fn only_listed_actions_reach_the_interface() {
        let tmp = Scratch::new();
        let mut m = Mobile::load(&tmp.0);
        let (id, sent) = linked(&mut m);
        let ask = |op: &str| json!({"type":"do","id":7,"op":op,"data":{"key":"claude:1"}});
        assert_eq!(m.receive(id, &ask("reply")).unwrap()["op"], "reply");
        for op in ["open", "login", "remove", "configure", "input", ""] {
            assert!(m.receive(id, &ask(op)).is_none());
            assert_eq!(sent.try_recv().unwrap()["id"], 7);
        }
        assert!(m.receive(Uuid::new_v4(), &ask("reply")).is_none());
        m.receive(id, &Value::Null);
        assert!(m.relay.is_none() && m.retry.is_some());
    }
    #[test]
    fn starting_with_windows_can_be_switched() {
        let name = format!("SuperTerminal-test-{}", Uuid::new_v4());
        assert!(!starts(&name));
        start_with_windows(&name, true).unwrap();
        let on = starts(&name);
        start_with_windows(&name, false).unwrap();
        assert!(on && !starts(&name));
    }
    #[test]
    fn a_damaged_file_is_kept() {
        let tmp = Scratch::new();
        std::fs::write(tmp.0.join("mobile.json"), "{").unwrap();
        let mut m = Mobile::load(&tmp.0);
        let tx = mpsc::channel().0;
        assert!(m.control(&json!({"action":"pair"}), &tx).is_err());
        assert_eq!(std::fs::read(tmp.0.join("mobile.json")).unwrap(), b"{");
    }
    #[test]
    fn phone_text_is_never_an_option_or_subcommand() {
        assert_eq!(prompt("login").unwrap(), " login ");
        assert_eq!(prompt("--help").unwrap(), " --help ");
        assert_eq!(prompt("a\r\nb\u{1b}[31m").unwrap(), " a\nb[31m ");
        assert!(prompt(" \n ").is_none());
        assert!(prompt(&"a".repeat(6001)).is_none());
    }
}
