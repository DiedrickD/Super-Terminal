use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn find() -> Result<PathBuf> {
    let mut paths = Vec::new();
    for (key, suffix) in [("APPDATA", "npm"), ("ProgramFiles", "nodejs")] {
        if let Some(dir) = env::var_os(key) {
            let root = PathBuf::from(dir)
                .join(suffix)
                .join(r"node_modules\@openai");
            for package in [
                r"codex\node_modules\@openai\codex-win32-x64",
                "codex-win32-x64",
                "codex",
            ] {
                for bin in ["bin", "codex"] {
                    paths.push(
                        root.join(package)
                            .join(r"vendor\x86_64-pc-windows-msvc")
                            .join(bin)
                            .join("codex.exe"),
                    );
                }
            }
        }
    }
    for sub in [r".local\bin", r".codex\bin"] {
        paths.push(
            PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default())
                .join(sub)
                .join("codex.exe"),
        );
    }
    paths
        .into_iter()
        .find(|p| p.is_file())
        .context("Codex CLI tidak ditemukan. Pasang @openai/codex untuk menghubungkan akun.")
}
pub fn edge() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(env::var_os)
        .map(|p| PathBuf::from(p).join(r"Microsoft\Edge\Application\msedge.exe"))
        .find(|p| p.is_file())
}
pub fn version(bin: &Path) -> Option<String> {
    let out = Command::new(bin)
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .ok()?;
    let v = String::from_utf8(out.stdout).ok()?;
    v.split_ascii_whitespace()
        .find(|x| x.contains('.') && x.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .map(str::to_owned)
}

#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SessionIssue {
    Unauthorized,
    Revoked,
    LoginRequired,
}
impl std::fmt::Display for SessionIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Revoked => "Sesi dicabut. Silakan login ulang.",
            _ => "Sesi berakhir. Silakan login ulang.",
        })
    }
}
impl std::error::Error for SessionIssue {}
impl SessionIssue {
    fn from_rpc(error: &Value) -> Option<Self> {
        // Only a rejected refresh token is definitive. An access-token 401 can recover.
        let message = error["message"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let code = error["data"]["code"].as_str().unwrap_or_default();
        let matches = |terms: &[&str]| terms.iter().any(|s| code == *s || message.contains(s));
        if matches(&["refresh token was revoked", "refresh_token_revoked"]) {
            Some(Self::Revoked)
        } else if matches(&[
            "refresh_token_expired",
            "refresh_token_reused",
            "refresh_token_invalidated",
            "sign in again",
        ]) {
            Some(Self::LoginRequired)
        } else if matches(&[
            "unauthorized",
            "unauthorised",
            "token_revoked",
            "not logged in",
            "login required",
        ]) || message
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|s| s == "401")
            || error["code"] == 401
        {
            Some(Self::Unauthorized)
        } else {
            None
        }
    }

    fn signed_out(self) -> Value {
        let reason = if self == Self::Revoked {
            "revoked"
        } else {
            "reauth"
        };
        json!({"status":"signedOut", "reason":reason})
    }
}

