mod clip;
mod db;
mod ocr;

use arboard::Clipboard;
use base64::Engine;
use clip::Shared;
use db::{Db, ItemView, Payload};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicI64, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

struct AppState {
    db: Shared<Db>,
    clipboard: Shared<Clipboard>,
    /// 설정 화면의 값 전체 (get_settings 와 같은 모양)
    settings: Mutex<Value>,
    /// 앱이 직접 클립보드를 바꾼 직후에는 알림을 띄우지 않는다 (밀리초 시각).
    quiet_until: AtomicI64,
    /// 진행 중인 순차 붙여넣기
    queue: Mutex<Option<Queue>>,
    /// 팝업 밖에서 마지막으로 클릭한 창 (Windows HWND). 항상 위에 고정 모드에서 붙여넣을 곳.
    last_target: AtomicIsize,
    /// 이 시각 전에 일어난 클립보드 변경 한 번은 기록하지 않는다 (밀리초 시각, 0이면 없음).
    /// copymem에서 붙여넣은 항목이 맨 위로 올라가 목록 순서가 바뀌지 않게 한다.
    skip_capture_until: AtomicI64,
    toast: Mutex<ToastState>,
}

/// 토스트 창은 필요할 때만 만든다 (알림을 꺼 두면 평소에는 창이 없다).
/// 창이 막 만들어져 페이지가 아직 안 열렸으면 보낼 이벤트를 모아 두었다가 toast_ready 때 넘긴다.
#[derive(Default)]
struct ToastState {
    /// 페이지가 열려 이벤트를 받을 수 있음
    ready: bool,
    /// 아직 못 보낸 이벤트 (이름, 내용)
    pending: Vec<(&'static str, Value)>,
    /// 페이지가 열리면 띄울 모서리
    show_corner: Option<String>,
}

/// 클립보드 감시 스레드가 기록하기 전에 묻는다. 한 번 쓰면 사라진다.
pub(crate) fn take_skip_capture(app: &AppHandle) -> bool {
    now_ms() < app.state::<AppState>().skip_capture_until.swap(0, Ordering::Relaxed)
}

/// copymem이 클립보드에 항목을 올리기 직전에 부른다.
fn before_put(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.quiet_until.store(now_ms() + 1500, Ordering::Relaxed);
    state.skip_capture_until.store(now_ms() + 1000, Ordering::Relaxed);
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------- 창 표시 ----------

/// 숨긴 창의 웹뷰는 메모리를 덜 쓰게 하고(WebView2가 캐시·그려 둔 이미지를 비움), 다시 띄우면 되돌린다.
#[cfg(windows)]
fn webview_memory(win: &tauri::WebviewWindow, low: bool) {
    let _ = win.with_webview(move |w| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        };
        use windows_core::Interface;
        // 창을 숨겨도 웹뷰는 보이는 것으로 남아 있어서 직접 알린다 (페이지의 document.hidden도 따라 바뀜)
        let _ = w.controller().SetIsVisible(!low);
        let Ok(core) = w.controller().CoreWebView2() else { return };
        let Ok(core) = core.cast::<ICoreWebView2_19>() else { return };
        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        let _ = core.SetMemoryUsageTargetLevel(level);
    });
}
#[cfg(not(windows))]
fn webview_memory(_: &tauri::WebviewWindow, _: bool) {}

/// 단축키·트레이로 팝업을 연다. 이미 열려 있으면 자리는 그대로 두고 앞으로만 가져온다.
/// 팝업은 닫기 버튼으로만 닫힌다.
fn show_popup(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else { return };
    if win.is_visible().unwrap_or(false) {
        // Windows는 최소화된 창도 visible로 본다
        let _ = win.unminimize();
        let _ = win.set_focus();
        return;
    }
    // 열기 직전에 쓰던 창이 붙여넣을 곳이다
    remember_target(app);

    // 주 모니터(Windows 설정의 '주 디스플레이')의 오른쪽 아래(작업 표시줄 안쪽)에 띄운다.
    // 화면보다 높으면 화면에 맞춘다.
    if let Ok(Some(m)) = app.primary_monitor() {
        let scale = m.scale_factor();
        let area = m.work_area();
        let margin = (12.0 * scale) as i32;
        let mut size = win.outer_size().unwrap_or_default();
        if size.width == 0 {
            // 한 번도 띄운 적 없는 창은 크기가 0으로 읽힐 수 있다 (tauri.conf.json의 기본 크기)
            size = LogicalSize::new(440.0, 720.0).to_physical(scale);
        }
        let max_h = area.size.height.saturating_sub(2 * margin as u32);
        if size.height > max_h {
            size.height = max_h;
            let _ = win.set_size(size);
        }
        let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
        let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }

    webview_memory(&win, false);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("popup-shown", ());
    clip::backfill_icons(app.clone(), app.state::<AppState>().db.clone());
}

fn hide_popup(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
        webview_memory(&win, true);
    }
    // macOS는 앱 자체를 숨겨야 이전 앱으로 포커스가 돌아간다.
    #[cfg(target_os = "macos")]
    let _ = app.hide();
}

// ---------- 붙여넣을 창 ----------

