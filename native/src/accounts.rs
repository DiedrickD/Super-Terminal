//! Sign-in state for CLIs that own their credentials. Tokens are never read here.
use crate::{
    codex::{Cancel, now},
    launcher::{self, Action, Agent, Kind},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

fn run(
    exe: &Path,
    kind: Kind,
    home: &Path,
    own: bool,
    args: &[&str],
    input: Option<String>,
    cancel: &Cancel,
) -> Result<(bool, String)> {
    let bin = (kind.provider() == launcher::Provider::Codex).then_some(exe);
    let mut child = Command::new(exe)
        .args(args)
        .env_clear()
        .envs(launcher::environment(kind, bin, home, own))
        .current_dir(std::env::var_os("USERPROFILE").unwrap_or_default())
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("CLI tidak bisa dijalankan.")?;
    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        pipe.write_all(text.as_bytes())?;
    }
    let mut out = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = out.by_ref().take(65536).read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    let ok = loop {
        if let Some(status) = child.try_wait()? {
            break status.success();
        }
        if cancel.stopped() || start.elapsed() > Duration::from_secs(25) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("CLI belum merespons.");
        }
        thread::sleep(Duration::from_millis(60));
    };
    Ok((ok, reader.join().unwrap_or_default()))
}

fn claude_status(ok: bool, text: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(text).context("Status Claude Code tidak terbaca.")?;
    if !ok || v["loggedIn"] != true {
        return Ok(json!({"status":"signedOut"}));
    }
    // Organization identifiers and paths stay out of the interface.
    Ok(json!({
        "status":"ready", "email":v["email"].as_str().unwrap_or_default(),
        "plan":v["subscriptionType"].as_str().or(v["authMethod"].as_str()).unwrap_or_default(),
        "checked":now()
    }))
}
fn claude_limits(v: &Value) -> Option<Value> {
    let window = |name: &str| {
        let w = &v["rate_limits"][name];
        let used = w["utilization_precise"]
            .as_f64()
            .or(w["utilization"].as_f64())?;
        let reset = w["resets_at"]
            .as_str()
            .and_then(|t| OffsetDateTime::parse(t, &Rfc3339).ok())
            .map(|t| t.unix_timestamp() * 1000);
        Some(json!({"remaining":(100.0 - used).clamp(0.0, 100.0),"reset":reset}))
    };
    let (five, week) = (window("five_hour"), window("seven_day"));
    (five.is_some() || week.is_some()).then(|| json!({"five":five,"week":week}))
}
/// Asks Claude Code for the plan allowance. No prompt is sent, so this uses none of it.
fn claude_usage(exe: &Path, home: &Path, own: bool, cancel: &Cancel) -> Option<Value> {
    let kind = Kind::Agent(Agent::Claude, Action::Start);
    let mut child = Command::new(exe)
        .args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ])
        // Without the user's settings, no hooks, plugins or MCP servers start.
        .args([
            "--verbose",
            "--no-session-persistence",
            "--strict-mcp-config",
        ])
        .args(["--setting-sources", ""])
        .env_clear()
        .envs(launcher::environment(kind, None, home, own))
        // The user allowed this one request. Everything else optional stays off.
        .env_remove("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC")
        .env("DISABLE_TELEMETRY", "1")
        .env("DISABLE_ERROR_REPORTING", "1")
        .env("DISABLE_AUTOUPDATER", "1")
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let out = BufReader::new(child.stdout.take()?);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in out.lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && v["response"]["request_id"] == "usage"
            {
                let _ = tx.send(claude_limits(&v["response"]["response"]));
                break;
            }
        }
    });
    for (id, ask) in [("start", "initialize"), ("usage", "get_usage")] {
        let request = json!({"type":"control_request","request_id":id,"request":{"subtype":ask}});
        let _ = writeln!(input, "{request}");
    }
    let start = Instant::now();
    let found = loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(found) => break found,
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            Err(_) if cancel.stopped() || start.elapsed() > Duration::from_secs(15) => break None,
            Err(_) => (),
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    found
}
pub fn check(agent: Agent, home: &Path, own: bool, cancel: Cancel) -> Result<Value> {
    let Ok(exe) = agent.find() else {
        return Ok(json!({"status":"missing"}));
    };
    let kind = Kind::Agent(agent, Action::Start);
    match agent {
        Agent::Claude => {
            if own && !home.is_dir() {
                return Ok(json!({"status":"signedOut"}));
            }
            let (ok, text) = run(
                &exe,
                kind,
                home,
                own,
                &["auth", "status", "--json"],
                None,
                &cancel,
            )?;
            let mut info = claude_status(ok, &text)?;
            if info["status"] == "ready"
                && let Some(limits) = claude_usage(&exe, home, own, &cancel)
            {
                info["limits"] = limits;
            }
            Ok(info)
        }
        Agent::Antigravity => {
            let (ok, _) = run(&exe, kind, home, own, &["login", "--status"], None, &cancel)?;
            Ok(json!({"status":if ok {"ready"} else {"signedOut"},"checked":now()}))
        }
    }
}
pub fn antigravity_logout(home: &Path) -> Result<()> {
    let exe = Agent::Antigravity.find()?;
    let kind = Kind::Agent(Agent::Antigravity, Action::Start);
    let cancel = Cancel::default();
    let (ok, _) = run(&exe, kind, home, false, &["logout"], None, &cancel)?;
    ensure!(ok, "Gagal keluar dari Antigravity.");
    Ok(())
}
/// `own` marks an extra account with its own configuration folder.
pub fn claude_logout(home: &Path, own: bool) -> Result<()> {
    // Some logins live outside the profile folder, so only the CLI knows.
    let signed_out = |v: Value| v["status"] == "signedOut";
    if own
        && !home.join(".credentials.json").is_file()
        && check(Agent::Claude, home, own, Cancel::default()).is_ok_and(signed_out)
    {
        return Ok(());
    }
    let exe = Agent::Claude.find()?;
    let kind = Kind::Agent(Agent::Claude, Action::Start);
    let (ok, _) = run(
        &exe,
        kind,
        home,
        own,
        &["auth", "logout"],
        None,
        &Cancel::default(),
    )?;
    ensure!(ok, "Gagal keluar dari Claude Code. Profil tetap tersimpan.");
    Ok(())
}
/// The key travels only through stdin. Codex stores it in the profile's auth.json.
pub fn codex_key(bin: &Path, home: &Path, token: bool, key: &str) -> Result<()> {
    let key = key.trim();
    ensure!(
        (16..=8192).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()),
        "Kunci tidak lengkap atau berisi spasi. Salin ulang, lalu coba lagi."
    );
    let flag = if token {
        "--with-access-token"
    } else {
        "--with-api-key"
    };
    let (ok, _) = run(
        bin,
        Kind::Codex,
        home,
        true,
        &["login", flag],
        Some(format!("{key}\n")),
        &Cancel::default(),
    )?;
    ensure!(ok, "Codex menolak kunci ini. Periksa lalu coba lagi.");
    Ok(())
}

