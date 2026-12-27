//! Evidence for chats where the user asked for it. The agent writes a report and images,
//! and this module checks them before anything is shown or printed. Everything in them is untrusted.
use crate::{
    codex,
    launcher::{Agent, Kind, quote},
    projects::redact,
    sessions::clip,
    store,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

const REPORT: &str = "laporan.json";
const RULES: &str = "aturan.md";
/// The current code of a folder. After `/clear` the same terminal belongs to another chat.
const CODE: &str = "id.txt";
const MAX_REPORT: u64 = 200_000;
const MAX_IMAGE: u64 = 6_000_000;
const MAX_IMAGES: usize = 8;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Name of the folder. Usually the terminal that asked first.
    pub id: String,
    /// Short name of this chat's evidence, the same in the chat and in the interface.
    pub code: String,
    /// Conversation, known once the agent has started one.
    pub key: String,
    pub pdf: bool,
    pub at: u64,
    pub title: String,
    pub error: String,
    pub file: String,
    stamp: (u64, u64),
}
pub struct Proof {
    root: PathBuf,
    entries: Vec<Entry>,
    /// Open terminals and the entry they write to.
    open: HashMap<String, String>,
    busy: bool,
    next: Instant,
}
/// A changed report, ready to be checked outside the main loop.
pub struct Job {
    pub id: String,
    pub key: String,
    pub pdf: bool,
    dir: PathBuf,
    out: PathBuf,
    stamp: (u64, u64),
}
pub struct Done {
    pub id: String,
    pub key: String,
    stamp: (u64, u64),
    result: Result<(Report, Option<Result<PathBuf>>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Lulus,
    Gagal,
    Belum,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Criterion {
    kriteria: String,
    hasil: Outcome,
    #[serde(default)]
    bukti: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Sebelum,
    Sesudah,
    Hasil,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Image {
    file: String,
    #[serde(default)]
    judul: String,
    tahap: Stage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Better {
    Turun,
    Naik,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Measure {
    ukuran: String,
    #[serde(default)]
    sebelum: Option<f64>,
    sesudah: f64,
    #[serde(default)]
    satuan: String,
    #[serde(default)]
    lebih_baik: Option<Better>,
    #[serde(default)]
    cara: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    judul: String,
    diminta: String,
    #[serde(default)]
    ringkasan: String,
    diharapkan: Vec<Criterion>,
    #[serde(default)]
    perubahan: Vec<String>,
    #[serde(default)]
    gambar: Vec<Image>,
    #[serde(default)]
    benchmark: Vec<Measure>,
    #[serde(default)]
    belum_dicek: Vec<String>,
    /// What the check removed or changed. Never taken from the agent.
    #[serde(default, skip_deserializing)]
    pub catatan: Vec<String>,
    /// The block that closes the agent's answer, made from this report.
    #[serde(default, skip_deserializing)]
    pub blok: String,
}

/// A code nobody else in the list has, stable because it is stored with the entry.
fn code(id: &str, taken: &[String]) -> String {
    let hex = id.replace('-', "").to_uppercase();
    (4..=hex.len())
        .flat_map(|len| (0..=hex.len() - len).map(move |at| (at, len)))
        .filter_map(|(at, len)| hex.get(at..at + len))
        .map(|part| format!("BKT-{part}"))
        .find(|c| !taken.contains(c))
        .unwrap_or_else(|| format!("BKT-{hex}"))
}
/// Fixed text that closes an answer, so a chat can be matched with its report.
fn block(code: &str, dir: &Path, r: &Report) -> String {
    let count = |o| r.diharapkan.iter().filter(|c| c.hasil == o).count();
    let mut out = format!("BUKTI {code}\n");
    for (n, c) in r.diharapkan.iter().enumerate() {
        let word = match c.hasil {
            Outcome::Lulus => "LULUS",
            Outcome::Gagal => "GAGAL",
            Outcome::Belum => "BELUM",
        };
        let text = c.kriteria.split_whitespace().collect::<Vec<_>>().join(" ");
        out += &format!("{}. {word} | {}\n", n + 1, clip(&text, 80));
    }
    out + &format!(
        "Total: {} lulus, {} gagal, {} belum\nScreenshot: {} | Benchmark: {}\nLaporan: {}",
        count(Outcome::Lulus),
        count(Outcome::Gagal),
        count(Outcome::Belum),
        r.gambar.len(),
        r.benchmark.len(),
        dir.join(REPORT).display()
    )
}
/// The code in the first line of such a block.
fn named(answer: &str) -> Option<&str> {
    answer.lines().rev().find_map(|l| {
        let l = l.trim_matches(|c: char| c.is_whitespace() || "*#`>_".contains(c));
        let code = l.strip_prefix("BUKTI ")?.trim();
        (code.starts_with("BKT-") && !code.contains(' ')).then_some(code)
    })
}

/// Standing instruction for the agent of one chat.
fn rules(dir: &Path, code: &str) -> String {
    let sample = Report {
        judul: String::new(),
        diminta: String::new(),
        ringkasan: String::new(),
        diharapkan: [
            ("Kriteria pertama, singkat", Outcome::Lulus),
            ("Kriteria kedua, singkat", Outcome::Belum),
        ]
        .map(|(text, hasil)| Criterion {
            kriteria: text.into(),
            hasil,
            bukti: String::new(),
        })
        .into(),
        perubahan: vec![],
        gambar: vec![],
        benchmark: vec![],
        belum_dicek: vec![],
        catatan: vec![],
        blok: String::new(),
    };
    let sample = block(code, dir, &sample);
    let edge = codex::edge().map_or(String::new(), |p| {
        format!(
            " Kalau tidak ada alat browser, Edge bisa memotret halaman: \"{}\" --headless=new --screenshot=<file.png> --window-size=1280,800 <url>.",
            p.display()
        )
    });
    format!(
        r#"MODE BUKTI AKTIF. Pengguna ingin memeriksa sendiri hasil kerjamu.
Bukti ini hanya milik percakapan ini. Jangan membaca atau mengubah folder bukti lain, walau proyeknya sama.
Setiap kali satu tugas selesai, sebelum jawaban terakhir, tulis laporan ke folder ini: {dir}
Untuk obrolan atau pertanyaan biasa, jangan tulis laporan. Tugas berikutnya di percakapan ini menimpa laporan lama.

Cara kerja:
1. Sebelum mengubah apa pun, tentukan hasil yang diharapkan. Kalau tampilan akan berubah, ambil screenshot "sebelum". Kalau kecepatan atau ukuran relevan, ukur angka awalnya.
2. Kerjakan tugasnya, lalu periksa setiap hasil yang diharapkan dengan benar-benar menjalankannya.
3. Simpan gambar PNG, JPG, atau WebP langsung di folder itu (maksimal 8, masing-masing di bawah 6 MB). Lihat gambarnya untuk memastikan isinya benar.{edge}
4. Terakhir, tulis {REPORT} (UTF-8) di folder itu dengan bentuk persis ini:
{{"judul":"Judul singkat","diminta":"Yang diminta pengguna","ringkasan":"Hasilnya dalam satu atau dua kalimat","diharapkan":[{{"kriteria":"Hasil yang seharusnya terjadi","hasil":"lulus","bukti":"Cara memeriksanya dan apa yang terlihat"}}],"perubahan":["Apa yang berubah bagi pengguna"],"gambar":[{{"file":"sebelum.png","judul":"Apa yang terlihat","tahap":"sebelum"}}],"benchmark":[{{"ukuran":"Waktu buka halaman","sebelum":3.1,"sesudah":1.2,"satuan":"detik","lebih_baik":"turun","cara":"Rata-rata 5 kali buka di komputer ini"}}],"belum_dicek":["Yang belum diperiksa dan alasannya"]}}
hasil hanya "lulus", "gagal", atau "belum". tahap hanya "sebelum", "sesudah", atau "hasil". Angka benchmark ditulis sebagai angka, dan sebelum boleh null. Daftar yang tidak berlaku dibiarkan kosong.
5. Tutup jawaban terakhirmu dengan blok ini, di dalam code block, sebagai bagian paling akhir. Bentuk dan urutan barisnya jangan diubah. Isinya harus sama dengan {REPORT}:
{sample}
Satu baris untuk setiap kriteria, dengan LULUS, GAGAL, atau BELUM. ID bukti ({code}) bisa berganti, jadi baca dulu {CODE} di folder itu setiap kali menulis blok, dan pakai isinya. Tanpa laporan, jangan menulis blok ini.

Aturan isi:
- Jangan pernah mengarang bukti, angka, atau screenshot. Yang tidak diperiksa ditulis "belum" dan masuk belum_dicek. Yang gagal ditulis "gagal".
- Pakai bahasa Indonesia sehari-hari yang mudah dipahami orang yang tidak membaca kode.
- Jangan tulis kata sandi, token, kunci API, atau data pribadi. Jangan memotret layar yang memuatnya.
- Jangan membuat PDF. Aplikasi yang membuatnya.
- Jangan menyalin laporan ini ke proyek pengguna."#,
        dir = dir.display()
    )
}
/// Codex replaces its developer instructions instead of adding to them.
fn has_own_rules(home: &Path, dir: &Path) -> bool {
    dir.ancestors()
        .map(|d| d.join(".codex").join("config.toml"))
        .chain([home.join("config.toml")])
        .filter_map(|p| fs::read_to_string(p).ok())
        .any(|t| {
            t.lines()
                .any(|l| l.trim_start().starts_with("developer_instructions"))
        })
}

impl Proof {
    pub fn load(base: &Path) -> Self {
        let root = base.join("bukti");
        let read = fs::read(root.join("daftar.json")).ok();
        let mut entries: Vec<Entry> = read
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        entries.retain(|e| store::valid_id(&e.id));
        // Evidence from earlier versions gets its code here. It follows from the ID, so it stays the same.
        let mut taken: Vec<_> = entries.iter().map(|e| e.code.clone()).collect();
        for e in entries.iter_mut().filter(|e| e.code.is_empty()) {
            e.code = code(&e.id, &taken);
            taken.push(e.code.clone());
        }
        Self {
            root,
            entries,
            open: HashMap::new(),
            busy: false,
            next: Instant::now(),
        }
    }
    fn save(&self) {
        let _ = store::write_file(&self.root.join("daftar.json"), &self.entries);
    }
    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .rfind(|e| !key.is_empty() && e.key == key)
    }
    fn dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }
    fn new_code(&self, id: &str) -> String {
        let taken: Vec<_> = self.entries.iter().map(|e| e.code.clone()).collect();
        code(id, &taken)
    }
    /// The folder an agent writes to, with its instructions and current code.
    fn prepare(&self, id: &str, code: &str) -> Result<String> {
        let dir = self.dir(id);
        fs::create_dir_all(&dir)?;
        let text = rules(&dir, code);
        fs::write(dir.join(RULES), &text)?;
        fs::write(dir.join(CODE), code)?;
        Ok(text)
    }
    /// Give an entry another folder, together with everything in it.
    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        fs::rename(self.dir(from), self.dir(to))?;
        let pdf = |id: &str| self.root.join("pdf").join(format!("{id}.pdf"));
        let moved = fs::rename(pdf(from), pdf(to)).is_ok();
        let file = pdf(to).to_string_lossy().into_owned();
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == from) {
            e.id = to.into();
            e.file = if moved { file } else { String::new() };
        }
        Ok(())
    }
    /// Command line options and an opening prompt for a chat with evidence.
    /// `key` is the conversation that continues, if any.
    pub fn start(
        &mut self,
        tab: &str,
        key: &str,
        want: Option<bool>,
        kind: Kind,
        home: &Path,
        folder: &Path,
    ) -> Result<(String, String)> {
        let known = self.entry(key).map(|e| e.id.clone());
        // Only a new chat can switch this on. An older one keeps what it started with.
        let id = match (known, want) {
            (Some(id), _) => id,
            (None, Some(pdf)) if key.is_empty() => {
                ensure!(store::valid_id(tab), "ID terminal tidak valid.");
                store::check_dir(&self.root)?;
                fs::create_dir_all(self.dir(tab))?;
                self.entries.retain(|e| e.id != tab);
                let code = self.new_code(tab);
                self.entries.push(Entry {
                    id: tab.into(),
                    code,
                    pdf,
                    ..Default::default()
                });
                self.save();
                tab.to_owned()
            }
            _ => return Ok(Default::default()),
        };
        let dir = self.dir(&id);
        let code = self.entries.iter().find(|e| e.id == id);
        let code = code.map(|e| e.code.clone()).unwrap_or_default();
        let text = self.prepare(&id, &code)?;
        self.open.insert(tab.into(), id);
        self.next = Instant::now();
        let ask = format!(
            "Baca {} dan ikuti selama percakapan ini. Belum ada tugas, jadi cukup balas: Mode bukti siap.",
            dir.join(RULES).display()
        );
        Ok(match kind {
            Kind::Agent(Agent::Claude, _) => (
                format!("--append-system-prompt {}", quote(&text)),
                String::new(),
            ),
            Kind::Codex if !has_own_rules(home, folder) => {
                let value = format!("developer_instructions={}", serde_json::to_string(&text)?);
                (format!("-c {}", quote(&value)), String::new())
            }
            // Antigravity has no such option. A continued conversation has read the file already.
            _ if key.is_empty() => (String::new(), ask),
            _ => Default::default(),
        })
    }
    pub fn link(&mut self, tab: &str, key: &str) {
        let Some(id) = self.open.get(tab).cloned() else {
            return;
        };
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else {
            return;
        };
        if e.key == key {
            return;
        }
        if e.key.is_empty() {
            e.key = key.into();
            return self.save();
        }
        // A report being checked keeps its folder. The next scan tries again.
        if !self.busy && self.switch(&id, key).is_ok() {
            self.save();
        }
    }
    /// The terminal moved to another conversation, for example with `/clear`. Its agent keeps
    /// writing to the same folder, so the earlier chat takes its evidence to a folder of its own.
    fn switch(&mut self, id: &str, key: &str) -> Result<()> {
        let pdf = self.entries.iter().any(|e| e.id == id && e.pdf);
        let kept = uuid::Uuid::new_v4().to_string();
        let back = self.entry(key).map(|e| e.id.clone());
        self.rename(id, &kept)?;
        let code = match back {
            // A conversation that had evidence before gets it back.
            Some(old) => {
                if let Err(e) = self.rename(&old, id) {
                    self.rename(&kept, id)?;
                    return Err(e);
                }
                let found = self.entries.iter().find(|e| e.id == id);
                found.map(|e| e.code.clone()).unwrap_or_default()
            }
            None => {
                let code = self.new_code(&uuid::Uuid::new_v4().to_string());
                self.entries.push(Entry {
                    id: id.into(),
                    code: code.clone(),
                    key: key.into(),
                    pdf,
                    ..Default::default()
                });
                code
            }
        };
        // A report written just before the switch is still checked, for the chat that wrote it.
        self.open.insert(kept.clone(), kept);
        self.prepare(id, &code).map(|_| ())
    }
    /// With several terminals in one folder the owner of a chat is uncertain. Its answer names the evidence.
    pub fn claim(&mut self, key: &str, answer: &str) {
        let Some(code) = named(answer) else { return };
        if self.entry(key).is_some() {
            return;
        }
        let mut free = self.entries.iter_mut();
        if let Some(e) = free.find(|e| e.key.is_empty() && e.code == code) {
            e.key = key.into();
            self.save();
        }
    }
    pub fn close(&mut self, open: impl Fn(&str) -> bool) {
        // A report written just before the terminal closed still counts.
        if !self.busy {
            let waiting: Vec<_> = self
                .entries
                .iter()
                .filter(|e| changed(&self.dir(&e.id), e.stamp).is_some())
                .map(|e| e.id.clone())
                .collect();
            self.open
                .retain(|tab, id| open(tab) || waiting.contains(id));
        }
    }
    pub fn deadline(&self, other: Instant) -> Instant {
        match self.open.is_empty() || self.busy {
            true => other,
            false => other.min(self.next),
        }
    }
    /// The next report that changed and has been quiet for a moment.
    pub fn job(&mut self) -> Option<Job> {
        if self.open.is_empty() || self.busy || Instant::now() < self.next {
            return None;
        }
        self.next = Instant::now() + Duration::from_secs(2);
        let found = self.entries.iter().find_map(|e| {
            let open = self.open.values().any(|id| *id == e.id);
            let stamp = changed(&self.dir(&e.id), e.stamp).filter(|_| open)?;
            (codex::now().saturating_sub(stamp.0) > 1500).then_some((e, stamp))
        });
        let (e, stamp) = found?;
        let job = self.task(e, stamp);
        self.busy = true;
        Some(job)
    }
    fn task(&self, e: &Entry, stamp: (u64, u64)) -> Job {
        Job {
            id: e.id.clone(),
            key: e.key.clone(),
            pdf: e.pdf,
            dir: self.dir(&e.id),
            out: self.root.join("pdf").join(format!("{}.pdf", e.id)),
            stamp,
        }
    }
    /// Make the PDF for an existing report, also when it was not asked for at the start.
    pub fn print(&self, key: &str) -> Result<Job> {
        let e = self
            .entry(key)
            .context("Belum ada bukti di percakapan ini.")?;
        let mut job = self.task(e, e.stamp);
        job.pdf = true;
        Ok(job)
    }
    /// Returns the title and a problem with the PDF, if the report could be read.
    pub fn finish(&mut self, done: Done) -> Option<(String, String)> {
        self.busy = false;
        let e = self.entries.iter_mut().find(|e| e.id == done.id)?;
        e.stamp = done.stamp;
        let result = match done.result {
            Ok((report, pdf)) => {
                e.at = codex::now();
                e.title = report.judul;
                e.error.clear();
                e.file.clear();
                let mut problem = String::new();
                match pdf {
                    Some(Ok(file)) => e.file = file.to_string_lossy().into(),
                    Some(Err(error)) => problem = error.to_string(),
                    None => (),
                }
                Some((e.title.clone(), problem))
            }
            Err(error) => {
                e.error = error.to_string();
                None
            }
        };
        self.save();
        result
    }
    /// Short facts per conversation. The report itself is read when it is shown.
    pub fn state(&self) -> Value {
        let mut rows = serde_json::Map::new();
        for e in &self.entries {
            let ready = json!({"code":e.code,"pdf":e.pdf,"at":e.at,"title":e.title,"error":e.error,
                "file":!e.file.is_empty() && Path::new(&e.file).is_file()});
            if !e.key.is_empty() {
                rows.insert(e.key.clone(), ready);
                continue;
            }
            // Not matched with a conversation yet, but its terminal is known.
            for (tab, _) in self.open.iter().filter(|(_, id)| **id == e.id) {
                rows.insert(format!("tab:{tab}"), ready.clone());
            }
        }
        Value::Object(rows)
    }
    pub fn report(&self, key: &str) -> Result<Report> {
        let e = self
            .entry(key)
            .context("Belum ada bukti di percakapan ini.")?;
        let dir = self.dir(&e.id);
        let mut report = read(&dir)?;
        report.blok = block(&e.code, &dir, &report);
        Ok(report)
    }
    pub fn folder(&self, key: &str) -> Result<PathBuf> {
        let e = self
            .entry(key)
            .context("Belum ada bukti di percakapan ini.")?;
        Ok(self.dir(&e.id))
    }
    pub fn pdf(&self, key: &str) -> Option<PathBuf> {
        let file = PathBuf::from(&self.entry(key)?.file);
        (file.starts_with(&self.root) && file.is_file()).then_some(file)
    }
}
fn changed(dir: &Path, old: (u64, u64)) -> Option<(u64, u64)> {
    let m = fs::symlink_metadata(dir.join(REPORT)).ok()?;
    let at = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let stamp = (at.as_millis() as u64, m.len());
    (stamp != old).then_some(stamp)
}
pub fn run(job: Job) -> Done {
    let result = read(&job.dir).map(|report| {
        let pdf = job.pdf.then(|| print(&job.dir, &report, &job.out));
        (report, pdf)
    });
    Done {
        id: job.id,
        key: job.key,
        stamp: job.stamp,
        result,
    }
}

fn plain_file(path: &Path) -> bool {
    // Links and other reparse points could lead out of the folder.
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
}
/// Read an image only if it is a real picture directly inside the folder.
pub fn image(dir: &Path, name: &str) -> Result<(&'static str, Vec<u8>)> {
    let safe = !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " ._()-".contains(c));
    ensure!(safe, "Nama gambar tidak diizinkan.");
    let path = dir.join(name);
    ensure!(plain_file(&path), "Gambarnya tidak ada.");
    let home = fs::canonicalize(dir)?;
    ensure!(
        fs::canonicalize(&path)?.parent() == Some(&home),
        "Gambarnya di luar folder bukti."
    );
    let mut bytes = Vec::new();
    fs::File::open(&path)?
        .take(MAX_IMAGE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_IMAGE,
        "Gambarnya lebih dari 6 MB."
    );
    let kind = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] if bytes.len() > 24 => {
            let side = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
            let fits = |n: u32| (1..=10_000).contains(&n);
            ensure!(
                fits(side(16)) && fits(side(20)),
                "Ukuran gambarnya tidak wajar."
            );
            "image/png"
        }
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        _ => bail!("Filenya bukan gambar PNG, JPG, atau WebP."),
    };
    Ok((kind, bytes))
}
pub fn data_url(dir: &Path, name: &str) -> Result<String> {
    let (kind, bytes) = image(dir, name)?;
    Ok(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}
fn tidy(text: &str, max: usize) -> String {
    let text: String = text
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .filter(|c| !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect();
    clip(&redact(text.trim()), max)
}
fn read(dir: &Path) -> Result<Report> {
    let path = dir.join(REPORT);
    ensure!(plain_file(&path), "Laporan bukti belum ada.");
    let mut bytes = Vec::new();
    fs::File::open(&path)?
        .take(MAX_REPORT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_REPORT,
        "Laporan bukti terlalu besar."
    );
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let mut r: Report = serde_json::from_slice(bytes)
        .context("Isi laporan bukti tidak sesuai format. Minta agen menulis ulang laporannya.")?;
    let mut notes = Vec::new();
    let mut cut = |name: &str, len: usize, max: usize| {
        if len > max {
            notes.push(format!("{name}: hanya {max} dari {len} yang ditampilkan."));
        }
    };
    cut("Syarat", r.diharapkan.len(), 30);
    cut("Perubahan", r.perubahan.len(), 20);
    cut("Gambar", r.gambar.len(), MAX_IMAGES);
    cut("Benchmark", r.benchmark.len(), 12);
    cut("Belum dicek", r.belum_dicek.len(), 20);
    r.judul = tidy(&r.judul, 120);
    r.diminta = tidy(&r.diminta, 800);
    r.ringkasan = tidy(&r.ringkasan, 800);
    ensure!(
        !r.judul.is_empty() && !r.diharapkan.is_empty(),
        "Laporan bukti tidak memuat judul atau hasil yang diharapkan."
    );
    r.diharapkan.truncate(30);
    for c in &mut r.diharapkan {
        c.kriteria = tidy(&c.kriteria, 300);
        c.bukti = tidy(&c.bukti, 500);
        // A pass without a way to check it is only a claim.
        if c.hasil == Outcome::Lulus && c.bukti.is_empty() {
            c.hasil = Outcome::Belum;
            c.bukti = "Agen menulis lulus tanpa menyebut buktinya.".into();
        }
    }
    r.diharapkan.retain(|c| !c.kriteria.is_empty());
    for list in [&mut r.perubahan, &mut r.belum_dicek] {
        list.truncate(20);
        list.iter_mut().for_each(|t| *t = tidy(t, 400));
        list.retain(|t| !t.is_empty());
    }
    r.gambar.truncate(MAX_IMAGES);
    r.gambar.retain_mut(|g| {
        g.judul = tidy(&g.judul, 160);
        let problem = image(dir, &g.file).err();
        if let Some(e) = &problem {
            notes.push(format!("Gambar {} dilewati. {e}", tidy(&g.file, 60)));
        }
        problem.is_none()
    });
    r.benchmark.truncate(12);
    r.benchmark
        .retain(|m| m.sesudah.is_finite() && m.sebelum.is_none_or(f64::is_finite));
    for m in &mut r.benchmark {
        m.ukuran = tidy(&m.ukuran, 120);
        m.satuan = tidy(&m.satuan, 20);
        m.cara = tidy(&m.cara, 300);
    }
    r.catatan = notes;
    Ok(r)
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}
fn number(n: f64) -> String {
    let text = format!("{n:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    let tail = if rest.is_empty() {
        String::new()
    } else {
        format!(",{rest}")
    };
    format!("{sign}{out}{tail}")
}
/// Difference in plain words, only when the numbers allow it.
fn change(m: &Measure) -> Option<String> {
    let old = m.sebelum.filter(|v| *v > 0.0)?;
    let part = (m.sesudah - old) / old * 100.0;
    if part.abs() < 1.0 {
        return Some("Hampir sama".into());
    }
    let word = if part < 0.0 { "Turun" } else { "Naik" };
    let good = m.lebih_baik.map(|b| (b == Better::Turun) == (part < 0.0));
    let tone = match good {
        Some(true) => ", lebih baik",
        Some(false) => ", lebih buruk",
        None => "",
    };
    Some(format!("{word} {}%{tone}", number(part.abs().round())))
}
fn html(dir: &Path, r: &Report) -> String {
    let count = |o| r.diharapkan.iter().filter(|c| c.hasil == o).count();
    let (pass, fail, open) = (
        count(Outcome::Lulus),
        count(Outcome::Gagal),
        count(Outcome::Belum),
    );
    let mut verdict = format!("{pass} dari {} terpenuhi", r.diharapkan.len());
    if fail > 0 {
        verdict += &format!(", {fail} gagal");
    }
    if open > 0 {
        verdict += &format!(", {open} belum diperiksa");
    }
    let mut out = format!(
        "<!doctype html><html lang=\"id\"><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\"><title>{0}</title><style>{STYLE}</style><h1>{0}</h1>",
        escape(&r.judul)
    );
    if !r.ringkasan.is_empty() {
        out += &format!("<p class=\"lead\">{}</p>", escape(&r.ringkasan));
    }
    if !r.diminta.is_empty() {
        out += &format!("<h2>Yang diminta</h2><p>{}</p>", escape(&r.diminta));
    }
    out += &format!("<h2>Yang diharapkan <span>{verdict}</span></h2><table class=\"goals\">");
    for c in &r.diharapkan {
        let (class, word) = match c.hasil {
            Outcome::Lulus => ("ok", "Lulus"),
            Outcome::Gagal => ("no", "Gagal"),
            Outcome::Belum => ("open", "Belum"),
        };
        out += &format!(
            "<tr><td class=\"{class}\">{word}</td><td><b>{}</b><small>{}</small></td></tr>",
            escape(&c.kriteria),
            escape(&c.bukti)
        );
    }
    out += "</table>";
    let list = |title: &str, rows: &[String]| {
        if rows.is_empty() {
            return String::new();
        }
        let rows: String = rows
            .iter()
            .map(|t| format!("<li>{}</li>", escape(t)))
            .collect();
        format!("<section><h2>{title}</h2><ul>{rows}</ul></section>")
    };
    out += &list("Yang berubah", &r.perubahan);
    if !r.gambar.is_empty() {
        let pair = r.gambar.iter().any(|g| g.tahap == Stage::Sebelum)
            && r.gambar.iter().any(|g| g.tahap == Stage::Sesudah);
        out += &format!(
            "<h2>Buktinya di layar</h2><div class=\"shots{}\">",
            if pair { " pair" } else { "" }
        );
        for g in &r.gambar {
            let Ok(src) = data_url(dir, &g.file) else {
                continue;
            };
            let stage = match g.tahap {
                Stage::Sebelum => "Sebelum",
                Stage::Sesudah => "Sesudah",
                Stage::Hasil => "Hasil",
            };
            out += &format!(
                "<figure><img src=\"{src}\"><figcaption><b>{stage}</b> {}</figcaption></figure>",
                escape(&g.judul)
            );
        }
        out += "</div>";
    }
    if !r.benchmark.is_empty() {
        out += "<h2>Hasil pengukuran</h2>";
        for m in &r.benchmark {
            let top = m.sebelum.unwrap_or(0.0).max(m.sesudah);
            let bar = |name: &str, v: f64| {
                let width = if top > 0.0 {
                    (v / top * 100.0).max(0.5)
                } else {
                    0.5
                };
                format!(
                    "<div class=\"bar\"><span>{name}</span><i><u style=\"width:{width:.1}%\"></u></i><b>{} {}</b></div>",
                    number(v),
                    escape(&m.satuan)
                )
            };
            out += &format!(
                "<section class=\"measure\"><h3>{}{}</h3>{}{}<small>{}</small></section>",
                escape(&m.ukuran),
                change(m).map_or(String::new(), |t| format!(" <span>{t}</span>")),
                m.sebelum.map_or(String::new(), |v| bar("Sebelum", v)),
                bar("Sesudah", m.sesudah),
                match m.cara.as_str() {
                    "" => "Cara mengukurnya tidak ditulis.".into(),
                    t => format!("Cara mengukur: {}", escape(t)),
                }
            );
        }
    }
    out += &list("Yang belum diperiksa", &r.belum_dicek);
    out += &list("Catatan aplikasi", &r.catatan);
    out + "<footer>Isi laporan ini ditulis oleh agen AI. Super Terminal memeriksa bentuk laporan dan filenya, bukan kebenaran isinya.</footer></html>"
}
const STYLE: &str = "@page{size:A4;margin:16mm 17mm}*{box-sizing:border-box}body{font:10.5pt/1.5 'Segoe UI',sans-serif;color:#1b1b1d;margin:0;overflow-wrap:anywhere}h1{font-size:20pt;line-height:1.25;margin:0 0 6px}h2{font-size:12.5pt;margin:22px 0 6px;break-after:avoid}h2 span,h3 span{font-weight:400;font-size:10pt;color:#5c5c61;margin-left:6px}h3{font-size:10.5pt;margin:0 0 4px}p{margin:0 0 6px}.lead{font-size:12pt;color:#3a3a3e}ul{margin:0;padding-left:18px}li{margin:2px 0}small{display:block;font-size:9.5pt;color:#5c5c61}table{border-collapse:collapse;width:100%}td{border-top:1px solid #dcdcdf;padding:7px 0;vertical-align:top}tr,figure,.measure{break-inside:avoid}.goals td:first-child{width:62px;font-weight:600}.goals b{font-weight:600}.ok{color:#23703c}.no{color:#b03527}.open{color:#8a5a00}.shots{display:grid;gap:14px}.pair{grid-template-columns:1fr 1fr}figure{margin:0}img{max-width:100%;max-height:120mm;border:1px solid #dcdcdf;border-radius:4px;display:block}figcaption{font-size:9.5pt;color:#5c5c61;margin-top:4px}figcaption b{color:#1b1b1d}.measure{margin:10px 0 14px}.bar{display:grid;grid-template-columns:62px 1fr 110px;gap:10px;align-items:center;font-size:9.5pt}.bar i{height:9px;background:#eeeef0;border-radius:3px;overflow:hidden}.bar u{display:block;height:100%;background:#8e8e94}.bar+.bar u{background:#1b1b1d}footer{margin-top:26px;border-top:1px solid #dcdcdf;padding-top:8px;font-size:9pt;color:#5c5c61}";

/// Print with Edge. Its own empty profile keeps it apart from the user's browser.
fn print(dir: &Path, r: &Report, out: &Path) -> Result<PathBuf> {
    let edge =
        codex::edge().context("PDF belum bisa dibuat karena Microsoft Edge tidak ditemukan.")?;
    let home = out.parent().context("Folder PDF tidak valid.")?;
    fs::create_dir_all(home)?;
    let work = std::env::temp_dir().join(format!("st-bukti-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&work)?;
    let result = (|| {
        let (page, made) = (work.join("bukti.html"), work.join("bukti.pdf"));
        fs::write(&page, html(dir, r))?;
        let url = format!(
            "file:///{}",
            page.to_string_lossy()
                .replace('\\', "/")
                .replace(' ', "%20")
        );
        let mut child = Command::new(edge)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--no-first-run",
                "--disable-extensions",
                "--no-pdf-header-footer",
            ])
            .arg(format!("--user-data-dir={}", work.join("profil").display()))
            .arg(format!("--print-to-pdf={}", made.display()))
            .arg(url)
            .creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .context("PDF gagal dibuat. Microsoft Edge tidak bisa dijalankan.")?;
        let start = Instant::now();
        let mut size = 0;
        // Edge writes the file at the end, sometimes from another process.
        let ready = loop {
            thread::sleep(Duration::from_millis(200));
            let now = fs::metadata(&made).map_or(0, |m| m.len());
            if now > 0 && now == size {
                break true;
            }
            size = now;
            if start.elapsed() > Duration::from_secs(45) {
                break false;
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        ensure!(
            ready,
            "PDF gagal dibuat karena Microsoft Edge tidak selesai."
        );
        ensure!(
            fs::read(&made)?.starts_with(b"%PDF"),
            "PDF yang dibuat rusak."
        );
        fs::copy(&made, out).context("PDF gagal disimpan. Tutup dulu PDF yang sedang terbuka.")?;
        Ok(out.to_path_buf())
    })();
    for _ in 0..10 {
        if fs::remove_dir_all(&work).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{launcher::Action, store::tests::Scratch};

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    fn sample() -> Value {
        json!({"judul":"Filter kota","diminta":"Tambah filter","diharapkan":[
            {"kriteria":"Daftar tersaring","hasil":"lulus","bukti":"Dicoba di browser"}]})
    }
    fn put(dir: &Path, v: &Value) {
        fs::write(dir.join(REPORT), v.to_string()).unwrap();
    }
    #[test]
    fn reports_are_checked_and_doubtful_claims_are_marked() {
        let d = Scratch::new();
        assert!(read(&d.0).is_err());
        fs::write(d.0.join("ok.png"), STANDARD.decode(PNG).unwrap()).unwrap();
        fs::write(d.0.join("palsu.png"), "<svg onload=x>").unwrap();
        fs::write(d.0.parent().unwrap().join("luar.png"), "x").ok();
        let mut v = sample();
        let more = json!({"kriteria":"Cepat","hasil":"lulus","bukti":" "});
        v["diharapkan"].as_array_mut().unwrap().push(more);
        v["diminta"] = json!("Pakai password=rahasia123");
        v["catatan"] = json!(["dari agen"]);
        let names = [
            "ok.png",
            "palsu.png",
            "../luar.png",
            "C:\\luar.png",
            "ok.png:x",
            "tidak ada.png",
        ];
        v["gambar"] = names.map(|n| json!({"file":n,"tahap":"hasil"})).into();
        put(&d.0, &v);
        let r = read(&d.0).unwrap();
        assert_eq!(r.gambar.len(), 1);
        assert_eq!(r.catatan.len(), 5);
        assert_eq!(r.diharapkan[1].hasil, Outcome::Belum);
        assert!(!r.diminta.contains("rahasia123"));
        // Wrong types, unknown words, missing parts and oversized files are refused.
        for (key, bad) in [
            ("judul", json!(3)),
            ("judul", json!("")),
            ("diharapkan", json!([])),
            ("diharapkan", json!([{"kriteria":"x","hasil":"mungkin"}])),
            ("benchmark", json!([{"ukuran":"x","sesudah":"cepat"}])),
            ("ringkasan", json!("x".repeat(MAX_REPORT as usize))),
        ] {
            let mut v = sample();
            v[key] = bad;
            put(&d.0, &v);
            assert!(read(&d.0).is_err(), "{key}");
        }
    }
    #[test]
    fn report_text_cannot_become_markup() {
        let d = Scratch::new();
        let evil = "<script>alert(1)</script><img src=x onerror=\"y\">";
        let mut v = sample();
        for key in ["judul", "diminta", "ringkasan"] {
            v[key] = json!(evil);
        }
        v["perubahan"] = json!([evil]);
        v["belum_dicek"] = json!([evil]);
        v["diharapkan"] = json!([{"kriteria":evil,"hasil":"gagal","bukti":evil}]);
        v["benchmark"] = json!([{"ukuran":evil,"sebelum":1200.5,"sesudah":600,"satuan":evil,"lebih_baik":"turun","cara":evil}]);
        put(&d.0, &v);
        let page = html(&d.0, &read(&d.0).unwrap());
        assert!(!page.contains("<script") && !page.contains("<img"));
        assert!(page.contains("Turun 50%, lebih baik") && page.contains("1.200,5"));
    }
    #[test]
    fn only_new_chats_switch_it_on_and_they_keep_it() {
        let d = Scratch::new();
        let mut p = Proof::load(&d.0);
        let tab = uuid::Uuid::new_v4().to_string();
        let claude = Kind::Agent(Agent::Claude, Action::Start);
        let off = p.start(&tab, "", None, claude, &d.0, &d.0).unwrap();
        let old = p
            .start(&tab, "claude:lama", Some(true), claude, &d.0, &d.0)
            .unwrap();
        assert_eq!((off, old), Default::default());
        let (args, prompt) = p.start(&tab, "", Some(true), claude, &d.0, &d.0).unwrap();
        assert!(args.starts_with("--append-system-prompt \"MODE BUKTI") && prompt.is_empty());
        p.link(&tab, "claude:baru");
        let mut p = Proof::load(&d.0);
        let again = uuid::Uuid::new_v4().to_string();
        assert!(
            !p.start(&again, "claude:baru", None, claude, &d.0, &d.0)
                .unwrap()
                .0
                .is_empty()
        );
        assert_eq!(p.state()["claude:baru"]["pdf"], true);
        let codex = p
            .start(&tab, "", Some(false), Kind::Codex, &d.0, &d.0)
            .unwrap()
            .0;
        assert!(codex.starts_with("-c \"developer_instructions="));
        // The user's own Codex instructions stay in place.
        fs::write(d.0.join("config.toml"), "developer_instructions = \"x\"").unwrap();
        let (args, prompt) = p
            .start(&tab, "", Some(false), Kind::Codex, &d.0, &d.0)
            .unwrap();
        assert!(args.is_empty() && prompt.contains(RULES));
    }
    #[test]
    fn two_chats_in_one_folder_never_share_evidence() {
        let d = Scratch::new();
        let mut p = Proof::load(&d.0);
        let tab = || uuid::Uuid::new_v4().to_string();
        let (a, b) = (tab(), tab());
        let claude = Kind::Agent(Agent::Claude, Action::Start);
        for t in [&a, &b] {
            p.start(t, "", Some(false), claude, &d.0, &d.0).unwrap();
        }
        let codes = p.state();
        let code = |s: &Value, key: &str| s[key]["code"].as_str().unwrap().to_owned();
        let (one, two) = (
            code(&codes, &format!("tab:{a}")),
            code(&codes, &format!("tab:{b}")),
        );
        assert!(one != two && one.starts_with("BKT-") && one.len() == 8);
        // The first is matched by its terminal, the second only by its answer.
        p.link(&a, "codex:a");
        p.claim("codex:lain", "Belum ada blok. BKT-0000");
        p.claim("codex:a", &format!("```\nBUKTI {two}\n```"));
        assert_eq!(p.entry("codex:a").unwrap().code, one);
        p.claim(
            "codex:b",
            &format!("Beres.\n```\nBUKTI {two}\n1. LULUS | x\n```"),
        );
        p.claim("codex:c", &format!("BUKTI {two}"));
        assert!(p.entry("codex:lain").is_none() && p.entry("codex:c").is_none());
        for (t, title) in [(&a, "Satu"), (&b, "Dua")] {
            let mut v = sample();
            v["judul"] = json!(title);
            put(&p.dir(t), &v);
        }
        assert_eq!(p.report("codex:a").unwrap().judul, "Satu");
        assert_eq!(p.report("codex:b").unwrap().judul, "Dua");
        // `/clear`: the same terminal starts another chat and the first keeps its report.
        p.link(&a, "codex:baru");
        assert_eq!(p.report("codex:a").unwrap().judul, "Satu");
        assert!(p.report("codex:baru").is_err());
        let new = code(&p.state(), "codex:baru");
        assert!(new != one && new != two);
        assert_eq!(fs::read_to_string(p.dir(&a).join(CODE)).unwrap(), new);
        assert!(p.dir(&a).join(RULES).is_file());
        let mut v = sample();
        v["judul"] = json!("Tiga");
        put(&p.dir(&a), &v);
        // Back to the first chat, then restart.
        p.link(&a, "codex:a");
        let p = Proof::load(&d.0);
        for (key, title, id) in [
            ("codex:a", "Satu", &one),
            ("codex:b", "Dua", &two),
            ("codex:baru", "Tiga", &new),
        ] {
            assert_eq!(p.report(key).unwrap().judul, title);
            assert_eq!(&code(&p.state(), key), id);
        }
        assert_eq!(p.folder("codex:a").unwrap(), p.dir(&a));
    }
    #[test]
    fn evidence_from_earlier_versions_gets_a_stable_code() {
        let d = Scratch::new();
        let root = d.0.join("bukti");
        let ids = [
            "7f3a0000-0000-4000-8000-000000000001",
            "7f3a0000-0000-4000-8000-000000000002",
        ];
        for id in ids {
            fs::create_dir_all(root.join(id)).unwrap();
            put(&root.join(id), &sample());
        }
        let list = json!([{"id":ids[0],"key":"claude:a","at":5,"title":"Filter kota"},{"id":ids[1],"key":"claude:b"}]);
        fs::write(root.join("daftar.json"), list.to_string()).unwrap();
        let state = Proof::load(&d.0).state();
        assert_eq!(state["claude:a"]["code"], "BKT-7F3A");
        assert_ne!(state["claude:b"]["code"], "BKT-7F3A");
        assert_eq!(state, Proof::load(&d.0).state());
        assert_eq!(
            Proof::load(&d.0).report("claude:b").unwrap().judul,
            "Filter kota"
        );
    }
    #[test]
    fn the_block_has_one_fixed_form() {
        let d = Scratch::new();
        let mut v = sample();
        v["diharapkan"] = json!([
            {"kriteria":"Daftar\ntersaring","hasil":"lulus","bukti":"Dicoba"},
            {"kriteria":"Cepat","hasil":"lulus","bukti":""},
            {"kriteria":"Rapi","hasil":"gagal","bukti":"Terpotong"}]);
        v["benchmark"] = json!([{"ukuran":"x","sesudah":1}]);
        put(&d.0, &v);
        let text = block("BKT-7F3A", &d.0, &read(&d.0).unwrap());
        assert_eq!(
            text,
            format!(
                "BUKTI BKT-7F3A\n1. LULUS | Daftar tersaring\n2. BELUM | Cepat\n3. GAGAL | Rapi\nTotal: 1 lulus, 1 gagal, 1 belum\nScreenshot: 0 | Benchmark: 1\nLaporan: {}",
                d.0.join(REPORT).display()
            )
        );
        assert_eq!(named(&format!("Selesai.\n\n{text}")), Some("BKT-7F3A"));
        assert_eq!(named("**BUKTI BKT-7F3A**"), Some("BKT-7F3A"));
        assert_eq!(named("Lihat BUKTI BKT-7F3A tadi"), None);
        let rules = rules(&d.0, "BKT-7F3A");
        assert!(rules.contains("BUKTI BKT-7F3A\n1. LULUS | ") && rules.contains(CODE));
    }
    #[test]
    fn a_changed_report_is_read_once() {
        let d = Scratch::new();
        let mut p = Proof::load(&d.0);
        let tab = uuid::Uuid::new_v4().to_string();
        let kind = Kind::Agent(Agent::Claude, Action::Start);
        p.start(&tab, "", Some(false), kind, &d.0, &d.0).unwrap();
        p.link(&tab, "claude:a");
        put(&p.dir(&tab), &sample());
        assert!(p.job().is_none());
        thread::sleep(Duration::from_millis(1600));
        p.next = Instant::now();
        let done = run(p.job().unwrap());
        assert_eq!(
            p.finish(done).unwrap(),
            ("Filter kota".into(), String::new())
        );
        p.next = Instant::now();
        assert!(p.job().is_none());
        assert_eq!(p.state()["claude:a"]["title"], "Filter kota");
        p.close(|_| false);
        assert!(p.open.is_empty());
    }
    #[test]
    #[ignore = "Prints ST_PROOF_DIR to ST_PROOF_DIR/contoh.pdf with Edge"]
    fn live_pdf() {
        let dir = PathBuf::from(std::env::var_os("ST_PROOF_DIR").unwrap());
        let start = Instant::now();
        let r = read(&dir).unwrap();
        print(&dir, &r, &dir.join("contoh.pdf")).unwrap();
        println!(
            "{} ms, catatan {:?}",
            start.elapsed().as_millis(),
            r.catatan
        );
    }
    /// The exact options a new terminal would get, used once without a terminal.
    #[test]
    #[ignore = "Uses quota: one small task with Claude haiku, or one question to Codex"]
    fn live_agents_follow_the_rules() {
        let user = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let base = PathBuf::from(std::env::var_os("ST_PROOF_DIR").unwrap());
        let folder = base.join("proyek");
        fs::create_dir_all(&folder).unwrap();
        let page = "<!doctype html><title>Toko</title><h1>Toko Maju</h1><p>Total: 1200000</p>";
        fs::write(folder.join("index.html"), page).unwrap();
        let ask = |bin: PathBuf, args: String| {
            let mut out = Command::new(bin);
            out.raw_arg(args).current_dir(&folder);
            let out = out.stdin(std::process::Stdio::null()).output().unwrap();
            println!("{}", String::from_utf8_lossy(&out.stdout));
            println!("{}", String::from_utf8_lossy(&out.stderr));
        };
        let mut p = Proof::load(&base);
        let mut open = |kind, home: &Path| {
            let tab = uuid::Uuid::new_v4().to_string();
            let options = p.start(&tab, "", Some(true), kind, home, &folder).unwrap();
            (tab, options)
        };
        let question = quote(
            "Apakah mode bukti aktif di percakapan ini? Jawab ya atau tidak, lalu sebut nama file laporannya. Jangan membuat file apa pun.",
        );
        // Codex asks only when a signed-in home is given.
        if let Some(home) = std::env::var_os("ST_PROOF_CODEX").map(PathBuf::from) {
            let (_, (args, _)) = open(Kind::Codex, &home);
            unsafe { std::env::set_var("CODEX_HOME", &home) };
            return ask(
                codex::find().unwrap(),
                format!("{args} exec --skip-git-repo-check {question}"),
            );
        }
        let (tab, (args, _)) = open(
            Kind::Agent(Agent::Claude, Action::Start),
            &user.join(".claude"),
        );
        let task = quote(
            "Tampilkan total di index.html dengan format rupiah, yaitu Rp1.200.000, dan beri warna hijau.",
        );
        ask(
            Agent::Claude.find().unwrap(),
            format!("-p {task} --model haiku --dangerously-skip-permissions {args}"),
        );
        p.link(&tab, "claude:uji");
        thread::sleep(Duration::from_secs(2));
        p.next = Instant::now();
        let done = run(p.job().expect("tidak ada laporan"));
        assert_eq!(p.finish(done).unwrap().1, "");
        println!(
            "{}\n{}",
            json!(p.report("claude:uji").unwrap()),
            p.pdf("claude:uji").unwrap().display()
        );
    }
}
