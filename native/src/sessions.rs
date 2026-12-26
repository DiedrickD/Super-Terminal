//! Local, read-only index of CLI conversations. Only the small history files and
//! the ends of recent transcripts are read. Nothing here calls a model.
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::UNIX_EPOCH,
};
use time::OffsetDateTime;

use crate::launcher::Provider;

const DAY: u64 = 86_400_000;
const WINDOW: u64 = 45 * DAY;
const PER_HOME: usize = 100;
const WORKERS: usize = 4;
const HISTORY_TAIL: u64 = 3 << 20;
const TRANSCRIPT_TAIL: u64 = 640 << 10;
const HEAD: u64 = 48 << 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub provider: Provider,
    pub account: String,
    pub id: String,
    pub cwd: PathBuf,
    /// Claude finds a conversation only from the folder it started in.
    pub start: PathBuf,
    /// Folders named by recent tool calls, most frequent first.
    pub touched: Vec<(PathBuf, u32)>,
    pub goal: String,
    pub prompts: Vec<String>,
    pub answer: String,
    /// Claude Code's own recap of the current state, when it has written one.
    pub recap: String,
    pub answered: bool,
    pub at: u64,
    pub file: PathBuf,
}
impl Session {
    pub fn key(&self) -> String {
        format!("{}:{}", self.provider.name(), self.id)
    }
    pub fn prompt(&self) -> &str {
        self.prompts.last().map_or("", String::as_str)
    }
}

#[derive(Clone, Default)]
struct Tail {
    cwd: Option<PathBuf>,
    prompt: Option<String>,
    answer: String,
    recap: String,
    touched: Vec<(PathBuf, u32)>,
    answered: bool,
    subagent: bool,
}
/// Parsed transcripts, reused until their size or modification time changes.
#[derive(Default)]
pub struct Cache(HashMap<PathBuf, (u64, u64, Tail)>);

#[derive(Default)]
struct Row {
    goal: String,
    prompts: Vec<String>,
    cwd: Option<PathBuf>,
    at: u64,
}

pub fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        text.into()
    } else {
        text.chars().take(max).collect::<String>() + "…"
    }
}
/// Conclusions and blockers often come last, so a long answer keeps both ends.
fn answer_text(text: &str) -> String {
    let text = text.trim();
    let count = text.chars().count();
    if count <= 6000 {
        return text.into();
    }
    let tail: String = text.chars().skip(count - 2500).collect();
    format!("{}\n{tail}", clip(text, 3400))
}
fn safe_id(id: &str) -> bool {
    (8..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
pub(crate) fn meta(path: &Path) -> Option<(u64, u64)> {
    let m = fs::metadata(path).ok().filter(|m| m.is_file())?;
    let at = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), at.as_millis() as u64))
}
pub(crate) fn slice(path: &Path, start: u64, max: u64) -> Vec<u8> {
    let mut out = Vec::new();
    if let Ok(mut f) = fs::File::open(path)
        && f.seek(SeekFrom::Start(start)).is_ok()
    {
        let _ = f.take(max).read_to_end(&mut out);
    }
    out
}
/// Complete JSON lines from the end of a file, oldest first.
pub(crate) fn tail(path: &Path, len: u64, max: u64) -> Vec<u8> {
    let start = len.saturating_sub(max);
    let mut data = slice(path, start, max);
    if start > 0 {
        let cut = data
            .iter()
            .position(|b| *b == b'\n')
            .map_or(data.len(), |n| n + 1);
        data.drain(..cut);
    }
    data
}
pub(crate) fn rows(data: &[u8]) -> impl DoubleEndedIterator<Item = Value> + '_ {
    data.split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .filter_map(|l| serde_json::from_slice(l).ok())
}
pub(crate) fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.trim().into();
    }
    let parts: Vec<_> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| !matches!(p["type"].as_str(), Some("tool_result" | "thinking")))
        .filter_map(|p| p["text"].as_str())
        .collect();
    parts.join("\n").trim().into()
}
/// Commands such as /usage are not a description of the work.
pub(crate) fn is_prompt(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && !s.starts_with('<')
        && !s.starts_with("# AGENTS.md")
        && !(s.starts_with('/')
            && s.split_whitespace()
                .next()
                .is_some_and(|w| !w[1..].contains('/')))
}

