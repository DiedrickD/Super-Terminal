//! Position of a conversation without a model, for work the digest has not reached yet.
use crate::sessions::{Session, clip};

fn plain(line: &str) -> String {
    let line = line
        .trim()
        .trim_start_matches(['#', '>', '-', '*', '•', ' '])
        .replace("**", "")
        .replace('`', "");
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Split on sentence endings, but keep names such as app.rs and 2.4.0 intact.
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code || line.trim_start().starts_with('|') {
            continue;
        }
        let line = plain(line);
        let mut start = 0;
        for (i, c) in line.char_indices() {
            let end = i + c.len_utf8();
            if matches!(c, '.' | '?' | '!') && line[end..].starts_with(' ') {
                out.push(line[start..end].trim().to_owned());
                start = end;
            }
        }
        out.push(line[start..].trim().to_owned());
    }
    out.retain(|s| s.chars().filter(|c| c.is_alphabetic()).count() >= 8);
    out
}
fn labelled(text: &str, names: &[&str]) -> Option<String> {
    text.lines().find_map(|line| {
        let line = plain(line);
        let lower = line.to_lowercase();
        let name = names.iter().find(|n| lower.starts_with(**n))?;
        let rest = line.get(name.len()..)?.trim_start();
        let rest = rest.strip_prefix(['—', '–', ':', '-', ','])?.trim();
        (!rest.is_empty()).then(|| rest.to_owned())
    })
}
const NEXT: &[&str] = &[
    "berikutnya",
    "selanjutnya",
    "langkah berikutnya",
    "langkah berikut",
    "langkah selanjutnya",
    "next steps",
    "next step",
    "next",
];
fn next_step(text: &str) -> String {
    labelled(text, NEXT)
        .or_else(|| {
            let all = sentences(text);
            let tail = &all[all.len().saturating_sub(4)..];
            tail.iter().rev().find(|s| s.ends_with('?')).cloned()
        })
        .unwrap_or_default()
}

/// Follow-ups such as "lanjut" say nothing on their own, so the goal is shown instead.
fn task(s: &Session) -> String {
    let words = |t: &str| t.split_whitespace().count();
    let last = s.prompts.iter().rev().find(|p| words(p) >= 4);
    plain(&last.unwrap_or(&s.goal).replace('\n', " "))
}

/// The sentence that names a blocker, until the recap writer has read the answer.
pub fn blocker(s: &Session) -> Option<String> {
    const SIGNS: &[&str] = &[
        "terblokir",
        "belum punya akses",
        "tidak punya akses",
        "belum ada akses",
        "tidak memiliki akses",
        "belum memiliki akses",
        "butuh akses",
        "perlu akses",
        "menunggu akses",
        "akses ditolak",
        "belum diberi izin",
        "belum dibagikan",
        "menunggu persetujuan",
        "blocked by",
        "blocked on",
        "i'm blocked",
        "don't have access",
        "do not have access",
        "need access to",
        "waiting for approval",
        "no read access",
        "no write access",
        "has no access",
        "belum ada yang menyetujui",
        "masih ditinjau",
        "belum mereka kirim",
        "tidak terdeteksi",
        "sedang dikunci",
    ];
    // A system alone says nothing. It counts only next to a failure.
    const SYSTEMS: &[&str] = &[
        "teleport",
        "tsh",
        "vpn",
        "google drive",
        "gdrive",
        "permission",
        "403",
        "ssh",
        "kredensial",
        "credential",
        "401",
        "api key",
        "kunci api",
        "token",
        "kuota",
        "quota",
        "izin",
        "portal",
    ];
    const FAILURES: &[&str] = &[
        "ditolak",
        "gagal",
        "habis",
        "kedaluwarsa",
        "tidak bisa",
        "belum bisa",
        "belum aktif",
        "terputus",
        "perlu login",
        "denied",
        "expired",
        "forbidden",
        "cannot",
        "can't",
        "unable",
        "failed",
        "rejected",
        "refused",
        "could not",
        "has been down",
        "menolak",
        "belum pernah",
    ];
    const SOLVED: &[&str] = &[
        "tidak lagi",
        "kini ",
        "because of",
        "penyebabnya",
        "readme",
        "panduan",
        "menjelaskan",
        "explains",
        "sudah tidak",
        "sudah bisa",
        "sudah aktif",
        "sudah beres",
        "berhasil",
        "diperbaiki",
        "no longer",
        "is fixed",
        "was fixed",
        "now works",
    ];
    if !s.answered {
        return None;
    }
    sentences(&s.answer).into_iter().find_map(|line| {
        // Quoted words are usually text on a screen, not the state of the work.
        let low = line.to_lowercase().replace(['“', '”'], "\"");
        let low: String = low.split('"').step_by(2).collect();
        let any = |words: &[&str]| words.iter().any(|w| low.contains(w));
        let hit = (any(SIGNS) || any(SYSTEMS) && any(FAILURES)) && !any(SOLVED);
        hit.then(|| clip(&line, 160))
    })
}

