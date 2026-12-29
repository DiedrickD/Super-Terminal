//! What Ctrl+V puts in a terminal: text, the locations of copied files, or an image.
//! Agents attach an image when its location is pasted, so a copied image is saved first.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, HGLOBAL},
        Graphics::{
            Gdi::{HBITMAP, HPALETTE},
            Imaging::*,
        },
        System::{Com::*, DataExchange::*, Memory::*},
        UI::Shell::{DragQueryFileW, HDROP},
    },
    core::w,
};

const BITMAP: u32 = 2;
const UNICODE_TEXT: u32 = 13;
const FILES: u32 = 15;
const MAX_TEXT: usize = 1048576;
const MAX_IMAGE: usize = 64 << 20;
const KEEP: Duration = Duration::from_secs(30 * 86400);

struct Open;
impl Open {
    /// Screenshot tools and clipboard history hold the clipboard briefly after every copy.
    fn new() -> Result<Self> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Self);
            }
            thread::sleep(Duration::from_millis(20));
        }
        anyhow::bail!("Clipboard sedang digunakan. Coba lagi.")
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

enum Content {
    Text(String),
    Files(Vec<String>),
    Png(Vec<u8>),
}

fn has(format: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}
fn data(format: u32) -> Result<HANDLE> {
    unsafe { GetClipboardData(format) }.context("Clipboard tidak bisa dibaca.")
}
fn bytes(format: u32, limit: usize) -> Result<Vec<u8>> {
    unsafe {
        let h = HGLOBAL(data(format)?.0);
        let size = GlobalSize(h);
        ensure!(
            size > 0 && size <= limit,
            "Isi clipboard terlalu besar untuk ditempel."
        );
        let ptr = GlobalLock(h).cast::<u8>();
        ensure!(!ptr.is_null(), "Clipboard tidak bisa dibaca.");
        let copy = std::slice::from_raw_parts(ptr, size).to_vec();
        let _ = GlobalUnlock(h);
        Ok(copy)
    }
}
fn text() -> Result<String> {
    let raw = bytes(UNICODE_TEXT, MAX_TEXT * 2 + 2)?;
    let (pairs, _) = raw.as_chunks::<2>();
    let words = pairs.iter().copied().map(u16::from_le_bytes);
    let words: Vec<u16> = words.take_while(|&v| v != 0).collect();
    let text = String::from_utf16_lossy(&words);
    ensure!(
        text.len() <= MAX_TEXT,
        "Teks terlalu panjang untuk ditempel."
    );
    Ok(text)
}
fn files() -> Result<Vec<String>> {
    let drop = HDROP(data(FILES)?.0);
    let count = unsafe { DragQueryFileW(drop, u32::MAX, None) };
    ensure!(count <= 100, "Terlalu banyak file untuk ditempel.");
    let name = |i| unsafe {
        let mut name = vec![0; DragQueryFileW(drop, i, None) as usize + 1];
        let size = DragQueryFileW(drop, i, Some(&mut name)) as usize;
        String::from_utf16_lossy(&name[..size])
    };
    Ok((0..count).map(name).collect())
}
/// Needs COM on this thread.
fn encode(image: HBITMAP) -> Result<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        // Many programs leave the alpha channel at zero, which would make the image invisible.
        let source =
            wic.CreateBitmapFromHBITMAP(image, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
        let stream = windows::Win32::UI::Shell::SHCreateMemStream(None)
            .context("Memori untuk gambar tidak tersedia.")?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.context("Gambar tidak bisa disimpan.")?;
        frame.Initialize(None)?;
        frame.WriteSource(&source, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut png = vec![0u8; size as usize];
        stream
            .Read(png.as_mut_ptr().cast(), size as u32, None)
            .ok()?;
        Ok(png)
    }
}
/// Office copies text together with a picture of it, so text goes first.
fn content() -> Result<Content> {
    let _open = Open::new()?;
    if has(FILES) {
        return files().map(Content::Files);
    }
    if has(UNICODE_TEXT) {
        return text().map(Content::Text);
    }
    let png = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if has(png)
        && let Ok(image) = bytes(png, MAX_IMAGE)
        && image.starts_with(b"\x89PNG\r\n\x1a\n")
    {
        return Ok(Content::Png(image));
    }
    ensure!(
        has(BITMAP),
        "Clipboard tidak berisi teks, gambar, atau file."
    );
    encode(HBITMAP(data(BITMAP)?.0)).map(Content::Png)
}

