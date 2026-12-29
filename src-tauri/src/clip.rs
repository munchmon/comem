use crate::db::{Db, Payload};
use arboard::{Clipboard, ImageData};
use base64::Engine;
use clipboard_master::{CallbackResult, ClipboardHandler, Master};
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

/// 이보다 큰 텍스트는 저장하지 않는다.
const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;
const THUMB_SIZE: u32 = 320;

pub type Shared<T> = Arc<Mutex<T>>;

fn hash_of(kind: &str, bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    kind.hash(&mut h);
    bytes.hash(&mut h);
    format!("{:016x}{:08x}", h.finish(), bytes.len())
}

fn encode_png(img: &RgbaImage) -> image::ImageResult<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png)?;
    Ok(buf.into_inner())
}

/// 지금 앞에 있는 앱 이름과 실행 파일 경로. copymem 자신이면 None (팝업에서 복사한 경우).
fn foreground_app() -> Option<(String, std::path::PathBuf)> {
    let w = active_win_pos_rs::get_active_window().ok()?;
    (w.process_id != std::process::id() as u64 && !w.app_name.is_empty())
        .then_some((w.app_name, w.process_path))
}

/// 실행 파일 아이콘을 PNG data URL로. 아이콘을 못 꺼내면 None.
#[cfg(windows)]
fn exe_icon(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    // 카드 아이콘은 18px. 고해상도 화면에서도 선명하게 32px로 꺼낸다
    const SIZE: u32 = 32;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut icon = std::ptr::null_mut();
        if SHDefExtractIconW(wide.as_ptr(), 0, 0, &mut icon, std::ptr::null_mut(), SIZE) != 0 || icon.is_null() {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        let ok = GetIconInfo(icon, &mut info) != 0;
        DestroyIcon(icon);
        if !ok {
            return None;
        }
        let mut bm: BITMAP = std::mem::zeroed();
        let has_color = !info.hbmColor.is_null()
            && GetObjectW(info.hbmColor, size_of::<BITMAP>() as i32, (&mut bm as *mut BITMAP).cast()) != 0;
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        let mut px = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
        let mut lines = 0;
        if has_color && !px.is_empty() {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // 위에서 아래로
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let dc = GetDC(std::ptr::null_mut());
            lines = GetDIBits(dc, info.hbmColor, 0, h as u32, px.as_mut_ptr().cast(), &mut bmi, DIB_RGB_COLORS);
            ReleaseDC(std::ptr::null_mut(), dc);
        }
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        DeleteObject(info.hbmMask);
        if lines == 0 {
            return None;
        }
        // BGRA → RGBA. 알파가 전부 0인 옛 아이콘은 불투명으로
        let opaque = px.chunks_exact(4).all(|p| p[3] == 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if opaque {
                p[3] = 255;
            }
        }
        let png = encode_png(&RgbaImage::from_raw(w as u32, h as u32, px)?).ok()?;
        Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
    }
}

#[cfg(not(windows))]
fn exe_icon(_path: &Path) -> Option<String> {
    None
}

/// 지금 실행 중인 프로그램들의 (앱 이름, 실행 파일). 이름은 active-win-pos-rs와 같은 방식
/// (파일 설명, 없으면 파일 이름)이라 저장된 출처 이름과 맞춰 볼 수 있다.
#[cfg(windows)]
fn running_apps() -> Vec<(String, std::path::PathBuf)> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::EnumProcesses;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let mut pids = vec![0u32; 4096];
    let mut bytes = 0u32;
    if unsafe { EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut bytes) } == 0 {
        return Vec::new();
    }
    pids.truncate(bytes as usize / 4);
    let mut paths = std::collections::BTreeSet::new();
    for pid in pids {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                paths.insert(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf[..len as usize])));
            }
            CloseHandle(h);
        }
    }
    paths
        .into_iter()
        .map(|p| {
            let name = file_description(&p).filter(|d| !d.is_empty()).unwrap_or_else(|| {
                p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
            });
            (name, p)
        })
        .collect()
}

#[cfg(not(windows))]
fn running_apps() -> Vec<(String, std::path::PathBuf)> {
    Vec::new()
}

/// 실행 파일 버전 정보의 FileDescription (첫 번째 언어)
#[cfg(windows)]
fn file_description(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(wide.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut info = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, size, info.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |key: String| {
            let key: Vec<u16> = key.encode_utf16().chain([0]).collect();
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            (VerQueryValueW(info.as_ptr().cast(), key.as_ptr(), &mut ptr, &mut len) != 0 && !ptr.is_null())
                .then_some((ptr as *const u16, len as usize))
        };
        let (lang, len) = query("\\VarFileInfo\\Translation".into())?;
        if len < 4 {
            return None;
        }
        let key = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *lang, *lang.add(1));
        let (desc, len) = query(key)?;
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(desc, len)).trim_matches('\0').to_owned())
    }
}

/// 아이콘이 없는 예전 출처 앱을 지금 실행 중인 프로그램에서 찾아 아이콘을 채운다.
/// 팝업을 열 때마다 백그라운드에서 돈다. 실행 중이 아닌 앱은 다음 기회에.
pub fn backfill_icons(app: AppHandle, db: Shared<Db>) {
    std::thread::spawn(move || {
        let mut missing = db.lock().unwrap().sources_without_icon().unwrap_or_default();
        if missing.is_empty() {
            return;
        }
        let mut found = false;
        for (name, path) in running_apps() {
            if !missing.remove(&name) {
                continue;
            }
            let icon = exe_icon(&path);
            found |= icon.is_some();
            let _ = db.lock().unwrap().set_app_icon(&name, icon.as_deref());
        }
        if found {
            let _ = app.emit("history-changed", ());
        }
    });
}

