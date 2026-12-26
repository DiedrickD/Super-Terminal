use crate::{
    core::{Call, Engine, Event},
    store::Store,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::Win32::{
    Foundation::HGLOBAL,
    System::{DataExchange::*, Memory::*},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Interface, PWSTR, w},
};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));
const NOTES: u32 = WM_APP + 8;
const WAKE: u32 = WM_APP + 2;
const CLASS: windows::core::PCWSTR = w!("Local.SuperTerminal.Rust.2");
const TITLE: windows::core::PCWSTR = w!("Super Terminal Rust");
static BUSY: AtomicBool = AtomicBool::new(false);
thread_local! {
    static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MINIMIZED: Cell<bool> = const { Cell::new(false) };
    static RING: RefCell<Option<Ring>> = const { RefCell::new(None) };
    static VIEW:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};
    static EVENTS:RefCell<Option<mpsc::Sender<Event>>>=const{RefCell::new(None)};
}

enum Message {
    Json(Value),
    Output(String, Vec<u8>),
}
#[derive(Clone)]
pub struct Sink {
    window: isize,
    output: mpsc::Sender<Message>,
}
impl Sink {
    #[cfg(test)]
    pub fn disconnected() -> Self {
        Self {
            window: 0,
            output: mpsc::channel().0,
        }
    }

    #[cfg(test)]
    pub fn capture() -> (Self, mpsc::Receiver<Value>) {
        let (output, rx) = mpsc::channel();
        let (tx, values) = mpsc::channel();
        thread::spawn(move || {
            for m in rx {
                let value = match m {
                    Message::Json(v) => v,
                    Message::Output(id, bytes) => encoded(&id, &bytes),
                };
                if tx.send(value).is_err() {
                    break;
                }
            }
        });
        (Self { window: 0, output }, values)
    }