/// 지금 앞에 있는 창이 copymem이 아니고 글을 받을 수 있는 보통 창이면 붙여넣을 곳으로 기억한다.
/// 팝업을 열 때, 그리고 팝업이 포커스를 잃을 때(다른 창을 클릭했을 때) 부른다.
/// 작업 표시줄·바탕화면·트레이·시작 메뉴는 기억하지 않는다 (거기에 붙여넣으면 아무 일도 안 일어남).
#[cfg(windows)]
fn remember_target(app: &AppHandle) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible};
    const SHELL: [&str; 8] = [
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Progman",
        "WorkerW",
        "NotifyIconOverflowWindow",
        "TopLevelWindowForOverflowXamlIsland",
        "Windows.UI.Core.CoreWindow",
        "XamlExplorerHostIslandWindow",
    ];
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) } == 0 {
        return;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == std::process::id() {
        return;
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    if SHELL.contains(&String::from_utf16_lossy(&buf[..len]).as_str()) {
        return;
    }
    app.state::<AppState>().last_target.store(hwnd as isize, Ordering::Relaxed);
}

/// 기억해 둔 창을 앞으로 가져온다 (최소화돼 있으면 되살림). 정말 앞으로 왔을 때만 true.
#[cfg(windows)]
fn focus_target(app: &AppHandle) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE};
    let hwnd = app.state::<AppState>().last_target.load(Ordering::Relaxed) as windows_sys::Win32::Foundation::HWND;
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return false;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
        GetForegroundWindow() == hwnd
    }
}

// 한계: 팝업을 둔 채 붙여넣기는 Windows만. 다른 OS는 팝업을 닫아 이전 창으로 돌아간 뒤 붙여넣는다.
#[cfg(not(windows))]
fn remember_target(_: &AppHandle) {}
#[cfg(not(windows))]
fn focus_target(_: &AppHandle) -> bool {
    false
}

/// 항목을 클립보드에 올린 다음 단계. 팝업은 닫지 않는다.
/// 붙여넣기면 마지막으로 쓰던 창으로 돌아가 붙여넣는다 (붙일 곳 클릭 → 항목 클릭 반복).
/// 붙여넣었으면 true. Windows: 돌아갈 창이 확실할 때만 붙여넣고, 아니면 복사만 한다 (팝업은 그대로).
/// 다른 OS: 팝업을 닫아 이전 창으로 돌아간 뒤 붙여넣는다.
fn after_put(app: &AppHandle, paste: bool) -> bool {
    if !paste {
        return false;
    }
    if cfg!(windows) {
        if !focus_target(app) {
            return false;
        }
    } else {
        hide_popup(app);
    }
    send_paste_keys(app);
    true
}

// ---------- 복사 알림 토스트 ----------

/// tauri.conf.json의 toast 창 크기와 같게 유지한다.
const TOAST_WIDTH: f64 = 360.0;
const TOAST_HEIGHT: f64 = 150.0;

/// 클립보드 감시 스레드가 새 복사를 기록할 때마다 부른다.
pub(crate) fn on_captured(app: &AppHandle, id: i64) {
    fetch_link_title(app, id);
    let state = app.state::<AppState>();
    let retention = state.settings.lock().unwrap()["retention"].as_str().unwrap_or_default().to_string();
    apply_retention(app, &retention);
    // "bottom-right" | "top-right" | "bottom-left" | "top-left" | "off"
    let corner = state.settings.lock().unwrap()["toast"].as_str().unwrap_or("bottom-right").to_string();
    if corner == "off" || now_ms() < state.quiet_until.load(Ordering::Relaxed) {
        return;
    }
    // 팝업을 쓰는 중이면 목록이 바로 바뀌므로 알림은 생략한다.
    // 팝업은 다른 곳을 클릭해도 열려 있으므로 '보이는지'가 아니라 '포커스가 있는지'로 본다.
    let popup_focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    if popup_focused {
        return;
    }
    let Ok(Some(item)) = state.db.lock().unwrap().get(id) else { return };
    show_toast(app, &corner);
    emit_toast(app, "toast", json!(item));
}

/// 토스트 창 (없으면 tauri.conf.json의 설정으로 만든다).
/// Windows에서는 메인 스레드에서 창을 만들면 멈추므로 다른 스레드에서 부른다.
fn toast_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(win) = app.get_webview_window("toast") {
        return Some(win);
    }
    let config = app.config().app.windows.iter().find(|w| w.label == "toast")?.clone();
    tauri::WebviewWindowBuilder::from_config(app, &config).ok()?.build().ok()
}

/// 토스트 창에 이벤트를 보낸다. 창이 열리는 중이면 모아 두고, 창이 없고 열 예정도 없으면 버린다.
fn emit_toast(app: &AppHandle, event: &'static str, payload: Value) {
    let state = app.state::<AppState>();
    let mut toast = state.toast.lock().unwrap();
    if toast.ready {
        drop(toast);
        let _ = app.emit_to("toast", event, payload);
    } else if toast.show_corner.is_some() || app.get_webview_window("toast").is_some() {
        toast.pending.push((event, payload));
    }
}

/// 토스트 페이지가 열려 이벤트를 받을 준비가 되면 부른다. 그동안 모아 둔 이벤트를 돌려준다.
#[tauri::command]
fn toast_ready(app: AppHandle, state: State<AppState>) -> Vec<Value> {
    let (events, corner) = {
        let mut toast = state.toast.lock().unwrap();
        toast.ready = true;
        (std::mem::take(&mut toast.pending), toast.show_corner.take())
    };
    match corner {
        Some(corner) => show_toast(&app, &corner),
        None => {
            if let Some(win) = app.get_webview_window("toast") {
                webview_memory(&win, true);
            }
        }
    }
    events.into_iter().map(|(event, payload)| json!({ "event": event, "payload": payload })).collect()
}

/// 알림이 꺼져 있고 순차 붙여넣기 중도 아니면 숨은 토스트 창을 없앤다.
fn drop_toast_if_unused(app: &AppHandle) {
    let state = app.state::<AppState>();
    let off = state.settings.lock().unwrap()["toast"].as_str().unwrap_or("off") == "off";
    if !off || state.queue.lock().unwrap().is_some() {
        return;
    }
    if let Some(win) = app.get_webview_window("toast") {
        if !win.is_visible().unwrap_or(false) {
            let _ = win.destroy();
        }
    }
}

