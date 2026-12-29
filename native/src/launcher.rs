use anyhow::{Context, Result, bail};
use std::{
    env,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
}
impl Provider {
    pub const ALL: [Self; 3] = [Self::Codex, Self::Claude, Self::Antigravity];
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Antigravity => "antigravity",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Antigravity => "Antigravity",
        }
    }
    /// The account that shares its login with the CLI outside this app.
    pub fn builtin(self) -> &'static str {
        match self {
            Self::Codex => "default",
            other => other.name(),
        }
    }
    pub fn parse(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name() == s)
            .context("Penyedia akun tidak dikenal.")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Antigravity,
    Claude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    Browser,
    Console,
    Sso,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Continue,
    Login(Login),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Codex,
    Resume,
    /// Sign in with a device code, for browsers on another device.
    CodexLogin,
    Shell,
    Agent(Agent, Action),
}

impl Kind {
    pub fn parse(s: &str) -> Result<Self> {
        use Action::*;
        Ok(match s {
            "codex" => Self::Codex,
            "resume" => Self::Resume,
            "codex-login-code" => Self::CodexLogin,
            "shell" => Self::Shell,
            "antigravity" => Self::Agent(Agent::Antigravity, Start),
            "antigravity-continue" => Self::Agent(Agent::Antigravity, Continue),
            "antigravity-login" => Self::Agent(Agent::Antigravity, Login(self::Login::Browser)),
            "antigravity-login-code" => Self::Agent(Agent::Antigravity, Login(self::Login::Code)),
            "claude" => Self::Agent(Agent::Claude, Start),
            "claude-continue" => Self::Agent(Agent::Claude, Continue),
            "claude-login" => Self::Agent(Agent::Claude, Login(self::Login::Browser)),
            "claude-login-console" => Self::Agent(Agent::Claude, Login(self::Login::Console)),
            "claude-login-sso" => Self::Agent(Agent::Claude, Login(self::Login::Sso)),
            _ => bail!("Jenis terminal tidak dikenal."),
        })
    }
    pub fn is_codex(self) -> bool {
        matches!(self, Self::Codex | Self::Resume)
    }
    pub fn is_agent(self) -> bool {
        self.is_codex() || matches!(self, Self::Agent(_, Action::Start | Action::Continue))
    }
    pub fn is_login(self) -> bool {
        matches!(self, Self::CodexLogin | Self::Agent(_, Action::Login(_)))
    }
    /// PowerShell keeps the environment of the selected Codex account.
    pub fn provider(self) -> Provider {
        match self {
            Self::Agent(Agent::Claude, _) => Provider::Claude,
            Self::Agent(Agent::Antigravity, _) => Provider::Antigravity,
            _ => Provider::Codex,
        }
    }
}

impl Agent {
    pub fn args(self, action: Action) -> &'static str {
        match (self, action) {
            (_, Action::Start) => "",
            (_, Action::Continue) => "--continue",
            (Self::Antigravity, Action::Login(Login::Code)) => "login --no-browser",
            (Self::Antigravity, Action::Login(_)) => "login",
            (Self::Claude, Action::Login(Login::Console)) => "auth login --console",
            (Self::Claude, Action::Login(Login::Sso)) => "auth login --sso",
            (Self::Claude, Action::Login(_)) => "auth login --claudeai",
        }
    }

    pub fn find(self) -> Result<PathBuf> {
        let (root, dir, exe, title) = match self {
            Self::Antigravity => ("LOCALAPPDATA", r"agy\bin", "agy.exe", "Antigravity CLI"),
            Self::Claude => ("USERPROFILE", r".local\bin", "claude.exe", "Claude Code"),
        };
        let local = env::var_os(root).map(|p| PathBuf::from(p).join(dir));
        let path = env::var_os("PATH").unwrap_or_default();
        find_exe(exe, local, &path).with_context(|| {
            format!("{title} tidak ditemukan. Pasang {exe} lalu buka ulang Super Terminal.")
        })
    }
}

