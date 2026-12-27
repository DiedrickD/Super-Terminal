//! Turn by turn record of CLI conversations: each real prompt with the agent's final
//! answer. Read-only and local. Nothing here calls a model.
use memchr::{memchr, memrchr};
use serde::{Serialize, de::IgnoredAny};
use serde_json::Value;
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    launcher::Provider,
    sessions::{Session, clip, is_prompt, meta, parallel, relevant, rows, slice, text},
};

const MAX_READ: u64 = 24 << 20;
const HEAD: u64 = 256 << 10;
/// Large files are read in parts, so memory use does not follow their size.
const CHUNK: u64 = 2 << 20;
const MAX_FILES: usize = 400;
const MAX_TURNS: usize = 400;

#[derive(Serialize, Clone)]
pub struct Turn {
    /// Time of the prompt in milliseconds.
    pub at: u64,
    /// Time of the last assistant text, 0 if there is none.
    pub done: u64,
    pub prompt: String,
    /// Final answer. Empty while the agent has only written commentary.
    pub result: String,
    pub finished: bool,
}

/// Parsed transcripts, reused until their size or modification time changes.
#[derive(Default)]
pub struct Cache(HashMap<PathBuf, Entry>);
struct Entry {
    len: u64,
    at: u64,
    /// Everything before this offset has been read. The bytes in front of it are kept to
    /// notice a file that was rewritten instead of extended.
    read: u64,
    edge: Vec<u8>,
    log: Log,
}

#[derive(Clone, Default)]
struct Log {
    turns: Vec<Turn>,
    /// False after input that is not a prompt, so its answer is not credited to the last one.
    open: bool,
    /// Claude message that is still being written: its ID and the text so far.
    message: (String, String),
    /// Conversations of subagents are not the user's own turns.
    skip: bool,
}
impl Log {
    fn prompt(&mut self, at: u64, body: &str) {
        self.open = true;
        self.turns.push(Turn {
            at,
            done: 0,
            prompt: clip(body, 1500),
            result: String::new(),
            finished: false,
        });
    }
    fn last(&mut self) -> Option<&mut Turn> {
        self.turns.last_mut().filter(|_| self.open)
    }
    fn commentary(&mut self, at: u64, spoke: bool) {
        if let Some(t) = self.last() {
            t.finished = false;
            if spoke {
                t.done = at;
            }
        }
    }
    fn answer(&mut self, at: u64, body: &str, finished: bool) {
        if let Some(t) = self.last() {
            t.done = at;
            t.result = clip(body, 4000);
            t.finished = finished;
        }
    }
}

fn stamp(v: &Value) -> u64 {
    v.as_str()
        .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
        .and_then(|d| u64::try_from(d.unix_timestamp_nanos() / 1_000_000).ok())
        .unwrap_or_default()
}

fn subagent(path: &Path) -> bool {
    rows(&slice(path, 0, HEAD)).next().is_some_and(|head| {
        let p = &head["payload"];
        p["source"].is_object() || p["parent_thread_id"].is_string()
    })
}
fn codex(log: &mut Log, data: &[u8]) {
    let marks = ["\"UserMessage\"", "\"AgentMessage\"", "\"task_complete\""];
    for v in relevant(data, &marks) {
        if v["type"] != "event_msg" {
            continue;
        }
        let (at, p) = (stamp(&v["timestamp"]), &v["payload"]);
        let item = &p["item"];
        match (p["type"].as_str(), item["type"].as_str()) {
            (Some("item_completed"), Some("UserMessage")) => {
                let body = text(&item["content"]);
                if is_prompt(&body) {
                    log.prompt(at, &body);
                } else if !body.starts_with('<') {
                    log.open = false;
                }
            }
            (Some("item_completed"), Some("AgentMessage")) => {
                let body = text(&item["content"]);
                if item["phase"] == "commentary" {
                    log.commentary(at, !body.is_empty());
                } else if !body.is_empty() {
                    log.answer(at, &body, false);
                }
            }
            (Some("task_complete"), _) => {
                if let Some(s) = p["last_agent_message"].as_str().filter(|s| !s.is_empty()) {
                    log.answer(at, s, true);
                }
            }
            _ => (),
        }
    }
}

