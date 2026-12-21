use super::windows::{is_desktop_or_shell_class, process_name_for_hwnd, window_class_name};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    ptr::null_mut,
    sync::{mpsc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
#[cfg(not(test))]
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Security::TOKEN_QUERY,
    System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, POINT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        Gdi::*,
    },
    System::Threading::GetCurrentThreadId,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering};

static MOUSE_TARGET: AtomicU32 = AtomicU32::new(0);
static TRIGGER: AtomicU8 = AtomicU8::new(3);
static PRESSED: AtomicBool = AtomicBool::new(false);
static CAPTURE_STARTED: AtomicU32 = AtomicU32::new(0);
static CAPTURING: AtomicBool = AtomicBool::new(false);
static DX: AtomicI32 = AtomicI32::new(0);
static DY: AtomicI32 = AtomicI32::new(0);
static MOUSE_BLOCKED: AtomicBool = AtomicBool::new(false);
static PRESSED_STARTED: AtomicU32 = AtomicU32::new(0);
pub(super) static HOOK_READY: AtomicBool = AtomicBool::new(false);
#[derive(Debug, PartialEq, Clone, Copy)]
enum Action {
    Down,
    Up,
    Click,
}
type Replay = (u8, Action, std::time::Instant);
const OPEN_MOUSE: u32 = WM_APP + 1;
pub(super) const REPLAY: usize = 0x4D4B574C;
const CLICK_DELAY_MS: u32 = 180;

#[derive(Clone, Copy)]
struct Pending {
    button: u8,
    start: POINT,
    time: u32,
    timer: usize,
    foreground: HWND,
}

thread_local! {
    static REPLAY_QUEUE: std::cell::OnceCell<mpsc::Sender<Replay>> = const { std::cell::OnceCell::new() };
    static PENDING: std::cell::Cell<Option<Pending>> = const { std::cell::Cell::new(None) };
    // Track native button transitions on this hook thread. The asynchronous
    // OS key state can still describe the previous click inside a low-level hook.
    static FORWARDED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static HELD: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static CONSUMED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

fn default_mouse() -> bool {
    true
}
fn default_buttons() -> u8 {
    3
}
#[cfg(test)]
thread_local! { static TEST_FULLSCREEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[cfg(test)]
fn fullscreen() -> bool {
    TEST_FULLSCREEN.get()
}
#[cfg(test)]
fn mouse_blocked() -> bool {
    TEST_FULLSCREEN.get()
}
#[cfg(test)]
fn mouse_blocked_live() -> bool {
    TEST_FULLSCREEN.get()
}
#[cfg(not(test))]
fn fullscreen() -> bool {
    super::windows::is_foreground_fullscreen(&[])
}
#[cfg(not(test))]
unsafe fn is_window_elevated(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if proc_handle.is_null() {
        return true;
    }
    let mut token = null_mut();
    let ok = OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token);
    CloseHandle(proc_handle);
    if ok == 0 {
        return true;
    }
    CloseHandle(token);
    false
}
#[cfg(not(test))]
fn mouse_blocked_live() -> bool {
    if fullscreen() {
        return true;
    }
    unsafe {
        if is_window_elevated(GetForegroundWindow()) {
            return true;
        }
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            let root = GetAncestor(WindowFromPoint(pt), GA_ROOT);
            if is_window_elevated(root) {
                return true;
            }
        }
    }
    false
}
#[cfg(not(test))]
fn mouse_blocked() -> bool {
    MOUSE_BLOCKED.load(Ordering::Relaxed)
}

impl Pending {
    fn matches(self, pt: POINT, time: u32) -> bool {
        let age = time.wrapping_sub(self.time);
        age <= CLICK_DELAY_MS
            && (age < 55
                || (self.start.x.abs_diff(pt.x) <= 14 && self.start.y.abs_diff(pt.y) <= 14))
    }
    unsafe fn forward(self, released: bool) {
        let action = if released {
            Action::Click
        } else {
            Action::Down
        };
        if queue_button(self.button, action) && !released {
            FORWARDED.set(FORWARDED.get() | self.button);
        }
    }
}

// Hand off immediately without waiting for another hook-thread message.
fn queue_button(button: u8, action: Action) -> bool {
    REPLAY_QUEUE.with(|q| {
        q.get()
            .is_some_and(|tx| tx.send((button, action, std::time::Instant::now())).is_ok())
    })
}

static REPLAY_BUSY: AtomicBool = AtomicBool::new(false);
static REPLAY_START: AtomicU32 = AtomicU32::new(0);

fn replay_stalled() -> bool {
    REPLAY_BUSY.load(Ordering::Acquire)
        && ticks().wrapping_sub(REPLAY_START.load(Ordering::Relaxed)) > 400
}