/// Models Codex last offered this account, so they can be picked instead of typed.
pub fn codex_models(home: &Path) -> Vec<String> {
    let data = std::fs::read(home.join("models_cache.json")).unwrap_or_default();
    let data: Value = serde_json::from_slice(&data).unwrap_or_default();
    let rows = data["models"].as_array().cloned().unwrap_or_default();
    rows.iter()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| m["slug"].as_str().map(str::to_owned))
        .take(12)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn claude_status_keeps_only_display_fields() {
        let text = r#"{"loggedIn":true,"email":"a@example.invalid","subscriptionType":"pro","orgId":"rahasia","configDirectory":"C:\\x"}"#;
        let v = claude_status(true, text).unwrap();
        assert_eq!(v["status"], "ready");
        assert_eq!(v["plan"], "pro");
        assert!(!v.to_string().contains("rahasia") && !v.to_string().contains("C:"));
        assert_eq!(
            claude_status(false, r#"{"loggedIn":false}"#).unwrap()["status"],
            "signedOut"
        );
        assert!(claude_status(true, "bukan json").is_err());
    }
    #[test]
    fn malformed_keys_never_reach_codex() {
        for key in ["", "pendek", "sk-valid-length-but\nnewline"] {
            assert!(codex_key(Path::new("absent.exe"), Path::new("."), false, key).is_err());
        }
    }
    #[test]
    fn claude_allowance_becomes_what_is_left() {
        let read = claude_limits(&json!({"rate_limits":{
            "five_hour":{"utilization":97,"utilization_precise":96.5,"resets_at":"2026-12-26T18:00:00+00:00"},
            "seven_day":{"utilization":13,"resets_at":null}}}))
        .unwrap();
        assert_eq!(
            read["five"],
            json!({"remaining":3.5,"reset":1798308000000_u64})
        );
        assert_eq!(read["week"]["remaining"], 87.0);
        assert!(claude_limits(&json!({"rate_limits":null})).is_none());
    }
    #[test]
    #[ignore = "Asks the signed-in Claude Code for its allowance"]
    fn live_claude_allowance() {
        let user = std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let start = Instant::now();
        let exe = Agent::Claude.find().unwrap();
        let found = claude_usage(&exe, &user.join(".claude"), false, &Cancel::default());
        println!("{:?} {found:?}", start.elapsed());
        assert!(found.is_some());
    }
}
