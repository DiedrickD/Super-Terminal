use crate::{
    codex,
    core::Event,
    desktop::Sink,
    launcher::{self, Kind},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender, SyncSender},
    thread,
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::{Console::*, JobObjects::*, Pipes::CreatePipe, Threading::*},
    },
    core::{HSTRING, PWSTR},
};

/// Every agent opened here works without permission prompts, as the user asked.
pub const SKIP: &str = "--dangerously-skip-permissions";
pub const ACCESS: &str = r#"--no-daemon --sandbox danger-full-access --ask-for-approval never -c model_provider=\"openai\" -c forced_login_method=\"chatgpt\""#;

fn pipe() -> Result<(File, File)> {
    let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
    unsafe {
        CreatePipe(&mut read, &mut write, None, 65536)?;
        Ok((
            File::from_raw_handle(read.0),
            File::from_raw_handle(write.0),
        ))
    }
}
fn raw(file: &impl AsRawHandle) -> HANDLE {
    HANDLE(file.as_raw_handle())
}
fn job() -> Result<OwnedHandle> {
    unsafe {
        let job = OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            raw(&job),
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )?;
        Ok(job)
    }
}
pub fn track_process(process: &impl AsRawHandle) -> Result<OwnedHandle> {
    let handle = job()?;
    unsafe {
        AssignProcessToJobObject(raw(&handle), raw(process))?;
    }
    Ok(handle)
}
fn env_block(req: &Request<'_>) -> Vec<u16> {
    let mut block = Vec::new();
    for (k, v) in launcher::environment(req.kind, req.bin, req.home, req.own_login) {
        block.extend(k.encode_wide());
        block.push(b'=' as u16);
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}
fn size(cols: u64, rows: u64) -> COORD {
    COORD {
        X: cols.clamp(10, 600) as i16,
        Y: rows.clamp(3, 300) as i16,
    }
}

struct Console(HPCON);
impl Drop for Console {
    fn drop(&mut self) {
        unsafe { ClosePseudoConsole(self.0) }
    }
}

struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.0) }
    }
}
const CHATGPT: &str = r#" -c forced_login_method=\"chatgpt\""#;
fn codex_args(kind: &str, skip: &[codex::LocalTool], model: &str) -> Result<String> {
    ensure!(
        matches!(kind, "codex" | "resume"),
        "Jenis terminal tidak dikenal."
    );
    let mut args = ACCESS.to_owned() + model;
    for codex::LocalTool { name, command } in skip {
        let named = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
        let safe = !command.is_empty()
            && !command.ends_with('\\')
            && !command.contains('"')
            && !command.chars().any(char::is_control);
        // Codex still starts a tool that cannot be named safely on a command line.
        if !named || !safe {
            continue;
        }
        // Codex validates the transport before it merges project-only servers.
        // Supply the configured executable without copying its arguments or environment.
        let quoted = serde_json::to_string(command)?.replace('"', r#"\""#);
        args.push_str(&format!(
            r#" -c "mcp_servers.{name}.command={quoted}" -c mcp_servers.{name}.enabled=false"#
        ));
    }
    if kind == "resume" {
        args.push_str(" resume");
    }
    Ok(args)
}
/// Identifiers and paths come from the engine. Prompts are single quoted arguments.
fn target(req: &Request<'_>) -> String {
    let mut args = String::new();
    let agent = match req.kind {
        Kind::Agent(agent, launcher::Action::Start) => Some(agent),
        Kind::Codex => None,
        _ => return args,
    };
    if let Some(id) = req.session {
        args += &match agent {
            None => format!(" resume {id}"),
            Some(launcher::Agent::Claude) if req.fresh => format!(" --session-id {id}"),
            Some(launcher::Agent::Claude) => format!(" --resume {id}"),
            Some(launcher::Agent::Antigravity) => format!(" --conversation {id}"),
        };
    }
    if let Some(prompt) = req.prompt {
        let prompt = launcher::quote(prompt);
        // Claude's --add-dir accepts several values, so the prompt must come before it.
        args = match agent {
            Some(launcher::Agent::Antigravity) => format!("{args} -i {prompt}"),
            Some(_) => format!(" {prompt}{args}"),
            None => format!("{args} {prompt}"),
        };
        if let (Some(_), Some(dir)) = (agent, req.packets) {
            args += &format!(" --add-dir {}", launcher::quote(&dir.to_string_lossy()));
        }
    }
    args
}
/// Model names reach a command line, so only plain names are accepted.
pub fn valid_model(name: &str) -> bool {
    name.is_empty()
        || name.len() <= 60
            && name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" ._:/[]()-".contains(&b))
}
fn model(req: &Request<'_>) -> String {
    match req.model {
        "" => String::new(),
        name => format!(" --model {}", launcher::quote(name)),
    }
}
fn command(req: &Request<'_>) -> Result<(PathBuf, String)> {
    match req.kind {
        Kind::CodexLogin => Ok((
            req.bin.context("Codex CLI tidak ditemukan.")?.to_path_buf(),
            "login --device-auth".into(),
        )),
        Kind::Shell => Ok((
            PathBuf::from(env::var_os("SystemRoot").context("SystemRoot tidak tersedia.")?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            "-NoLogo -NoProfile".into(),
        )),
        Kind::Agent(agent, action) => {
            let args = agent.args(action);
            let args = match action {
                launcher::Action::Login(_) => args.into(),
                _ => format!("{SKIP}{} {args}", model(req)).trim_end().to_owned(),
            };
            Ok((agent.find()?, args))
        }
        Kind::Codex | Kind::Resume => Ok((
            req.bin.context("Codex CLI tidak ditemukan.")?.to_path_buf(),
            codex_args(
                if req.kind == Kind::Resume {
                    "resume"
                } else {
                    "codex"
                },
                req.skip,
                &model(req),
            )?
            .replace(if req.api { CHATGPT } else { "\0" }, ""),
        )),
    }
}
fn spawn(
    console: &Console,
    job: &OwnedHandle,
    req: &Request<'_>,
    exe: &Path,
    args: &str,
) -> Result<OwnedHandle> {
    let cmd = format!(r#""{}" {}"#, exe.display(), args);
    let mut line: Vec<u16> = OsStr::new(&cmd).encode_wide().chain([0]).collect();
    let block = env_block(req);
    unsafe {
        let mut bytes = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut bytes);
        let mut backing = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(backing.as_mut_ptr().cast());
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut bytes)?;
        let attr = Attributes(list);
        UpdateProcThreadAttribute(
            attr.0,
            0,
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
            Some(console.0.0 as *const _),
            size_of::<HPCON>(),
            None,
            None,
        )?;
        let mut start = STARTUPINFOEXW::default();
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        start.lpAttributeList = attr.0;
        // When this app was started from a script, its own redirected input would
        // reach the child instead of the pseudoconsole. Empty handles prevent that.
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        let mut info = PROCESS_INFORMATION::default();
        CreateProcessW(
            &HSTRING::from(exe),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            Some(block.as_ptr().cast()),
            &HSTRING::from(req.dir),
            &start.StartupInfo,
            &mut info,
        )?;
        let process = OwnedHandle::from_raw_handle(info.hProcess.0);
        let primary = OwnedHandle::from_raw_handle(info.hThread.0);
        if let Err(e) = AssignProcessToJobObject(raw(job), raw(&process)) {
            let _ = TerminateProcess(raw(&process), 1);
            return Err(e.into());
        }
        ensure!(
            ResumeThread(raw(&primary)) != u32::MAX,
            "Terminal tidak bisa dijalankan."
        );
        Ok(process)
    }
}