struct Client {
    child: Child,
    lines: mpsc::Receiver<Value>,
    next: u64,
    cancel: Cancel,
}
impl Drop for Client {
    fn drop(&mut self) {
        self.child.stdin.take();
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
impl Client {
    fn new(bin: &Path, home: &Path, cancel: Cancel) -> Result<Self> {
        ensure!(!cancel.stopped(), "Dibatalkan.");
        let mut child = Command::new(bin)
            // Without this, every quota check downloads the plugin catalogue into the
            // profile, and stopping it halfway leaves the unfinished copy behind.
            .args([
                "app-server",
                "--stdio",
                "-c",
                r#"model_provider="openai""#,
                "-c",
                "features.plugins=false",
            ])
            .env_clear()
            .envs(crate::launcher::environment(
                crate::launcher::Kind::Codex,
                Some(bin),
                home,
                false,
            ))
            .current_dir(env::var_os("USERPROFILE").unwrap_or_default())
            .creation_flags(CREATE_NO_WINDOW.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Codex tidak bisa dijalankan.")?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, lines) = mpsc::sync_channel(24);
        thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str::<Value>(&line)
                    && (value.get("id").is_some() || value["method"] == "account/login/completed")
                    && tx.send(value).is_err()
                {
                    break;
                }
            }
        });
        let mut c = Self {
            child,
            lines,
            next: 0,
            cancel,
        };
        c.request("initialize",json!({"clientInfo":{"name":"super_terminal","title":"Super Terminal","version":env!("CARGO_PKG_VERSION")}}))?;
        c.send(json!({"method":"initialized"}))?;
        Ok(c)
    }
    fn send(&mut self, packet: Value) -> Result<()> {
        writeln!(self.child.stdin.as_mut().unwrap(), "{packet}").context("Koneksi Codex terputus.")
    }
    fn recv(&self, until: Instant) -> Result<Value> {
        loop {
            ensure!(!self.cancel.stopped(), "Dibatalkan.");
            ensure!(
                Instant::now() < until,
                "Codex terlalu lama merespons. Coba lagi."
            );
            match self.lines.recv_timeout(Duration::from_millis(80)) {
                Ok(v) => return Ok(v),
                Err(mpsc::RecvTimeoutError::Disconnected) => bail!("Koneksi Codex terputus."),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
    }
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        self.send(json!({"method":method,"id":self.next,"params":params}))?;
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let v = self.recv(end)?;
            if v["id"] != self.next || v.get("method").is_some() {
                continue;
            }
            if let Some(e) = v.get("error") {
                if let Some(issue) = SessionIssue::from_rpc(e) {
                    return Err(issue.into());
                }
                bail!("Layanan Codex belum merespons.")
            }
            return v
                .get("result")
                .cloned()
                .context("Jawaban Codex tidak lengkap.");
        }
    }
}

fn login_url(url: &str) -> bool {
    [
        "https://auth.openai.com/",
        "https://auth0.openai.com/",
        "https://chatgpt.com/",
    ]
    .iter()
    .any(|s| url.starts_with(s))
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '\\')
}
pub fn login(bin: &Path, home: &Path, cancel: Cancel, private: bool, smoke: bool) -> Result<()> {
    let mut client = Client::new(bin, home, cancel)?;
    let reply = client.request("account/login/start", json!({"type":"chatgpt"}))?;
    let id = reply["loginId"]
        .as_str()
        .filter(|v| !v.is_empty())
        .context("Login tidak tersedia.")?;
    let url = reply["authUrl"]
        .as_str()
        .context("Alamat login tidak tersedia.")?;
    ensure!(
        reply["type"] == "chatgpt" && login_url(url),
        "Alamat login ditolak."
    );
    let result = (|| {
        if !smoke && !client.cancel.stopped() {
            if private && let Some(path) = edge() {
                Command::new(path)
                    .args(["--inprivate", "--new-window", url])
                    .spawn()
                    .context("Edge gagal dibuka.")?;
            } else {
                crate::desktop::browse(url)?;
            }
        }
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            let message = client.recv(deadline)?;
            if message["method"] == "account/login/completed" && message["params"]["loginId"] == id
            {
                ensure!(
                    message["params"]["success"] == true,
                    "Login belum selesai. Silakan coba lagi."
                );
                return Ok(());
            }
        }
    })();
    if result.is_err() {
        let _ =
            client.send(json!({"id":99,"method":"account/login/cancel","params":{"loginId":id}}));
        let _ = client.lines.recv_timeout(Duration::from_millis(350));
    }
    result
}
pub fn logout(bin: &Path, home: &Path, cancel: Cancel) -> Result<()> {
    if !home.is_dir() {
        return Ok(());
    }
    let mut c = Client::new(bin, home, cancel)?;
    c.request("account/logout", Value::Null)
        .context("Gagal keluar dari Codex. Profil tetap tersimpan.")?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalTool {
    pub name: String,
    pub command: String,
}
fn optional_stdio(config: &Value) -> Result<Vec<LocalTool>> {
    let config = config
        .as_object()
        .context("Konfigurasi Codex tidak tersedia.")?;
    let mut tools = Vec::new();
    if let Some(servers) = config.get("mcp_servers").and_then(Value::as_object) {
        for (name, entry) in servers {
            if let Some(command) = entry["command"].as_str()
                && !entry["url"].is_string()
                && entry["enabled"] != false
                && entry["required"] != true
            {
                tools.push(LocalTool {
                    name: name.clone(),
                    command: command.to_string(),
                });
            }
        }
    }
    Ok(tools)
}

pub fn local_tools(bin: &Path, home: &Path, dir: &Path, cancel: Cancel) -> Result<Vec<LocalTool>> {
    let mut client = Client::new(bin, home, cancel)?;
    // Query the configuration Codex actually resolved for this folder. A flag for
    // a missing server would create an invalid entry with no transport.
    let response = client.request("config/read", json!({"cwd":dir,"includeLayers":false}))?;
    optional_stdio(&response["config"])
}

pub fn owner(email: &str) -> String {
    if email.is_empty() {
        return String::new();
    }
    format!("{:x}", Sha256::digest(email.to_lowercase().as_bytes()))
}
fn period(home: &Path, email: &str, id: Option<&str>) -> Option<i64> {
    let file = home.join("auth.json");
    let st = fs::symlink_metadata(&file).ok()?;
    if !st.is_file() || st.file_attributes() & 0x400 != 0 || st.len() > 1024 * 1024 {
        return None;
    }
    let data: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let payload = URL_SAFE_NO_PAD
        .decode(data["tokens"]["id_token"].as_str()?.split('.').nth(1)?)
        .ok()?;
    let meta: Value = serde_json::from_slice(&payload).ok()?;
    let details = &meta["https://api.openai.com/auth"];
    if !meta["email"].as_str()?.eq_ignore_ascii_case(email) || email.is_empty() {
        return None;
    }
    if let (Some(a), Some(b)) = (id, details["chatgpt_account_id"].as_str())
        && a != b
    {
        return None;
    }
    if details["chatgpt_plan_type"]
        .as_str()
        .is_some_and(|v| v != "plus")
    {
        return None;
    }
    let end = OffsetDateTime::parse(
        details["chatgpt_subscription_active_until"].as_str()?,
        &Rfc3339,
    )
    .ok()?;
    Some(end.unix_timestamp() * 1000)
}

fn timestamp_ms(seconds: &Value) -> Option<u64> {
    seconds
        .as_u64()
        .filter(|s| (1..=8_640_000_000_000).contains(s))
        .map(|s| s * 1000)
}

fn reset_summary(summary: &Value) -> Option<Value> {
    // Details can be omitted or capped. Only the server's total is authoritative.
    let count = summary["availableCount"].as_u64()?;
    let expiry = summary["credits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            count > 0 && row["status"] == "available" && row["resetType"] == "codexRateLimits"
        })
        .filter_map(|row| timestamp_ms(&row["expiresAt"]))
        .min();
    // Keep credit IDs and all redemption data out of the WebView.
    Some(json!({"count":count,"expiresAt":expiry}))
}

