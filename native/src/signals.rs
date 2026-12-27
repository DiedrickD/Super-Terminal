//! Working, waiting and finished events from Claude Code's per-tab hooks.
//! Only the state and the reason for a request are written, never prompts or answers.
use crate::{
    handoff,
    launcher::{Action, Agent, Kind, quote},
    pty, store,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;

struct Inbox {
    tab: String,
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
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        if f.path()
            .extension()
            .is_some_and(|e| e == "state" || e == "tmp")
        {
            let _ = fs::remove_file(f.path());
        }
    }
    let _ = fs::remove_dir(dir);
}
/// One report from a hook: the state, its reason, and Claude's current conversation.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Signal {
    pub state: String,
    pub why: String,
    pub session: String,
    /// Remaining plan allowance, when this report carries it.
    #[serde(default)]
    pub limits: Value,
}
pub struct Signals {
    root: PathBuf,
    inboxes: Vec<Inbox>,
    next: Instant,
}
impl Signals {
    pub fn load(base: &Path) -> Self {
        let root = base.join("signals");
        if store::check_dir(&root).is_ok() {
            for f in fs::read_dir(&root).into_iter().flatten().flatten() {
                if store::valid_id(&f.file_name().to_string_lossy()) {
                    clean(&f.path())
                }
            }
        }
        Self {
            root,
            inboxes: vec![],
            next: Instant::now(),
        }
    }
    pub fn deadline(&self, other: Instant) -> Instant {
        if self.inboxes.is_empty() {
            other
        } else {
            other.min(self.next)
        }
    }
    pub fn register(&mut self, kind: Kind, tab: &str) -> Result<Option<String>> {
        if !matches!(
            kind,
            Kind::Agent(Agent::Claude, Action::Start | Action::Continue)
        ) {
            return Ok(None);
        }
        store::check_dir(&self.root)?;
        fs::create_dir_all(&self.root)?;
        let token = Uuid::new_v4().to_string();
        let dir = self.root.join(&token);
        fs::create_dir(&dir)?;
        self.inboxes.push(Inbox {
            tab: tab.into(),
            dir,
        });
        self.next = Instant::now();
        Ok(Some(token))
    }
    pub fn poll(&mut self, tabs: &HashMap<String, pty::Tab>) -> Vec<(String, Signal)> {
        if self.inboxes.is_empty() || Instant::now() < self.next {
            return vec![];
        }
        self.next = Instant::now() + Duration::from_millis(500);
        let mut found = Vec::new();
        for inbox in &self.inboxes {
            for f in fs::read_dir(&inbox.dir).into_iter().flatten().flatten() {
                let path = f.path();
                if path.extension().is_none_or(|e| e != "state") {
                    continue;
                }
                if let Ok(bytes) = fs::read(&path)
                    && let Ok(signal) = serde_json::from_slice::<Signal>(&bytes)
                {
                    let name = f.file_name().to_string_lossy().into_owned();
                    found.push((name, inbox.tab.clone(), signal));
                }
                let _ = fs::remove_file(path);
            }
        }
        self.inboxes.retain(|i| tabs.contains_key(&i.tab));
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.into_iter().map(|(_, tab, s)| (tab, s)).collect()
    }
}