    /// `blocked` shows the Windows warning icon, so blockers stand out from results.
    pub fn notify(&self, title: &str, prompt: &str, summary: &str, blocked: bool) -> bool {
        let hwnd = HWND(self.window as _);
        let mut data = tray(hwnd);
        let prompt = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
        let summary = summary
            .lines()
            .find(|s| !s.trim().is_empty())
            .unwrap_or_default();
        let body = format!("{}\n{}", short(&prompt, 86), short(summary, 165));
        unsafe {
            data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
            data.hIcon = icon();
            data.uCallbackMessage = NOTES;
            data.szTip = wide("Super Terminal");
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.uFlags = NIF_INFO;
            data.szInfoTitle = wide(title);
            data.szInfo = wide(&body);
            data.dwInfoFlags = if blocked { NIIF_WARNING } else { NIIF_INFO };
            Shell_NotifyIconW(NIM_MODIFY, &data).as_bool()
        }
    }
    /// The user is already looking at this window.
    pub fn focused(&self) -> bool {
        unsafe { GetForegroundWindow() == HWND(self.window as _) && self.window != 0 }
    }
    pub fn busy(&self, v: bool) {
        BUSY.store(v, Ordering::Release);
    }
    pub fn send(&self, v: Value) -> bool {
        self.post(Message::Json(v))
    }
    pub fn output(&self, id: &str, bytes: &[u8]) -> bool {
        self.post(Message::Output(id.into(), bytes.into()))
    }
    fn post(&self, m: Message) -> bool {
        if self.output.send(m).is_err() {
            return false;
        }
        #[cfg(test)]
        if self.window == 0 {
            return true;
        }
        unsafe { PostMessageW(Some(HWND(self.window as _)), WAKE, WPARAM(0), LPARAM(0)).is_ok() }
    }
    pub fn event(&self, name: &str, value: Value) -> bool {
        self.send(json!({"event":name,"value":value}))
    }
}
fn encoded(id: &str, bytes: &[u8]) -> Value {
    json!({"event":"output","value":{"id":id,"text":STANDARD.encode(bytes)}})
}
const SLOTS: usize = 64;
const SLOT: usize = 32768;
/// Memory shared with the page. JSON messages cost milliseconds for a full chunk of output,
/// so the bytes go here and only their position is sent. One flag per slot comes first:
/// the app sets it and the page clears it after copying the bytes.
struct Ring {
    buffer: ICoreWebView2SharedBuffer,
    start: *mut u8,
    next: usize,
    ready: bool,
}
impl Ring {
    fn new(env: &ICoreWebView2Environment, web: &ICoreWebView2) -> windows::core::Result<Self> {
        unsafe {
            let env: ICoreWebView2Environment12 = env.cast()?;
            let buffer = env.CreateSharedBuffer((SLOTS + SLOTS * SLOT) as u64)?;
            let mut start = std::ptr::null_mut();
            buffer.Buffer(&mut start)?;
            web.cast::<ICoreWebView2_17>()?.PostSharedBufferToScript(
                &buffer,
                COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_WRITE,
                w!("{}"),
            )?;
            Ok(Self {
                buffer,
                start,
                next: 0,
                ready: false,
            })
        }
    }
    /// Nothing when the page has not caught up. The caller then sends the bytes as text.
    fn put(&mut self, id: &str, bytes: &[u8]) -> Option<Value> {
        let slot = self.next;
        // The flags stay valid as long as `buffer` is open.
        let flag = unsafe { AtomicU8::from_ptr(self.start.add(slot)) };
        if !self.ready || bytes.len() > SLOT || flag.load(Ordering::Acquire) != 0 {
            return None;
        }
        let at = SLOTS + slot * SLOT;
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.start.add(at), bytes.len()) };
        flag.store(1, Ordering::Release);
        self.next = (slot + 1) % SLOTS;
        Some(json!({"event":"output","value":{"id":id,"slot":slot,"at":at,"size":bytes.len()}}))
    }
}
impl Drop for Ring {
    fn drop(&mut self) {
        let _ = unsafe { self.buffer.Close() };
    }
}
/// Answers the page's own files from memory. Every other address does not exist.
fn serve(
    env: &ICoreWebView2Environment,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        let mut uri = PWSTR::null();
        args.Request()?.Uri(&mut uri)?;
        let uri = CoTaskMemPWSTR::from(uri).to_string();
        let file = ASSETS
            .iter()
            .find(|(name, _)| uri.strip_prefix(ORIGIN) == Some(*name));
        let (body, status, reason, headers) = match file {
            Some(("", page)) => (
                *page,
                200,
                w!("OK"),
                w!("Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store"),
            ),
            Some((_, script)) => (
                *script,
                200,
                w!("OK"),
                w!(
                    "Content-Type: text/javascript; charset=utf-8\r\nCache-Control: max-age=31536000, immutable\r\nX-Content-Type-Options: nosniff"
                ),
            ),
            None => (&[][..], 404, w!("Not Found"), w!("")),
        };
        let body = SHCreateMemStream(Some(body));
        let reply = env.CreateWebResourceResponse(body.as_ref(), status, reason, headers)?;
        args.SetResponse(&reply)
    }
}
fn tray(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}
fn short(text: &str, limit: usize) -> String {
    let mut result = String::new();
    let mut size = 0;
    for c in text.chars().filter(|c| *c != '\0') {
        size += c.len_utf16();
        if size >= limit {
            result.push('…');
            break;
        }
        result.push(c);
    }
    result
}
fn wide<const N: usize>(s: &str) -> [u16; N] {
    let mut buf = [0; N];
    for (i, c) in short(s, N - 1).encode_utf16().enumerate() {
        buf[i] = c
    }
    buf
}
pub fn browse(url: &str) -> Result<()> {
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    ensure!(result.0 as isize > 32, "Browser gagal dibuka.");
    Ok(())
}

pub fn clipboard_text() -> Result<String> {
    unsafe {
        const UNICODE_TEXT: u32 = 13;
        OpenClipboard(None).context("Clipboard sedang digunakan. Coba lagi.")?;
        let text = (|| -> Result<String> {
            let h = HGLOBAL(
                GetClipboardData(UNICODE_TEXT)
                    .context("Clipboard tidak memuat teks.")?
                    .0,
            );
            let words = GlobalSize(h) / 2;
            ensure!(
                words > 0 && words <= 1048577,
                "Teks terlalu panjang untuk ditempel."
            );
            let ptr = GlobalLock(h).cast::<u16>();
            ensure!(!ptr.is_null(), "Clipboard tidak bisa dibaca.");
            let data = std::slice::from_raw_parts(ptr, words);
            let end = data.iter().position(|&v| v == 0).unwrap_or(words);
            let text = String::from_utf16_lossy(&data[..end]);
            let _ = GlobalUnlock(h);
            ensure!(
                text.len() <= 1048576,
                "Teks terlalu panjang untuk ditempel."
            );
            Ok(text)
        })();
        let _ = CloseClipboard();
        text
    }
}