enum Action {
    Write(String),
    Size(COORD),
}
pub struct Tab {
    pub profile: String,
    pub kind: Kind,
    pub dir: PathBuf,
    pub project: String,
    /// Known up front for Claude and resumed work, otherwise matched after a scan.
    pub session: Option<String>,
    pub started: u64,
    pub state: String,
    /// What a waiting agent needs from the user.
    pub why: String,
    pub busy_since: u64,
    _job: OwnedHandle,
    actions: Sender<Action>,
    pub ack: SyncSender<()>,
}
impl Tab {
    pub fn input(&self, text: String) {
        let _ = self.actions.send(Action::Write(text));
    }
    pub fn resize(&self, x: u64, y: u64) {
        let _ = self.actions.send(Action::Size(size(x, y)));
    }
}
pub struct Request<'a> {
    pub profile: String,
    pub id: String,
    pub dir: &'a Path,
    pub bin: Option<&'a Path>,
    pub home: &'a Path,
    pub kind: Kind,
    pub token: Option<&'a str>,
    pub project: String,
    pub session: Option<&'a str>,
    /// The session ID is new instead of an existing conversation.
    pub fresh: bool,
    pub prompt: Option<&'a str>,
    pub packets: Option<&'a Path>,
    /// Quoted options of the evidence mode, or empty.
    pub extra: &'a str,
    pub own_login: bool,
    pub api: bool,
    pub skip: &'a [codex::LocalTool],
    pub model: &'a str,
    pub cols: u64,
    pub rows: u64,
}
pub fn open(req: Request, events: Sender<Event>, sink: Sink) -> Result<Tab> {
    let (exe, mut args) = command(&req)?;
    if let Some(token) = req.token {
        // Codex flags belong before the optional resume subcommand.
        let extra = crate::signals::args(token, req.home, req.dir)?;
        args = format!("{extra} {args}");
    }
    if !req.extra.is_empty() {
        args = format!("{} {args}", req.extra);
    }
    let rest = target(&req);
    args = if matches!(req.kind, Kind::Agent(launcher::Agent::Claude, _)) {
        format!("{} {args}", rest.trim_start())
    } else {
        args + &rest
    };
    let (read_in, mut write_in) = pipe()?;
    let (mut read_out, write_out) = pipe()?;
    let console = Console(unsafe {
        CreatePseudoConsole(size(req.cols, req.rows), raw(&read_in), raw(&write_out), 0)?
    });
    drop((read_in, write_out));
    let job = job()?;
    let process = spawn(&console, &job, &req, &exe, &args)
        .context("Terminal tidak bisa dibuka. Periksa izin folder dan instalasi CLI.")?;
    let (actions, rx) = mpsc::channel();
    let (ack, credits) = mpsc::sync_channel(8);
    for _ in 0..8 {
        ack.send(())?;
    }
    let id = req.id.clone();
    // Keep at most eight unread chunks in the renderer, including hidden tabs.
    let output = thread::spawn(move || {
        let mut bytes = [0u8; 32768];
        while let Ok(n) = read_out.read(&mut bytes) {
            if n == 0 || credits.recv().is_err() {
                break;
            }
            if !sink.event(
                "output",
                json!({"id":id,"bytes":STANDARD.encode(&bytes[..n])}),
            ) {
                break;
            }
        }
    });
    let id = req.id;
    let console = std::sync::Arc::new(console);
    let weak = std::sync::Arc::downgrade(&console);
    thread::spawn(move || {
        while let Ok(action) = rx.recv() {
            match action {
                Action::Write(s) => {
                    if write_in.write_all(s.as_bytes()).is_err() {
                        break;
                    }
                }
                Action::Size(dim) => {
                    if let Some(console) = weak.upgrade() {
                        let _ = unsafe { ResizePseudoConsole(console.0, dim) };
                    }
                }
            }
        }
    });
    thread::spawn(move || {
        let mut code = 0;
        unsafe {
            WaitForSingleObject(raw(&process), INFINITE);
            let _ = GetExitCodeProcess(raw(&process), &mut code);
        }
        drop(console);
        let _ = output.join();
        let _ = events.send(Event::Exited(id, code));
    });
    Ok(Tab {
        profile: req.profile,
        kind: req.kind,
        dir: req.dir.into(),
        project: req.project,
        session: req
            .session
            .map(|id| format!("{}:{id}", req.kind.provider().name())),
        started: codex::now(),
        state: "open".into(),
        why: String::new(),
        busy_since: 0,
        _job: job,
        actions,
        ack,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // Explicit opt-in for measuring a live CLI without sending a prompt or logging terminal content.
    #[test]
    #[ignore = "Starts Codex for 25 seconds with the selected CODEX_HOME"]
    fn measure_live_terminal() {
        use std::time::{Duration, Instant};
        let bin = codex::find().unwrap();
        let home =
            PathBuf::from(env::var_os("CODEX_HOME").expect("Set CODEX_HOME before measuring"));
        let dir = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        let light = env::var("ST_BENCH_MODE").as_deref() == Ok("light");
        let skip = if light {
            codex::local_tools(&bin, &home, &dir, codex::Cancel::default()).unwrap()
        } else {
            vec![]
        };
        let (sink, rx) = Sink::capture();
        let (tx, events) = mpsc::channel();
        let tab = open(
            Request {
                profile: "test".into(),
                id: "test-tab".into(),
                dir: &dir,
                bin: Some(&bin),
                home: &home,
                kind: Kind::Codex,
                token: None,
                project: String::new(),
                session: None,
                fresh: false,
                prompt: None,
                packets: None,
                extra: "",
                own_login: false,
                api: false,
                skip: &skip,
                model: &env::var("ST_BENCH_MODEL").unwrap_or_default(),
                cols: 110,
                rows: 32,
            },
            tx,
            sink,
        )
        .unwrap();
        println!("Harness PID {}, skipped {}", std::process::id(), skip.len());
        let mut received = 0;
        let mut seen = Vec::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(25) {
            if let Ok(frame) = rx.recv_timeout(Duration::from_millis(100)) {
                let bytes = STANDARD
                    .decode(frame["value"]["bytes"].as_str().unwrap())
                    .unwrap();
                if bytes.windows(4).any(|w| w == b"\x1b[6n") {
                    tab.input("\x1b[1;1R".into());
                }
                received += bytes.len();
                seen.extend_from_slice(&bytes);
                tab.ack.try_send(()).unwrap();
            }
            if let Ok(Event::Exited(_, code)) = events.try_recv() {
                let seen = String::from_utf8_lossy(&seen).replace('\x1b', "~");
                panic!("Codex exited early with code {code}: {seen}");
            }
        }
        drop(tab);
        assert!(events.recv_timeout(Duration::from_secs(5)).is_ok());
        assert!(received > 0);
        println!("Received {received} bytes");
    }
    #[test]
    fn conversations_and_prompts_use_each_cli_syntax() {
        let path = Path::new(r"C:\Data App");
        let line = |kind: &str, session, fresh, prompt| {
            target(&Request {
                profile: String::new(),
                id: String::new(),
                dir: path,
                bin: None,
                home: path,
                kind: Kind::parse(kind).unwrap(),
                token: None,
                project: String::new(),
                session,
                fresh,
                prompt,
                packets: Some(path),
                extra: "",
                own_login: false,
                api: false,
                skip: &[],
                model: "",
                cols: 80,
                rows: 24,
            })
        };
        assert_eq!(line("codex", Some("id"), false, None), " resume id");
        assert_eq!(line("codex", None, false, Some("a \"b\"")), r#" "a \"b\"""#);
        assert_eq!(line("claude", Some("id"), false, None), " --resume id");
        assert_eq!(
            line("claude", Some("id"), true, Some("baca")),
            r#" "baca" --session-id id --add-dir "C:\Data App""#
        );
        assert_eq!(
            line("antigravity", None, false, Some("baca")),
            r#" -i "baca" --add-dir "C:\Data App""#
        );
        assert_eq!(
            line("antigravity", Some("id"), false, None),
            " --conversation id"
        );
        for kind in ["shell", "claude-login", "resume", "claude-continue"] {
            assert_eq!(line(kind, Some("id"), false, Some("x")), "");
        }
        assert!(ACCESS.contains(CHATGPT));
        assert_eq!(
            codex_args("codex", &[], " --model \"x\"").unwrap(),
            format!("{ACCESS} --model \"x\"")
        );
        for name in ["", "opus", "claude-opus-5-6[1m]", "Gemini 3 Pro (High)"] {
            assert!(valid_model(name));
        }
        for name in ["-x", "a\"b", "a&b", " a", "a\n"] {
            assert!(!valid_model(name));
        }
    }
    #[test]
    fn only_explicit_qualified_server_ids_can_be_overridden() {
        assert_eq!(codex_args("codex", &[], "").unwrap(), ACCESS);
        assert_eq!(
            codex_args("resume", &[], "").unwrap(),
            format!("{ACCESS} resume")
        );
        let tool = |name: &str, command: &str| codex::LocalTool {
            name: name.into(),
            command: command.into(),
        };
        assert_eq!(
            codex_args(
                "resume",
                &[tool("chrome-devtools", r"C:\Program Files\node.exe")],
                ""
            )
            .unwrap(),
            format!(
                r#"{ACCESS} -c "mcp_servers.chrome-devtools.command=\"C:\\Program Files\\node.exe\"" -c mcp_servers.chrome-devtools.enabled=false resume"#
            )
        );
        for invalid in ["", "x.y", "a --other", "foo=bar", "x\"y"] {
            assert_eq!(
                codex_args("codex", &[tool(invalid, "cmd")], "").unwrap(),
                ACCESS
            );
        }
        for invalid in ["", "node\nnext", "node\" --flag", "folder\\"] {
            assert_eq!(
                codex_args("codex", &[tool("rea", invalid)], "").unwrap(),
                ACCESS
            );
        }
    }
}