pub(super) fn start_replay_worker() {
    let (tx, rx) = mpsc::channel::<Replay>();
    REPLAY_QUEUE.with(|q| {
        let _ = q.set(tx);
    });
    std::thread::Builder::new()
        .name("wheel-clicks".into())
        .spawn(move || {
            let mut held = 0u8;
            while let Ok((button, action, queued)) = rx.recv() {
                // Never play a backlog of clicks after a stall. Only balance
                // releases for presses actually delivered by this worker.
                if action == Action::Up {
                    if held & button == 0 {
                        continue;
                    }
                    held &= !button;
                } else if queued.elapsed() > Duration::from_millis(400) {
                    continue;
                }
                REPLAY_START.store(ticks(), Ordering::Relaxed);
                REPLAY_BUSY.store(true, Ordering::Release);
                let sent = unsafe { dispatch_button(button, action) };
                REPLAY_BUSY.store(false, Ordering::Release);
                if action == Action::Down && sent {
                    held |= button;
                }
            }
        })
        .expect("mouse replay worker");
}

unsafe fn dispatch_button(button: u8, action: Action) -> bool {
    let (down, up) = if button == 1 {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    } else {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    };
    // A completed click must enter the input stream as one ordered pair.
    let input = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: REPLAY,
            },
        },
    };
    let mut pair = [input(down), input(up)];
    let count = match action {
        Action::Down => 1,
        Action::Up => {
            pair[0] = input(up);
            1
        }
        Action::Click => 2,
    };
    let sent = SendInput(count, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    if count == 2 && sent == 1 {
        SendInput(1, &pair[1], std::mem::size_of::<INPUT>() as i32);
    }
    sent != 0
}

pub(super) unsafe fn reset_mouse_state() {
    if let Some(first) = PENDING.take() {
        KillTimer(null_mut(), first.timer);
    }
    let outstanding = FORWARDED.take();
    for button in [1, 2] {
        if outstanding & button != 0 {
            queue_button(button, Action::Up);
        }
    }
    HELD.set(0);
    CONSUMED.set(0);
    PRESSED.store(false, Ordering::Release);
    CAPTURING.store(false, Ordering::Release);
}

unsafe extern "system" fn expire(_: HWND, _: u32, timer: usize, _: u32) {
    if let Some(first) = PENDING.get().filter(|p| p.timer == timer) {
        PENDING.set(None);
        KillTimer(null_mut(), timer);
        if first.foreground == GetForegroundWindow() && !mouse_blocked() {
            first.forward(false);
        } else {
            CONSUMED.set(first.button);
        }
    }
}

fn ticks() -> u32 {
    static BASE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BASE.get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u32
}

fn begin_capture() {
    CAPTURE_STARTED.store(ticks(), Ordering::Relaxed);
    DX.store(0, Ordering::Relaxed);
    DY.store(0, Ordering::Relaxed);
    CAPTURING.store(true, Ordering::Release);
}

unsafe fn start_mouse(target: u32, buttons: u8) -> bool {
    PRESSED_STARTED.store(ticks(), Ordering::Relaxed);
    PRESSED.store(true, Ordering::Release);
    if PostThreadMessageW(target, OPEN_MOUSE, 0, 0) != 0 {
        CONSUMED.set(buttons);
        return true;
    }
    PRESSED.store(false, Ordering::Release);
    CAPTURING.store(false, Ordering::Release);
    false
}

fn mouse_button(msg: u32, data: u32) -> (u8, bool) {
    match msg {
        WM_LBUTTONDOWN => (1, true),
        WM_LBUTTONUP => (1, false),
        WM_RBUTTONDOWN => (2, true),
        WM_RBUTTONUP => (2, false),
        WM_MBUTTONDOWN => (4, true),
        WM_MBUTTONUP => (4, false),
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            (if data >> 16 == 1 { 8 } else { 16 }, msg == WM_XBUTTONDOWN)
        }
        _ => (0, false),
    }
}