/// Prompt text without the context blocks that an IDE puts in front of it.
fn claude_prompt(content: &Value) -> String {
    let Some(parts) = content.as_array() else {
        return text(content);
    };
    let parts: Vec<_> = parts
        .iter()
        .filter_map(|p| p["text"].as_str())
        .filter(|s| !s.starts_with("<ide_") && !s.starts_with("<system-reminder"))
        .collect();
    parts.join("\n").trim().into()
}
fn claude(log: &mut Log, data: &[u8]) {
    let marks = [
        "\"type\":\"user\"",
        "\"type\":\"assistant\"",
        "\"queued_command\"",
    ];
    for v in relevant(data, &marks) {
        if v["isSidechain"] == true || v["isMeta"] == true || v["isCompactSummary"] == true {
            continue;
        }
        let (at, m) = (stamp(&v["timestamp"]), &v["message"]);
        match v["type"].as_str() {
            Some("user") => {
                let content = &m["content"];
                let tool = |p: &Value| p["type"] == "tool_result";
                let origin = v["origin"]["kind"].as_str();
                if origin.is_some_and(|k| k != "human")
                    || content.as_array().is_some_and(|c| c.iter().any(tool))
                {
                    continue;
                }
                let body = claude_prompt(content);
                if body.starts_with("[Request interrupted") {
                    continue;
                }
                let pasted = origin.is_some() && body.starts_with("<pasted_content");
                if is_prompt(&body) || pasted {
                    log.prompt(at, &body);
                } else if body.is_empty() || body.starts_with("<command-") {
                    log.open = false;
                }
            }
            // A prompt typed while the agent was still working.
            Some("attachment") => {
                let a = &v["attachment"];
                let body = claude_prompt(&a["prompt"]);
                if a["type"] == "queued_command"
                    && a["commandMode"] == "prompt"
                    && a["isMeta"] != true
                    && a["origin"]["kind"].as_str().is_none_or(|k| k == "human")
                    && is_prompt(&body)
                {
                    log.prompt(at, &body);
                }
            }
            Some("assistant") if v["isApiErrorMessage"] != true => {
                let body = text(&m["content"]);
                if !matches!(
                    m["stop_reason"].as_str(),
                    Some("end_turn" | "stop_sequence" | "max_tokens" | "refusal")
                ) {
                    log.commentary(at, !body.is_empty());
                } else if !body.is_empty() {
                    // One message can span several lines, one for each content block.
                    let id = m["id"].as_str().unwrap_or_default();
                    let mut message = std::mem::take(&mut log.message);
                    if !id.is_empty() && message.0 == id {
                        message.1 = message.1 + "\n" + &body;
                    } else {
                        message = (id.into(), body);
                    }
                    log.answer(at, &message.1, m["stop_reason"] == "end_turn");
                    log.message = message;
                }
            }
            _ => (),
        }
    }
}

fn antigravity(log: &mut Log, data: &[u8]) {
    for v in relevant(data, &["\"USER_INPUT\"", "\"PLANNER_RESPONSE\""]) {
        let at = stamp(&v["created_at"]);
        let body = text(&v["content"]);
        match v["type"].as_str() {
            Some("USER_INPUT") if v["source"] == "USER_EXPLICIT" => {
                let body = body.strip_prefix("<USER_REQUEST>").unwrap_or(&body);
                let body = body.split("</USER_REQUEST>").next().unwrap_or_default();
                let body = body.split("<ADDITIONAL_METADATA>").next();
                let body = body.unwrap_or_default().trim();
                if is_prompt(body) {
                    log.prompt(at, body);
                } else {
                    log.open = false;
                }
            }
            Some("PLANNER_RESPONSE") => {
                let idle = v["tool_calls"].as_array().is_none_or(Vec::is_empty);
                if idle && v["status"] == "DONE" && !body.is_empty() {
                    log.answer(at, &body, true);
                } else {
                    log.commentary(at, !body.is_empty());
                }
            }
            _ => (),
        }
    }
}

