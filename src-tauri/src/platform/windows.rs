use crate::input::InputAggregator;
use crate::platform::RunningAppInfo;
use crate::stats::StatsTracker;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    CloseHandle, BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_ABANDONED, WAIT_OBJECT_0,
    WAIT_TIMEOUT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, GetMonitorInfoW, GetPixel, MonitorFromPoint, MonitorFromWindow, ReleaseDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
    WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SendMessageTimeoutW, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindow,
    TranslateMessage, UnhookWindowsHookEx, GUITHREADINFO, GWL_EXSTYLE, HWND_TOPMOST,
    KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, SMTO_ABORTIFHUNG, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

const EM_GETPASSWORDCHAR: u32 = 0x00D2;

static GLOBAL_AGGREGATOR: OnceLock<Arc<Mutex<InputAggregator>>> = OnceLock::new();
static GLOBAL_STATS: OnceLock<Arc<Mutex<StatsTracker>>> = OnceLock::new();
static GLOBAL_HOTKEYS: OnceLock<Arc<Mutex<VecDeque<&'static str>>>> = OnceLock::new();
static CTRL_HELD: AtomicBool = AtomicBool::new(false);
static ALT_HELD: AtomicBool = AtomicBool::new(false);
static LAST_HOTKEY_MS: AtomicU64 = AtomicU64::new(0);

pub fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_vk_down(vk: u32) -> bool {
    if vk == 0 {
        return false;
    }
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

pub fn acquire_single_instance_guard() -> bool {
    let name = to_wide("Global\\MeowKeysSingleInstanceMutex");
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            eprintln!(
                "MeowKeys 无法创建单实例锁：{}",
                std::io::Error::last_os_error()
            );
            return true;
        }
        // The object can outlive its owner. Keep the acquired handle for the
        // lifetime of the main thread, including when recovering a stale lock.
        match WaitForSingleObject(handle, 0) {
            WAIT_OBJECT_0 => true,
            WAIT_ABANDONED => {
                eprintln!("MeowKeys 已接管上次退出遗留的单实例锁。");
                true
            }
            WAIT_TIMEOUT => {
                CloseHandle(handle);
                eprintln!("MeowKeys 已在运行，请从系统托盘打开或先退出已有实例。");
                false
            }
            _ => {
                eprintln!(
                    "MeowKeys 无法检查单实例锁：{}",
                    std::io::Error::last_os_error()
                );
                CloseHandle(handle);
                true
            }
        }
    }
}

pub fn vk_to_code(vk: u32) -> Option<&'static str> {
    match vk {
        0x41 => Some("KeyA"),
        0x42 => Some("KeyB"),
        0x43 => Some("KeyC"),
        0x44 => Some("KeyD"),
        0x45 => Some("KeyE"),
        0x46 => Some("KeyF"),
        0x47 => Some("KeyG"),
        0x48 => Some("KeyH"),
        0x49 => Some("KeyI"),
        0x4A => Some("KeyJ"),
        0x4B => Some("KeyK"),
        0x4C => Some("KeyL"),
        0x4D => Some("KeyM"),
        0x4E => Some("KeyN"),
        0x4F => Some("KeyO"),
        0x50 => Some("KeyP"),
        0x51 => Some("KeyQ"),
        0x52 => Some("KeyR"),
        0x53 => Some("KeyS"),
        0x54 => Some("KeyT"),
        0x55 => Some("KeyU"),
        0x56 => Some("KeyV"),
        0x57 => Some("KeyW"),
        0x58 => Some("KeyX"),
        0x59 => Some("KeyY"),
        0x5A => Some("KeyZ"),
        0x30 => Some("Digit0"),
        0x31 => Some("Digit1"),
        0x32 => Some("Digit2"),
        0x33 => Some("Digit3"),
        0x34 => Some("Digit4"),
        0x35 => Some("Digit5"),
        0x36 => Some("Digit6"),
        0x37 => Some("Digit7"),
        0x38 => Some("Digit8"),
        0x39 => Some("Digit9"),
        0x20 => Some("Space"),
        0x0D => Some("Enter"),
        0x08 => Some("Backspace"),
        0x09 => Some("Tab"),
        0x1B => Some("Escape"),
        0x14 => Some("CapsLock"),
        0xA0 | 0x10 => Some("ShiftLeft"),
        0xA1 => Some("ShiftRight"),
        0xA2 | 0x11 => Some("ControlLeft"),
        0xA3 => Some("ControlRight"),
        0xA4 | 0x12 => Some("AltLeft"),
        0xA5 => Some("AltRight"),
        0x5B => Some("MetaLeft"),
        0x5C => Some("MetaRight"),
        0x25 => Some("ArrowLeft"),
        0x26 => Some("ArrowUp"),
        0x27 => Some("ArrowRight"),
        0x28 => Some("ArrowDown"),
        0xC0 => Some("Backquote"),
        0xBD => Some("Minus"),
        0xBB => Some("Equal"),
        0xDB => Some("BracketLeft"),
        0xDD => Some("BracketRight"),
        0xDC => Some("Backslash"),
        0xBA => Some("Semicolon"),
        0xDE => Some("Quote"),
        0xBC => Some("Comma"),
        0xBE => Some("Period"),
        0xBF => Some("Slash"),
        _ => None,
    }
}

unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let msg = wparam as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        let now = current_epoch_ms();

        if matches!(kb.vkCode, 0x11 | 0xA2 | 0xA3) {
            if is_down {
                CTRL_HELD.store(true, Ordering::Relaxed);
            } else if is_up {
                CTRL_HELD.store(false, Ordering::Relaxed);
            }
        } else if matches!(kb.vkCode, 0x12 | 0xA4 | 0xA5) {
            if is_down {
                ALT_HELD.store(true, Ordering::Relaxed);
            } else if is_up {
                ALT_HELD.store(false, Ordering::Relaxed);
            }
        }

        if is_down {
            let ctrl_down = CTRL_HELD.load(Ordering::Relaxed)
                || is_vk_down(0x11)
                || is_vk_down(0xA2)
                || is_vk_down(0xA3);
            let alt_down = ALT_HELD.load(Ordering::Relaxed)
                || (kb.flags & 0x20) != 0
                || is_vk_down(0x12)
                || is_vk_down(0xA4)
                || is_vk_down(0xA5);
            if ctrl_down && alt_down {
                let action = match kb.vkCode {
                    0x43 => Some("visibility"),   // Ctrl+Alt+C
                    0x54 => Some("clickthrough"), // Ctrl+Alt+T
                    0x4E => Some("next_breed"),   // Ctrl+Alt+N
                    0x45 => Some("toggle_panel"), // Ctrl+Alt+E
                    _ => None,
                };
                if let Some(act) = action {
                    let prev = LAST_HOTKEY_MS.load(Ordering::Relaxed);
                    if now.saturating_sub(prev) >= 280 {
                        LAST_HOTKEY_MS.store(now, Ordering::Relaxed);
                        if let Some(hk_arc) = GLOBAL_HOTKEYS.get() {
                            if let Ok(mut q) = hk_arc.lock() {
                                q.push_back(act);
                            }
                        }
                    }
                }
            }
        }

        if let Some(key_code) = vk_to_code(kb.vkCode) {
            let mut is_new_press = false;
            if let Some(agg_arc) = GLOBAL_AGGREGATOR.get() {
                if let Ok(mut agg) = agg_arc.try_lock() {
                    let caps = (GetKeyState(0x14) & 1) != 0;
                    agg.set_caps_lock(caps);
                    if is_down {
                        is_new_press = agg.on_key_down(key_code.to_string(), kb.vkCode, now);
                    } else if is_up {
                        agg.on_key_up(key_code);
                    }
                }
            }
            if is_new_press {
                if let Some(stats_arc) = GLOBAL_STATS.get() {
                    if let Ok(mut st) = stats_arc.try_lock() {
                        st.record_key(now);
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

thread_local! {
    static MOUSE_ACTIVITY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        MOUSE_ACTIVITY.set(true);
        let ms = &*(lparam as *const MSLLHOOKSTRUCT);
        if ms.dwExtraInfo == super::wheel::REPLAY {
            return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
        }
        let msg = wparam as u32;
        let now = current_epoch_ms();
        let mut is_new_click = false;

        if let Some(agg_arc) = GLOBAL_AGGREGATOR.get() {
            if let Ok(mut agg) = agg_arc.try_lock() {
                match msg {
                    WM_LBUTTONDOWN => is_new_click = agg.on_mouse_down("MouseLeft", 0x01, now),
                    WM_LBUTTONUP => agg.on_mouse_up("MouseLeft"),
                    WM_RBUTTONDOWN => is_new_click = agg.on_mouse_down("MouseRight", 0x02, now),
                    WM_RBUTTONUP => agg.on_mouse_up("MouseRight"),
                    WM_MBUTTONDOWN => is_new_click = agg.on_mouse_down("MouseMiddle", 0x04, now),
                    WM_MBUTTONUP => agg.on_mouse_up("MouseMiddle"),
                    WM_MOUSEWHEEL => {
                        let delta = ((ms.mouseData >> 16) & 0xffff) as i16;
                        agg.on_wheel(delta, now);
                    }
                    _ => {}
                }
            }
        }
        let consumed = super::wheel::mouse_input(msg, ms);
        if is_new_click {
            if let Some(stats_arc) = GLOBAL_STATS.get() {
                if let Ok(mut st) = stats_arc.try_lock() {
                    st.record_click();
                }
            }
        }
        if consumed {
            return 1;
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn start_input_hook(
    aggregator: Arc<Mutex<InputAggregator>>,
    stats: Arc<Mutex<StatsTracker>>,
    hotkeys: Arc<Mutex<VecDeque<&'static str>>>,
) {
    let _ = GLOBAL_AGGREGATOR.set(aggregator.clone());
    let _ = GLOBAL_STATS.set(stats);
    let _ = GLOBAL_HOTKEYS.set(hotkeys);
    std::thread::Builder::new()
        .name("win32-input-hook".to_string())
        .spawn(move || unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), hmod, 0);
            let mut ms_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hmod, 0);
            super::wheel::HOOK_READY.store(!ms_hook.is_null(), Ordering::Release);
            if let Ok(mut agg) = aggregator.lock() {
                agg.set_monitoring_connected(!kb_hook.is_null() && !ms_hook.is_null());
            }

            let timer = SetTimer(std::ptr::null_mut(), 0, 750, None);
            super::wheel::start_replay_worker();
            let mut previous = get_cursor_screen_pos();
            let mut missed = 0;
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_TIMER && msg.wParam == timer && msg.lParam == 0 {
                    let current = get_cursor_screen_pos();
                    if MOUSE_ACTIVITY.take() {
                        missed = 0;
                    } else if current.is_some() && previous != current {
                        missed += 1;
                    }
                    previous = current;
                    if ms_hook.is_null() || missed >= 2 {
                        let next = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hmod, 0);
                        if !next.is_null() {
                            if !ms_hook.is_null() {
                                UnhookWindowsHookEx(ms_hook);
                            }
                            ms_hook = next;
                            super::wheel::reset_mouse_state();
                            missed = 0;
                            eprintln!("MeowKeys 已恢复鼠标监听");
                        }
                        super::wheel::HOOK_READY
                            .store(!ms_hook.is_null() && missed < 2, Ordering::Release);
                    }
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .ok();
}

pub fn is_focused_password_field() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(fg, &mut pid);
        if tid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        let mut gti: GUITHREADINFO = std::mem::zeroed();
        gti.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut gti) == 0 || gti.hwndFocus.is_null() {
            return false;
        }
        let mut res: usize = 0;
        let ok = SendMessageTimeoutW(
            gti.hwndFocus,
            EM_GETPASSWORDCHAR,
            0,
            0,
            SMTO_ABORTIFHUNG,
            20,
            &mut res,
        );
        ok != 0 && res != 0
    }
}

pub fn snap_to_rect(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    insets: (i32, i32, i32, i32),
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    threshold: i32,
) -> (i32, i32) {
    let (pad_l, pad_t, pad_r, pad_b) = insets;
    let vis_w = (w - pad_l - pad_r).max(64);
    let vis_h = (h - pad_t - pad_b).max(64);

    let mut vx = (x + pad_l).clamp(left, right - vis_w);
    let mut vy = (y + pad_t).clamp(top, bottom - vis_h);

    if (vx - left).abs() <= threshold {
        vx = left;
    } else if (right - (vx + vis_w)).abs() <= threshold {
        vx = right - vis_w;
    }

    if (vy - top).abs() <= threshold {
        vy = top;
    } else if (bottom - (vy + vis_h)).abs() <= threshold {
        vy = bottom - vis_h;
    }

    (vx - pad_l, vy - pad_t)
}

pub fn snap_window_position(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    insets: (i32, i32, i32, i32),
    threshold: i32,
) -> (i32, i32) {
    unsafe {
        let center = POINT {
            x: x + w / 2,
            y: y + h / 2,
        };
        let mon = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return (x, y);
        }
        let work = mi.rcWork;
        snap_to_rect(
            x,
            y,
            w,
            h,
            insets,
            work.left,
            work.top,
            work.right,
            work.bottom,
            threshold,
        )
    }
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "MeowKeys";

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let subkey = to_wide(RUN_SUBKEY);
        let value = to_wide(RUN_VALUE);
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut typ = 0u32;
        let mut size = 0u32;
        let rc = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            std::ptr::null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        rc == 0 && size > 0
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    unsafe {
        let subkey = to_wide(RUN_SUBKEY);
        let value = to_wide(RUN_VALUE);
        let mut hkey = std::ptr::null_mut();
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey);
        if rc != 0 {
            return Err(format!("RegOpenKeyExW failed: {rc}"));
        }

        let res = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let quoted = format!("\"{}\"", exe.display());
            let wide = to_wide(&quoted);
            let bytes_len = (wide.len() * 2) as u32;
            RegSetValueExW(
                hkey,
                value.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                bytes_len,
            )
        } else {
            let del_rc = RegDeleteValueW(hkey, value.as_ptr());
            if del_rc == 2 {
                0
            } else {
                del_rc
            }
        };

        RegCloseKey(hkey);
        if res != 0 {
            return Err(format!("Registry update failed: {res}"));
        }
        Ok(enabled)
    }
}