/// 바로 전 클립보드 내용과 다르면 true. 지금 내용을 기억해 둔다.
fn remember(last: &mut Option<String>, hash: &str) -> bool {
    let changed = last.as_deref() != Some(hash);
    *last = Some(hash.to_string());
    changed
}

/// 현재 클립보드 내용을 읽어 기록에 넣고, 해당 항목의 id를 돌려준다.
/// PowerPoint 등 Office는 붙여넣을 때마다 같은 내용을 클립보드에 다시 올린다.
/// 바로 전과 같은 내용이면 기록도 알림도 하지 않는다 (skip이면 내용만 기억한다).
fn capture(clipboard: &Shared<Clipboard>, db: &Shared<Db>, last: &mut Option<String>, skip: bool) -> Option<i64> {
    let app = foreground_app();
    if let Some((name, path)) = &app {
        // 앱마다 처음 한 번만 아이콘을 꺼내 둔다
        let db = db.lock().unwrap();
        if !db.has_app_icon(name) {
            let _ = db.set_app_icon(name, exe_icon(path).as_deref());
        }
    }
    let source = app.as_ref().map(|(name, _)| name.as_str());
    let mut cb = clipboard.lock().unwrap();

    if let Ok(text) = cb.get_text() {
        if text.trim().is_empty() || text.len() > MAX_TEXT_BYTES {
            return None;
        }
        let hash = hash_of("text", text.as_bytes());
        if !remember(last, &hash) || skip {
            return None;
        }
        let db = db.lock().unwrap();
        return match db.bump_if_exists(&hash, source).ok()? {
            Some(id) => Some(id),
            None => db.insert_text(&hash, &text, source).ok(),
        };
    }

    if let Ok(img) = cb.get_image() {
        drop(cb);
        let hash = hash_of("image", &img.bytes);
        if !remember(last, &hash) || skip {
            return None;
        }
        let db = db.lock().unwrap();
        if let Some(id) = db.bump_if_exists(&hash, source).ok()? {
            return Some(id);
        }
        let Some(rgba) =
            RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
        else {
            return None;
        };
        let thumb = image::DynamicImage::ImageRgba8(rgba.clone())
            .resize(THUMB_SIZE, THUMB_SIZE, FilterType::Triangle)
            .to_rgba8();
        let (Ok(full_png), Ok(thumb_png)) = (encode_png(&rgba), encode_png(&thumb)) else {
            return None;
        };
        let thumb_url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(thumb_png)
        );
        let id = db
            .insert_image(&hash, &thumb_url, rgba.width() as i64, rgba.height() as i64, source)
            .ok()?;
        let _ = std::fs::write(db.image_path(id), full_png);
        return Some(id);
    }
    None
}

struct Handler {
    app: AppHandle,
    clipboard: Shared<Clipboard>,
    db: Shared<Db>,
    /// 바로 전 클립보드 내용의 해시
    last_hash: Option<String>,
}

impl ClipboardHandler for Handler {
    fn on_clipboard_change(&mut self) -> CallbackResult {
        // copymem이 올린 것도 내용은 읽어 기억해야, 붙여넣을 때 다시 올라오는 같은 내용을 알아본다
        let skip = crate::take_skip_capture(&self.app);
        if let Some(id) = capture(&self.clipboard, &self.db, &mut self.last_hash, skip) {
            let _ = self.app.emit("history-changed", ());
            crate::on_captured(&self.app, id);
        }
        CallbackResult::Next
    }

    fn on_clipboard_error(&mut self, _error: std::io::Error) -> CallbackResult {
        CallbackResult::Next
    }
}

/// 백그라운드 스레드에서 클립보드 변경을 감시한다.
pub fn start_watcher(app: AppHandle, clipboard: Shared<Clipboard>, db: Shared<Db>) {
    std::thread::spawn(move || {
        let handler = Handler { app, clipboard, db, last_hash: None };
        match Master::new(handler) {
            Ok(mut master) => {
                let _ = master.run();
            }
            Err(e) => eprintln!("clipboard watcher failed: {e}"),
        }
    });
}

/// 기록 항목을 시스템 클립보드에 다시 올린다.
pub fn put(clipboard: &Shared<Clipboard>, payload: Payload) -> Result<(), String> {
    match payload {
        Payload::Text(text) => clipboard.lock().unwrap().set_text(text).map_err(|e| e.to_string()),
        Payload::Image { png_path } => put_image(clipboard, load_png(&png_path)?),
    }
}

/// HTML(글·이미지를 함께 담음)과, HTML을 못 받는 곳을 위한 텍스트를 함께 올린다.
pub fn put_html(clipboard: &Shared<Clipboard>, html: &str, plain: &str) -> Result<(), String> {
    clipboard.lock().unwrap().set_html(html, Some(plain)).map_err(|e| e.to_string())
}

pub fn put_image(clipboard: &Shared<Clipboard>, img: RgbaImage) -> Result<(), String> {
    clipboard
        .lock()
        .unwrap()
        .set_image(ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: Cow::Owned(img.into_raw()),
        })
        .map_err(|e| e.to_string())
}

fn load_png(path: &Path) -> Result<RgbaImage, String> {
    image::open(path)
        .map(|i| i.to_rgba8())
        .map_err(|e| format!("이미지를 열 수 없습니다: {e}"))
}

#[cfg(test)]
mod tests {
    /// 실행 중인 프로그램 이름과 아이콘 추출 여부: cargo test running_apps -- --ignored --nocapture
    #[test]
    #[ignore]
    fn running_apps_have_icons() {
        let apps = super::running_apps();
        assert!(!apps.is_empty());
        for (name, path) in &apps {
            println!("{name}\t{}\t{}", super::exe_icon(path).is_some(), path.display());
        }
    }
}