/// 토스트 창을 주 모니터의 corner 모서리 (작업 표시줄 안쪽)에 띄운다.
fn show_toast(app: &AppHandle, corner: &str) {
    let ready = app.state::<AppState>().toast.lock().unwrap().ready;
    let toast = app.get_webview_window("toast").filter(|_| ready);
    let Some(toast) = toast else {
        // 창이 없거나 열리는 중: 페이지가 열리면(toast_ready) 띄운다
        app.state::<AppState>().toast.lock().unwrap().show_corner = Some(corner.to_string());
        if app.get_webview_window("toast").is_none() {
            let app = app.clone();
            std::thread::spawn(move || {
                let _ = toast_window(&app);
            });
        }
        return;
    };
    // 팝업과 같이 주 모니터에 띄운다
    if let Ok(Some(m)) = app.primary_monitor() {
        place_toast(&toast, &m, corner);
    }
    // 창 설정 focusable: false (WS_EX_NOACTIVATE) 라서 띄워도 쓰던 창의 포커스를 뺏지 않는다.
    // 태그 입력하느라 포커스를 허용했던 창은 새로 띄우기 전에 되돌린다. 이미 떠 있으면 건드리지 않는다.
    if !toast.is_visible().unwrap_or(false) {
        let _ = toast.set_focusable(false);
        webview_memory(&toast, false);
        let _ = toast.show();
    }
}

/// 토스트를 화면 모서리(작업 표시줄 안쪽)에 놓는다.
fn place_toast(toast: &tauri::WebviewWindow, m: &tauri::Monitor, corner: &str) {
    // 한 번도 띄운 적 없는 창은 크기가 0으로 읽히므로 설정값으로 계산한다.
    let size = LogicalSize::new(TOAST_WIDTH, TOAST_HEIGHT).to_physical::<i32>(m.scale_factor());
    let area = m.work_area();
    let margin = (16.0 * m.scale_factor()) as i32;
    let x = if corner.ends_with("left") {
        area.position.x + margin
    } else {
        area.position.x + area.size.width as i32 - size.width - margin
    };
    let y = if corner.starts_with("top") {
        area.position.y + margin
    } else {
        area.position.y + area.size.height as i32 - size.height - margin
    };
    let _ = toast.set_position(PhysicalPosition::new(x, y));
}

/// 토스트의 '열기' 버튼: copymem 팝업을 연다.
#[tauri::command]
fn open_main(app: AppHandle) {
    show_popup(&app);
}

// ---------- 링크 미리보기 ----------

/// 제목이 아직 없는 링크면 (설정이 켜져 있을 때) 페이지 제목을 가져와 저장한다.
fn fetch_link_title(app: &AppHandle, id: i64) {
    let state = app.state::<AppState>();
    if state.settings.lock().unwrap()["linkPreview"] != json!(true) {
        return;
    }
    let Ok(Some(item)) = state.db.lock().unwrap().get(id) else { return };
    let Some(link) = item.link.filter(|l| l.title.is_none()) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(title) = page_title(&link.url) else { return };
        let state = app.state::<AppState>();
        if state.db.lock().unwrap().set_link_title(id, &title).is_ok() {
            let _ = app.emit("history-changed", ());
        }
    });
}

/// 페이지 앞부분만 받아 <title>을 꺼낸다.
/// 한계: UTF-8 페이지만 제대로 읽는다. EUC-KR 같은 옛 인코딩 사이트가 많으면 charset을 보고 변환.
fn page_title(url: &str) -> Option<String> {
    use std::io::Read;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let mut res = agent
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (copymem link preview)")
        .call()
        .ok()?;
    let mut buf = Vec::new();
    res.body_mut().as_reader().take(512 * 1024).read_to_end(&mut buf).ok()?;
    let html = String::from_utf8_lossy(&buf);
    // ASCII만 소문자로 바꾸므로 위치가 원문과 같다
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = open + lower[open..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    let title = html[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&amp;", "&");
    (!title.is_empty()).then(|| title.chars().take(200).collect())
}

/// 붙여넣기 키(Ctrl+V / Cmd+V)를 보낸다. 메인 스레드에서 불러야 한다.
fn press_paste() {
    let Ok(mut enigo) = Enigo::new(&Settings::default()) else { return };
    #[cfg(target_os = "macos")]
    let (modifier, v) = (Key::Meta, Key::Other(9)); // kVK_ANSI_V
    #[cfg(not(target_os = "macos"))]
    let (modifier, v) = (Key::Control, Key::Unicode('v'));
    let _ = enigo.key(modifier, Direction::Press);
    let _ = enigo.key(v, Direction::Click);
    let _ = enigo.key(modifier, Direction::Release);
}

/// 포커스가 원래 창으로 돌아간 뒤 붙여넣기 키를 보낸다.
fn send_paste_keys(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let _ = app.run_on_main_thread(press_paste);
    });
}

// ---------- 합쳐 / 순차 붙여넣기 ----------

#[cfg(target_os = "macos")]
const PASTE_KEYS: &str = "Cmd+V";
#[cfg(not(target_os = "macos"))]
const PASTE_KEYS: &str = "Ctrl+V";

fn paste_shortcut() -> Shortcut {
    PASTE_KEYS.parse().expect("붙여넣기 단축키")
}

/// 순차 붙여넣기: 선택한 항목들과 다음에 붙여넣을 순서
struct Queue {
    ids: Vec<i64>,
    index: usize,
}

fn preview_line(state: &AppState, id: i64) -> String {
    match state.db.lock().unwrap().get(id) {
        Ok(Some(item)) if item.kind == "image" => "이미지".into(),
        Ok(Some(item)) => {
            let text = item.link.and_then(|l| l.title).unwrap_or(item.preview);
            text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string()
        }
        _ => String::new(),
    }
}

/// 토스트 창에 진행 상태를 보낸다. 끝났으면 null.
fn emit_queue(app: &AppHandle) {
    let state = app.state::<AppState>();
    let progress = state.queue.lock().unwrap().as_ref().map(|q| (q.index, q.ids.len(), q.ids[q.index]));
    let payload = progress.map(|(index, total, id)| {
        json!({ "index": index, "total": total, "next": preview_line(&state, id) })
    });
    emit_toast(app, "queue", json!(payload));
}