fn history(provider: Provider, home: &Path) -> HashMap<String, Row> {
    let path = match provider {
        Provider::Antigravity => home.join(r"antigravity-cli\history.jsonl"),
        _ => home.join("history.jsonl"),
    };
    let mut map: HashMap<String, Row> = HashMap::new();
    let Some((len, _)) = meta(&path) else {
        return map;
    };
    let (id, prompt, at, cwd) = match provider {
        Provider::Codex => ("session_id", "text", "ts", ""),
        Provider::Claude => ("sessionId", "display", "timestamp", "project"),
        Provider::Antigravity => ("conversationId", "display", "timestamp", "workspace"),
    };
    for v in rows(&tail(&path, len, HISTORY_TAIL)) {
        let (Some(id), Some(body)) = (v[id].as_str(), v[prompt].as_str()) else {
            continue;
        };
        if !safe_id(id) || !is_prompt(body) {
            continue;
        }
        let row = map.entry(id.into()).or_default();
        let stamp = v[at].as_u64().unwrap_or_default();
        row.at = row.at.max(if stamp < 100_000_000_000 {
            stamp * 1000
        } else {
            stamp
        });
        if row.goal.is_empty() {
            row.goal = clip(body, 1500);
        }
        row.prompts.push(clip(body, 4000));
        if row.prompts.len() > 8 {
            row.prompts.remove(0);
        }
        if let Some(dir) = v[cwd].as_str() {
            row.cwd = Some(dir.into());
        }
    }
    map
}

fn codex_files(home: &Path, since: u64) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    let first = OffsetDateTime::from_unix_timestamp((since / 1000) as i64)
        .map(|d| format!("{:04}{:02}{:02}", d.year(), d.month() as u8, d.day()))
        .unwrap_or_default();
    let list = |p: &Path| -> Vec<PathBuf> {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .collect()
    };
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    for year in list(&home.join("sessions")) {
        for month in list(&year) {
            for day in list(&month) {
                if name(&year) + &name(&month) + &name(&day) < first {
                    continue;
                }
                for file in list(&day) {
                    let stem = name(&file);
                    if let Some(stem) = stem
                        .strip_prefix("rollout-")
                        .and_then(|s| s.strip_suffix(".jsonl"))
                        && let Some(id) = stem.len().checked_sub(36).and_then(|n| stem.get(n..))
                        && safe_id(id)
                    {
                        found.insert(id.into(), file);
                    }
                }
            }
        }
    }
    found
}
fn claude_files(home: &Path) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    for dir in fs::read_dir(home.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
    {
        for f in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = f.path();
            if path.extension().is_some_and(|e| e == "jsonl")
                && let Some(id) = path.file_stem().and_then(|s| s.to_str())
                && safe_id(id)
            {
                found.insert(id.into(), path);
            }
        }
    }
    found
}

/// Paths below `user` in raw JSON, where separators are `\\\\` or `/`. Agents are often
/// started in the user folder, so the files they touch identify the project.
fn touched(data: &[u8], user: &Path) -> Vec<(PathBuf, u32)> {
    let text = String::from_utf8_lossy(data);
    let root = user.to_string_lossy().replace('\\', "/").to_lowercase();
    let mut counts: HashMap<String, u32> = HashMap::new();
    let Some(drive) = root.get(..2).filter(|d| d.ends_with(':')) else {
        return vec![];
    };
    for (at, _) in text.match_indices(':') {
        let Some(start) = at.checked_sub(1) else {
            continue;
        };
        if !text
            .get(start..=at)
            .is_some_and(|d| d.eq_ignore_ascii_case(drive))
        {
            continue;
        }
        let mut path = String::new();
        let mut depth = 0;
        for c in text[start..].chars().take(400) {
            if matches!(c, '\\' | '/') {
                if !path.ends_with('/') {
                    depth += 1;
                    path.push('/');
                }
            } else if c.is_control() || "\"'<>|?*`,;()[]{}$".contains(c) {
                break;
            } else {
                path.push(c);
            }
        }
        let parts: Vec<_> = path.split('/').collect();
        let base = root.split('/').count();
        if depth < base
            || parts.len() <= base
            || !path.to_lowercase().starts_with(&(root.clone() + "/"))
        {
            continue;
        }
        if parts[base].is_empty()
            || parts[base].starts_with('.')
            || parts[base].eq_ignore_ascii_case("AppData")
        {
            continue;
        }
        let end = parts.len().min(base + 4);
        *counts.entry(parts[..end].join("\\")).or_default() += 1;
    }
    let mut list: Vec<_> = counts
        .into_iter()
        .map(|(p, n)| (PathBuf::from(p), n))
        .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(24);
    list
}
/// Skip large tool output before parsing. Only these records carry conversation state.
pub(crate) fn relevant<'a>(
    data: &'a [u8],
    marks: &'a [&'a str],
) -> impl Iterator<Item = Value> + 'a {
    data.split(|b| *b == b'\n')
        .filter(move |line| {
            let head = &line[..line.len().min(6000)];
            let tail = &line[line.len().saturating_sub(1500)..];
            marks.iter().any(|m| {
                let m = m.as_bytes();
                head.windows(m.len()).any(|w| w == m) || tail.windows(m.len()).any(|w| w == m)
            })
        })
        .filter_map(|line| serde_json::from_slice(line).ok())
}