/// The user's own status line wins, because only one can run.
fn has_status_line(home: &Path, dir: &Path) -> bool {
    let project = dir.join(".claude");
    [home, &project].into_iter().any(|d| {
        ["settings.json", "settings.local.json"].iter().any(|f| {
            fs::read(d.join(f))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .is_some_and(|v| !v["statusLine"].is_null())
        })
    })
}
/// Claude reports its allowance to the status line only. Nothing is printed there.
fn limits(v: &Value) -> Option<Value> {
    let window = |name: &str| {
        let w = &v["rate_limits"][name];
        let used = w["used_percentage"].as_f64().filter(|n| *n >= 0.0)?;
        let reset = w["resets_at"].as_u64().map(|s| s * 1000);
        Some(json!({"remaining":(100.0 - used).max(0.0),"reset":reset}))
    };
    let (five, week) = (window("five_hour"), window("seven_day"));
    (five.is_some() || week.is_some()).then(|| json!({"five":five,"week":week}))
}
pub fn args(token: &str, home: &Path, dir: &Path) -> Result<String> {
    ensure!(store::valid_id(token), "ID sinyal tidak valid.");
    let path = env::current_exe()?
        .to_str()
        .context("Lokasi aplikasi tidak valid.")?
        .replace('\\', "/");
    ensure!(
        !path.contains(['"', '$', '`', '%', '\r', '\n']),
        "Lokasi aplikasi tidak didukung untuk hook."
    );
    let command = format!(r#""{path}" --signal-hook {token}"#);
    let hooks = json!([{"hooks":[{"type":"command","command":command,"timeout":5}]}]);
    // These tools stop and wait for the user even with full access.
    let mut asks = hooks.clone();
    asks[0]["matcher"] = json!("AskUserQuestion|ExitPlanMode");
    let mut settings = json!({"hooks":{"UserPromptSubmit":hooks,"Stop":hooks,"StopFailure":hooks,"Notification":hooks,
        "PreToolUse":asks,"PostToolUse":asks}});
    if !has_status_line(home, dir) {
        settings["statusLine"] = json!({"type":"command","command":command});
    }
    Ok(format!("--settings {}", quote(&settings.to_string())))
}
/// What the user has to do, in their language.
fn reason(v: &Value) -> String {
    let tool = v["tool_name"].as_str().unwrap_or_default();
    let message = v["message"].as_str().unwrap_or_default();
    let asked = message.split("permission to use ").nth(1);
    let error = v["error"].as_str().unwrap_or_default();
    let text = if v["hook_event_name"] == "StopFailure" {
        match error {
            "rate_limit" | "billing_error" => "Kuota akun ini habis. Pindah akun atau tunggu",
            "authentication_failed" => "Masuk lagi ke akun Claude ini",
            _ => "Claude berhenti karena error. Kirim ulang promptnya",
        }
        .into()
    } else if tool == "ExitPlanMode" {
        "Setujui rencana agen".into()
    } else if tool == "AskUserQuestion" {
        let ask = v["tool_input"]["questions"][0]["question"].as_str();
        ask.map_or("Jawab pertanyaan agen".into(), |q| format!("Jawab: {q}"))
    } else if let Some(name) = asked {
        let low = name.to_lowercase();
        if low.contains("chrome") || low.contains("browser") {
            "Beri izin akses Chrome".into()
        } else {
            let name = name.trim_end_matches('.').rsplit("__").next();
            format!("Beri izin memakai {}", name.unwrap_or_default())
        }
    } else {
        String::new()
    };
    let text = text.replace(|c: char| c.is_control(), " ");
    crate::projects::redact(&crate::sessions::clip(&text, 160))
}
fn status(v: &Value) -> Option<&'static str> {
    if v.get("agent_id").is_some_and(|id| !id.is_null()) {
        return None;
    }
    match v["hook_event_name"].as_str()? {
        "UserPromptSubmit" => Some("running"),
        // Subagents and workflows wake the agent again. A dev server does not count.
        "Stop"
            if v["background_tasks"].as_array().is_some_and(|l| {
                l.iter().any(|t| {
                    matches!(
                        t["type"].as_str(),
                        Some("subagent" | "workflow" | "teammate")
                    )
                })
            }) =>
        {
            Some("running")
        }
        "Stop" => Some("done"),
        // The turn ended on an API or quota error.
        "StopFailure" => Some("error"),
        "PreToolUse" => Some("waiting"),
        "PostToolUse" => Some("running"),
        "Notification"
            if matches!(
                v["notification_type"].as_str(),
                Some("permission_prompt" | "elicitation_dialog")
            ) =>
        {
            Some("waiting")
        }
        _ => None,
    }
}
/// The account a prompt asks to continue with, when it names one that exists.
fn moved(v: &Value, base: &Path) -> Option<String> {
    if v["hook_event_name"] != "UserPromptSubmit" || v.get("agent_id").is_some_and(|a| !a.is_null())
    {
        return None;
    }
    let name = handoff::account(v["prompt"].as_str()?)?;
    let config = fs::read(base.join("profiles-v3.json")).ok()?;
    let config: store::Config = serde_json::from_slice(&config).ok()?;
    (!handoff::find(&name, &config.targets()).is_empty()).then_some(name)
}
pub fn receive() -> Result<()> {
    let token = env::args().nth(2).context("Missing id")?;
    ensure!(store::valid_id(&token), "Invalid id");
    let base = PathBuf::from(env::var_os("LOCALAPPDATA").context("No appdata")?);
    let base = base.join("SuperTerminal");
    let dir = base.join("signals").join(token);
    ensure!(fs::symlink_metadata(&dir)?.is_dir(), "Unknown tab");
    let data = serde_json::from_reader(std::io::stdin().take(4 << 20))?;
    let account = moved(&data, &base);
    let state = match account {
        Some(_) => Some("handoff"),
        None => status(&data),
    };
    let limits = limits(&data).filter(|_| state.is_none());
    if state.is_some() || limits.is_some() {
        let session = data["session_id"].as_str().unwrap_or_default();
        let signal = Signal {
            state: state.unwrap_or_default().into(),
            limits: limits.unwrap_or_default(),
            why: account.clone().unwrap_or_else(|| reason(&data)),
            session: Some(session)
                .filter(|s| store::valid_id(s))
                .unwrap_or_default()
                .into(),
        };
        let name = format!("{}-{}.state", crate::codex::now(), Uuid::new_v4());
        store::write_file(&dir.join(name), &signal)?;
    }
    if account.is_some() {
        // The app opens the other account. This one must not start on the request as well.
        let answer =
            json!({"decision":"block","reason":"Dilanjutkan di akun lain oleh Super Terminal."});
        println!("{answer}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    #[test]
    fn events_are_ordered_and_ignore_subagents_and_idle_reminders() {
        let event = |name: &str, kind: &str| {
            status(&json!({"hook_event_name":name,"notification_type":kind}))
        };
        assert_eq!(event("UserPromptSubmit", ""), Some("running"));
        assert_eq!(event("Notification", "permission_prompt"), Some("waiting"));
        assert_eq!(event("Notification", "idle_prompt"), None);
        assert_eq!(event("PreToolUse", ""), Some("waiting"));
        let ask = |v: Value| reason(&v);
        assert_eq!(event("StopFailure", ""), Some("error"));
        let limit = json!({"hook_event_name":"StopFailure","error":"rate_limit"});
        assert!(ask(limit).starts_with("Kuota"));
        assert_eq!(
            ask(
                json!({"message":"Claude needs your permission to use mcp__claude-in-chrome__tabs"})
            ),
            "Beri izin akses Chrome"
        );
        assert_eq!(
            ask(json!({"message":"Claude needs your permission to use Bash"})),
            "Beri izin memakai Bash"
        );
        assert_eq!(
            ask(
                json!({"tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Pakai A?"}]}})
            ),
            "Jawab: Pakai A?"
        );
        assert_eq!(
            status(&json!({"hook_event_name":"Stop","agent_id":"x"})),
            None
        );
        let tasks = |kind: &str| {
            status(&json!({"hook_event_name":"Stop","background_tasks":[{"type":kind}]}))
        };
        assert_eq!(tasks("subagent"), Some("running"));
        assert_eq!(tasks("shell"), Some("done"));
        let d = Scratch::new();
        store::write_file(&d.0.join("profiles-v3.json"), &store::Config::default()).unwrap();
        let ask = |text: &str| {
            moved(
                &json!({"hook_event_name":"UserPromptSubmit","prompt":text}),
                &d.0,
            )
        };
        assert_eq!(ask("lanjut di akun Claude").as_deref(), Some("claude"));
        assert_eq!(ask("lanjut di akun lain").as_deref(), Some(""));
        assert_eq!(ask("lanjut di akun entah"), None);
        assert_eq!(ask("perbaiki akun claude"), None);
        let quota =
            json!({"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1738425600}}});
        let read = limits(&quota).unwrap();
        assert_eq!(
            read["five"],
            json!({"remaining":76.5,"reset":1738425600000_u64})
        );
        assert!(read["week"].is_null() && limits(&json!({"cost":{}})).is_none());
        let d = Scratch::new();
        let token = Uuid::new_v4().to_string();
        assert!(args(&token, &d.0, &d.0).unwrap().contains("statusLine"));
        store::write_file(&d.0.join("settings.json"), &json!({"statusLine":{}})).unwrap();
        assert!(!args(&token, &d.0, &d.0).unwrap().contains("statusLine"));
        let mut s = Signals::load(&d.0);
        assert!(s.register(Kind::Codex, "a").unwrap().is_none());
        let kind = Kind::Agent(Agent::Claude, Action::Start);
        let token = s.register(kind, "a").unwrap().unwrap();
        let dir = d.0.join("signals").join(token);
        store::write_file(
            &dir.join("2-x.state"),
            &json!({"state":"done","why":"","session":""}),
        )
        .unwrap();
        store::write_file(
            &dir.join("1-x.state"),
            &json!({"state":"running","why":"","session":""}),
        )
        .unwrap();
        let states: Vec<_> = s
            .poll(&HashMap::new())
            .into_iter()
            .map(|r| r.1.state)
            .collect();
        assert_eq!(states, ["running", "done"]);
        assert!(!dir.exists() && s.inboxes.is_empty());
    }
}
