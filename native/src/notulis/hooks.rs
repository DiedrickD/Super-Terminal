//! Receive only completed turns. Never parse PTY input, ANSI output, or login screens.
use super::{Turn, clip};
use crate::{
    launcher::{Action, Agent, Kind},
    store,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub fn source(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Codex | Kind::Resume => Some("Codex"),
        Kind::Agent(_, Action::Login) | Kind::Shell => None,
        Kind::Agent(Agent::Claude, _) => Some("Claude Code"),
        Kind::Agent(Agent::Antigravity, _) => Some("Antigravity"),
    }
}

fn exe() -> Result<String> {
    Ok(env::current_exe()?
        .to_str()
        .context("Lokasi aplikasi tidak valid.")?
        .replace('\\', "/"))
}

// Quote a single argv element for CreateProcessW, including JSON containing quotes.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in s.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        out.push_str(&"\\".repeat(if c == '"' { slashes * 2 + 1 } else { slashes }));
        slashes = 0;
        out.push(c);
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

fn hook_command(suffix: &str) -> Result<String> {
    let path = exe()?;
    ensure!(
        !path.contains(['"', '$', char::from(96), '%', '\r', '\n']),
        "Lokasi aplikasi tidak didukung untuk hook."
    );
    Ok(format!(r#""{path}" --notulis-hook {suffix}"#))
}
pub fn args(kind: Kind, token: &str) -> Result<String> {
    ensure!(store::valid_id(token), "ID Notulis tidak valid.");
    match kind {
        Kind::Codex | Kind::Resume => {
            let cmd = json!([exe()?, "--notulis-hook", token]);
            Ok(format!("-c {}", quote(&format!("notify={cmd}"))))
        }
        Kind::Agent(_, Action::Login) | Kind::Shell => Ok(String::new()),
        Kind::Agent(Agent::Claude, _) => {
            let command = hook_command(token)?;
            let hooks = json!([{"hooks":[{"type":"command","command":command,"timeout":5}]}]);
            let settings = json!({"hooks":{"UserPromptSubmit":hooks,"Stop":hooks}});
            Ok(format!("--settings {}", quote(&settings.to_string())))
        }
        Kind::Agent(Agent::Antigravity, _) => Ok("--no-server".into()),
    }
}

// Antigravity only loads hooks from config/hooks.json or workspace files.
// This integration is opt-in. Do not replace other entries or unrecognized files.
pub fn agy_hook(enable: bool) -> Result<()> {
    let file = PathBuf::from(env::var_os("USERPROFILE").context("Profil Windows tidak tersedia.")?)
        .join(r".gemini\config\hooks.json");
    update_hook(&file, enable, &hook_command("agy")?)
}
fn update_hook(file: &Path, enable: bool, command: &str) -> Result<()> {
    let key = "super-terminal-notulis";
    let mut hooks = if file.try_exists()? {
        ensure!(
            fs::symlink_metadata(file)?.is_file(),
            "Berkas hook tidak valid."
        );
        serde_json::from_slice::<Value>(&fs::read(file)?)?
    } else {
        json!({})
    };
    let map = hooks
        .as_object_mut()
        .context("Format hooks.json tidak didukung.")?;
    let item = json!({"Stop":[{"type":"command","command":command,"timeout":5}]});
    if let Some(old) = map.get(key) {
        ensure!(
            old == &item,
            "Hook Notulis sudah diubah. Periksa hooks.json."
        );
        if enable {
            return Ok(());
        }
        map.remove(key);
    } else if enable {
        map.insert(key.into(), item);
    } else {
        return Ok(());
    }
    fs::create_dir_all(file.parent().unwrap())?;
    store::write_file(file, &hooks)
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default().trim()
}

fn agy_turn(v: &Value) -> Option<Turn> {
    let session = field(v, "conversationId");
    if !store::valid_id(session)
        || field(v, "hookEventName") != "Stop"
        || v["fullyIdle"] != true
        || matches!(field(v, "terminationReason"), "ERROR" | "USER_CANCELED")
        || !["", session].contains(&field(v, "rootConversationId"))
    {
        return None;
    }
    // Derive the path from the UUID, never follow a transcriptPath from stdin.
    let folder = PathBuf::from(env::var_os("USERPROFILE")?)
        .join(r".gemini\antigravity-cli\brain")
        .join(session);
    let mut file = fs::File::open(folder.join(r".system_generated\logs\transcript.jsonl")).ok()?;
    file.seek(SeekFrom::Start(
        file.metadata().ok()?.len().saturating_sub(4194304),
    ))
    .ok()?;
    let mut buf = Vec::new();
    file.take(4194304).read_to_end(&mut buf).ok()?;
    let mut answer = None;
    for line in buf.rsplit(|b| *b == b'\n') {
        let Ok(step) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if step["type"] == "USER_INPUT" && answer.is_none() {
            return None;
        }
        if step["type"] == "PLANNER_RESPONSE" && step["status"] == "DONE" && answer.is_none() {
            if !field(&step, "content").is_empty()
                && step
                    .get("tool_calls")
                    .is_none_or(|x| x.as_array().is_none_or(Vec::is_empty))
            {
                answer = Some((
                    step["step_index"].to_string(),
                    field(&step, "content").to_owned(),
                ));
            } else {
                return None;
            }
        }
        if step["type"] == "USER_INPUT" && step["source"] == "USER_EXPLICIT" {
            let (id, text) = answer?;
            return Turn::new(session, &id, field(&step, "content"), &text);
        }
    }
    None
}

fn parse(dir: &Path, v: &Value) -> Option<Turn> {
    if field(v, "type") == "agent-turn-complete" {
        let inputs = v["input-messages"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        return Turn::new(
            field(v, "thread-id"),
            field(v, "turn-id"),
            &inputs,
            field(v, "last-assistant-message"),
        );
    }
    let session = field(v, "session_id");
    if !store::valid_id(session) || v.get("agent_id").is_some_and(|id| !id.is_null()) {
        return None;
    }
    let file = dir.join(format!("{session}.prompt"));
    match field(v, "hook_event_name") {
        "UserPromptSubmit" => {
            let prompt = clip(field(v, "prompt"), 8000);
            store::write_file(&file, &prompt).ok()?;
            None
        }
        "Stop" => {
            let prompt: String = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
            let turn = Turn::new(
                session,
                &Uuid::new_v4().to_string(),
                &prompt,
                field(v, "last_assistant_message"),
            )?;
            fs::remove_file(file).ok()?;
            Some(turn)
        }
        _ => None,
    }
}

pub fn receive() -> Result<()> {
    let mut args = env::args().skip(2);
    let mut token = args.next().context("Missing id")?;
    let agy = token == "agy";
    if agy {
        token = env::var("ST_NOTULIS_TAB")?
    }
    ensure!(store::valid_id(&token), "Invalid id");
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").context("No appdata")?)
        .join(r"SuperTerminal\notulis-inbox")
        .join(token);
    ensure!(fs::symlink_metadata(&dir)?.is_dir(), "Unknown tab");
    let data: Value = if let Some(s) = args.next() {
        serde_json::from_str(&s)?
    } else {
        serde_json::from_reader(std::io::stdin().take(2_097_152))?
    };
    let turn = if agy {
        agy_turn(&data)
    } else {
        parse(&dir, &data)
    };
    if let Some(turn) = turn {
        let path = dir.join(format!("{}-{}.json", crate::codex::now(), Uuid::new_v4()));
        store::write_file(&path, &turn)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    #[test]
    fn codex_does_not_include_tool_output_or_unrelated_events() {
        let dir = Scratch::new();
        let mut msg = json!({"type":"agent-turn-complete","thread-id":"abc","turn-id":"1","input-messages":["one","two"],"last-assistant-message":"done","tool":"private"});
        let turn = parse(&dir.0, &msg).unwrap();
        assert_eq!(turn.prompt, "one\ntwo");
        assert_eq!(turn.answer, "done");
        msg["type"] = json!("other");
        assert!(parse(&dir.0, &msg).is_none());
    }
    #[test]
    fn claude_pairs_only_matching_sessions_once() {
        let dir = Scratch::new();
        let id = Uuid::new_v4().to_string();
        let input = json!({"session_id":id,"hook_event_name":"UserPromptSubmit","prompt":"test"});
        let stop =
            json!({"session_id":id,"hook_event_name":"Stop","last_assistant_message":"final"});
        assert!(parse(&dir.0, &input).is_none());
        let mut other = stop.clone();
        other["session_id"] = json!(Uuid::new_v4().to_string());
        assert!(parse(&dir.0, &other).is_none());
        assert_eq!(parse(&dir.0, &stop).unwrap().prompt, "test");
        assert!(parse(&dir.0, &stop).is_none());
    }
    #[test]
    fn agy_config_preserves_existing_hooks() {
        let dir = Scratch::new();
        let file = dir.0.join("hooks.json");
        let other = json!({"other":{"enabled":false}});
        store::write_file(&file, &other).unwrap();
        update_hook(&file, true, "cmd").unwrap();
        assert!(update_hook(&file, false, "different").is_err());
        update_hook(&file, false, "cmd").unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap(),
            other
        );
    }
}