fn codex_tail(path: &Path, len: u64, user: &Path) -> Tail {
    let data = tail(path, len, TRANSCRIPT_TAIL);
    let mut out = Tail {
        touched: touched(&data, user),
        ..Default::default()
    };
    if let Some(head) = rows(&slice(path, 0, HEAD)).next() {
        let p = &head["payload"];
        out.subagent = p["source"].is_object() || p["parent_thread_id"].is_string();
        out.cwd = p["cwd"].as_str().map(Into::into);
    }
    for v in relevant(
        &data,
        &[
            "\"turn_context\"",
            "\"task_started\"",
            "\"UserMessage\"",
            "\"AgentMessage\"",
            "\"task_complete\"",
        ],
    ) {
        let p = &v["payload"];
        match (v["type"].as_str(), p["type"].as_str()) {
            (Some("turn_context"), _) => {
                if let Some(dir) = p["cwd"].as_str() {
                    out.cwd = Some(dir.into())
                }
            }
            (_, Some("task_started")) => out.answered = false,
            (_, Some("item_completed")) => {
                let body = text(&p["item"]["content"]);
                match p["item"]["type"].as_str() {
                    Some("UserMessage") if is_prompt(&body) => {
                        out.prompt = Some(clip(&body, 4000));
                        out.answered = false;
                    }
                    Some("AgentMessage") if !body.is_empty() => out.answer = answer_text(&body),
                    _ => (),
                }
            }
            (_, Some("task_complete")) => {
                if let Some(s) = p["last_agent_message"].as_str().filter(|s| !s.is_empty()) {
                    out.answer = answer_text(s)
                }
                out.answered = true;
            }
            _ => (),
        }
    }
    out
}
fn claude_tail(path: &Path, len: u64, user: &Path) -> Tail {
    let data = tail(path, len, TRANSCRIPT_TAIL);
    let mut out = Tail {
        touched: touched(&data, user),
        ..Default::default()
    };
    for v in relevant(
        &data,
        &[
            "\"type\":\"user\"",
            "\"type\":\"assistant\"",
            "\"away_summary\"",
        ],
    ) {
        if v["isSidechain"] == true {
            continue;
        }
        if let Some(dir) = v["cwd"].as_str() {
            out.cwd = Some(dir.into())
        }
        let body = text(&v["message"]["content"]);
        match v["type"].as_str() {
            Some("system") if v["subtype"] == "away_summary" => {
                let text = v["content"].as_str().unwrap_or_default();
                let text = text.split("(disable recaps").next().unwrap_or_default();
                let text = text.split("(turn off recaps").next().unwrap_or_default();
                out.recap = clip(text.trim().trim_start_matches("recap:"), 1200);
            }
            Some("user") if v["isMeta"] != true && is_prompt(&body) => {
                out.recap.clear();
                out.prompt = Some(clip(&body, 4000));
                out.answered = false;
            }
            Some("assistant") => {
                if !body.is_empty() {
                    out.answer = answer_text(&body)
                }
                out.answered = v["message"]["stop_reason"] == "end_turn";
            }
            _ => (),
        }
    }
    out
}
fn agy_tail(path: &Path, len: u64, user: &Path) -> Tail {
    let data = tail(path, len, TRANSCRIPT_TAIL);
    let mut out = Tail {
        touched: touched(&data, user),
        ..Default::default()
    };
    for v in relevant(&data, &["\"USER_INPUT\"", "\"PLANNER_RESPONSE\""]) {
        let body = text(&v["content"]);
        match v["type"].as_str() {
            Some("USER_INPUT") if v["source"] == "USER_EXPLICIT" => {
                if is_prompt(&body) {
                    out.prompt = Some(clip(&body, 4000));
                }
                out.answered = false;
            }
            Some("PLANNER_RESPONSE") => {
                let idle = v["tool_calls"].as_array().is_none_or(Vec::is_empty);
                out.answered = idle && v["status"] == "DONE" && !body.is_empty();
                if !body.is_empty() {
                    out.answer = answer_text(&body)
                }
            }
            _ => (),
        }
    }
    out
}