/// Read what was added since the last time, or the end of a new file.
fn parse(provider: Provider, path: &Path, len: u64, at: u64, old: Option<&Entry>) -> Entry {
    let same = |e: &&Entry| {
        let edge = e.edge.len() as u64;
        len >= e.read && len - e.read <= MAX_READ && slice(path, e.read - edge, edge) == e.edge
    };
    let mut entry = match old.filter(same) {
        Some(e) => Entry {
            len,
            at,
            read: e.read,
            edge: e.edge.clone(),
            log: e.log.clone(),
        },
        None => Entry {
            len,
            at,
            read: len.saturating_sub(MAX_READ),
            edge: vec![],
            log: Log {
                skip: provider == Provider::Codex && subagent(path),
                ..Default::default()
            },
        },
    };
    if entry.log.skip {
        return entry;
    }
    let read = match provider {
        Provider::Codex => codex,
        Provider::Claude => claude,
        Provider::Antigravity => antigravity,
    };
    // The first line after a jump into the file is cut off.
    let mut cut = entry.edge.is_empty() && entry.read > 0;
    let mut size = CHUNK;
    while entry.read < len {
        let data = slice(path, entry.read, size.min(len - entry.read));
        let last = entry.read + data.len() as u64 >= len || data.is_empty();
        let mut end = memrchr(b'\n', &data).map_or(0, |n| n + 1);
        // A last line without its end counts once it is complete.
        let rest = &data[end..];
        if last && !rest.is_empty() && serde_json::from_slice::<IgnoredAny>(rest).is_ok() {
            end = data.len();
        }
        if end == 0 {
            if last {
                break;
            }
            size *= 2;
            continue;
        }
        let first = match std::mem::take(&mut cut) {
            true => memchr(b'\n', &data).map_or(end, |n| n + 1),
            false => 0,
        };
        read(&mut entry.log, &data[first..end]);
        entry.read += end as u64;
        entry.edge = data[end.saturating_sub(64)..end].to_vec();
        size = CHUNK;
        if last {
            break;
        }
    }
    entry
}

/// Turns that started in `from..to`, newest first, with their session keys.
pub fn range(list: &[Session], from: u64, to: u64, cache: &mut Cache) -> Vec<(String, Turn)> {
    let files: Vec<_> = list
        .iter()
        .filter(|s| s.at >= from)
        .filter_map(|s| meta(&s.file).map(|(len, at)| (s, len, at)))
        .collect();
    let stale: Vec<_> = files
        .iter()
        .filter(|(s, len, at)| {
            cache
                .0
                .get(&s.file)
                .is_none_or(|e| e.len != *len || e.at != *at)
        })
        .collect();
    let parsed = parallel(&stale, |(s, len, at)| {
        let old = cache.0.get(&s.file);
        (s.file.clone(), parse(s.provider, &s.file, *len, *at, old))
    });
    cache.0.extend(parsed);

    let mut found: Vec<(&Session, &Turn)> = files
        .iter()
        .filter_map(|(s, ..)| cache.0.get(&s.file).map(|e| (*s, &e.log.turns)))
        .flat_map(|(s, turns)| turns.iter().map(move |t| (s, t)))
        .filter(|(_, t)| (from..to).contains(&t.at))
        .collect();
    found.sort_by_key(|(_, t)| Reverse(t.at));
    // A forked conversation repeats the turns of its parent.
    let mut seen = HashSet::new();
    found.retain(|(_, t)| seen.insert((t.at, t.prompt.as_str())));
    let out = found
        .into_iter()
        .take(MAX_TURNS)
        .map(|(s, t)| (s.key(), t.clone()))
        .collect();

    if cache.0.len() > MAX_FILES {
        let used: HashSet<_> = files.iter().take(MAX_FILES).map(|f| &f.0.file).collect();
        cache.0.retain(|path, _| used.contains(path));
    }
    out
}