// Only start a chord while both presses can still be withheld. Never open
// a wheel in the middle of a drag that was already delivered to an app.
pub(super) unsafe fn mouse_input(msg: u32, event: &MSLLHOOKSTRUCT) -> bool {
    let (button, down) = mouse_button(msg, event.mouseData);
    let previous = HELD.get();
    if button != 0 {
        HELD.set(if down {
            previous | button
        } else {
            previous & !button
        });
    }
    if !down && button & FORWARDED.get() != 0 {
        FORWARDED.set(FORWARDED.get() & !button);
        return queue_button(button, Action::Up);
    }
    let mut consumed = CONSUMED.get();
    if button != 0 && consumed & button != 0 {
        if !down {
            CONSUMED.set(consumed & !button);
            if TRIGGER.load(Ordering::Relaxed) & button != 0 {
                PRESSED.store(false, Ordering::Release);
            }
            return true;
        }
        // A missed button-up must not permanently swallow subsequent clicks.
        if !PRESSED.load(Ordering::Acquire) && !CAPTURING.load(Ordering::Acquire) {
            consumed &= !button;
            CONSUMED.set(consumed);
        } else {
            return true;
        }
    }
    // Stop intercepting motion on the very first release, even while the
    // worker is still hiding the overlay or switching the target window.
    if CAPTURING.load(Ordering::Acquire)
        && (MOUSE_TARGET.load(Ordering::Relaxed) == 0 || PRESSED.load(Ordering::Acquire))
    {
        // Release input even if the window thread stops responding.
        if ticks().wrapping_sub(CAPTURE_STARTED.load(Ordering::Relaxed)) > 15000 {
            CAPTURING.store(false, Ordering::Release);
            PRESSED.store(false, Ordering::Release);
            CONSUMED.set(0);
            return false;
        }
        if msg == WM_MOUSEMOVE {
            // The OS cursor stays at its original position. The hook reports
            // where it would have moved had the event been passed through.
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) != 0 {
                DX.fetch_add(event.pt.x - pt.x, Ordering::Relaxed);
                DY.fetch_add(event.pt.y - pt.y, Ordering::Relaxed);
            }
            return true;
        }
        if down {
            CONSUMED.set(consumed | button);
            return true;
        }
        return matches!(msg, WM_MOUSEWHEEL | WM_MOUSEHWHEEL);
    }
    let target = MOUSE_TARGET.load(Ordering::Acquire);
    let trigger = TRIGGER.load(Ordering::Relaxed);
    if PRESSED.load(Ordering::Acquire) {
        if !CAPTURING.load(Ordering::Acquire)
            && ticks().wrapping_sub(PRESSED_STARTED.load(Ordering::Relaxed)) > 1500
        {
            PRESSED.store(false, Ordering::Release);
            CONSUMED.set(0);
        } else {
            if down {
                CONSUMED.set(consumed | button);
                return true;
            }
            return matches!(msg, WM_MOUSEWHEEL | WM_MOUSEHWHEEL);
        }
    }
    if let Some(first) = PENDING.get() {
        let close = first.matches(event.pt, event.time);
        if msg == WM_MOUSEMOVE && close {
            return false;
        }
        PENDING.set(None);
        KillTimer(null_mut(), first.timer);
        let released = button == first.button && !down;
        if first.foreground != GetForegroundWindow() || mouse_blocked() {
            if !released {
                CONSUMED.set(first.button);
            }
            return released;
        }
        if target != 0
            && trigger == 3
            && event.time.wrapping_sub(first.time) <= CLICK_DELAY_MS
            && down
            && button == 1
            && start_mouse(target, 3)
        {
            return true;
        }
        first.forward(released);
        return released;
    }
    if target == 0 || !down || consumed != 0 || trigger & button == 0 || mouse_blocked() {
        return false;
    }
    if trigger == 3 && (button != 2 || replay_stalled()) {
        return false;
    }
    if previous & !button != 0 {
        return false;
    }
    if trigger != 3 {
        return start_mouse(target, trigger);
    }
    let timer = SetTimer(null_mut(), 0, CLICK_DELAY_MS, Some(expire));
    if timer == 0 {
        return false;
    }
    PENDING.set(Some(Pending {
        button,
        start: event.pt,
        time: event.time,
        timer,
        foreground: GetForegroundWindow(),
    }));
    true
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Debug)]
pub struct Config {
    #[serde(default = "default_mouse")]
    mouse: bool,
    #[serde(default = "default_buttons")]
    buttons: u8,
    mods: u32,
    key: u32,
    limit: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mouse: true,
            buttons: 3,
            mods: MOD_CONTROL | MOD_ALT,
            key: 87,
            limit: 8,
        }
    }
}
impl Config {
    fn validate(self) -> Result<(), String> {
        if !(2..=12).contains(&self.limit) {
            return Err("窗口数量应为 2 至 12".into());
        }
        if self.mouse {
            if !matches!(self.buttons, 3 | 4 | 8 | 16) {
                return Err("鼠标组合无效".into());
            }
            return Ok(());
        }
        if !(1..=7).contains(&self.mods) || !matches!(self.key,48..=57|65..=90|112..=122) {
            return Err("请选择修饰键和字母、数字或 F1–F11".into());
        }
        if self.mods & 3 == 3 && matches!(self.key, 67 | 69 | 78 | 84) {
            return Err("这个组合与桌宠快捷键冲突".into());
        }
        Ok(())
    }
    fn held(self) -> bool {
        if self.mouse {
            return PRESSED.load(Ordering::Acquire);
        }
        let down = |vk: u32| unsafe { GetAsyncKeyState(vk as i32) < 0 };
        down(self.key)
            && [(MOD_ALT, 18), (MOD_CONTROL, 17), (MOD_SHIFT, 16)]
                .iter()
                .all(|&(flag, vk)| self.mods & flag == 0 || down(vk))
    }
}

