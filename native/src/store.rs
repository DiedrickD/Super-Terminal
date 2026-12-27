use crate::{handoff::Target, launcher::Provider};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use time::{Date, UtcOffset, macros::format_description};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub manual_date: String,
    pub owner: String,
    /// Empty for Codex profiles created before other providers were supported.
    pub provider: String,
    /// Codex profile that signs in with an API key or access token.
    pub api: bool,
}
impl Profile {
    pub fn provider(&self) -> Provider {
        Provider::parse(&self.provider).unwrap_or(Provider::Codex)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Selected Codex account. PowerShell uses it as well.
    pub active: String,
    /// Selected Claude Code account.
    pub claude: String,
    /// Windows notifications for finished work and questions.
    pub alerts: bool,
    /// Work that was last active before this day is not reported as blocked.
    pub blocked_since: String,
    /// Account that writes recaps. Unset until the user decides, empty when off.
    pub writer: Option<String>,
    pub writer_model: String,
    /// Load every MCP server in Codex instead of only the remote ones.
    pub tools: bool,
    pub motion: bool,
    /// Selected account, and the model last used with each account.
    pub last: String,
    pub models: BTreeMap<String, String>,
    pub folder: PathBuf,
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active: String::new(),
            claude: String::new(),
            alerts: true,
            blocked_since: "2026-12-20".into(),
            writer: None,
            writer_model: String::new(),
            tools: false,
            motion: true,
            last: String::new(),
            models: BTreeMap::new(),
            folder: PathBuf::new(),
            profiles: vec![],
        }
    }
}

impl Config {
    /// Every account by the names shown in the interface.
    pub fn targets(&self) -> Vec<Target> {
        let row = |id: &str, provider: Provider, name: &str| Target {
            id: id.into(),
            names: [
                if name == "Utama" {
                    provider.title()
                } else {
                    name
                },
                provider.title(),
                provider.name(),
            ]
            .map(String::from)
            .into(),
        };
        let shared = [Provider::Claude, Provider::Antigravity];
        self.profiles
            .iter()
            .map(|p| row(&p.id, p.provider(), &p.name))
            .chain(shared.map(|p| row(p.builtin(), p, "Utama")))
            .collect()
    }
}

pub struct Store {
    pub base: PathBuf,
    pub user: PathBuf,
    pub default_home: PathBuf,
    pub file: PathBuf,
    pub config: Config,
}

pub fn label(val: &str) -> String {
    val.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(36)
        .collect::<String>()
        .trim()
        .to_owned()
}
/// Start of a day on this computer, in milliseconds. An empty date means no limit.
pub fn day_start(date: &str) -> u64 {
    let Ok(day) = Date::parse(date, format_description!("[year]-[month]-[day]")) else {
        return 0;
    };
    let start = day.midnight();
    let zone = UtcOffset::local_offset_at(start.assume_utc()).unwrap_or(UtcOffset::UTC);
    (start.assume_offset(zone).unix_timestamp().max(0) * 1000) as u64
}
pub fn valid_date(s: &str) -> bool {
    s.is_empty()
        || (s.len() == 10 && Date::parse(s, format_description!("[year]-[month]-[day]")).is_ok())
}
pub fn valid_id(s: &str) -> bool {
    Uuid::parse_str(s).is_ok_and(|id| id.to_string() == s)
}

