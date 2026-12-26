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
    let mut pairs = launcher::environment(req.kind, req.bin, req.home);
    if let Some(token) = req.token
        && matches!(req.kind, Kind::Agent(launcher::Agent::Antigravity, _))
    {
        pairs.push(("ST_NOTULIS_TAB".into(), token.into()));
        pairs.sort_by_cached_key(|(k, _)| k.to_ascii_uppercase());
    }
    for (k, v) in pairs {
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
fn codex_args(kind: &str, skip: &[codex::LocalTool]) -> Result<String> {
    ensure!(
        matches!(kind, "codex" | "resume"),
        "Jenis terminal tidak dikenal."
    );
    let mut args = ACCESS.to_owned();
    for codex::LocalTool { name, command } in skip {
        ensure!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "Nama alat MCP tidak didukung. Gunakan Codex lengkap."
        );
        ensure!(
            !command.is_empty()
                && !command.ends_with('\\')
                && !command.contains('"')
                && !command.chars().any(char::is_control),
            "Lokasi alat MCP tidak didukung. Gunakan Codex lengkap."
        );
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
fn command(req: &Request<'_>) -> Result<(PathBuf, String)> {
    match req.kind {
        Kind::Shell => Ok((
            PathBuf::from(env::var_os("SystemRoot").context("SystemRoot tidak tersedia.")?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            "-NoLogo -NoProfile".into(),
        )),
        Kind::Agent(agent, action) => Ok((agent.find()?, agent.args(action).into())),
        Kind::Codex | Kind::Resume => Ok((
            req.bin.context("Codex CLI tidak ditemukan.")?.to_path_buf(),
            codex_args(
                if req.kind == Kind::Resume {
                    "resume"
                } else {
                    "codex"
                },
                req.skip,
            )?,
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
    pub skip: &'a [codex::LocalTool],
    pub cols: u64,
    pub rows: u64,
}
pub fn open(req: Request, events: Sender<Event>, sink: Sink) -> Result<Tab> {
    let (exe, mut args) = command(&req)?;
    if let Some(token) = req.token {
        // Codex flags belong before the optional resume subcommand.
        let extra = crate::notulis::hooks::args(req.kind, token)?;
        args = format!("{extra} {args}");
    }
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
                skip: &skip,
                cols: 110,
                rows: 32,
            },
            tx,
            sink,
        )
        .unwrap();
        println!("Harness PID {}, skipped {}", std::process::id(), skip.len());
        let mut received = 0;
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
                tab.ack.try_send(()).unwrap();
            }
            if let Ok(Event::Exited(_, code)) = events.try_recv() {
                panic!("Codex exited early with code {code} after {received} bytes");
            }
        }
        drop(tab);
        assert!(events.recv_timeout(Duration::from_secs(5)).is_ok());
        assert!(received > 0);
        println!("Received {received} bytes");
    }
    #[test]
    fn only_explicit_qualified_server_ids_can_be_overridden() {
        assert_eq!(codex_args("codex", &[]).unwrap(), ACCESS);
        assert_eq!(
            codex_args("resume", &[]).unwrap(),
            format!("{ACCESS} resume")
        );
        let tool = |name: &str, command: &str| codex::LocalTool {
            name: name.into(),
            command: command.into(),
        };
        assert_eq!(
            codex_args(
                "resume",
                &[tool("chrome-devtools", r"C:\Program Files\node.exe")]
            )
            .unwrap(),
            format!(
                r#"{ACCESS} -c "mcp_servers.chrome-devtools.command=\"C:\\Program Files\\node.exe\"" -c mcp_servers.chrome-devtools.enabled=false resume"#
            )
        );
        for invalid in ["", "x.y", "a --other", "foo=bar", "x\"y"] {
            assert!(codex_args("codex", &[tool(invalid, "cmd")]).is_err());
        }
        for invalid in ["", "node\nnext", "node\" --flag", "folder\\"] {
            assert!(codex_args("codex", &[tool("rea", invalid)]).is_err());
        }
    }
}
