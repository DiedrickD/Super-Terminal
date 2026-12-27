//! Disk space used by this app, and the part of it that can be downloaded again.
use crate::store;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};

const HOUR: Duration = Duration::from_secs(3600);

/// Links are neither followed nor counted.
fn linked(m: &fs::Metadata) -> bool {
    m.file_attributes() & 0x400 != 0
}
fn size(path: &Path) -> u64 {
    let Ok(m) = fs::symlink_metadata(path) else {
        return 0;
    };
    if linked(&m) {
        return 0;
    }
    if !m.is_dir() {
        return m.len();
    }
    let list = fs::read_dir(path).into_iter().flatten().flatten();
    list.map(|f| match f.metadata() {
        Ok(m) if m.is_file() => m.len(),
        Ok(m) if !linked(&m) => size(&f.path()),
        _ => 0,
    })
    .sum()
}
fn age(path: &Path) -> Duration {
    let time = fs::symlink_metadata(path).and_then(|m| m.modified()).ok();
    time.and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or_default()
}
/// Unfinished plugin downloads, left when Codex was stopped halfway.
fn leftovers(home: &Path) -> Vec<PathBuf> {
    let tmp = home.join(".tmp");
    if store::check_dir(&tmp).is_err() {
        return vec![];
    }
    let list = fs::read_dir(tmp).into_iter().flatten().flatten();
    list.filter(|f| {
        f.file_name()
            .to_string_lossy()
            .starts_with("plugins-clone-")
    })
    .map(|f| f.path())
    .filter(|p| age(p) > HOUR)
    .collect()
}
/// Folders Codex downloads again when it needs them. Logins, settings and conversations are elsewhere.
fn caches(home: &Path, removed: bool) -> Vec<PathBuf> {
    // A marketplace added by hand may exist only here.
    let config = fs::read_to_string(home.join("config.toml")).unwrap_or_default();
    if !removed && config.contains("marketplaces") {
        return leftovers(home);
    }
    let mut list = vec![home.join(".tmp"), home.join("cache")];
    if removed && store::check_dir(&home.join("plugins")).is_ok() {
        list.push(home.join("plugins").join("cache"));
    }
    list.retain(|p| p.is_dir() && store::check_dir(p).is_ok());
    list
}
/// Profile folders this app created: ID, folder.
fn homes(base: &Path) -> Vec<(String, PathBuf)> {
    let root = base.join("profiles");
    if store::check_dir(base).is_err() || store::check_dir(&root).is_err() {
        return vec![];
    }
    let list = fs::read_dir(root).into_iter().flatten().flatten();
    list.map(|f| (f.file_name().to_string_lossy().into_owned(), f.path()))
        .filter(|(id, p)| store::valid_id(id) && p.is_dir() && store::check_dir(p).is_ok())
        .collect()
}
fn disk(path: &Path) -> Option<(u64, u64)> {
    let (mut free, mut total) = (0, 0);
    let path = HSTRING::from(path);
    unsafe { GetDiskFreeSpaceExW(&path, Some(&mut free), Some(&mut total), None).ok()? };
    Some((free, total))
}
/// `known` are the accounts still listed in the app.
pub fn measure(base: &Path, known: &HashSet<String>) -> Value {
    let mut cache = 0;
    let mut removed = 0;
    let mut rows = Vec::new();
    for (id, home) in homes(base) {
        let bytes = size(&home);
        let gone = !known.contains(&id);
        let extra: u64 = caches(&home, gone).iter().map(|p| size(p)).sum();
        cache += extra;
        if gone {
            removed += bytes;
        } else {
            rows.push(json!({"id":id,"bytes":bytes,"cache":extra}));
        }
    }
    let disk = disk(base);
    json!({"total":size(base),"cache":cache,"removed":removed,"accounts":rows,
        "free":disk.map(|d| d.0),"disk":disk.map(|d| d.1),"at":crate::codex::now()})
}
fn erase(list: Vec<PathBuf>) {
    for path in list {
        // Files still in use stay. The next cleaning takes them.
        let _ = fs::remove_dir_all(path);
    }
}
/// Without asking: unfinished downloads, and caches of accounts removed from the app over a day ago.
pub fn tidy(base: &Path, known: &HashSet<String>) {
    for (id, home) in homes(base) {
        let list = fs::read_dir(&home).into_iter().flatten().flatten();
        let quiet = list.map(|f| age(&f.path())).min().unwrap_or_default() > 24 * HOUR;
        erase(if !known.contains(&id) && quiet {
            caches(&home, true)
        } else {
            leftovers(&home)
        });
    }
}
/// On request: every cache except those of accounts in use.
pub fn clean(base: &Path, known: &HashSet<String>, busy: &HashSet<String>) -> Result<u64> {
    let list: Vec<_> = homes(base)
        .into_iter()
        .filter(|(id, _)| !busy.contains(id))
        .flat_map(|(id, home)| caches(&home, !known.contains(&id)))
        .collect();
    let sizes = |list: &[PathBuf]| list.iter().map(|p| size(p)).sum::<u64>();
    let before = sizes(&list);
    erase(list.clone());
    let freed = before.saturating_sub(sizes(&list));
    (freed > 0 || before == 0)
        .then_some(freed)
        .context("Cache sedang dipakai program lain. Tutup Codex, lalu coba lagi.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    fn put(path: PathBuf) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, [0; 1000]).unwrap();
    }
    #[test]
    fn cleaning_never_touches_logins_history_or_accounts_in_use() {
        let d = Scratch::new();
        let id = || uuid::Uuid::new_v4().to_string();
        let (idle, busy, gone, custom) = (id(), id(), id(), id());
        let home = |id: &str| d.0.join("profiles").join(id);
        for id in [&idle, &busy, &gone, &custom] {
            for file in [
                "auth.json",
                "sessions/a.jsonl",
                ".tmp/plugins/x",
                "cache/y",
                "plugins/cache/z",
            ] {
                put(home(id).join(file));
            }
        }
        // Git marks its files read-only.
        let locked = home(&idle).join(".tmp/plugins/x");
        let mut rights = fs::metadata(&locked).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&locked, rights).unwrap();
        fs::write(home(&custom).join("config.toml"), "[marketplaces.saya]").unwrap();
        put(d.0.join("profiles").join("bukan-akun").join("cache/y"));
        let known: HashSet<_> = [&idle, &busy, &custom].into_iter().cloned().collect();
        let info = measure(&d.0, &known);
        assert_eq!(info["cache"], 2000 * 2 + 3000);
        assert_eq!(info["removed"], 5000);
        assert!(info["free"].as_u64().unwrap() > 0);
        // Everything here is new, so nothing is removed without asking.
        tidy(&d.0, &known);
        assert_eq!(measure(&d.0, &known)["total"], info["total"]);
        assert!(home(&gone).join("cache/y").exists());
        let freed = clean(&d.0, &known, &HashSet::from([busy.clone()])).unwrap();
        assert_eq!(freed, 5000);
        for id in [&idle, &busy, &gone, &custom] {
            assert!(home(id).join("auth.json").exists());
            assert!(home(id).join("sessions/a.jsonl").exists());
        }
        assert!(!home(&idle).join(".tmp").exists() && home(&idle).join("plugins/cache/z").exists());
        assert!(!home(&gone).join("plugins/cache").exists());
        assert!(home(&busy).join("cache/y").exists() && home(&custom).join("cache/y").exists());
        assert!(d.0.join("profiles/bukan-akun/cache/y").exists());
    }
}