pub(super) fn process_name_for_hwnd(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc_handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc_handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(proc_handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
    }
}

pub fn list_running_apps() -> Vec<RunningAppInfo> {
    struct EnumCtx {
        seen: HashSet<String>,
        items: Vec<RunningAppInfo>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut title_buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&title_buf[..copied as usize]);
        if let Some(proc_name) = process_name_for_hwnd(hwnd) {
            let ctx = &mut *(lparam as *mut EnumCtx);
            let key = proc_name.to_lowercase();
            if !ctx.seen.contains(&key) {
                ctx.seen.insert(key);
                ctx.items.push(RunningAppInfo {
                    name: title,
                    process_name: proc_name,
                });
            }
        }
        1
    }

    let mut ctx = EnumCtx {
        seen: HashSet::new(),
        items: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
    }
    ctx.items.sort_by(|a, b| a.process_name_cmp(b));
    ctx.items
}

trait CmpHelper {
    fn process_name_cmp(&self, other: &Self) -> std::cmp::Ordering;
}
impl CmpHelper for RunningAppInfo {
    fn process_name_cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.process_name
            .to_lowercase()
            .cmp(&other.process_name.to_lowercase())
    }
}

pub(super) fn window_class_name(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 128];
        let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

pub(super) fn is_desktop_or_shell_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
    )
}