type Request = (Config, mpsc::Sender<Result<(), String>>);
#[derive(Default)]
pub struct Service {
    status: Mutex<(Config, bool)>,
    worker: Mutex<Option<(u32, mpsc::Sender<Request>)>>,
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let config = fs::read(crate::settings::default_settings_path().with_file_name("wheel.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Config>(&bytes).ok())
        .filter(|c| c.validate().is_ok())
        .unwrap_or_default();
    app.manage(Service {
        status: Mutex::new((config, false)),
        ..Default::default()
    });
    WebviewWindowBuilder::new(app, "wheel", WebviewUrl::App("wheel.html".into()))
        .title("MeowKeys · 窗口切换")
        .inner_size(480., 480.)
        .visible(false)
        .focused(false)
        .focusable(false)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .transparent(true)
        .build()?;
    Ok(())
}

#[tauri::command]
pub fn wheel_config(service: State<Service>) -> (Config, bool) {
    let (cfg, ready) = *service.status.lock().unwrap();
    (
        cfg,
        ready && (!cfg.mouse || HOOK_READY.load(Ordering::Acquire)),
    )
}

#[tauri::command]
pub fn wheel_ready(window: WebviewWindow, service: State<Service>) {
    if window.label() != "wheel" || service.worker.lock().unwrap().is_some() {
        return;
    }
    // Native acrylic fills the entire window, including the transparent fade.
    std::thread::spawn(move || unsafe { run(window) });
}

#[tauri::command]
pub async fn save_wheel(config: Config, service: State<'_, Service>) -> Result<(), String> {
    config.validate()?;
    let (tx, rx) = mpsc::channel();
    {
        let worker = service.worker.lock().unwrap();
        let (tid, queue) = worker.as_ref().ok_or("轮盘尚未就绪")?;
        queue.send((config, tx)).map_err(|_| "轮盘已停止")?;
        if unsafe { PostThreadMessageW(*tid, WM_APP, 0, 0) } == 0 {
            return Err("无法更新轮盘".into());
        }
    }
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "更新超时，请重试")?
}

// RegisterHotKey delivers WM_HOTKEY to its calling thread. Keep registration,
// reconfiguration and release tracking together, off the WebView UI thread.
unsafe fn run(window: WebviewWindow) {
    let service = window.state::<Service>();
    let mut msg: MSG = std::mem::zeroed();
    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
    let (tx, rx) = mpsc::channel::<Request>();
    let mut worker = service.worker.lock().unwrap();
    if worker.is_some() {
        return;
    }
    let mut id = 1;
    let mut cfg = service.status.lock().unwrap().0;
    let mut registered =
        !cfg.mouse && RegisterHotKey(null_mut(), id, cfg.mods | MOD_NOREPEAT, cfg.key) != 0;
    TRIGGER.store(cfg.buttons, Ordering::Relaxed);
    if cfg.mouse {
        MOUSE_TARGET.store(GetCurrentThreadId(), Ordering::Release);
    }
    *service.status.lock().unwrap() = (cfg, cfg.mouse || registered);
    *worker = Some((GetCurrentThreadId(), tx));
    drop(worker);
    let timer = SetTimer(null_mut(), 0, 150, None);
    let mut suspended = false;
    let mut slots = Vec::new();
    MOUSE_BLOCKED.store(mouse_blocked_live(), Ordering::Relaxed);
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        match msg.message {
            OPEN_MOUSE => {
                if cfg.mouse && cfg.held() && !fullscreen() {
                    show(&window, cfg, &mut slots);
                }
                CAPTURING.store(false, Ordering::Release);
                PRESSED.store(false, Ordering::Release);
            }
            WM_TIMER => {
                let blocked = mouse_blocked_live();
                MOUSE_BLOCKED.store(blocked, Ordering::Relaxed);
                if !cfg.mouse {
                    if blocked && registered {
                        UnregisterHotKey(null_mut(), id);
                        registered = false;
                        suspended = true;
                    } else if !blocked && suspended {
                        registered =
                            RegisterHotKey(null_mut(), id, cfg.mods | MOD_NOREPEAT, cfg.key) != 0;
                        suspended = false;
                        *service.status.lock().unwrap() = (cfg, registered);
                    }
                }
            }
            WM_HOTKEY if registered && msg.wParam == id as usize && cfg.held() && !fullscreen() => {
                show(&window, cfg, &mut slots);
                CAPTURING.store(false, Ordering::Release);
            }
            WM_APP => {
                let Ok((next, reply)) = rx.try_recv() else {
                    continue;
                };
                let replace =
                    !next.mouse && (!registered || (next.key, next.mods) != (cfg.key, cfg.mods));
                let new_id = 3 - id;
                if replace
                    && RegisterHotKey(null_mut(), new_id, next.mods | MOD_NOREPEAT, next.key) == 0
                {
                    let _ = reply.send(Err("快捷键已被占用，请换一个组合".into()));
                    continue;
                }
                let path = crate::settings::default_settings_path().with_file_name("wheel.json");
                let bytes = match serde_json::to_vec(&next) {
                    Ok(b) => b,
                    Err(err) => {
                        if replace {
                            UnregisterHotKey(null_mut(), new_id);
                        }
                        let _ = reply.send(Err(err.to_string()));
                        continue;
                    }
                };
                if let Err(err) = crate::settings::write_file_atomic(&path, &bytes) {
                    if replace {
                        UnregisterHotKey(null_mut(), new_id);
                    }
                    let _ = reply.send(Err(err));
                    continue;
                }
                if replace || next.mouse {
                    if registered {
                        UnregisterHotKey(null_mut(), id);
                    }
                    id = new_id;
                }
                suspended = false;
                TRIGGER.store(next.buttons, Ordering::Relaxed);
                registered = !next.mouse;
                MOUSE_TARGET.store(
                    if next.mouse { GetCurrentThreadId() } else { 0 },
                    Ordering::Release,
                );
                cfg = next;
                *service.status.lock().unwrap() = (cfg, true);
                let _ = reply.send(Ok(()));
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    KillTimer(null_mut(), timer);
    MOUSE_TARGET.store(0, Ordering::Release);
    if registered {
        UnregisterHotKey(null_mut(), id);
    }
}

#[derive(Serialize, Clone)]
struct Item {
    #[serde(skip)]
    hwnd: isize,
    #[serde(skip)]
    pid: u32,
    title: String,
    app: String,
    icon: Option<String>,
    current: bool,
}
struct List {
    foreground: HWND,
    items: Vec<Item>,
}

unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
    let list = &mut *(param as *mut List);
    if hwnd == GetShellWindow() || IsWindowVisible(hwnd) == 0 || IsWindowEnabled(hwnd) == 0 {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let owner = GetWindow(hwnd, GW_OWNER);
    if pid == std::process::id()
        || style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
        || (style & WS_EX_APPWINDOW == 0
            && !owner.is_null()
            && IsWindowVisible(owner) != 0
            && IsWindowEnabled(owner) != 0)
    {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 || is_desktop_or_shell_class(&window_class_name(hwnd)) {
        return 1;
    }
    let mut buf = [0u16; 512];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 512);
    let title = String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .to_owned();
    if title.is_empty() {
        return 1;
    }
    list.items.push(Item {
        hwnd: hwnd as isize,
        pid,
        title,
        app: String::new(),
        icon: None,
        current: hwnd == list.foreground,
    });
    1
}

type WindowId = (isize, u32);

// EnumWindows follows z-order. Retain live window identities before filling
// holes, so focusing a window cannot reorder the others or evict them.
fn arrange(items: &mut Vec<Item>, slots: &mut Vec<WindowId>, limit: usize) {
    let count = items.len().min(limit);
    let mut ordered: Vec<Option<Item>> = vec![None; count];
    for (place, id) in ordered.iter_mut().zip(slots.iter()) {
        if let Some(i) = items.iter().position(|w| (w.hwnd, w.pid) == *id) {
            *place = Some(items.remove(i));
        }
    }
    // An external focus change may bring an unlisted window into a full wheel.
    if let Some(i) = items.iter().position(|w| w.current) {
        if count > 0 {
            let slot = ordered
                .iter()
                .position(Option::is_none)
                .unwrap_or(count - 1);
            ordered[slot] = Some(items.remove(i));
        }
    }
    let mut rest = std::mem::take(items).into_iter();
    items.extend(
        ordered
            .into_iter()
            .filter_map(|w| w.or_else(|| rest.next())),
    );
    slots.clear();
    slots.extend(items.iter().map(|w| (w.hwnd, w.pid)));
}

unsafe fn icon(hwnd: HWND) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut handle = GetClassLongPtrW(hwnd, GCLP_HICON);
    if handle == 0 {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            ICON_BIG as usize,
            0,
            SMTO_ABORTIFHUNG,
            10,
            &mut handle,
        );
    }
    if handle == 0 {
        handle = GetClassLongPtrW(hwnd, GCLP_HICONSM);
    }
    if handle == 0 {
        return None;
    }
    // GetIconInfo gives us copies of the bitmaps; the HICON is borrowed.
    let mut source: ICONINFO = std::mem::zeroed();
    if GetIconInfo(handle as HICON, &mut source) == 0 {
        return None;
    }
    let mono = source.hbmColor.is_null();
    let mut bitmap: BITMAP = std::mem::zeroed();
    let read = GetObjectW(
        if mono {
            source.hbmMask
        } else {
            source.hbmColor
        },
        std::mem::size_of::<BITMAP>() as i32,
        (&mut bitmap as *mut BITMAP).cast(),
    );
    for part in [source.hbmColor, source.hbmMask] {
        if !part.is_null() {
            DeleteObject(part);
        }
    }
    let width = bitmap.bmWidth;
    let height = if mono {
        bitmap.bmHeight / 2
    } else {
        bitmap.bmHeight
    };
    if read == 0 || !(1..=512).contains(&width) || !(1..=512).contains(&height) {
        return None;
    }
    let rgba_len = (width * height * 4) as usize;
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return None;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() {
        DeleteDC(dc);
        return None;
    }
    let old = SelectObject(dc, bmp);
    std::ptr::write_bytes(bits, 0, rgba_len);
    DrawIconEx(
        dc,
        0,
        0,
        handle as HICON,
        width,
        height,
        0,
        null_mut(),
        DI_NORMAL,
    );
    GdiFlush();
    let mut rgba = std::slice::from_raw_parts(bits.cast::<u8>(), rgba_len).to_vec();
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    if rgba.chunks_exact(4).all(|p| p[3] == 0) {
        return None;
    }
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2)
    }
    let mut bytes = vec![];
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