/// Claude names the transcript folder after the starting folder, with symbols as dashes.
fn starting(file: &Path, first: Option<&Path>, cwd: &Path) -> PathBuf {
    let name = file.parent().and_then(Path::file_name).unwrap_or_default();
    let name = name.to_string_lossy().to_lowercase();
    let same = |p: &&Path| {
        let dashed = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let path = p.to_string_lossy().to_lowercase();
        path.chars().map(dashed).collect::<String>() == name
    };
    first
        .into_iter()
        .chain(cwd.ancestors())
        .find(same)
        .or(first)
        .unwrap_or(cwd)
        .into()
}
#[allow(clippy::too_many_arguments)]
fn collect(
    provider: Provider,
    account: &str,
    home: &Path,
    user: &Path,
    now: u64,
    cache: &mut Cache,
    used: &mut HashSet<PathBuf>,
    out: &mut Vec<Session>,
) {
    let since = now.saturating_sub(WINDOW);
    let mut known = history(provider, home);
    let files = match provider {
        Provider::Codex => codex_files(home, since),
        Provider::Claude => claude_files(home),
        // Antigravity can hold thousands of conversations. Its history names the useful ones.
        Provider::Antigravity => known
            .keys()
            .map(|id| {
                let path = home
                    .join(r"antigravity-cli\brain")
                    .join(id)
                    .join(r".system_generated\logs\transcript.jsonl");
                (id.clone(), path)
            })
            .collect(),
    };
    let mut recent: Vec<_> = files
        .into_iter()
        .filter_map(|(id, path)| {
            let (len, at) = meta(&path)?;
            (at >= since).then_some((at, len, id, path))
        })
        .collect();
    recent.sort_by(|a, b| b.0.cmp(&a.0));
    recent.truncate(PER_HOME * 2);
    let stale: Vec<_> = recent
        .iter()
        .filter(|(at, len, _, path)| {
            cache
                .0
                .get(path)
                .is_none_or(|(l, t, _)| l != len || t != at)
        })
        .collect();
    let next = AtomicUsize::new(0);
    let parsed: Vec<_> = thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            while let Some((at, len, _, path)) = stale.get(next.fetch_add(1, Ordering::Relaxed)) {
                let info = match provider {
                    Provider::Codex => codex_tail(path, *len, user),
                    Provider::Claude => claude_tail(path, *len, user),
                    Provider::Antigravity => agy_tail(path, *len, user),
                };
                done.push((path.clone(), (*len, *at, info)));
            }
            done
        };
        let jobs: Vec<_> = (0..WORKERS).map(|_| scope.spawn(work)).collect();
        jobs.into_iter()
            .flat_map(|j| j.join().unwrap_or_default())
            .collect()
    });
    cache.0.extend(parsed);
    let mut kept = 0;
    for (at, _, id, path) in recent {
        if kept == PER_HOME {
            break;
        }
        used.insert(path.clone());
        let Some((_, _, info)) = cache.0.get(&path).cloned() else {
            continue;
        };
        if info.subagent {
            continue;
        }
        let row = known.remove(&id).unwrap_or_default();
        let mut prompts = row.prompts;
        // IDE sessions are absent from history.jsonl. The transcript still has the turn.
        if let Some(last) = info.prompt
            && prompts
                .last()
                .is_none_or(|p| p.split_whitespace().ne(last.split_whitespace()))
            && (prompts.is_empty() || at > row.at + 5000 && provider != Provider::Antigravity)
        {
            prompts.push(last);
        }
        // The latest directory follows an agent that starts in a parent folder.
        let first = row.cwd.clone();
        let Some(cwd) = info.cwd.or(row.cwd).filter(|p| p.is_absolute()) else {
            continue;
        };
        let start = if provider == Provider::Claude {
            starting(&path, first.as_deref(), &cwd)
        } else {
            cwd.clone()
        };
        if prompts.is_empty() {
            continue;
        }
        kept += 1;
        out.push(Session {
            provider,
            account: account.into(),
            id,
            cwd,
            start,
            goal: if row.goal.is_empty() {
                prompts[0].clone()
            } else {
                row.goal
            },
            prompts,
            touched: info.touched,
            answer: info.answer,
            recap: info.recap,
            answered: info.answered,
            at,
            file: path,
        });
    }
}

