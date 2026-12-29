#![windows_subsystem = "windows"]
mod accounts;
mod clipboard;
mod codex;
mod core;
mod desktop;
mod digest;
mod handoff;
mod journal;
mod launcher;
mod mobile;
mod phone;
mod projects;
mod proof;
mod pty;
mod recap;
mod sessions;
mod signals;
mod storage;
mod store;
use anyhow::{Context, Result};
use std::{env, fs, path::PathBuf, time::Instant};

fn start(smoke: bool, begin: Instant) -> Result<()> {
    let appdata =
        PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA tidak tersedia.")?);
    let mut user =
        PathBuf::from(env::var_os("USERPROFILE").context("USERPROFILE tidak tersedia.")?);
    let mut base = appdata.join("SuperTerminal");
    if smoke {
        base = env::temp_dir().join(format!("SuperTerminal-smoke-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&base)?;
        fs::write(
            env::temp_dir().join("SuperTerminal-smoke-last.txt"),
            base.to_string_lossy().as_bytes(),
        )?;
        user = base.clone();
        let test = uuid::Uuid::new_v4().to_string();
        let home = base.join("profiles").join(&test);
        fs::create_dir_all(&home)?;
        fs::write(
            home.join("config.toml"),
            "cli_auth_credentials_store = \"file\"\n",
        )?;
        store::write_file(
            &base.join("profiles.json"),
            &serde_json::json!({"profiles":[{"id":"default","name":"Utama"},{"id":test,"name":"Uji kedua"}]}),
        )?;
    }
    let store = store::Store::load(base, &user)?;
    desktop::run(store, codex::find().ok(), smoke, begin)
}
fn main() {
    if env::args_os().nth(1).is_some_and(|s| s == "--signal-hook") {
        // A missing/closed inbox must never block the agent or open another UI.
        let _ = signals::receive();
        return;
    }
    let begin = Instant::now();
    let smoke = env::args_os().any(|a| a == "--smoke-test");
    if let Err(e) = start(smoke, begin) {
        if smoke {
            let _ = fs::write(
                env::temp_dir().join("SuperTerminal-smoke-error.txt"),
                format!("{e:#}"),
            );
        } else {
            desktop::show_error(&format!("Super Terminal Rust gagal dijalankan.\n\n{e:#}"));
        }
        std::process::exit(1);
    }
}