/// 선택한 순서대로 글과 이미지를 하나로 합쳐 클립보드에 올린다.
/// 포커스는 바꾸지 않고 붙여넣지도 않는다. 사용자가 원하는 곳에서 Ctrl+V 하면 한 번에 들어간다.
/// 이미지가 섞이면 HTML(이미지를 안에 담음)로 올리고, HTML을 못 받는 곳을 위해 글만 이은 텍스트도 함께 둔다.
#[tauri::command]
fn merge_paste(app: AppHandle, state: State<AppState>, ids: Vec<i64>, separator: String) -> Result<(), String> {
    let parts: Vec<Payload> = {
        let db = state.db.lock().unwrap();
        ids.iter().filter_map(|&id| db.payload(id).ok().flatten()).collect()
    };
    let images = parts.iter().filter(|p| matches!(p, Payload::Image { .. })).count();
    let texts = parts.len() - images;
    if parts.is_empty() {
        return Err("합칠 항목이 없습니다".into());
    }
    before_put(&app);
    if images == 0 {
        let joined: Vec<&str> = parts.iter().filter_map(|p| match p { Payload::Text(t) => Some(t.as_str()), _ => None }).collect();
        clip::put(&state.clipboard, Payload::Text(joined.join(&separator)))?;
    } else if parts.len() == 1 {
        clip::put(&state.clipboard, parts.into_iter().next().unwrap())?;
    } else {
        let (html, plain) = merged_html(&parts, &separator)?;
        clip::put_html(&state.clipboard, &html, &plain)?;
    }

    // 무엇이 준비됐는지 토스트로만 알린다 (복사 알림을 꺼 두었어도)
    let corner = state.settings.lock().unwrap()["toast"].as_str().unwrap_or("off").to_string();
    show_toast(&app, if corner == "off" { "bottom-right" } else { &corner });
    emit_toast(&app, "merged", json!({ "texts": texts, "images": images }));
    Ok(())
}

/// 합친 HTML과, 글만 이은 텍스트
fn merged_html(parts: &[Payload], separator: &str) -> Result<(String, String), String> {
    let escape = |t: &str| {
        t.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace("\r\n", "\n")
            .replace('\n', "<br>")
    };
    let mut html = Vec::new();
    let mut plain = Vec::new();
    for part in parts {
        match part {
            Payload::Text(t) => {
                html.push(format!("<span style=\"white-space:pre-wrap\">{}</span>", escape(t)));
                plain.push(t.as_str());
            }
            Payload::Image { png_path } => {
                let png = std::fs::read(png_path).map_err(|e| format!("이미지를 열 수 없습니다: {e}"))?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(png);
                html.push(format!("<img src=\"data:image/png;base64,{b64}\">"));
            }
        }
    }
    // 이미지 앞뒤는 구분자가 비어 있어도 줄을 바꾼다
    let sep = escape(if separator.is_empty() { "\n" } else { separator });
    Ok((html.join(&sep), plain.join(separator)))
}

/// 순차 붙여넣기 시작. 끝날 때까지 Ctrl+V를 가로채서 누를 때마다 다음 항목을 붙여넣는다.
#[tauri::command]
fn start_queue(app: AppHandle, state: State<AppState>, ids: Vec<i64>) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister(paste_shortcut()); // 이미 진행 중이었으면 새로 시작
    shortcuts
        .register(paste_shortcut())
        .map_err(|e| format!("{PASTE_KEYS}를 가로챌 수 없습니다: {e}"))?;
    *state.queue.lock().unwrap() = Some(Queue { ids, index: 0 });
    // 팝업은 둔 채 붙여넣을 창으로 돌아간다
    if !focus_target(&app) {
        hide_popup(&app);
    }
    // 복사 알림을 꺼 두었어도 진행 상태는 보여준다
    let corner = state.settings.lock().unwrap()["toast"].as_str().unwrap_or("off").to_string();
    show_toast(&app, if corner == "off" { "bottom-right" } else { &corner });
    emit_queue(&app);
    Ok(())
}

/// 순차 붙여넣기 중 Ctrl+V를 누르면: 이번 항목을 클립보드에 올리고 대신 붙여넣은 뒤 다음으로 넘어간다.
fn queue_paste(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(id) = state.queue.lock().unwrap().as_ref().map(|q| q.ids[q.index]) else { return };
    let payload = state.db.lock().unwrap().payload(id).ok().flatten();
    if let Some(payload) = payload {
        before_put(app);
        let _ = clip::put(&state.clipboard, payload);
    }
    // 가로채고 있는 Ctrl+V를 잠깐 풀어야 보내는 키가 앱에 닿는다
    let _ = app.global_shortcut().unregister(paste_shortcut());
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = app.run_on_main_thread(press_paste);
        std::thread::sleep(Duration::from_millis(150));
        let state = app.state::<AppState>();
        let done = match state.queue.lock().unwrap().as_mut() {
            Some(q) => {
                q.index += 1;
                q.index >= q.ids.len()
            }
            None => true, // 그사이 중지됨
        };
        if done {
            finish_queue(&app);
        } else {
            let _ = app.global_shortcut().register(paste_shortcut());
            emit_queue(&app);
        }
    });
}

fn finish_queue(app: &AppHandle) {
    *app.state::<AppState>().queue.lock().unwrap() = None;
    let _ = app.global_shortcut().unregister(paste_shortcut());
    emit_toast(app, "queue", Value::Null);
}

#[tauri::command]
fn stop_queue(app: AppHandle) {
    finish_queue(&app);
}

// ---------- 프론트엔드 명령 ----------