#[cfg(test)]
mod tests {
    fn turns(s: &Session) -> Vec<Turn> {
        meta(&s.file).map_or_else(Vec::new, |(len, at)| {
            parse(s.provider, &s.file, len, at, None).log.turns
        })
    }
    use super::*;
    use crate::{codex::now, sessions, store::tests::Scratch};
    use serde_json::json;
    use std::{fs, time::Instant};

    fn session(provider: Provider, file: PathBuf, rows: &[Value]) -> Session {
        // Malformed lines before and after must not matter.
        let body: String = rows.iter().map(|r| format!("{r}\n")).collect();
        fs::write(
            &file,
            format!("{{\"UserMessage\"\n{body}{{\"type\":\"user\""),
        )
        .unwrap();
        Session {
            provider,
            account: "a".into(),
            id: file.file_stem().unwrap().to_string_lossy().into(),
            cwd: "C:\\a".into(),
            start: "C:\\a".into(),
            touched: vec![],
            goal: String::new(),
            prompts: vec![],
            answer: String::new(),
            recap: String::new(),
            answered: false,
            at: u64::MAX,
            file,
        }
    }
    fn at(second: u32) -> String {
        format!("1970-01-01T00:00:{second:02}.500Z")
    }
    fn check(s: &Session) {
        let got: Vec<_> = turns(s)
            .into_iter()
            .map(|t| (t.at, t.done, t.prompt, t.result, t.finished))
            .collect();
        let want = [
            (1500, 5500, "Satu".into(), "Hasil satu".into(), true),
            (6500, 7500, "Dua".into(), String::new(), false),
        ];
        assert_eq!(got, want);
    }