/// Newest first. Accounts are scanned separately because a session only resumes in its home.
pub fn scan(
    homes: &[(Provider, String, PathBuf)],
    user: &Path,
    cache: &mut Cache,
    now: u64,
) -> Vec<Session> {
    let mut out = Vec::new();
    let mut used = HashSet::new();
    for (provider, account, home) in homes {
        collect(
            *provider, account, home, user, now, cache, &mut used, &mut out,
        );
    }
    cache.0.retain(|path, _| used.contains(path));
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

pub fn iso(ms: u64) -> String {
    let Ok(d) = OffsetDateTime::from_unix_timestamp((ms / 1000) as i64) else {
        return String::new();
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        d.year(),
        d.month() as u8,
        d.day(),
        d.hour(),
        d.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{codex::now, store::tests::Scratch};
    use serde_json::json;

    const ID: &str = "0198c0de-1111-7222-8333-444455556666";
    fn lines(path: &Path, rows: &[Value]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            rows.iter().map(|r| format!("{r}\n")).collect::<String>(),
        )
        .unwrap();
    }
    fn today() -> String {
        let d = OffsetDateTime::now_utc();
        format!(
            r"sessions\{:04}\{:02}\{:02}",
            d.year(),
            d.month() as u8,
            d.day()
        )
    }

    #[test]
    fn claude_uses_the_last_real_prompt_and_latest_directory() {
        let d = Scratch::new();
        lines(
            &d.0.join("history.jsonl"),
            &[
                json!({"display":"Bangun laporan","timestamp":1000,"project":"C:\\a","sessionId":ID}),
                json!({"display":"/usage","timestamp":2000,"project":"C:\\a","sessionId":ID}),
            ],
        );
        lines(
            &d.0.join("projects")
                .join("C--a")
                .join(format!("{ID}.jsonl")),
            &[
                json!({"type":"user","cwd":"C:\\a","message":{"content":"Bangun laporan"}}),
                json!({"type":"user","cwd":"C:\\a","message":{"content":[{"type":"tool_result","content":"rahasia"}]}}),
                json!({"type":"assistant","cwd":"C:\\a\\b","message":{"stop_reason":"end_turn","content":[{"type":"thinking","text":"x"},{"type":"text","text":"Selesai."}]}}),
                json!({"type":"system","subtype":"away_summary","content":"Laporan siap. Next: uji. (turn off recaps in /config)"}),
                json!({"type":"assistant","isSidechain":true,"cwd":"C:\\z","message":{"stop_reason":"tool_use","content":[{"type":"text","text":"sub"}]}}),
            ],
        );
        let mut cache = Cache::default();
        let homes = [(Provider::Claude, "claude".to_owned(), d.0.clone())];
        let found = scan(&homes, &d.0, &mut cache, now());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].prompt(), "Bangun laporan");
        assert_eq!(found[0].prompts.len(), 1);
        assert_eq!(found[0].cwd, PathBuf::from("C:\\a\\b"));
        assert_eq!(found[0].answer, "Selesai.");
        assert_eq!(found[0].recap, "Laporan siap. Next: uji.");
        assert!(found[0].answered);
        assert_eq!(scan(&homes, &d.0, &mut cache, now()), found);
    }

    #[test]
    fn codex_skips_subagents_and_marks_unfinished_turns() {
        let d = Scratch::new();
        let dir = d.0.join(today());
        let other = "0198c0de-1111-7222-8333-444455557777";
        lines(
            &dir.join(format!("rollout-2026-01-01T00-00-00-{ID}.jsonl")),
            &[
                json!({"type":"session_meta","payload":{"id":ID,"cwd":"C:\\a","source":"cli"}}),
                json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"Perbaiki tes"}]}}}),
                json!({"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"Beres"}}),
                json!({"type":"event_msg","payload":{"type":"task_started"}}),
            ],
        );
        lines(
            &dir.join(format!("rollout-2026-01-01T00-00-00-{other}.jsonl")),
            &[
                json!({"type":"session_meta","payload":{"id":other,"cwd":"C:\\a","source":{"subagent":{}}}}),
            ],
        );
        let found = scan(
            &[(Provider::Codex, "default".into(), d.0.clone())],
            &d.0,
            &mut Cache::default(),
            now(),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].prompt(), "Perbaiki tes");
        assert_eq!(found[0].answer, "Beres");
        assert!(!found[0].answered);
    }

    #[test]
    fn antigravity_gets_its_folder_from_history() {
        let d = Scratch::new();
        lines(
            &d.0.join(r"antigravity-cli\history.jsonl"),
            &[
                json!({"display":"Desain halaman","timestamp":now(),"workspace":"C:\\web","conversationId":ID}),
                json!({"display":"abaikan","timestamp":now(),"workspace":"C:\\web","conversationId":"../../escape"}),
            ],
        );
        lines(
            &d.0.join(r"antigravity-cli\brain")
                .join(ID)
                .join(r".system_generated\logs\transcript.jsonl"),
            &[
                json!({"type":"USER_INPUT","source":"USER_EXPLICIT","content":"<USER_REQUEST>Desain</USER_REQUEST>"}),
                json!({"type":"PLANNER_RESPONSE","status":"DONE","content":"Siap"}),
            ],
        );
        let found = scan(
            &[(Provider::Antigravity, "antigravity".into(), d.0.clone())],
            &d.0,
            &mut Cache::default(),
            now(),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].cwd, PathBuf::from("C:\\web"));
        assert_eq!(found[0].prompt(), "Desain halaman");
        assert!(found[0].answered);
    }

    #[test]
    fn touched_folders_come_from_paths_below_the_user_folder() {
        let raw = r#"{"a":"C:\\Users\\u\\app\\src\\main.rs","b":"c:/Users/u/app/src/lib.rs lalu","c":"C:\\Users\\u\\AppData\\Local\\x\\y","d":"C:\\Windows\\x\\y","e":"C:\\Users\\u\\catatan.txt","f":"é:"}"#;
        let list = touched(raw.as_bytes(), Path::new(r"C:\Users\u"));
        let total: u32 = list.iter().map(|r| r.1).sum();
        // Files are kept here. The project lookup walks up to an existing folder.
        assert_eq!(total, 3);
        assert_eq!(
            list.iter()
                .filter(|r| r.0.starts_with(r"C:\Users\u\app"))
                .count(),
            2
        );
    }

    #[test]
    fn long_transcripts_start_at_a_complete_line() {
        let d = Scratch::new();
        let file = d.0.join("x.jsonl");
        fs::write(&file, "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n").unwrap();
        let data = tail(&file, 24, 12);
        assert_eq!(rows(&data).collect::<Vec<_>>(), [json!({"c":3})]);
        assert!(is_prompt("/home/x rusak") && !is_prompt("/clear") && !is_prompt("  "));
    }

    #[test]
    #[ignore = "Reads this computer's own CLI history and prints counts only"]
    fn measure_local_history() {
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
        let mut cache = Cache::default();
        for _ in 0..2 {
            let start = std::time::Instant::now();
            let list = scan(&homes, &user, &mut cache, now());
            for p in Provider::ALL {
                let count = list.iter().filter(|s| s.provider == p).count();
                println!("{} {count} percakapan", p.name());
            }
            println!("{} ms", start.elapsed().as_millis());
        }
    }
}
