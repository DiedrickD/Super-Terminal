use anyhow::{Context, Result, bail};
use std::{
    env,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Antigravity,
    Claude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Continue,
    Login,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Codex,
    Resume,
    Shell,
    Agent(Agent, Action),
}

impl Kind {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "codex" => Self::Codex,
            "resume" => Self::Resume,
            "shell" => Self::Shell,
            "antigravity" => Self::Agent(Agent::Antigravity, Action::Start),
            "antigravity-continue" => Self::Agent(Agent::Antigravity, Action::Continue),
            "antigravity-login" => Self::Agent(Agent::Antigravity, Action::Login),
            "claude" => Self::Agent(Agent::Claude, Action::Start),
            "claude-continue" => Self::Agent(Agent::Claude, Action::Continue),
            "claude-login" => Self::Agent(Agent::Claude, Action::Login),
            _ => bail!("Jenis terminal tidak dikenal."),
        })
    }
    pub fn is_codex(self) -> bool {
        matches!(self, Self::Codex | Self::Resume)
    }
}

impl Agent {
    pub fn args(self, action: Action) -> &'static str {
        match (self, action) {
            (_, Action::Start) => "",
            (_, Action::Continue) => "--continue",
            (Self::Antigravity, Action::Login) => "login",
            (Self::Claude, Action::Login) => "auth login",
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
                | "ST_NOTULIS_TAB"
                | "TERM"
                | "COLORTERM"
                | "PATH"
        )
}

pub fn environment(kind: Kind, bin: Option<&Path>, home: &Path) -> Vec<(OsString, OsString)> {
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
                Kind::Agent(agent, Action::Login)
            );
            assert_eq!(agent.args(Action::Start), "");
            assert_eq!(agent.args(Action::Continue), "--continue");
        }
        assert_eq!(Agent::Antigravity.args(Action::Login), "login");
        assert_eq!(Agent::Claude.args(Action::Login), "auth login");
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
            );
            assert_eq!(env.iter().any(|(k, _)| k == "CODEX_HOME"), agent.is_none());
        }
    }
}