pub fn git() -> Option<PathBuf> {
    let local = env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"Git\cmd"));
    find_exe("git.exe", local, &env::var_os("PATH").unwrap_or_default())
}

// Quote a single argv element for CreateProcessW, including JSON containing quotes.
pub fn quote(s: &str) -> String {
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

// A project's working directory must never participate in executable lookup.
fn find_exe(name: &str, local: Option<PathBuf>, path: &OsStr) -> Option<PathBuf> {
    local
        .into_iter()
        .chain(env::split_paths(path))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}

fn allowed_env(key: &str, agent: Option<Agent>) -> bool {
    let k = key.to_ascii_uppercase();
    if agent != Some(Agent::Claude) && (k.starts_with("ANTHROPIC_") || k.starts_with("CLAUDE_")) {
        return false;
    }
    if agent != Some(Agent::Antigravity)
        && (k.starts_with("AGY_")
            || k.starts_with("ANTIGRAVITY_")
            || matches!(k.as_str(), "GEMINI_API_KEY" | "GOOGLE_API_KEY"))
    {
        return false;
    }
    !["CODEX_", "CHATGPT_", "OPENAI_", "ELECTRON_", "WEBVIEW2_"]
        .iter()
        .any(|p| k.starts_with(p))
        && !matches!(
            k.as_str(),
            "NODE_OPTIONS"
                | "NODE_PATH"
                | "RUST_LOG"
                | "RUST_BACKTRACE"
                | "CLAUDECODE"
                | "TERM"
                | "COLORTERM"
                | "PATH"
        )
}

/// `own_login` marks an extra Claude account with its own configuration folder.
pub fn environment(
    kind: Kind,
    bin: Option<&Path>,
    home: &Path,
    own_login: bool,
) -> Vec<(OsString, OsString)> {
    let agent = match kind {
        Kind::Agent(agent, _) => Some(agent),
        _ => None,
    };
    let mut pairs: Vec<_> = env::vars_os()
        .filter(|(k, _)| allowed_env(&k.to_string_lossy(), agent))
        .collect();
    let mut path = env::var_os("PATH").unwrap_or_default();
    // Preserve the legacy PowerShell profile, but never point another agent
    // at a Codex home or add Codex's bundled programs to its PATH.
    if agent.is_none()
        && let Some(dir) = bin.and_then(Path::parent)
    {
        path = env::join_paths(
            [dir.to_path_buf(), dir.join(r"..\codex-path")]
                .into_iter()
                .chain(env::split_paths(&path)),
        )
        .unwrap_or(path);
        pairs.push(("CODEX_HOME".into(), home.as_os_str().into()));
    }
    if agent == Some(Agent::Claude) && own_login {
        // These variables outrank the stored login and would select another account.
        pairs.retain(|(k, _)| {
            !matches!(
                k.to_string_lossy().to_ascii_uppercase().as_str(),
                "ANTHROPIC_API_KEY"
                    | "ANTHROPIC_AUTH_TOKEN"
                    | "CLAUDE_CODE_OAUTH_TOKEN"
                    | "CLAUDE_CONFIG_DIR"
            )
        });
        pairs.push(("CLAUDE_CONFIG_DIR".into(), home.as_os_str().into()));
    }
    pairs.extend([
        ("Path".into(), path),
        ("TERM".into(), "xterm-256color".into()),
        ("COLORTERM".into(), "truecolor".into()),
    ]);
    pairs.sort_by_cached_key(|(k, _)| k.to_ascii_uppercase());
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;

    #[test]
    fn only_known_commands_and_fixed_arguments() {
        for (name, agent) in [
            ("antigravity", Agent::Antigravity),
            ("claude", Agent::Claude),
        ] {
            assert_eq!(
                Kind::parse(name).unwrap(),
                Kind::Agent(agent, Action::Start)
            );
            assert_eq!(
                Kind::parse(&format!("{name}-continue")).unwrap(),
                Kind::Agent(agent, Action::Continue)
            );
            assert_eq!(
                Kind::parse(&format!("{name}-login")).unwrap(),
                Kind::Agent(agent, Action::Login(Login::Browser))
            );
            assert_eq!(agent.args(Action::Start), "");
            assert_eq!(agent.args(Action::Continue), "--continue");
        }
        for (name, args) in [
            ("antigravity-login", "login"),
            ("antigravity-login-code", "login --no-browser"),
            ("claude-login", "auth login --claudeai"),
            ("claude-login-console", "auth login --console"),
            ("claude-login-sso", "auth login --sso"),
        ] {
            let kind = Kind::parse(name).unwrap();
            let Kind::Agent(agent, action) = kind else {
                panic!()
            };
            assert!(kind.is_login());
            assert_eq!(agent.args(action), args);
        }
        assert_eq!(Kind::parse("codex-login-code").unwrap(), Kind::CodexLogin);
        for invalid in [
            "",
            "cmd",
            "agy.exe",
            "claude --help",
            "claude-continue & exit",
        ] {
            assert!(Kind::parse(invalid).is_err());
        }
    }

    #[test]
    fn fixed_executable_names_ignore_relative_paths_and_prefer_local_install() {
        let tmp = Scratch::new();
        let local = tmp.0.join("install dir");
        std::fs::create_dir(&local).unwrap();
        std::fs::write(tmp.0.join("agy.exe"), "").unwrap();
        std::fs::write(local.join("agy.exe"), "").unwrap();
        let paths = env::join_paths([Path::new("."), &tmp.0]).unwrap();
        assert_eq!(
            find_exe("agy.exe", Some(local.clone()), &paths),
            Some(local.join("agy.exe"))
        );
        assert_eq!(
            find_exe("agy.exe", None, &paths),
            Some(tmp.0.join("agy.exe"))
        );
        assert!(find_exe("claude.exe", None, &paths).is_none());
    }

    #[test]
    fn env_is_independent() {
        for agent in [None, Some(Agent::Antigravity), Some(Agent::Claude)] {
            for k in [
                "Codex_home",
                "OpenAI_API_KEY",
                "CODEX_THREAD_ID",
                "NODE_OPTIONS",
                "ELECTRON_RUN_AS_NODE",
                "WEBVIEW2_USER_DATA_FOLDER",
                "CLAUDECODE",
            ] {
                assert!(!allowed_env(k, agent));
            }
            assert!(allowed_env("USERPROFILE", agent));
            assert_eq!(
                allowed_env("Anthropic_AUTH_TOKEN", agent),
                agent == Some(Agent::Claude)
            );
            assert_eq!(
                allowed_env("GEMINI_API_KEY", agent),
                agent == Some(Agent::Antigravity)
            );
            let kind = agent.map_or(Kind::Codex, |a| Kind::Agent(a, Action::Start));
            let env = environment(
                kind,
                Some(Path::new(r"C:\bin\codex.exe")),
                Path::new("test-home"),
                false,
            );
            assert_eq!(env.iter().any(|(k, _)| k == "CODEX_HOME"), agent.is_none());
        }
    }

    #[test]
    fn extra_claude_accounts_have_their_own_folder() {
        let kind = Kind::Agent(Agent::Claude, Action::Start);
        let dir = |own| {
            environment(kind, None, Path::new("akun"), own)
                .into_iter()
                .find(|(k, _)| k == "CLAUDE_CONFIG_DIR")
                .map(|(_, v)| v)
        };
        assert_eq!(dir(true), Some("akun".into()));
        assert_ne!(dir(false), Some("akun".into()));
    }

    #[test]
    fn quoting_survives_command_line_parsing() {
        assert_eq!(quote(r#"a "b" c\"#), r#""a \"b\" c\\""#);
    }
}