#[tauri::command]
fn list_items(
    state: State<AppState>,
    query: String,
    filter: String,
    offset: i64,
) -> Result<Vec<ItemView>, String> {
    state.db.lock().unwrap().list(&query, &filter, offset).map_err(|e| e.to_string())
}

/// 글자(인식한 글자 등)를 클립보드에 올린다. copymem이 올린 것이라 기록에 새로 남기지 않는다.
#[tauri::command]
fn copy_text(app: AppHandle, state: State<AppState>, text: String) -> Result<(), String> {
    before_put(&app);
    clip::put(&state.clipboard, Payload::Text(text))
}

/// 항목을 클립보드에 올리고, paste가 true면 이전 창에 바로 붙여넣는다.
#[tauri::command]
fn use_item(app: AppHandle, state: State<AppState>, id: i64, paste: bool) -> Result<bool, String> {
    let payload = state
        .db
        .lock()
        .unwrap()
        .payload(id)
        .map_err(|e| e.to_string())?
        .ok_or("항목을 찾을 수 없습니다")?;
    before_put(&app);
    clip::put(&state.clipboard, payload)?;
    Ok(after_put(&app, paste))
}

#[tauri::command]
fn toggle_pin(state: State<AppState>, id: i64) -> Result<(), String> {
    state.db.lock().unwrap().toggle_pin(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_item(state: State<AppState>, id: i64) -> Result<(), String> {
    state.db.lock().unwrap().remove(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_item(state: State<AppState>, id: i64) -> Result<Option<ItemView>, String> {
    state.db.lock().unwrap().get(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_tags(app: AppHandle, state: State<AppState>, id: i64, tags: Vec<String>) -> Result<(), String> {
    state.db.lock().unwrap().set_tags(id, tags).map_err(|e| e.to_string())?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

/// 태그를 모든 항목에서 지운다.
#[tauri::command]
fn delete_tag(app: AppHandle, state: State<AppState>, tag: String) -> Result<(), String> {
    state.db.lock().unwrap().remove_tag(&tag).map_err(|e| e.to_string())?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

#[tauri::command]
fn all_tags(state: State<AppState>) -> Result<Vec<String>, String> {
    state.db.lock().unwrap().all_tags().map_err(|e| e.to_string())
}

// ---------- 글자 인식 ----------

/// 이미지 항목의 글자를 인식해 저장하고 돌려준다. 저장한 글자는 검색에 걸린다.
/// 인식은 오래 걸릴 수 있어 별도 스레드에서 한다.
#[tauri::command]
async fn ocr_item(app: AppHandle, id: i64) -> Result<String, String> {
    let path = app.state::<AppState>().db.lock().unwrap().image_path(id);
    let models = app
        .path()
        .resolve("resources/ocr", tauri::path::BaseDirectory::Resource)
        .map_err(|e| e.to_string())?;
    let text = tauri::async_runtime::spawn_blocking(move || ocr::recognize(&models, &path))
        .await
        .map_err(|e| e.to_string())??;
    app.state::<AppState>().db.lock().unwrap().set_ocr(id, &text).map_err(|e| e.to_string())?;
    let _ = app.emit("history-changed", ());
    Ok(text)
}

// ---------- 이미지 편집기 ----------

/// 이미지 항목을 편집기 창으로 연다. 같은 이미지의 창이 이미 있으면 앞으로 가져온다.
/// (창을 만드는 명령은 Windows에서 멈추지 않도록 async여야 한다)
#[tauri::command]
async fn open_editor(app: AppHandle, id: i64) -> Result<(), String> {
    let label = format!("editor-{id}");
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.set_focus();
        return Ok(());
    }
    let title = match ui_lang(&app) {
        "ko" => "이미지 편집 · CoMem",
        "ja" => "画像編集 · CoMem",
        _ => "Edit image · CoMem",
    };
    // 창은 떴는데 WebView2 준비가 실패하면 창이 바로 사라진다 (가끔 있는 일). 한 번 더 시도한다
    let mut last_err = String::new();
    for attempt in 0..2 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300)); // 비동기 작업 스레드라 UI는 안 멈춤
        }
        match tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App(format!("editor.html?id={id}").into()))
            .title(title)
            .inner_size(1100.0, 720.0)
            .min_inner_size(640.0, 480.0)
            .center()
            .build()
        {
            Ok(_) => return Ok(()),
            Err(e) => {
                eprintln!("편집기 창을 열지 못함 ({attempt}): {e}");
                last_err = e.to_string();
            }
        }
    }
    Err(last_err)
}

/// 원본 이미지 (data URL)
#[tauri::command]
fn get_image(state: State<AppState>, id: i64) -> Result<String, String> {
    let path = state.db.lock().unwrap().image_path(id);
    let png = std::fs::read(&path).map_err(|e| format!("이미지를 열 수 없습니다: {e}"))?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// 편집한 이미지를 클립보드에 올리고 편집기 창을 닫는다.
/// 클립보드 감시 스레드가 이를 새 항목으로 기록한다 (원본은 그대로 남음).
#[tauri::command]
fn save_edited_image(
    window: tauri::WebviewWindow,
    state: State<AppState>,
    data_url: String,
    keep_open: Option<bool>,
) -> Result<(), String> {
    let b64 = data_url.split_once(',').map(|(_, b)| b).ok_or("잘못된 이미지입니다")?;
    let png = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgba8();
    clip::put_image(&state.clipboard, img)?;
    if !keep_open.unwrap_or(false) {
        let _ = window.close();
    }
    Ok(())
}

/// 편집기를 닫는다 (Esc). 편집 중이던 그림은 버리고 원본은 그대로 둔다.
#[tauri::command]
fn close_editor(window: tauri::WebviewWindow) -> Result<(), String> {
    if !window.label().starts_with("editor-") {
        return Err("편집기 창이 아닙니다".into());
    }
    window.close().map_err(|e| e.to_string())
}

/// 링크 카드의 주소를 기본 브라우저로 연다. http/https 주소만 연다.
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !db::is_url(&url) {
        return Err("열 수 없는 주소입니다".into());
    }
    app.opener().open_url(url.trim(), None::<&str>).map_err(|e| e.to_string())
}

/// 저장 대화상자에서 고른 이름·위치로 이미지 원본을 복사하고 경로를 돌려준다. 취소하면 None.
#[tauri::command]
async fn save_image(app: AppHandle, window: tauri::WebviewWindow, id: i64, name: String) -> Result<Option<String>, String> {
    let src = app.state::<AppState>().db.lock().unwrap().image_path(id);
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_file_name(name)
        .add_filter("PNG", &["png"])
        .blocking_save_file();
    let Some(dst) = picked else { return Ok(None) };
    let dst = dst.into_path().map_err(|e| e.to_string())?;
    std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
    Ok(Some(dst.to_string_lossy().into_owned()))
}

/// 편집기에서 지금 그린 결과를 PNG 파일로 저장한다. 취소하면 None.
#[tauri::command]
async fn save_png(window: tauri::WebviewWindow, data_url: String, name: String) -> Result<Option<String>, String> {
    let b64 = data_url.split_once(',').map(|(_, b)| b).ok_or("잘못된 이미지입니다")?;
    let png = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_file_name(name)
        .add_filter("PNG", &["png"])
        .blocking_save_file();
    let Some(dst) = picked else { return Ok(None) };
    let dst = dst.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&dst, png).map_err(|e| e.to_string())?;
    Ok(Some(dst.to_string_lossy().into_owned()))
}

#[derive(serde::Deserialize)]
struct SaveFile {
    id: i64,
    /// 확장자 없는 기본 이름. 글은 .txt, 이미지는 .png를 붙인다
    name: String,
}

const FEEDBACK_URL: &str = "https://bundle.munchmon.cloud/copymem/feedback";

/// 익명 의견을 보낸다. **글만 보낸다** (버전·기기·설정 등 다른 정보는 붙이지 않음).
/// 받는 쪽은 server/feedback/ (IP를 기록하지 않음)
#[tauri::command]
async fn send_feedback(text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() || text.chars().count() > 100 {
        return Err("내용이 비었거나 너무 깁니다".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        agent
            .post(FEEDBACK_URL)
            .header("User-Agent", "CoMem")
            .header("Content-Type", "application/json")
            .send(json!({ "text": text }).to_string())
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 마지막으로 save_items가 저장한 폴더 ("폴더 열기"용)
static LAST_SAVE_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// 설정 맨 아래 '오픈소스 라이선스': 설치 폴더의 THIRD_PARTY_NOTICES.txt를 기본 앱(메모장)으로 연다
#[tauri::command]
fn open_licenses(app: AppHandle) -> Result<(), String> {
    let path = app
        .path()
        .resolve("THIRD_PARTY_NOTICES.txt", tauri::path::BaseDirectory::Resource)
        .map_err(|e| e.to_string())?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// 방금 저장한 폴더를 탐색기로 연다
#[tauri::command]
fn open_saved_folder(app: AppHandle) -> Result<(), String> {
    let dir = LAST_SAVE_DIR.lock().unwrap().clone().ok_or("저장한 폴더가 없습니다")?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// 고른 항목을 한 폴더에 하나씩 파일로 저장한다 (글 → txt, 이미지 → png).
/// 같은 이름이 있으면 _2, _3 … 을 붙인다. 저장한 개수, 취소하면 None.
#[tauri::command]
async fn save_items(app: AppHandle, window: tauri::WebviewWindow, files: Vec<SaveFile>) -> Result<Option<usize>, String> {
    let picked = app.dialog().file().set_parent(&window).blocking_pick_folder();
    let Some(dir) = picked else { return Ok(None) };
    let dir = dir.into_path().map_err(|e| e.to_string())?;
    *LAST_SAVE_DIR.lock().unwrap() = Some(dir.clone());
    let (mut texts, mut images, mut links) = (0, 0, 0);
    for f in files {
        let (payload, kind) = {
            let state = app.state::<AppState>();
            let db = state.db.lock().unwrap();
            let kind = db.get(f.id).ok().flatten().map(|i| i.kind).unwrap_or_default();
            (db.payload(f.id).map_err(|e| e.to_string())?, kind)
        };
        let Some(payload) = payload else { continue };
        let ext = match payload {
            Payload::Image { .. } => "png",
            Payload::Text(_) => "txt",
        };
        let base: String = f.name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
        let mut dst = dir.join(format!("{base}.{ext}"));
        let mut n = 2;
        while dst.exists() {
            dst = dir.join(format!("{base}_{n}.{ext}"));
            n += 1;
        }
        match payload {
            Payload::Image { png_path } => std::fs::copy(&png_path, &dst).map(|_| ()),
            Payload::Text(text) => std::fs::write(&dst, text),
        }
        .map_err(|e| e.to_string())?;
        match (ext, kind.as_str()) {
            ("png", _) => images += 1,
            (_, "link") => links += 1,
            _ => texts += 1,
        }
    }
    // 결과와 '폴더 열기'는 토스트로 알린다 (복사 알림을 꺼 두었어도)
    let corner = app.state::<AppState>().settings.lock().unwrap()["toast"].as_str().unwrap_or("off").to_string();
    show_toast(&app, if corner == "off" { "bottom-right" } else { &corner });
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.to_string_lossy().into_owned());
    emit_toast(&app, "saved", json!({ "folder": folder, "texts": texts, "images": images, "links": links }));
    Ok(Some(texts + images + links))
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_popup(&app);
}

#[tauri::command]
fn hide_toast(app: AppHandle) {
    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.hide();
        webview_memory(&toast, true);
    }
    drop_toast_if_unused(&app);
}

/// 토스트의 태그 입력칸을 직접 눌렀을 때만 키보드 포커스를 준다.
#[tauri::command]
fn focus_toast(app: AppHandle) {
    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.set_focusable(true);
        let _ = toast.set_focus();
    }
}

// ---------- 설정 ----------

#[cfg(target_os = "macos")]
const DEFAULT_HOTKEY: &str = "Cmd+Shift+V";
#[cfg(not(target_os = "macos"))]
const DEFAULT_HOTKEY: &str = "Ctrl+Shift+V";

/// DB에 저장된 설정을 기본값 위에 덮어 읽는다.
fn load_settings(db: &Db) -> Value {
    let mut s = json!({
        "hotkey": DEFAULT_HOTKEY,
        "retention": "30d",
        "toast": "off",
        "toastSeconds": 4,
        "linkPreview": true,
        "sourceApp": true,
        "autostart": false,
        "alwaysOnTop": false,
        "theme": "light",
        "lang": "auto",
        "clickAction": "paste",
        "autoUpdate": true,
    });
    if let Some(saved) = db.get_setting("app").and_then(|v| serde_json::from_str::<Map<String, Value>>(&v).ok()) {
        s.as_object_mut().unwrap().extend(saved);
    }
    s
}

/// 보관 기간이 지난 항목을 지운다. 앱 시작, 설정 변경, 새 복사 때마다 부른다.
fn apply_retention(app: &AppHandle, retention: &str) {
    let days = match retention {
        "7d" => 7,
        "30d" => 30,
        "90d" => 90,
        _ => return,
    };
    let cutoff = now_ms() - days * 24 * 60 * 60 * 1000;
    let removed = app.state::<AppState>().db.lock().unwrap().prune_before(cutoff).unwrap_or(0);
    if removed > 0 {
        let _ = app.emit("history-changed", ());
    }
}

/// 설정의 '기록 전체 삭제'. 고정한 항목은 남긴다. 지운 개수를 돌려준다.
#[tauri::command]
fn clear_history(app: AppHandle, state: State<AppState>) -> Result<usize, String> {
    let removed = state.db.lock().unwrap().prune_before(i64::MAX).map_err(|e| e.to_string())?;
    let _ = app.emit("history-changed", ());
    Ok(removed)
}

/// 빈 문자열이면 단축키 없음: 아무것도 등록하지 않는다 (팝업은 트레이로 연다)
fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    if hotkey.is_empty() {
        return Ok(());
    }
    let shortcut: Shortcut = hotkey.parse().map_err(|_| format!("쓸 수 없는 단축키: {hotkey}"))?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| format!("단축키 등록 실패 ({hotkey}): {e}"))
}

/// 화면 언어 "ko" | "en" | "ja". 설정이 "auto"면 시스템 언어를 따른다 (그 밖의 언어는 영어)
fn ui_lang(app: &AppHandle) -> &'static str {
    let pref = app.state::<AppState>().settings.lock().unwrap()["lang"].as_str().unwrap_or("auto").to_string();
    let tag = if pref == "auto" { system_locale() } else { pref };
    match tag.get(..2) {
        Some("ko") => "ko",
        Some("ja") => "ja",
        _ => "en",
    }
}