pub struct Recap {
    pub task: String,
    pub now: String,
    pub next: String,
}
pub fn build(s: &Session) -> Recap {
    let (now, next) = if !s.recap.is_empty() {
        let text = plain(&s.recap);
        // Claude writes "<goal>: <state>. Next: <step>."
        let split = ["Next: ", "Next, ", "Next step: ", "Berikutnya: "]
            .iter()
            .find_map(|m| text.split_once(m));
        match split {
            Some((state, next)) => (state.trim().to_owned(), next.trim().to_owned()),
            None => (text, String::new()),
        }
    } else {
        let state = sentences(&s.answer).into_iter().next().unwrap_or_default();
        (state, next_step(&s.answer))
    };
    Recap {
        task: clip(&task(s), 220),
        now: clip(&now, 260),
        next: clip(&next, 220),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Provider;

    fn session(prompts: &[&str], answer: &str, recap: &str) -> Session {
        Session {
            provider: Provider::Claude,
            account: "claude".into(),
            id: "x".into(),
            cwd: "C:\\x".into(),
            start: "C:\\x".into(),
            touched: vec![],
            goal: "Sambungkan laporan ke lembar data".into(),
            prompts: prompts.iter().map(|s| s.to_string()).collect(),
            answer: answer.into(),
            recap: recap.into(),
            answered: true,
            at: 1,
            file: "x".into(),
        }
    }
    #[test]
    fn claude_recap_is_split_into_state_and_next_step() {
        let s = session(
            &["lanjut"],
            "",
            "Menyambungkan lembar Q1: Q4 aman, Q1 meleset. Next: bagikan lembar sebagai Editor.",
        );
        let r = build(&s);
        assert_eq!(r.task, "Sambungkan laporan ke lembar data");
        assert_eq!(r.now, "Menyambungkan lembar Q1: Q4 aman, Q1 meleset.");
        assert_eq!(r.next, "bagikan lembar sebagai Editor.");
    }
    #[test]
    fn a_blocker_is_found_even_when_the_answer_sounds_finished() {
        let found = |a: &str| blocker(&session(&["Tarik data"], a, ""));
        let text = "Selesai. Query sudah ditulis. Saya belum punya akses ke Teleport produksi.";
        assert_eq!(
            found(text).unwrap(),
            "Saya belum punya akses ke Teleport produksi."
        );
        for text in [
            "Tidak ada data karena belum punya akses.",
            "Beres. Folder Google Drive tim belum dibagikan ke akun ini.",
            "Koneksi VPN terputus, jadi server tidak terjangkau.",
            "Git push failed: permission denied for this repository.",
        ] {
            assert!(found(text).is_some(), "{text}");
        }
        assert!(found("Sesi Teleport sudah aktif, data berhasil ditarik.").is_none());
        assert!(found("Halaman login gagal kini menampilkan pesan yang jelas.").is_none());
        assert!(found("Masalah akses ditolak sudah diperbaiki dan tesnya lulus.").is_none());
    }
    #[test]
    fn plain_answers_use_the_first_sentence_and_closing_question() {
        let s = session(
            &["Perbaiki build rilis aplikasi"],
            "## Selesai\n**Build 2.4.0** di `app.rs` sudah lulus. Detail lain.\n```\nabaikan kode ini?\n```\n| a | b |\nMau saya buka PR sekarang?",
            "",
        );
        let r = build(&s);
        assert_eq!(r.now, "Build 2.4.0 di app.rs sudah lulus.");
        assert_eq!(r.next, "Mau saya buka PR sekarang?");
        assert_eq!(build(&session(&["é"], "🎯", "")).now, "");
    }
}
