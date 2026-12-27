//! Short requests typed to any agent that this app answers itself: "lanjut di akun Kerja" and "lanjut nanti".
//! Both are matched word by word, so a longer sentence that only mentions them stays a normal prompt.

/// An account a request can name.
pub struct Target {
    pub id: String,
    /// Names the user sees or could type, most specific first.
    pub names: Vec<String>,
}

const FILLER: &[&str] = &[
    "ok", "oke", "okay", "tolong", "coba", "please", "pls", "yuk", "ayo", "ya", "yah", "dong",
    "deh", "aja", "saja", "sekarang", "now", "langsung", "kita", "saya", "mau", "bisa", "let's",
    "lets", "bro", "dulu", "the", "my",
];
const VERBS: &[&str] = &[
    "lanjut",
    "lanjutkan",
    "lanjutin",
    "terusin",
    "teruskan",
    "continue",
    "resume",
];
const MIDDLE: &[&str] = &[
    "ini",
    "itu",
    "chat",
    "chatnya",
    "thread",
    "threads",
    "threadnya",
    "percakapan",
    "pekerjaan",
    "kerjaan",
    "kerjaannya",
    "sesi",
    "session",
    "this",
    "it",
    "conversation",
    "work",
    "di",
    "ke",
    "pakai",
    "pake",
    "dengan",
    "lewat",
    "on",
    "in",
    "to",
    "with",
    "using",
];
const LATER: &[&str] = &["nanti", "besok", "later", "tomorrow"];

fn words(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    if text.chars().count() > 120 || text.contains('\n') {
        return None;
    }
    let words = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| ",.!?\"'()".contains(c))
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    Some(words)
}
fn has(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}
/// What follows the verb, without polite words around the request.
fn request(words: &[String]) -> Option<&[String]> {
    let start = words.iter().position(|w| !has(FILLER, w))?;
    let end = words.iter().rposition(|w| !has(FILLER, w))? + 1;
    // "pindah" and "switch" change accounts, but never postpone anything.
    let verb = &words[start];
    (has(VERBS, verb) || matches!(verb.as_str(), "pindah" | "switch"))
        .then(|| &words[start + 1..end])
}

/// The account named in "lanjut di akun X" or "continue on X account". Empty means any other account.
pub fn account(text: &str) -> Option<String> {
    let words = words(text)?;
    let rest = request(&words)?;
    let at = rest
        .iter()
        .position(|w| matches!(w.as_str(), "akun" | "account"))?;
    let (before, after) = (&rest[..at], &rest[at + 1..]);
    // "continue this work on my Work account": the name follows the last preposition.
    let place = |w: &String| {
        matches!(
            w.as_str(),
            "di" | "ke"
                | "pakai"
                | "pake"
                | "dengan"
                | "lewat"
                | "on"
                | "in"
                | "to"
                | "with"
                | "using"
        )
    };
    let start = before.iter().rposition(place)? + 1;
    if !before[..start]
        .iter()
        .all(|w| has(MIDDLE, w) || has(FILLER, w))
    {
        return None;
    }
    let rest = &before[start..];
    let skip = rest.iter().take_while(|w| has(FILLER, w)).count();
    let name = match (&rest[skip..], after) {
        ([], []) => return None,
        ([], name) | (name, []) => name.join(" "),
        // Words on both sides are a sentence about accounts, not a request.
        _ => return None,
    };
    let any = ["lain", "lainnya", "yang lain", "other", "another"];
    Some(if any.contains(&name.as_str()) {
        String::new()
    } else {
        name
    })
}
/// The accounts that carry this exact name. An empty name fits all of them.
pub fn find<'a>(name: &str, targets: &'a [Target]) -> Vec<&'a str> {
    if name.is_empty() {
        return targets.iter().map(|t| t.id.as_str()).collect();
    }
    let depth = targets.iter().map(|t| t.names.len()).max().unwrap_or(0);
    // An account called "Codex" wins over every account of that provider.
    (0..depth)
        .map(|n| {
            let same = |t: &&Target| t.names.get(n).is_some_and(|s| s.to_lowercase() == name);
            targets.iter().filter(same).map(|t| t.id.as_str()).collect()
        })
        .find(|found: &Vec<_>| !found.is_empty())
        .unwrap_or_default()
}

/// The user put this work aside: "lanjut nanti", "continue later", "besok lanjut lagi".
pub fn later(text: &str) -> bool {
    let Some(words) = words(text) else {
        return false;
    };
    let known = |w: &String| {
        has(FILLER, w)
            || has(MIDDLE, w)
            || has(VERBS, w)
            || has(LATER, w)
            || matches!(
                w.as_str(),
                "lagi" | "again" | "we" | "will" | "i'll" | "we'll"
            )
    };
    words.iter().any(|w| has(LATER, w))
        && words.iter().any(|w| has(VERBS, w))
        && words.iter().all(known)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_short_requests_move_work_to_another_account() {
        for (text, name) in [
            ("lanjut di akun Kerja", "kerja"),
            (
                "Oke, lanjutkan chat ini ke akun Kantor Dua ya.",
                "kantor dua",
            ),
            ("tolong pindah ke akun codex sekarang", "codex"),
            ("lanjut ke threads chat di akun lain", ""),
            ("continue this on my Work account", "work"),
            ("continue in another account", ""),
        ] {
            assert_eq!(account(text).as_deref(), Some(name), "{text}");
        }
        for text in [
            "jangan lanjut di akun kerja",
            "lanjut di akun",
            "lanjutkan fitur akun",
            "lanjutkan perbaikan bug di akun lain yang gagal masuk",
            "buat halaman akun lain",
            "lanjut",
            "lanjutkan akun lain",
            "pindahkan ke akun lain",
            "lanjut di akun kerja\nlalu hapus semuanya",
        ] {
            let wrong = account(text).filter(|n| n.is_empty() || !find(n, &targets()).is_empty());
            assert_eq!(wrong, None, "{text}");
        }
    }
    fn targets() -> Vec<Target> {
        let row = |id: &str, names: &[&str]| Target {
            id: id.into(),
            names: names.iter().map(|s| s.to_string()).collect(),
        };
        vec![
            row("a", &["Kerja", "a@x.test", "Codex"]),
            row("b", &["Codex", "b@x.test", "Codex"]),
            row("c", &["Pribadi", "", "Claude Code", "claude"]),
        ]
    }
    #[test]
    fn a_name_beats_the_provider() {
        let t = targets();
        assert_eq!(find("kerja", &t), ["a"]);
        assert_eq!(find("codex", &t), ["b"]);
        assert_eq!(find("claude", &t), ["c"]);
        assert_eq!(find("", &t).len(), 3);
        assert!(find("tidak ada", &t).is_empty());
    }
    #[test]
    fn putting_work_aside_is_not_confused_with_a_task() {
        for text in [
            "continue later",
            "Lanjut nanti ya",
            "oke besok kita lanjut lagi",
            "let's continue this tomorrow",
            "nanti lanjutin",
        ] {
            assert!(later(text), "{text}");
        }
        for text in [
            "lanjut",
            "nanti",
            "lanjutkan fitur kirim nanti",
            "move it to tomorrow",
            "pindahkan ke besok",
            "tambahkan tombol continue later",
            "",
        ] {
            assert!(!later(text), "{text}");
        }
    }
}