fn selection(x: f64, y: f64, count: usize) -> Option<usize> {
    if count == 0 || x.hypot(y) < 0.32 {
        return None;
    }
    let turn = x.atan2(-y) / std::f64::consts::TAU;
    Some(((turn * count as f64).round() as isize).rem_euclid(count as isize) as usize)
}

// The virtual pointer moves while the real cursor stays over its original
// app. Give the wheel thread a tiny non-activating surface at that point:
// ShowCursor only affects the thread that owns the window under the cursor.
struct CursorGuard(HWND);

impl CursorGuard {
    unsafe fn hide() -> Option<Self> {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            windows_sys::w!("STATIC"),
            std::ptr::null(),
            WS_POPUP,
            pt.x - 2,
            pt.y - 2,
            5,
            5,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return None;
        }
        // Alpha zero would make this window transparent to hit testing.
        if SetLayeredWindowAttributes(hwnd, 0, 1, LWA_ALPHA) == 0 {
            DestroyWindow(hwnd);
            return None;
        }
        ShowCursor(0);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(Self(hwnd))
    }

    unsafe fn pump(&self) {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, self.0, 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
    }
}

impl Drop for CursorGuard {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
            ShowCursor(1);
        }
    }
}

unsafe fn show(window: &WebviewWindow, cfg: Config, slots: &mut Vec<WindowId>) {
    let Ok(raw) = window.hwnd() else { return };
    let hwnd = raw.0 as HWND;
    let mut origin = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut origin) == 0 {
        return;
    }
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(
        MonitorFromPoint(origin, MONITOR_DEFAULTTONEAREST),
        &mut info,
    ) == 0
    {
        return;
    }
    let rect = info.rcMonitor;
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let mut list = List {
        foreground: GetForegroundWindow(),
        items: vec![],
    };
    EnumWindows(Some(collect), (&mut list as *mut List) as LPARAM);
    if !cfg.held() {
        return;
    }
    arrange(&mut list.items, slots, cfg.limit);
    for item in &mut list.items {
        let handle = item.hwnd as HWND;
        item.icon = icon(handle);
        if item.icon.is_none() {
            let app = process_name_for_hwnd(handle).unwrap_or_default();
            item.app = app.trim_end_matches(".exe").into();
        }
    }
    // Move first so Windows has applied the destination monitor's DPI.
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        cx - 100,
        cy - 100,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE,
    );
    let radius = (GetDpiForWindow(hwnd) as i32 * 240 / 96)
        .min((rect.bottom - rect.top).min(rect.right - rect.left) * 44 / 100);
    if radius <= 0 {
        return;
    }
    let size = radius * 2;
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        cx - radius,
        cy - radius,
        size,
        size,
        SWP_NOACTIVATE,
    );
    let region = CreateEllipticRgn(0, 0, size + 1, size + 1);
    if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
        DeleteObject(region);
    }
    let dark_theme = super::windows::sample_wheel_luma(cx, cy, radius).is_some_and(|l| l > 0.56);
    let _ = window.emit_to("wheel", "wheel-theme", dark_theme);
    if window.emit_to("wheel", "wheel-open", &list.items).is_err() || !cfg.held() {
        return;
    }
    if !cfg.held() || fullscreen() || GetForegroundWindow() != list.foreground {
        return;
    }
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW,
    );
    if IsWindowVisible(hwnd) == 0 {
        return;
    }
    begin_capture();
    let cursor = CursorGuard::hide();
    let mut selected = None;
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    let started = std::time::Instant::now();
    loop {
        if let Some(guard) = &cursor {
            guard.pump();
        }
        if GetAsyncKeyState(27) < 0
            || !CAPTURING.load(Ordering::Acquire)
            || GetForegroundWindow() != list.foreground
            || fullscreen()
            || started.elapsed() > Duration::from_secs(30)
        {
            selected = None;
            break;
        }
        let dx = DX.swap(0, Ordering::Relaxed);
        let dy = DY.swap(0, Ordering::Relaxed);
        if dx != 0 || dy != 0 {
            x += dx as f64 / radius as f64;
            y += dy as f64 / radius as f64;
            let scale = (x.hypot(y) / 0.93).max(1.);
            x /= scale;
            y /= scale;
            let _ = window.emit_to("wheel", "wheel-pointer", (x, y));
        }
        let next = selection(x, y, list.items.len());
        if next != selected {
            selected = next;
            let _ = window.emit_to("wheel", "wheel-hover", selected);
        }
        if !cfg.held() {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    drop(cursor);
    ShowWindow(hwnd, SW_HIDE);
    if fullscreen() || GetForegroundWindow() != list.foreground {
        return;
    }
    if let Some(index) = selected {
        let item = &list.items[index];
        if item.current {
            return;
        }
        let target = item.hwnd as HWND;
        let mut pid = 0;
        GetWindowThreadProcessId(target, &mut pid);
        if pid == item.pid && IsWindowVisible(target) != 0 {
            if IsIconic(target) != 0 {
                ShowWindowAsync(target, SW_RESTORE);
            }
            SetForegroundWindow(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Both hook tests drive the same process-wide capture flags.
    static HOOK_TEST: Mutex<()> = Mutex::new(());
    #[test]
    fn mouse_defaults_and_gesture_bounds() {
        let cfg: Config = serde_json::from_str(r#"{"mods":3,"key":87,"limit":10}"#).unwrap();
        assert!(cfg.mouse);
        assert_eq!(cfg.limit, 10);
        let press = Pending {
            button: 2,
            start: POINT { x: 50, y: -100 },
            foreground: null_mut(),
            time: 42,
            timer: 0,
        };
        assert!(press.matches(press.start, 42 + CLICK_DELAY_MS));
        assert!(!press.matches(press.start, 43 + CLICK_DELAY_MS));
        assert!(press.matches(POINT { x: 55, y: -100 }, 43));
        assert!(!press.matches(POINT { x: 90, y: -100 }, 135));
    }
    #[test]
    fn mouse_chord_posts_once_and_consumes_both_releases() {
        let _guard = HOOK_TEST.lock().unwrap();
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            MOUSE_TARGET.store(GetCurrentThreadId(), Ordering::Release);
            for _ in 0..100 {
                // Standalone left-click is never intercepted under Route 1.
                let left: MSLLHOOKSTRUCT = std::mem::zeroed();
                assert!(!mouse_input(WM_LBUTTONDOWN, &left));
                assert!(PENDING.get().is_none());
                assert!(!mouse_input(WM_LBUTTONUP, &left));

                // Right-then-left rocker gesture opens the wheel and consumes both releases.
                let mut event: MSLLHOOKSTRUCT = std::mem::zeroed();
                assert!(mouse_input(WM_RBUTTONDOWN, &event));
                assert!(!Config::default().held());
                event.time += 35;
                event.pt.x += 12;
                assert!(!mouse_input(WM_MOUSEMOVE, &event));
                event.time += 70;
                assert!(mouse_input(WM_LBUTTONDOWN, &event));
                assert!(Config::default().held());
                assert_ne!(
                    PeekMessageW(&mut msg, null_mut(), OPEN_MOUSE, OPEN_MOUSE, PM_REMOVE),
                    0
                );
                assert_eq!(msg.message, OPEN_MOUSE);
                assert!(!mouse_input(WM_MOUSEMOVE, &event));
                begin_capture();
                assert!(mouse_input(WM_MOUSEMOVE, &event));
                assert!(mouse_input(WM_MOUSEWHEEL, &event));
                assert!(mouse_input(WM_RBUTTONUP, &event));
                assert!(!Config::default().held());
                assert!(!mouse_input(WM_MOUSEMOVE, &event));
                CAPTURING.store(false, Ordering::Release);
                assert!(mouse_input(WM_LBUTTONUP, &event));
                assert_eq!(CONSUMED.get(), 0);
                assert_eq!(
                    PeekMessageW(&mut msg, null_mut(), OPEN_MOUSE, OPEN_MOUSE, PM_REMOVE),
                    0
                );
            }
            // Missed button-up recovery: stale CONSUMED bit must not swallow new clicks.
            CONSUMED.set(2);
            PRESSED.store(false, Ordering::Release);
            CAPTURING.store(false, Ordering::Release);
            let recover: MSLLHOOKSTRUCT = std::mem::zeroed();
            assert!(mouse_input(WM_RBUTTONDOWN, &recover));
            assert!(PENDING.get().is_some());
            PENDING.set(None);
            HELD.set(0);
            CONSUMED.set(0);

            for (trigger, down, up, data) in [
                (3, WM_RBUTTONDOWN, WM_RBUTTONUP, 0),
                (4, WM_MBUTTONDOWN, WM_MBUTTONUP, 0),
                (8, WM_XBUTTONDOWN, WM_XBUTTONUP, 1 << 16),
                (16, WM_XBUTTONDOWN, WM_XBUTTONUP, 2 << 16),
            ] {
                TRIGGER.store(trigger, Ordering::Relaxed);
                let mut event: MSLLHOOKSTRUCT = std::mem::zeroed();
                event.mouseData = data;
                TEST_FULLSCREEN.set(true);
                assert!(!mouse_input(down, &event));
                assert!(!mouse_input(WM_LBUTTONDOWN, &event));
                assert!(!mouse_input(WM_MOUSEMOVE, &event));
                assert!(!mouse_input(WM_MOUSEWHEEL, &event));
                assert!(!mouse_input(up, &event));
                assert!(!mouse_input(WM_LBUTTONUP, &event));
                assert!(PENDING.get().is_none());
                assert!(!CAPTURING.load(Ordering::Acquire));
                TEST_FULLSCREEN.set(false);
                if trigger != 3 {
                    assert!(mouse_input(down, &event));
                    assert!(mouse_input(WM_MOUSEHWHEEL, &event));
                    assert!(mouse_input(up, &event));
                    CAPTURING.store(false, Ordering::Release);
                    assert_ne!(
                        PeekMessageW(&mut msg, null_mut(), OPEN_MOUSE, OPEN_MOUSE, PM_REMOVE),
                        0
                    );
                }
            }
            TRIGGER.store(3, Ordering::Relaxed);
            MOUSE_TARGET.store(0, Ordering::Release);
        }
    }
    #[test]
    fn click_and_drag_are_forwarded_in_order_outside_hook() {
        let _guard = HOOK_TEST.lock().unwrap();
        unsafe {
            let (tx, rx) = mpsc::channel();
            REPLAY_QUEUE.with(|q| q.set(tx).unwrap());
            let first = Pending {
                button: 2,
                start: POINT { x: 100, y: 100 },
                time: 20,
                timer: 0,
                foreground: GetForegroundWindow(),
            };
            first.forward(true);
            first.forward(false);
            let event: MSLLHOOKSTRUCT = std::mem::zeroed();
            assert!(mouse_input(WM_RBUTTONUP, &event));
            for action in [Action::Click, Action::Down, Action::Up] {
                assert_eq!(rx.try_recv().unwrap().1, action);
            }
            assert_eq!(FORWARDED.get(), 0);
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn wheel_keeps_positions_across_focus_changes() {
        let mut slots = Vec::new();
        let mut open = |ids: &[isize], fg: isize, limit: usize| {
            let mut windows: Vec<_> = ids
                .iter()
                .map(|&hwnd| Item {
                    hwnd,
                    pid: 101,
                    title: format!("title {fg}"),
                    app: String::new(),
                    icon: None,
                    current: hwnd == fg,
                })
                .collect();
            arrange(&mut windows, &mut slots, limit);
            assert!(windows.iter().any(|w| w.current && w.hwnd == fg));
            windows.iter().map(|w| w.hwnd).collect::<Vec<_>>()
        };
        assert_eq!(open(&[1, 2, 3, 4], 1, 3), [1, 2, 3]);
        assert_eq!(open(&[3, 1, 4, 2], 3, 3), [1, 2, 3]);
        assert_eq!(open(&[2, 3, 1, 4], 2, 3), [1, 2, 3]);
        assert_eq!(open(&[4, 2, 3, 1], 4, 3), [1, 2, 4]);
        assert_eq!(open(&[4, 5, 1], 4, 3), [1, 5, 4]);
        assert_eq!(open(&[1, 4], 4, 3), [1, 4]);
        assert_eq!(open(&[4], 4, 3), [4]);
    }

    #[test]
    fn sectors() {
        assert_eq!(selection(0., 0., 8), None);
        assert_eq!(selection(0., -0.31, 8), None);
        assert_eq!(selection(0., -0.33, 8), Some(0));
        assert_eq!(selection(0.2, 0.2, 8), None);
        assert_eq!(selection(1., 0., 0), None);
        assert_eq!(selection(-1., 0., 1), Some(0));
        for count in 2..=12 {
            for i in 0..count {
                let angle = i as f64 * std::f64::consts::TAU / count as f64;
                assert_eq!(selection(angle.sin(), -angle.cos(), count), Some(i));
            }
        }
    }
    #[test]
    fn config() {
        let mut cfg = Config::default();
        assert!(cfg.validate().is_ok());
        assert!(cfg.mouse);
        cfg.mouse = false;
        cfg.key = 67;
        assert!(cfg.validate().is_err());
        cfg.key = 87;
        cfg.limit = 13;
        assert!(cfg.validate().is_err());
    }
}
