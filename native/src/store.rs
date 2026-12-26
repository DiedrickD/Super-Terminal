use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use time::{Date, macros::format_description};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub manual_date: String,
    pub owner: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub active: String,
    pub folder: PathBuf,
    pub profiles: Vec<Profile>,
}

pub struct Store {
    pub base: PathBuf,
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
        let file = base.join("profiles-v2.json");
        let old = base.join("profiles.json");
        let first = !file.try_exists()?;
        let source = if first { &old } else { &file };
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
        if !ids.contains(&config.active) {
            config.active = "default".into()
        }
        if !config.folder.is_absolute() || !config.folder.is_dir() {
            config.folder = user.to_path_buf()
        }
        let store = Self {
            config,
            base,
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
        ensure!(valid_id(id), "ID profil tidak valid.");
        let parent = self.base.join("profiles");
        check_dir(&parent)?;
        let home = parent.join(id);
        check_dir(&home)?;
        Ok(home)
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
}