fn limits(v: &Value) -> Result<Value> {
    let q = v["rateLimitsByLimitId"]
        .get("codex")
        .filter(|q| !q.is_null())
        .unwrap_or(&v["rateLimits"]);
    ensure!(
        q.is_object() && q["limitId"].as_str().is_none_or(|x| x == "codex"),
        "Kuota Codex tidak tersedia."
    );
    let window = |minutes: u64| -> Option<Value> {
        let w = [&q["primary"], &q["secondary"]]
            .into_iter()
            .find(|w| w["windowDurationMins"] == minutes)?;
        let used = w["usedPercent"].as_f64()?;
        if used < 0.0 {
            return None;
        }
        let reset = timestamp_ms(&w["resetsAt"]);
        Some(json!({"remaining":(100.0-used).max(0.0),"reset":reset}))
    };
    Ok(json!({
        "five":window(300), "week":window(10080), "plan":q["planType"],
        "blocked":v["ordinaryUsageAllowed"]==false,
        "resets":reset_summary(&v["rateLimitResetCredits"])
    }))
}
fn read(client: &mut Client, home: &Path, renew: bool, early: &impl Fn(Value)) -> Result<Value> {
    let account = client.request("account/read", json!({"refreshToken":renew}))?;
    let a = account
        .get("account")
        .context("Jawaban akun tidak lengkap.")?;
    if a.is_null() {
        return Ok(json!({"status":"signedOut"}));
    }
    let email = a["email"].as_str().unwrap_or_default();
    let plan = a["planType"]
        .as_str()
        .unwrap_or("unknown")
        .to_ascii_lowercase();
    if a["type"] != "chatgpt" {
        // Usage-based logins work in Codex but have no plan allowance to display.
        return Ok(json!({"status":"ready","email":email,"plan":"api","checked":now()}));
    }
    let mut out = json!({"status":"ready","email":email,"plan":plan});
    early(out.clone());
    let data = client.request("account/rateLimits/read", Value::Null)?;
    let q = limits(&data)?;
    out["limits"] = q;
    out["period"] = json!(period(home, email, data["accountId"].as_str()));
    out["checked"] = json!(now());
    Ok(out)
}
pub fn check(bin: &Path, home: &Path, cancel: Cancel, early: impl Fn(Value)) -> Result<Value> {
    if !home.is_dir() {
        return Ok(json!({"status":"signedOut"}));
    }
    check_session(|renew| {
        let mut c = Client::new(bin, home, cancel.clone())?;
        read(&mut c, home, renew, &early)
    })
}