#[cfg(windows)]
fn system_locale() -> String {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..(len.max(1) - 1) as usize]).to_lowercase()
}

#[cfg(not(windows))]
fn system_locale() -> String {
    std::env::var("LANG").unwrap_or_default().to_lowercase()
}

/// 트레이 오른쪽 클릭 메뉴 (알림 켜기/끄기는 설정 화면에서 한다)
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let (open, quit) = match ui_lang(app) {
        "ko" => ("열기", "종료"),
        "ja" => ("開く", "終了"),
        _ => ("Open", "Quit"),
    };
    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

#[tauri::command]
fn get_settings(app: AppHandle, state: State<AppState>) -> Value {
    let mut s = state.settings.lock().unwrap().clone();
    // 자동 실행은 사용자가 OS에서 직접 끌 수도 있으므로 실제 상태를 보여준다
    if let Ok(on) = app.autolaunch().is_enabled() {
        s["autostart"] = json!(on);
    }
    s
}

/// 바뀐 값만 받아 반영하고 저장한다. 반영에 실패한 값은 저장하지 않는다.
#[tauri::command]
fn set_settings(app: AppHandle, state: State<AppState>, settings: Map<String, Value>) -> Result<(), String> {
    let old_hotkey = state.settings.lock().unwrap()["hotkey"].as_str().unwrap_or_default().to_string();
    if let Some(hotkey) = settings.get("hotkey").and_then(Value::as_str) {
        if hotkey != old_hotkey {
            // 새 단축키가 등록된 다음에 예전 것을 푼다 (실패하면 예전 것이 그대로 남음)
            register_hotkey(&app, hotkey)?;
            if let Ok(old) = old_hotkey.parse::<Shortcut>() {
                let _ = app.global_shortcut().unregister(old);
            }
            if hotkey.is_empty() {
                // 시작할 때 저장된 조합 대신 기본 단축키가 잡혀 있을 수 있다
                if let Ok(default) = DEFAULT_HOTKEY.parse::<Shortcut>() {
                    let _ = app.global_shortcut().unregister(default);
                }
            }
        }
    }
    if let Some(on) = settings.get("autostart").and_then(Value::as_bool) {
        let launcher = app.autolaunch();
        if on { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())?;
    }
    if let Some(on) = settings.get("alwaysOnTop").and_then(Value::as_bool) {
        if let Some(win) = app.get_webview_window("main") {
            win.set_always_on_top(on).map_err(|e| e.to_string())?;
        }
    }

    let saved = {
        let mut s = state.settings.lock().unwrap();
        s.as_object_mut().unwrap().extend(settings.clone());
        s.to_string()
    };
    state.db.lock().unwrap().set_setting("app", &saved).map_err(|e| e.to_string())?;

    if let Some(retention) = settings.get("retention").and_then(Value::as_str) {
        apply_retention(&app, retention);
    }
    if settings.contains_key("lang") {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(&app)) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    if settings.contains_key("toast") {
        drop_toast_if_unused(&app);
    }
    Ok(())
}

