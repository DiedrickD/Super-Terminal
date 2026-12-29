//! Outgoing status only. A topic must never become a remote command channel.
use crate::{launcher::Provider, store};
use anyhow::{Context, Result, bail, ensure};
use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    io::Write,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{self, SyncSender},
    thread,
};
use uuid::Uuid;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Serialize, Deserialize)]
struct Subscription {
    topic: String,
    enabled: bool,
}
impl Subscription {
    fn new() -> Self {
        Self {
            topic: format!("st-{}", Uuid::new_v4().simple()),
            enabled: false,
        }
    }
    fn load(base: &Path) -> Result<Option<Self>> {
        let (data, failed) = store::read_file(&base.join("phone.json"));
        ensure!(!failed, "Pengaturan HP tidak bisa dibaca.");
        let Some(bytes) = data else { return Ok(None) };
        let sub: Self = serde_json::from_slice(&bytes).context("Pengaturan HP rusak.")?;
        ensure!(
            sub.topic
                .strip_prefix("st-")
                .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())),
            "Topik HP tidak valid."
        );
        Ok(Some(sub))
    }
    fn pairing(&self) -> Result<Value> {
        let link = format!("ntfy://ntfy.sh/{}?display=Super+Terminal", self.topic);
        Ok(json!({"topic":self.topic,"enabled":self.enabled,"pixels":pixels(&link)?}))
    }
}

pub fn pixels(link: &str) -> Result<String> {
    let qr = QrCode::new(link.as_bytes())?;
    let bits: String = qr
        .into_colors()
        .into_iter()
        .map(|c| if c == Color::Dark { '1' } else { '0' })
        .collect();
    Ok(bits)
}

pub fn settings(base: &Path, action: &str) -> Result<Value> {
    let file = base.join("phone.json");
    let mut sub = if action == "rotate" {
        Subscription::new()
    } else {
        Subscription::load(base)?.unwrap_or_else(Subscription::new)
    };
    match action {
        "show" => (),
        "enable" => sub.enabled = true,
        "disable" => sub.enabled = false,
        "rotate" => (),
        _ => bail!("Pilihan HP tidak dikenal."),
    }
    if action != "show" || !file.try_exists()? {
        store::write_file(&file, &sub)?;
    }
    sub.pairing()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Done,
    Waiting,
    Error,
    Blocked,
    Test,
}
impl Status {
    fn payload(self, topic: &str, provider: Provider) -> Value {
        let message = match self {
            Self::Done => "selesai menjawab.",
            Self::Waiting => "menunggu jawabanmu.",
            Self::Error => "berhenti karena kesalahan.",
            Self::Blocked => "terblokir. Periksa pekerjaan di PC.",
            Self::Test => "Tes berhasil. HP ini sudah menerima notifikasi.",
        };
        let body = if self == Self::Test {
            message.to_owned()
        } else {
            format!("{} {message}", provider.title())
        };
        json!({"topic":topic,"title":"Super Terminal","message":body,
            "priority":if matches!(self, Self::Waiting | Self::Error | Self::Blocked) {4} else {3}})
    }
}

// Use Windows' HTTPS client with a fixed URL. Keep the topic out of the command line,
// disable user curl config and redirects, and never log the response or topic.
fn publish(topic: &str, status: Status, provider: Provider) -> Result<()> {
    let root = env::var_os("SystemRoot").context("Windows tidak ditemukan.")?;
    let mut child = Command::new(Path::new(&root).join(r"System32\curl.exe"))
        .args([
            "--disable",
            "--silent",
            "--fail",
            "--max-time",
            "12",
            "--connect-timeout",
            "6",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "https://ntfy.sh/",
        ])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("curl Windows gagal dijalankan.")?;
    let written = child
        .stdin
        .take()
        .unwrap()
        .write_all(status.payload(topic, provider).to_string().as_bytes());
    let output = child.wait_with_output()?;
    written?;
    let response: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    ensure!(
        output.status.success() && response["event"] == "message" && response["topic"] == topic,
        "ntfy belum menerima pesan. Periksa internet atau coba lagi nanti."
    );
    Ok(())
}

pub fn test(base: &Path) -> Result<Value> {
    let sub = Subscription::load(base)?.context("Tampilkan kode QR lebih dulu.")?;
    publish(&sub.topic, Status::Test, Provider::Codex)?;
    Ok(Value::Null)
}

pub struct Phone {
    queue: Option<SyncSender<(String, Status, Provider)>>,
}
impl Phone {
    pub fn new() -> Self {
        Self { queue: None }
    }

    pub fn send(&mut self, base: &Path, status: Status, provider: Provider) {
        let Ok(Some(sub)) = Subscription::load(base) else {
            return;
        };
        if !sub.enabled {
            return;
        }
        let queue = self.queue.get_or_insert_with(|| {
            let (tx, rx) = mpsc::sync_channel::<(String, Status, Provider)>(16);
            let dir = base.to_owned();
            thread::spawn(move || {
                for (topic, event, agent) in rx {
                    // Recheck when draining so disabling or rotating cancels queued alerts.
                    if let Ok(Some(current)) = Subscription::load(&dir)
                        && current.enabled
                        && current.topic == topic
                    {
                        let _ = publish(&topic, event, agent);
                    }
                }
            });
            tx
        });
        let _ = queue.try_send((sub.topic, status, provider));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subscription_is_opt_in_and_can_be_revoked() {
        let dir = env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        assert!(Subscription::load(&dir).unwrap().is_none());
        let first = settings(&dir, "show").unwrap();
        assert_eq!(first["enabled"], false);
        assert_eq!(settings(&dir, "enable").unwrap()["topic"], first["topic"]);
        assert_eq!(settings(&dir, "show").unwrap()["enabled"], true);
        assert_eq!(settings(&dir, "disable").unwrap()["enabled"], false);
        let next = settings(&dir, "rotate").unwrap();
        assert_ne!(next["topic"], first["topic"]);
        assert_eq!(next["enabled"], false);
        std::fs::write(
            dir.join("phone.json"),
            br#"{"enabled":true,"topic":"public"}"#,
        )
        .unwrap();
        assert!(settings(&dir, "show").is_err());
        std::fs::remove_file(dir.join("phone.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn only_fixed_status_fields_leave_the_app() {
        for status in [
            Status::Done,
            Status::Waiting,
            Status::Error,
            Status::Blocked,
            Status::Test,
        ] {
            let msg = status.payload("topic", Provider::Claude);
            assert_eq!(msg.as_object().unwrap().len(), 4);
            assert_eq!(msg["topic"], "topic");
            assert_eq!(msg["title"], "Super Terminal");
            assert!(msg["message"].as_str().unwrap().len() < 80);
            assert_eq!(
                msg["priority"],
                if matches!(status, Status::Done | Status::Test) {
                    3
                } else {
                    4
                }
            );
        }
    }
    #[test]
    #[ignore = "Sends one generic test to a fresh random ntfy topic"]
    fn ntfy_accepts_test() {
        publish(&Subscription::new().topic, Status::Test, Provider::Codex).unwrap();
    }
}