/// Old pasted images go away by themselves. Only files made here are touched.
fn clean(dir: &Path) {
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name();
        let name = name.to_string_lossy();
        let old = f
            .metadata()
            .ok()
            .filter(|m| m.is_file())
            .and_then(|m| m.modified().ok());
        let old = old.and_then(|t| SystemTime::now().duration_since(t).ok());
        if name.starts_with("gambar-") && name.ends_with(".png") && old.is_some_and(|a| a > KEEP) {
            let _ = fs::remove_file(f.path());
        }
    }
}
fn save(dir: &Path, png: &[u8]) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    clean(dir);
    let id = uuid::Uuid::new_v4().simple().to_string();
    let path = dir.join(format!("gambar-{}.png", &id[..12]));
    fs::write(&path, png).context("Gambar tidak bisa disimpan.")?;
    Ok(path)
}
fn quoted(path: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "\\/:._-~".contains(c);
    if path.chars().all(plain) {
        path.to_owned()
    } else {
        format!("\"{path}\"")
    }
}

/// Every item is pasted on its own: not every agent finds several locations in one paste.
pub fn read(dir: &Path) -> Result<Vec<String>> {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let result = content();
    if com.is_ok() {
        unsafe { CoUninitialize() };
    }
    Ok(match result? {
        Content::Text(text) => vec![text],
        Content::Files(list) => list.iter().map(|p| quoted(p)).collect(),
        Content::Png(png) => vec![quoted(&save(dir, &png)?.to_string_lossy())],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    use windows::Win32::{
        Graphics::Gdi::{CreateBitmap, DeleteObject},
        System::StationsAndDesktops::{CreateWindowStationW, SetProcessWindowStation},
    };

    fn bitmap() -> HBITMAP {
        let pixels = [0x00ff_8040u32; 6];
        unsafe { CreateBitmap(3, 2, 1, 32, Some(pixels.as_ptr().cast())) }
    }
    fn size(png: &[u8]) -> (u32, u32) {
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let n = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (n(16), n(20))
    }
    fn put(format: u32, raw: &[u8]) {
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, raw.len()).unwrap();
            let ptr = GlobalLock(h).cast::<u8>();
            std::ptr::copy_nonoverlapping(raw.as_ptr(), ptr, raw.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(format, Some(HANDLE(h.0))).unwrap();
        }
    }
    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn locations_with_spaces_are_quoted() {
        assert_eq!(quoted("C:\\a\\b-1.png"), "C:\\a\\b-1.png");
        assert_eq!(quoted("C:\\a b\\c.png"), "\"C:\\a b\\c.png\"");
        assert_eq!(quoted("C:\\a&b.png"), "\"C:\\a&b.png\"");
    }
    #[test]
    fn only_old_images_made_here_are_removed() {
        let tmp = Scratch::new();
        let old = SystemTime::now() - KEEP - Duration::from_secs(60);
        for name in ["gambar-lama.png", "foto.png"] {
            let f = fs::File::create(tmp.0.join(name)).unwrap();
            f.set_modified(old).unwrap();
        }
        let new = save(&tmp.0, b"x").unwrap();
        assert!(new.exists() && tmp.0.join("foto.png").exists());
        assert!(!tmp.0.join("gambar-lama.png").exists());
    }
    /// Run alone: a private window station gives this process its own clipboard, so the
    /// clipboard of the user is never touched.
    #[test]
    #[ignore]
    fn text_files_and_images_are_read() {
        let tmp = Scratch::new();
        unsafe {
            let station = CreateWindowStationW(None, 0, 0x37f, None).unwrap();
            SetProcessWindowStation(station).unwrap();
        }
        let fill = |set: &dyn Fn()| {
            let _open = Open::new().unwrap();
            unsafe { EmptyClipboard() }.unwrap();
            set();
        };
        let image = || unsafe {
            SetClipboardData(BITMAP, Some(HANDLE(bitmap().0))).unwrap();
        };
        fill(&|| ());
        assert!(read(&tmp.0).is_err());

        fill(&|| put(UNICODE_TEXT, &utf16("C:\\a b\\ü.png\0")));
        assert_eq!(read(&tmp.0).unwrap(), ["C:\\a b\\ü.png"]);

        fill(&|| {
            put(UNICODE_TEXT, &utf16("sel\0"));
            image();
        });
        assert_eq!(read(&tmp.0).unwrap(), ["sel"]);

        fill(&|| {
            // DROPFILES: offset of the names, a point, and two flags. The last one says UTF-16.
            let mut raw: Vec<u8> = [20u32, 0, 0, 0, 1]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            raw.extend(utf16("C:\\satu.png\0C:\\dua kata.pdf\0\0"));
            put(FILES, &raw);
        });
        assert_eq!(
            read(&tmp.0).unwrap(),
            ["C:\\satu.png", "\"C:\\dua kata.pdf\""]
        );

        fill(&image);
        let list = read(&tmp.0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(size(&fs::read(list[0].trim_matches('"')).unwrap()), (3, 2));
    }
    #[test]
    fn a_bitmap_becomes_a_png() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let image = bitmap();
            assert_eq!(size(&encode(image).unwrap()), (3, 2));
            let _ = DeleteObject(image.into());
        }
    }
}