pub fn is_foreground_fullscreen(targets: &[String]) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        if is_desktop_or_shell_class(&window_class_name(fg)) {
            return false;
        }
        if !targets.is_empty() {
            let Some(proc_name) = process_name_for_hwnd(fg) else {
                return false;
            };
            let proc_lower = proc_name.to_lowercase();
            if !targets.iter().any(|t| t.to_lowercase() == proc_lower) {
                return false;
            }
        }

        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut rect) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        rect.left <= mi.rcMonitor.left
            && rect.top <= mi.rcMonitor.top
            && rect.right >= mi.rcMonitor.right
            && rect.bottom >= mi.rcMonitor.bottom
    }
}

pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

pub fn configure_pet_window_show_desktop(hwnd_val: isize) {
    if hwnd_val == 0 {
        return;
    }
    unsafe {
        let hwnd = hwnd_val as HWND;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next =
            (ex | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize) & !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn keep_pet_visible_on_desktop(hwnd_val: isize, always_on_top: bool) {
    if hwnd_val == 0 {
        return;
    }
    unsafe {
        let hwnd = hwnd_val as HWND;
        let iconic = IsIconic(hwnd) != 0;
        let fg = GetForegroundWindow();
        let on_desktop =
            !fg.is_null() && matches!(window_class_name(fg).as_str(), "Progman" | "WorkerW");
        if iconic || (always_on_top && on_desktop) {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            if always_on_top {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}

pub fn sample_screen_luma(x: i32, y: i32, w: i32, h: i32) -> Option<f32> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }
        let pts = [
            (x + (w * 4) / 100, y + (h * 16) / 100),
            (x + (w * 7) / 100, y + (h * 22) / 100),
            (x + (w * 86) / 100, y + (h * 16) / 100),
            (x + (w * 91) / 100, y + (h * 22) / 100),
        ];
        let mut sum = 0.0f32;
        let mut count = 0u32;
        for (sx, sy) in pts {
            let color = GetPixel(hdc, sx, sy);
            if color != 0xFFFF_FFFF {
                let r = (color & 0xFF) as f32;
                let g = ((color >> 8) & 0xFF) as f32;
                let b = ((color >> 16) & 0xFF) as f32;
                sum += (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
                count += 1;
            }
        }
        ReleaseDC(std::ptr::null_mut(), hdc);
        if count > 0 {
            Some(sum / count as f32)
        } else {
            None
        }
    }
}

pub fn sample_wheel_luma(cx: i32, cy: i32, radius: i32) -> Option<f32> {
    let r = (radius / 2).max(16);
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }
        let pts = [
            (cx, cy),
            (cx - r, cy),
            (cx + r, cy),
            (cx, cy - r),
            (cx, cy + r),
        ];
        let mut sum = 0.0f32;
        let mut count = 0u32;
        for (sx, sy) in pts {
            let color = GetPixel(hdc, sx, sy);
            if color != 0xFFFF_FFFF {
                let red = (color & 0xFF) as f32;
                let green = ((color >> 8) & 0xFF) as f32;
                let blue = ((color >> 16) & 0xFF) as f32;
                sum += (0.299 * red + 0.587 * green + 0.114 * blue) / 255.0;
                count += 1;
            }
        }
        ReleaseDC(std::ptr::null_mut(), hdc);
        if count > 0 {
            Some(sum / count as f32)
        } else {
            None
        }
    }
}

pub fn pet_away_from_edge_side(x: i32, y: i32, w: i32, h: i32) -> &'static str {
    unsafe {
        let center = POINT {
            x: x + w / 2,
            y: y + h / 2,
        };
        let mon = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return "left";
        }
        let work_mid = (mi.rcWork.left + mi.rcWork.right) / 2;
        if center.x >= work_mid {
            "left"
        } else {
            "right"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_virtual_keys() {
        assert_eq!(vk_to_code(0x41), Some("KeyA"));
        assert_eq!(vk_to_code(0x20), Some("Space"));
        assert_eq!(vk_to_code(0x0D), Some("Enter"));
        assert_eq!(vk_to_code(0xFFFF), None);
    }

    #[test]
    fn snaps_window_to_screen_work_edges() {
        let insets = (84, 66, 144, 46);
        // Near bottom-right work area: visible bottom (y + 480 - 46) snaps to 1040 -> y = 606
        assert_eq!(
            snap_to_rect(1480, 595, 564, 480, insets, 0, 0, 1920, 1040, 40),
            (1500, 606)
        );
        // Middle of screen stays un-snapped
        assert_eq!(
            snap_to_rect(500, 300, 564, 480, insets, 0, 0, 1920, 1040, 40),
            (500, 300)
        );
    }
}