// ---------- 자동 업데이트 ----------

/// 새 버전이 있으면 받아서 설치하고 다시 시작한다. 없으면 그냥 돌아온다.
/// (Windows는 설치 프로그램을 띄우면서 앱이 바로 종료된다)
async fn install_latest(app: &AppHandle) -> Result<(), String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let Some(update) = update else { return Ok(()) };
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart();
}

/// 새 버전 번호, 최신이면 null
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| u.version))
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    install_latest(&app).await
}

/// 시작 30초 뒤, 그 뒤로 6시간마다 확인한다. 설정 autoUpdate가 꺼져 있으면 건너뛴다.
fn start_auto_update(app: AppHandle) {
    if cfg!(debug_assertions) {
        return; // 개발 빌드가 설치본으로 바뀌지 않게
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        loop {
            let on = app.state::<AppState>().settings.lock().unwrap()["autoUpdate"].as_bool() != Some(false);
            if on {
                if let Err(e) = tauri::async_runtime::block_on(install_latest(&app)) {
                    eprintln!("업데이트 확인 실패: {e}");
                }
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

// ---------- 앱 시작 ----------

/// 트레이 아이콘. 화면 배율(100/125/150/200%)에 딱 맞는 크기(16/20/24/32px)를 골라
/// Windows가 큰 그림을 줄이면서 흐려지지 않게 한다.
fn tray_icon(app: &tauri::App) -> tauri::Result<tauri::image::Image<'static>> {
    let scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
    let png: &[u8] = match (16.0 * scale).round() as u32 {
        0..=17 => include_bytes!("../icons/tray-16.png"),
        18..=21 => include_bytes!("../icons/tray-20.png"),
        22..=27 => include_bytes!("../icons/tray-24.png"),
        _ => include_bytes!("../icons/tray-32.png"),
    };
    tauri::image::Image::from_bytes(png)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(
            // 단축키는 팝업 열기, 그리고 순차 붙여넣기 중에만 잡는 Ctrl+V
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if *shortcut == paste_shortcut() {
                        queue_paste(app);
                    } else {
                        show_popup(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = Db::open(&data_dir)?;
            let settings = load_settings(&db);
            let hotkey = settings["hotkey"].as_str().unwrap_or(DEFAULT_HOTKEY).to_string();
            let retention = settings["retention"].as_str().unwrap_or_default().to_string();
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(settings["alwaysOnTop"] == json!(true));
            }
            if let Some(win) = app.get_webview_window("main") {
                webview_memory(&win, true); // 숨긴 채 시작한다
            }
            let db = Arc::new(Mutex::new(db));
            // 클립보드 객체는 앱이 끝날 때까지 유지한다 (Linux에서는 놓으면 내용이 사라짐).
            let clipboard = Arc::new(Mutex::new(Clipboard::new()?));
            app.manage(AppState {
                db: db.clone(),
                clipboard: clipboard.clone(),
                settings: Mutex::new(settings),
                quiet_until: AtomicI64::new(0),
                queue: Mutex::new(None),
                last_target: AtomicIsize::new(0),
                skip_capture_until: AtomicI64::new(0),
                toast: Mutex::new(ToastState::default()),
            });
            apply_retention(app.handle(), &retention);
            // 알림이 켜져 있으면 첫 알림이 바로 뜨도록 토스트 창을 미리 만들어 둔다 (숨긴 채)
            if app.state::<AppState>().settings.lock().unwrap()["toast"] != json!("off") {
                let _ = toast_window(app.handle());
            }
            clip::start_watcher(app.handle().clone(), clipboard, db);
            start_auto_update(app.handle().clone());

            if let Err(e) = register_hotkey(app.handle(), &hotkey) {
                eprintln!("{e}");
                // 저장된 조합을 못 쓰면 기본 단축키라도 연다
                if hotkey != DEFAULT_HOTKEY {
                    let _ = register_hotkey(app.handle(), DEFAULT_HOTKEY);
                }
            }

            let menu = tray_menu(app.handle())?;
            TrayIconBuilder::with_id("main")
                .icon(tray_icon(app)?)
                .tooltip("CoMem")
                .menu(&menu)
                .show_menu_on_left_click(false) // 메뉴는 오른쪽 클릭, 왼쪽 두 번은 팝업 열기
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_popup(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                // 트레이 아이콘을 두 번 누르면 팝업을 연다
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                        show_popup(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        // 팝업은 다른 곳을 클릭해도 그대로 둔다 (닫기 버튼으로만 닫힘).
        // 대신 그때 클릭한 창을 기억해 두었다가 거기에 붙여넣는다.
        .on_window_event(|window, event| {
            if window.label() == "toast" {
                if let WindowEvent::Destroyed = event {
                    *window.app_handle().state::<AppState>().toast.lock().unwrap() = ToastState::default();
                }
                return;
            }
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::Focused(false) => remember_target(window.app_handle()),
                // Alt+F4 등으로 닫으면 창이 없어져 다시 열 수 없으므로 숨기기만 한다
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                    if let Some(win) = window.app_handle().get_webview_window("main") {
                        webview_memory(&win, true);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_items,
            use_item,
            copy_text,
            toggle_pin,
            delete_item,
            get_item,
            set_tags,
            all_tags,
            delete_tag,
            open_url,
            open_editor,
            get_image,
            save_edited_image,
            close_editor,
            ocr_item,
            merge_paste,
            start_queue,
            stop_queue,
            save_image,
            save_png,
            save_items,
            open_saved_folder,
            open_licenses,
            send_feedback,
            hide_window,
            hide_toast,
            focus_toast,
            toast_ready,
            open_main,
            get_settings,
            set_settings,
            clear_history,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running copymem");
}