fn folder(hwnd: HWND) -> Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT,
        )?;
        dialog.SetTitle(w!("Pilih folder untuk terminal baru"))?;
        if dialog.Show(Some(hwnd)).is_err() {
            return Ok(None);
        }
        let value = CoTaskMemPWSTR::from(dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?);
        Ok(Some(PathBuf::from(value.to_string())))
    }
}
fn fit(hwnd: HWND, view: &ICoreWebView2Controller) {
    unsafe {
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_ok() && rect.right > 0 && rect.bottom > 0 {
            let _ = view.SetBounds(rect);
        }
    }
}
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SIZE | WM_MOVE | WM_SETFOCUS => {
                VIEW.with_borrow(|view| {
                    if let Some(c) = view {
                        match msg {
                            WM_SIZE => {
                                let minimized = w.0 == SIZE_MINIMIZED as usize;
                                if MINIMIZED.replace(minimized) != minimized {
                                    let _ = c.SetIsVisible(!minimized);
                                    // Keep the PTY output acknowledgements flowing in the background.
                                    if let Ok(web) =
                                        c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>())
                                    {
                                        let _ = web.SetMemoryUsageTargetLevel(if minimized {
                                            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                                        } else {
                                            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                                        });
                                    }
                                }
                                if !minimized {
                                    fit(hwnd, c)
                                }
                            }
                            WM_MOVE => {
                                let _ = c.NotifyParentWindowPositionChanged();
                            }
                            _ => {
                                let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                            }
                        }
                    }
                });
            }
            NOTES if matches!(l.0 as u32, NIN_BALLOONUSERCLICK | WM_LBUTTONUP) => {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                EVENTS.with_borrow(|tx| {
                    if let Some(tx) = tx {
                        let _ = tx.send(Event::Clicked);
                    }
                });
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let min = &mut *(l.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd) as i32;
                min.ptMinTrackSize = POINT {
                    x: 840 * dpi / 96,
                    y: 550 * dpi / 96,
                };
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            WM_POWERBROADCAST if w.0 == 18 || w.0 == 7 => {
                EVENTS.with_borrow(|t| {
                    if let Some(tx) = t {
                        let _ = tx.send(Event::Refresh);
                    }
                });
                return LRESULT(1);
            }
            WM_CLOSE => {
                if BUSY.load(Ordering::Acquire)
                    && MessageBoxW(
                        Some(hwnd),
                        w!(
                            "Tutup Super Terminal Rust?\n\nSemua terminal dan proses login di jendela ini akan berhenti. Riwayat dan akun yang sudah masuk tetap tersimpan."
                        ),
                        TITLE,
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    ) != IDYES
                {
                    return LRESULT(0);
                }
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => (),
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}
/// The installer names the icon itself, so take the first one in the program file.
fn icon() -> HICON {
    let path = std::env::current_exe().unwrap_or_default();
    let mut found = HICON::default();
    unsafe {
        ExtractIconExW(&HSTRING::from(path.as_path()), 0, Some(&mut found), None, 1);
        if found.is_invalid() {
            found = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        }
    }
    found
}
fn window(smoke: bool) -> Result<HWND> {
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let name = if smoke {
            w!("Local.SuperTerminal.Rust.Test")
        } else {
            CLASS
        };
        let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x100f0f));
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: name,
            hIcon: icon(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: brush,
            ..Default::default()
        };
        ensure!(
            RegisterClassW(&class) != 0,
            "Jendela tidak dapat didaftarkan."
        );
        let dpi = GetDpiForSystem() as i32;
        let x = GetSystemMetrics(SM_CXSCREEN);
        let y = GetSystemMetrics(SM_CYSCREEN);
        let width = (1280 * dpi / 96).min(x * 95 / 100);
        let height = (820 * dpi / 96).min(y * 90 / 100);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            if smoke {
                w!("Super Terminal Rust Test")
            } else {
                TITLE
            },
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (x - width) / 2,
            (y - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let dark = 1i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            4,
        );
        // Same tone as the sidebar.
        let tone = 0x000b0a0au32;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&raw const tone).cast(), 4);
        // The window is there at once, and the interface fills it when ready.
        if !smoke {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        Ok(hwnd)
    }
}
fn controller(
    hwnd: HWND,
    dir: &Path,
) -> Result<(ICoreWebView2Environment, ICoreWebView2Controller)> {
    let user = HSTRING::from(dir);
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(None, &user, None, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |error, env| {
            error?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    let env = rx.recv()?.context(
        "WebView2 tidak tersedia. Pasang WebView2 Runtime, lalu buka lagi Super Terminal.",
    )?;
    let maker = env.clone();
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            maker
                .CreateCoreWebView2Controller(hwnd, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |error, controller| {
            error?;
            let _ = tx.send(controller);
            Ok(())
        }),
    )?;
    let c = rx.recv()?.context("WebView2 tidak bisa dibuat.")?;
    fit(hwnd, &c);
    unsafe {
        c.cast::<ICoreWebView2Controller2>()?
            .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: 15,
                G: 15,
                B: 16,
            })?;
        c.SetIsVisible(true)?;
        let web = c.CoreWebView2()?;
        let settings = web.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        let s = settings.cast::<ICoreWebView2Settings4>()?;
        s.SetIsPasswordAutosaveEnabled(false)?;
        s.SetIsGeneralAutofillEnabled(false)?;
        let mut token = 0;
        let mut first = true;
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut uri = PWSTR::null();
                    a.Uri(&mut uri)?;
                    let origin = CoTaskMemPWSTR::from(uri).to_string();
                    if !first || origin != ORIGIN {
                        a.SetCancel(true)?;
                    }
                    first = false;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let host = env.clone();
        web.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| match args {
                Some(args) => serve(&host, &args),
                None => Ok(()),
            })),
            &mut token,
        )?;
        web.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(a) = args {
                    a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
                if let Some(args) = a {
                    args.SetHandled(true)?
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok((env, c))
}

/// A browser that is still closing makes the next start wait about six seconds.
/// The file stays locked until this app has seen its browser exit.
fn lock(dir: &Path) -> Option<fs::File> {
    let _ = fs::create_dir_all(dir);
    let end = Instant::now() + Duration::from_secs(4);
    loop {
        let mut options = fs::OpenOptions::new();
        let options = options.write(true).create(true).truncate(true);
        match options.share_mode(0).open(dir.join("app.lock")) {
            Ok(file) => return Some(file),
            Err(_) if Instant::now() < end => thread::sleep(Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
}
fn close_browser(hwnd: HWND, env: &ICoreWebView2Environment, view: &ICoreWebView2Controller) {
    let exited = Rc::new(Cell::new(false));
    let flag = exited.clone();
    let mut token = 0;
    unsafe {
        let watched = env.cast::<ICoreWebView2Environment5>().and_then(|e| {
            e.add_BrowserProcessExited(
                &BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                    flag.set(true);
                    Ok(())
                })),
                &mut token,
            )
        });
        let _ = view.Close();
        // Gone at once, so a new start does not mistake it for a running app.
        let _ = DestroyWindow(hwnd);
        let end = Instant::now() + Duration::from_secs(3);
        let mut msg = MSG::default();
        while watched.is_ok() && !exited.get() && Instant::now() < end {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

pub fn run(store: Store, bin: Option<PathBuf>, smoke: bool, start: Instant) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if !smoke && let Ok(hwnd) = FindWindowW(CLASS, None) {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            return Ok(());
        }
        let hwnd = window(smoke)?;
        let (out, read) = mpsc::channel();
        let (tx, rx) = mpsc::channel();
        let sink = Sink {
            window: hwnd.0 as isize,
            output: out,
        };
        let events = tx.clone();
        EVENTS.set(Some(tx.clone()));
        let base = store.base.clone();
        let engine = thread::spawn(move || Engine::run(store, bin, sink, smoke, events, rx));
        let data = base.join("webview-rust");
        let _lock = lock(&data);
        let (env, c) = controller(hwnd, &data)?;
        VIEW.set(Some(c.clone()));
        let web = c.CoreWebView2()?;
        let mut token = 0;
        let host = env.clone();
        let mut ready = false;
        let sender = tx.clone();
        let log = base.join("startup-ms.txt");
        let diag = base.join("diagnostic.json");
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |web, a| {
                let Some(a) = a else { return Ok(()) };
                let mut source = PWSTR::null();
                a.Source(&mut source)?;
                if CoTaskMemPWSTR::from(source).to_string() != ORIGIN {
                    return Ok(());
                }
                let mut msg = PWSTR::null();
                a.WebMessageAsJson(&mut msg)?;
                let message = CoTaskMemPWSTR::from(msg).to_string();
                if let Ok(call) = serde_json::from_str::<Call>(&message) {
                    match call.method.as_str() {
                        "ring" => RING.with_borrow_mut(|r| {
                            if let Some(ring) = r {
                                ring.ready = true;
                            }
                        }),
                        "ready" if !ready => {
                            ready = true;
                            RING.set(web.and_then(|web| Ring::new(&host, &web).ok()));
                            READY.set(true);
                            let _ = fs::write(&log, start.elapsed().as_millis().to_string());
                            if !smoke {
                                let _ = ShowWindow(hwnd, SW_SHOW);
                                let _ = SetForegroundWindow(hwnd);
                            }
                        }
                        "folder" => {
                            let _ = PostMessageW(
                                Some(hwnd),
                                WAKE + 1,
                                WPARAM(call.id as usize),
                                LPARAM(0),
                            );
                        }
                        "smokeResult" if smoke => {
                            let pass = call.data["pass"] == true;
                            let _ = fs::write(base.join("result.json"), call.data.to_string());
                            PostQuitMessage(if pass { 0 } else { 1 });
                        }
                        "uiError" => {
                            if smoke {
                                let _ =
                                    fs::write(base.join("ui-error.json"), call.data.to_string());
                            }
                        }
                        _ => {
                            let _ = sender.send(Event::Call(call));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        if smoke {
            web.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move|web,_|{
                let path=diag.clone();
                if let Some(web)=web{
                    web.ExecuteScript(w!("JSON.stringify({url:location.href.slice(0,30),title:document.title,dom:document.body?.childElementCount,scripts:document.scripts.length,bridge:typeof window.desktop,term:typeof window.Terminal,app:typeof window.runSmokeTest,fonts:document.fonts.status})"),&ExecuteScriptCompletedHandler::create(Box::new(move|_,out|{
                        let _=fs::write(&path,out);Ok(())
                    })))?;
                }
                Ok(())
            })),&mut token)?;
        }
        web.Navigate(&HSTRING::from(ORIGIN))?;
        let timer = SetTimer(Some(hwnd), 1, if smoke { 40000 } else { 12000 }, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WAKE {
                for m in read.try_iter().take(24) {
                    let v = match m {
                        Message::Json(v) => v,
                        Message::Output(id, bytes) => RING
                            .with_borrow_mut(|r| r.as_mut().and_then(|r| r.put(&id, &bytes)))
                            .unwrap_or_else(|| encoded(&id, &bytes)),
                    };
                    let _ = web.PostWebMessageAsJson(&HSTRING::from(v.to_string()));
                }
            } else if msg.message == WAKE + 1 {
                let path = folder(hwnd).ok().flatten();
                let _ = tx.send(Event::Call(Call {
                    id: msg.wParam.0 as u64,
                    method: "folder".into(),
                    data: json!(path),
                }));
            } else if msg.message == WM_TIMER && msg.hwnd == hwnd && msg.wParam.0 == timer {
                let _ = KillTimer(Some(hwnd), timer);
                if smoke || !READY.get() {
                    if !smoke {
                        MessageBoxW(
                            None,
                            w!("Antarmuka gagal dimuat. Buka ulang Super Terminal Rust."),
                            TITLE,
                            MB_ICONERROR,
                        );
                    }
                    PostQuitMessage(1);
                }
            } else {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let _ = tx.send(Event::Stop);
        let _ = engine.join();
        RING.set(None);
        VIEW.set(None);
        EVENTS.set(None);
        let _ = Shell_NotifyIconW(NIM_DELETE, &tray(hwnd));
        close_browser(hwnd, &env, &c);
        ensure!(msg.wParam.0 == 0, "Antarmuka gagal dimuat.");
        Ok(())
    }
}
pub fn show_error(msg: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(msg), TITLE, MB_ICONERROR);
    }
}