fn check_session(mut attempt: impl FnMut(bool) -> Result<Value>) -> Result<Value> {
    match attempt(false) {
        Err(e) => match e.downcast::<SessionIssue>()? {
            SessionIssue::Unauthorized => (),
            issue => return Ok(issue.signed_out()),
        },
        ok => return ok,
    }
    // A forced refresh can return a null account instead of a second RPC error.
    match attempt(true) {
        Ok(info) if info["status"] == "signedOut" => Ok(SessionIssue::LoginRequired.signed_out()),
        Err(e) => Ok(e.downcast::<SessionIssue>()?.signed_out()),
        ok => ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_mode_keeps_required_disabled_and_http_settings_untouched() {
        let config = json!({"mcp_servers":{
            "playwright":{"command":"node"},
            "remote":{"url":"https://example.invalid"},
            "required":{"command":"must-run","required":true},
            "off":{"command":"optional","enabled":false},
            "other":{"env":{"key":"value"}}
        }});
        assert_eq!(
            optional_stdio(&config).unwrap(),
            [LocalTool {
                name: "playwright".into(),
                command: "node".into()
            }]
        );
        assert!(optional_stdio(&json!({})).unwrap().is_empty());
        assert!(optional_stdio(&Value::Null).is_err());
    }
    #[test]
    fn urls_are_restricted() {
        assert!(login_url(
            "https://auth.openai.com/authorize?code_challenge=abc"
        ));
        for url in [
            "https://auth.openai.com.fake/",
            "https://auth.openai.com@evil.test/",
            "file:///test",
            "https://chatgpt.com:443/",
            "https://chatgpt.com/\n",
        ] {
            assert!(!login_url(url));
        }
    }
    #[test]
    fn earned_resets_are_separate_from_allowances_and_general_credits() {
        let mut input = json!({"rateLimits":{"credits":{"hasCredits":true},
            "primary":{"windowDurationMins":300,"usedPercent":100,"resetsAt":123}
        },"ordinaryUsageAllowed":false});
        for unknown in [Value::Null, json!({}), json!({"availableCount":-1})] {
            input["rateLimitResetCredits"] = unknown;
            assert!(limits(&input).unwrap()["resets"].is_null());
        }
        for count in [0, 3] {
            input["rateLimitResetCredits"] = json!({"availableCount":count, "credits":null});
            let info = limits(&input).unwrap();
            assert_eq!(info["resets"], json!({"count":count,"expiresAt":null}));
            assert_eq!(info["blocked"], true);
            assert_eq!(info["five"]["reset"], 123000);
        }
    }
    #[test]
    fn reset_details_do_not_override_count_or_leak_ids() {
        let info = reset_summary(&json!({"availableCount":5,"credits":[
            {"id":"secret","status":"available","resetType":"codexRateLimits","expiresAt":200},
            {"status":"redeemed","resetType":"codexRateLimits","expiresAt":10},
            {"status":"redeeming","resetType":"codexRateLimits","expiresAt":20},
            {"status":"available","resetType":"unknown","expiresAt":42},
            {"status":"available","resetType":"codexRateLimits","expiresAt":132}
        ]}));
        assert_eq!(info, Some(json!({"count":5,"expiresAt":132000})));
    }
    #[test]
    fn quota_by_duration() {
        let q=limits(&json!({"ordinaryUsageAllowed":false,"rateLimitsByLimitId":{"codex":{"primary":{"windowDurationMins":10080,"usedPercent":120},"secondary":{"windowDurationMins":300,"usedPercent":4.5,"resetsAt":123}}}})).unwrap();
        assert_eq!(q["blocked"], true);
        assert_eq!(q["five"]["remaining"], 95.5);
        assert_eq!(q["week"]["remaining"], 0.0);
        assert_eq!(q["five"]["reset"], 123000);
        assert!(limits(&json!({"rateLimits":{"limitId":"unrelated"}})).is_err());
    }
}