    fn codex_rows(source: Value) -> Vec<Value> {
        let item = |s, kind: &str, phase: &str, body: &str| {
            json!({"timestamp":at(s),"type":"event_msg","payload":{"type":"item_completed",
                "item":{"type":kind,"phase":phase,"content":[{"type":"text","text":body}]}}})
        };
        vec![
            json!({"timestamp":at(0),"type":"session_meta","payload":{"cwd":"C:\\a","source":source}}),
            json!({"timestamp":at(1),"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"\"UserMessage\""}]}}),
            item(1, "UserMessage", "", "Satu"),
            item(2, "AgentMessage", "commentary", "Memeriksa"),
            item(3, "CommandExecution", "", "\"AgentMessage\""),
            item(4, "AgentMessage", "final_answer", "Hasil satu"),
            json!({"timestamp":at(5),"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"Hasil satu"}}),
            item(6, "UserMessage", "", "Dua"),
            item(7, "AgentMessage", "commentary", "Mulai"),
        ]
    }

    #[test]
    fn codex_turns() {
        let d = Scratch::new();
        let mut rows = codex_rows(json!("cli"));
        let s = session(Provider::Codex, d.0.join("a.jsonl"), &rows);
        // The first line of a rollout is always its metadata.
        let body: String = rows.iter().map(|r| format!("{r}\n")).collect();
        fs::write(&s.file, body + "{\"UserMessage\"").unwrap();
        check(&s);
        rows = codex_rows(json!({"subagent":{}}));
        let s = session(Provider::Codex, d.0.join("b.jsonl"), &rows);
        assert!(turns(&s).is_empty());
    }

    #[test]
    fn claude_turns() {
        let d = Scratch::new();
        let user =
            |s, body: Value| json!({"type":"user","timestamp":at(s),"message":{"content":body}});
        let agent = |s, id: &str, stop: &str, block: Value| {
            json!({"type":"assistant","timestamp":at(s),
                "message":{"id":id,"stop_reason":stop,"content":[block]}})
        };
        let say = |body: &str| json!({"type":"text","text":body});
        let mut side = agent(5, "z", "end_turn", say("sub"));
        side["isSidechain"] = json!(true);
        let mut side_prompt = user(5, json!("Tugas sub"));
        side_prompt["isSidechain"] = json!(true);
        let mut summary = user(5, json!("This session is being continued"));
        summary["isCompactSummary"] = json!(true);
        let mut notice = user(5, json!("Selesai di latar"));
        notice["origin"] = json!({"kind":"task-notification"});
        let rows = [
            user(
                1,
                json!([{"type":"text","text":"<ide_opened_file>x</ide_opened_file>"},{"type":"text","text":"Satu"}]),
            ),
            agent(2, "a", "tool_use", say("Memeriksa")),
            user(
                3,
                json!([{"type":"tool_result","content":"rahasia"},{"type":"text","text":"derau"}]),
            ),
            agent(
                4,
                "b",
                "end_turn",
                json!({"type":"thinking","thinking":"x","text":"x"}),
            ),
            agent(5, "b", "end_turn", say("Hasil satu")),
            side_prompt,
            side,
            summary,
            notice,
            user(5, json!("<command-name>/usage</command-name>")),
            agent(5, "c", "end_turn", say("Jawaban perintah")),
            json!({"type":"attachment","timestamp":at(6),"attachment":{"type":"queued_command","commandMode":"task-notification","prompt":"latar"}}),
            json!({"type":"attachment","timestamp":at(6),"attachment":{"type":"queued_command","commandMode":"prompt","prompt":"Dua"}}),
            agent(7, "d", "tool_use", say("Mulai")),
            user(8, json!("[Request interrupted by user]")),
        ];
        check(&session(Provider::Claude, d.0.join("a.jsonl"), &rows));
    }

    #[test]
    fn antigravity_turns() {
        let d = Scratch::new();
        let ask = |s, source: &str, body: &str| {
            json!({"type":"USER_INPUT","source":source,"status":"DONE","created_at":at(s),
                "content":format!("<USER_REQUEST>\n{body}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>x</ADDITIONAL_METADATA>")})
        };
        let plan = |s, body: &str, calls: Value| {
            json!({"type":"PLANNER_RESPONSE","status":"DONE","created_at":at(s),
                "content":body,"thinking":"x","tool_calls":calls})
        };
        let rows = [
            ask(1, "USER_EXPLICIT", "Satu"),
            plan(2, "Memeriksa", json!([{"name":"baca"}])),
            json!({"type":"GENERIC","source":"MODEL","created_at":at(3),"content":"\"USER_INPUT\""}),
            ask(4, "SUBAGENT", "Tugas sub"),
            plan(5, "Hasil satu", json!([])),
            json!({"type":"SYSTEM_MESSAGE","source":"SYSTEM","created_at":at(5),"content":"derau"}),
            ask(6, "USER_EXPLICIT", "Dua"),
            plan(7, "Mulai", json!([{"name":"baca"}])),
        ];
        check(&session(Provider::Antigravity, d.0.join("a.jsonl"), &rows));
    }

    #[test]
    fn range_filters_sorts_and_caches() {
        let d = Scratch::new();
        let ask =
            |s, body: &str| json!({"type":"user","timestamp":at(s),"message":{"content":body}});
        let mut list = vec![
            session(
                Provider::Claude,
                d.0.join("a.jsonl"),
                &[ask(1, "A"), ask(3, "B")],
            ),
            session(
                Provider::Claude,
                d.0.join("b.jsonl"),
                &[ask(1, "A"), ask(2, "C")],
            ),
        ];
        let mut cache = Cache::default();
        let names = |list: &[Session], from, to, cache: &mut Cache| -> String {
            let found = range(list, from, to, cache);
            found.into_iter().map(|(_, t)| t.prompt).collect()
        };
        assert_eq!(names(&list, 0, 9000, &mut cache), "BCA");
        assert_eq!(names(&list, 1500, 3500, &mut cache), "CA");
        let turns = |cache: &Cache| cache.0[&list[0].file].log.turns.as_ptr();
        let old = turns(&cache);
        names(&list, 0, 9000, &mut cache);
        assert_eq!(old, turns(&cache));
        list[0] = session(Provider::Claude, d.0.join("a.jsonl"), &[ask(4, "Baru")]);
        assert_eq!(names(&list, 0, 9000, &mut cache), "BaruCA");
        list[0].at = 0;
        assert_eq!(names(&list, 1, 9000, &mut cache), "CA");
    }

    #[test]
    fn added_lines_are_read_without_starting_over() {
        let d = Scratch::new();
        let path = d.0.join("a.jsonl");
        let ask = |s, body: &str| {
            json!({"type":"user","timestamp":at(s),"message":{"content":body}}).to_string()
        };
        let say = |s, body: &str| {
            json!({"type":"assistant","timestamp":at(s),"message":{"id":"m","stop_reason":"end_turn",
                "content":[{"type":"text","text":body}]}})
            .to_string()
        };
        let mut old = None;
        let mut step = |body: &str| {
            fs::write(&path, body).unwrap();
            let e = parse(Provider::Claude, &path, body.len() as u64, 0, old.as_ref());
            let new = parse(Provider::Claude, &path, body.len() as u64, 0, None);
            let show = |e: &Entry| serde_json::to_string(&e.log.turns).unwrap();
            assert_eq!(show(&e), show(&new));
            let turns = e.log.turns.clone();
            old = Some(e);
            turns
        };
        let mut body = format!("{}\n{}", ask(1, "Satu"), &say(2, "Awal")[..40]);
        assert_eq!(step(&body)[0].result, "");
        body = format!("{}\n{}", ask(1, "Satu"), say(2, "Awal"));
        assert_eq!(step(&body)[0].result, "Awal");
        // One message can continue on a line that arrives later.
        body += &format!("\n{}\n{}\n", say(3, "akhir"), ask(4, "Dua"));
        let turns = step(&body);
        assert_eq!((turns.len(), turns[0].result.as_str()), (2, "Awal\nakhir"));
        // A line larger than one part, then a file that was replaced.
        body += &format!(
            "{}\n{}\n",
            ask(5, &"x".repeat(CHUNK as usize * 2)),
            ask(6, "Tiga")
        );
        assert_eq!(step(&body).len(), 4);
        let other = format!("{}\n{}", ask(7, "Baru"), " ".repeat(body.len()));
        assert_eq!(step(&other).len(), 1);
    }

    #[test]
    #[ignore = "Reads this computer's own CLI history and prints counts only"]
    fn measure_local_journal() {
        let user = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let homes = [
            (Provider::Codex, "default".to_owned(), user.join(".codex")),
            (Provider::Claude, "claude".to_owned(), user.join(".claude")),
            (
                Provider::Antigravity,
                "antigravity".to_owned(),
                user.join(".gemini"),
            ),
        ];
        let list = sessions::scan(&homes, &user, &mut sessions::Cache::default(), now());
        let day = 86_400_000;
        let offset = 7 * 3_600_000; // WIB
        let today = (now() + offset) / day * day - offset;
        for (name, from) in [("today", today), ("7 days", today - 6 * day)] {
            let mut cache = Cache::default();
            for pass in ["cold", "cached"] {
                let start = Instant::now();
                let found = range(&list, from, today + day, &mut cache);
                let ms = start.elapsed().as_millis();
                let bytes: u64 = cache.0.values().map(|c| c.len.min(MAX_READ)).sum();
                println!(
                    "{name} {pass}: {ms} ms, {} files, {} MB, {} turns",
                    cache.0.len(),
                    bytes >> 20,
                    found.len()
                );
                for p in Provider::ALL {
                    let mine = || found.iter().filter(|(k, _)| k.starts_with(p.name()));
                    println!(
                        "  {}: {} turns, {} finished, {} with result",
                        p.name(),
                        mine().count(),
                        mine().filter(|(_, t)| t.finished).count(),
                        mine().filter(|(_, t)| !t.result.is_empty()).count()
                    );
                }
            }
        }
    }
}