pub fn check_dir(p: &Path) -> Result<()> {
    match fs::symlink_metadata(p) {
        Ok(m) => ensure!(
            m.is_dir() && m.file_attributes() & 0x400 == 0,
            "Folder profil tidak aman."
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
/// A file that exists but cannot be read must never be replaced by an empty one.
pub fn read_file(file: &Path) -> (Option<Vec<u8>>, bool) {
    match fs::read(file) {
        Ok(data) => (Some(data), false),
        Err(e) => (None, e.kind() != std::io::ErrorKind::NotFound),
    }
}
pub fn write_file(file: &Path, data: &impl Serialize) -> Result<()> {
    let temp = file.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let file_handle = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)?;
    let mut writer = std::io::BufWriter::new(file_handle);
    let result = (|| -> Result<()> {
        serde_json::to_writer_pretty(&mut writer, data)?;
        writer.flush()?;
        drop(writer);
        fs::rename(&temp, file)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
impl Store {
    pub fn load(base: PathBuf, user: &Path) -> Result<Self> {
        check_dir(&base)?;
        fs::create_dir_all(&base)?;
        // Older versions keep their own file, so a running window is never affected.
        let file = base.join("profiles-v3.json");
        let first = !file.try_exists()?;
        let legacy = [base.join("profiles-v2.json"), base.join("profiles.json")];
        let source = legacy
            .iter()
            .find(|p| first && p.is_file())
            .unwrap_or(&file);
        let mut config: Config = if source.try_exists()? {
            ensure!(
                fs::symlink_metadata(source)?.file_attributes() & 0x400 == 0,
                "Daftar akun tidak aman."
            );
            serde_json::from_slice(&fs::read(source)?)
                .context("Daftar akun rusak. Berkas asli tetap disimpan.")?
        } else {
            Config {
                profiles: vec![Profile {
                    id: "default".into(),
                    name: "Utama".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }
        };
        ensure!(
            config.profiles.first().is_some_and(|p| p.id == "default"),
            "Profil utama tidak ditemukan."
        );
        let mut ids = std::collections::HashSet::new();
        for p in &mut config.profiles {
            ensure!(ids.insert(p.id.clone()), "ID akun ganda.");
            p.name = label(&p.name);
            if p.name.is_empty() {
                p.name = "Profil".into()
            }
            if !valid_date(&p.manual_date) {
                p.manual_date.clear()
            }
        }
        let owned = |id: &str, provider| {
            config
                .profiles
                .iter()
                .any(|p| p.id == id && p.provider() == provider)
        };
        let active = owned(&config.active, Provider::Codex);
        let claude = owned(&config.claude, Provider::Claude);
        if !active {
            config.active = "default".into()
        }
        if !claude {
            config.claude = "claude".into()
        }
        if !config.folder.is_absolute() || !config.folder.is_dir() {
            config.folder = user.to_path_buf()
        }
        if config.writer.is_none() {
            // Keep the account chosen for summaries in earlier versions.
            let old = fs::read(base.join("notulis.json")).ok();
            let old: Option<serde_json::Value> = old.and_then(|d| serde_json::from_slice(&d).ok());
            let id = old
                .as_ref()
                .and_then(|v| v["config"]["account"].as_str().or(v["account"].as_str()))
                .filter(|id| *id == "claude" || config.profiles.iter().any(|p| p.id == *id));
            if let Some(id) = id {
                let claude = id == "claude"
                    || config
                        .profiles
                        .iter()
                        .any(|p| p.id == id && p.provider() == Provider::Claude);
                config.writer = Some(id.into());
                config.writer_model = if claude { "haiku" } else { "" }.into();
            }
        }
        let store = Self {
            config,
            base,
            user: user.to_path_buf(),
            default_home: user.join(".codex"),
            file,
        };
        for row in &store.config.profiles {
            store.home(&row.id)?;
        }
        if first {
            store.save()?;
        }
        Ok(store)
    }
    pub fn home(&self, id: &str) -> Result<PathBuf> {
        if id == "default" {
            return Ok(self.default_home.clone());
        }
        if id == "claude" {
            return Ok(self.user.join(".claude"));
        }
        if id == "antigravity" {
            return Ok(self.user.join(".gemini"));
        }
        ensure!(valid_id(id), "ID profil tidak valid.");
        let parent = self.base.join("profiles");
        check_dir(&parent)?;
        let home = parent.join(id);
        check_dir(&home)?;
        Ok(home)
    }
    pub fn provider(&self, id: &str) -> Result<Provider> {
        if let Some(p) = Provider::ALL.into_iter().find(|p| p.builtin() == id) {
            return Ok(p);
        }
        Ok(self.config.profiles[self.index(id)?].provider())
    }
    pub fn api(&self, id: &str) -> bool {
        self.index(id).is_ok_and(|i| self.config.profiles[i].api)
    }
    /// Every account that can hold conversations, including the shared logins.
    pub fn homes(&self) -> Vec<(Provider, String, PathBuf)> {
        let extra = [Provider::Claude, Provider::Antigravity].map(|p| (p, p.builtin().to_owned()));
        self.config
            .profiles
            .iter()
            .map(|p| (p.provider(), p.id.clone()))
            .chain(extra)
            .filter_map(|(p, id)| self.home(&id).ok().map(|home| (p, id, home)))
            .collect()
    }
    pub fn index(&self, id: &str) -> Result<usize> {
        self.config
            .profiles
            .iter()
            .position(|p| p.id == id)
            .context("Akun tidak ditemukan.")
    }
    pub fn save(&self) -> Result<()> {
        write_file(&self.file, &self.config).context("Pengaturan tidak bisa disimpan.")
    }
    pub fn commit(&mut self, next: Config) -> Result<()> {
        write_file(&self.file, &next).context("Pengaturan tidak bisa disimpan.")?;
        self.config = next;
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub struct Scratch(pub PathBuf);
    impl Scratch {
        pub fn new() -> Self {
            let path = std::env::temp_dir().join(format!("st-rust-test-{}", Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            assert!(
                self.0
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("st-rust-test-")
            );
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn dates_and_labels() {
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2027-02-29"));
        let day = day_start("2026-12-20");
        assert_eq!(day_start("2026-12-21") - day, 86_400_000);
        let utc = 1_797_724_800_000u64; // 2026-12-20 00:00 UTC
        assert!(day.abs_diff(utc) <= 14 * 3_600_000);
        assert_eq!(day_start(""), 0);
        assert_eq!(label("  A\nk\u{202e}un  "), "Akun");
    }
    #[test]
    fn migration_is_one_way_and_preserves_legacy_file() {
        let d = Scratch::new();
        let legacy = d.0.join("profiles.json");
        let id = Uuid::new_v4().to_string();
        write_file(&legacy,&serde_json::json!({"active":id,"profiles":[{"id":"default","name":"Akun 1"},{"id":id,"name":"Akun 2","manualDate":"2027-04-12","owner":"abc"}]})).unwrap();
        let before = fs::read(&legacy).unwrap();
        let mut s = Store::load(d.0.clone(), &d.0).unwrap();
        assert_eq!(s.config.active, id);
        assert_eq!(s.config.profiles[1].manual_date, "2027-04-12");
        assert!(s.home("../escape").is_err());
        s.config.profiles.pop();
        s.save().unwrap();
        let reopened = Store::load(d.0.clone(), &d.0).unwrap();
        assert_eq!(reopened.config.active, "default");
        assert_eq!(reopened.config.profiles.len(), 1);
        assert_eq!(fs::read(legacy).unwrap(), before);
    }
    #[test]
    fn earlier_rust_profiles_are_imported_without_changing_their_file() {
        let d = Scratch::new();
        let v2 = d.0.join("profiles-v2.json");
        write_file(
            &v2,
            &serde_json::json!({"active":"default","profiles":[{"id":"default","name":"Kerja"}]}),
        )
        .unwrap();
        let before = fs::read(&v2).unwrap();
        let mut s = Store::load(d.0.clone(), &d.0).unwrap();
        assert_eq!(s.config.profiles[0].name, "Kerja");
        assert!(s.config.alerts);
        assert_eq!(s.config.claude, "claude");
        let id = Uuid::new_v4().to_string();
        s.config.profiles.push(Profile {
            id: id.clone(),
            name: "Claude kerja".into(),
            provider: "claude".into(),
            ..Default::default()
        });
        s.config.claude = id.clone();
        s.config.active = id.clone();
        s.save().unwrap();
        let s = Store::load(d.0.clone(), &d.0).unwrap();
        assert_eq!(s.config.claude, id);
        assert_eq!(s.config.active, "default");
        assert_eq!(s.provider(&id).unwrap(), Provider::Claude);
        assert_eq!(s.provider("antigravity").unwrap(), Provider::Antigravity);
        assert!(s.provider("other").is_err());
        assert_eq!(s.homes().len(), 4);
        assert_eq!(fs::read(&v2).unwrap(), before);
    }
}
