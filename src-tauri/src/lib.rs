mod enhancements;
mod input;
mod platform;
mod settings;
mod stats;
mod tray;
mod updater;

use enhancements::{
    default_enhancements_path, load_enhancements, save_enhancements, EnhancementsConfig,
};
use input::{InputAggregator, InputFrame};
use platform::{CoverPayload, LyricsPayload, MusicState, RunningAppInfo, TrackEnrichment};
use serde::{Deserialize, Serialize};
use settings::{default_settings_path, load_settings, save_settings, PetSettings};
use stats::{default_stats_path, DailyStats, StatsTracker};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Position, State, WindowEvent};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateResponse {
    pub platform: String,
    pub settings: PetSettings,
    pub input: InputFrame,
    pub version: String,
}

pub struct AppSharedState {
    pub settings: Mutex<PetSettings>,
    pub settings_path: PathBuf,
    pub settings_dirty: AtomicBool,
    pub enhancements: Mutex<EnhancementsConfig>,
    pub enhancements_path: PathBuf,
    pub stats: Arc<Mutex<StatsTracker>>,
    pub music_state: Mutex<MusicState>,
    pub preferred_session: Mutex<String>,
    pub smtc_snapshot: Mutex<Option<platform::SmtcSnapshot>>,
    pub kugou_pos_ms: AtomicU64,
    pub pending_seek_ms: AtomicU64,
    pub track_enrichment: Mutex<TrackEnrichment>,
    pub enrich_request: Mutex<Option<(String, String, bool)>>,
    pub enrich_busy: AtomicBool,
    pub media_cmds: Arc<Mutex<VecDeque<String>>>,
    pub media_cv: Arc<Condvar>,
    pub audio_cmds: Arc<Mutex<VecDeque<String>>>,
    pub enrich_cv: Arc<Condvar>,
    pub hotkeys: Arc<Mutex<VecDeque<&'static str>>>,
    pub pet_hidden: Mutex<bool>,
    pub fullscreen_hidden: AtomicBool,
    pub panel_open: AtomicBool,
    pub panel_focus_mask: AtomicU8,
    pub win_x: AtomicI32,
    pub win_y: AtomicI32,
    pub win_scale_x100: AtomicI32,
    pub main_hwnd: AtomicIsize,
    pub island_win_x: AtomicI32,
    pub island_win_y: AtomicI32,
    pub island_scale_x100: AtomicI32,
    pub island_pill_w: AtomicI32,
    pub island_pill_h: AtomicI32,
    pub snap_pending: AtomicBool,
    pub last_moved_ms: AtomicU64,
    pub hit_regions: Mutex<Vec<HitRegion>>,
    pub input: Arc<Mutex<InputAggregator>>,
    pub last_heartbeat_ms: AtomicU64,
    pub pending_island_alert: Mutex<Option<serde_json::Value>>,
}

pub(crate) fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn panel_bit(label: &str) -> u8 {
    match label {
        "enhancements" => 1,
        "music" => 2,
        "chat" => 4,
        "todo" => 8,
        "island" => 16,
        _ => 0,
    }
}

impl AppSharedState {
    pub(crate) fn set_panel_focused(&self, label: &str, focused: bool) {
        let bit = panel_bit(label);
        if bit == 0 {
            return;
        }
        if focused {
            self.panel_focus_mask.fetch_or(bit, Ordering::Relaxed);
        } else {
            self.panel_focus_mask.fetch_and(!bit, Ordering::Relaxed);
        }
    }

    pub(crate) fn any_panel_focused(&self) -> bool {
        self.panel_focus_mask.load(Ordering::Relaxed) != 0
    }
}

fn current_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn apply_pet_visibility(app: &AppHandle, hidden: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = handle.get_webview_window("main") {
            if hidden {
                let _ = win.hide();
            } else {
                let _ = win.unminimize();
                let _ = win.show();
            }
        }
    });
}

fn physical_window_metrics(scale_x100: i32) -> (i32, i32, (i32, i32, i32, i32), i32) {
    let s = (scale_x100.max(50) as f64) / 100.0;
    (
        (564.0 * s).round() as i32,
        (480.0 * s).round() as i32,
        (
            (84.0 * s).round() as i32,
            (66.0 * s).round() as i32,
            (144.0 * s).round() as i32,
            (46.0 * s).round() as i32,
        ),
        (40.0 * s).round() as i32,
    )
}

pub fn reset_pet_window_position(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let state = app.state::<AppSharedState>();
        let (pw, ph, insets, threshold) =
            physical_window_metrics(state.win_scale_x100.load(Ordering::Relaxed));
        let pos = if let Ok(Some(mon)) = win.current_monitor() {
            let size = mon.size();
            let x = size.width as i32 - pw;
            let y = size.height as i32 - ph;
            platform::snap_window_position(x, y, pw, ph, insets, threshold)
        } else {
            (100, 100)
        };
        state.win_x.store(pos.0, Ordering::Relaxed);
        state.win_y.store(pos.1, Ordering::Relaxed);
        let _ = win.set_position(Position::Physical(PhysicalPosition { x: pos.0, y: pos.1 }));
    }
}

pub fn restore_or_reset_window_position(app: &AppHandle, settings: &PetSettings) {
    if let (Some(wx), Some(wy)) = (settings.window_x, settings.window_y) {
        if let Some(win) = app.get_webview_window("main") {
            let state = app.state::<AppSharedState>();
            let (pw, ph, insets, threshold) =
                physical_window_metrics(state.win_scale_x100.load(Ordering::Relaxed));
            let (sx, sy) = platform::snap_window_position(wx, wy, pw, ph, insets, threshold);
            state.win_x.store(sx, Ordering::Relaxed);
            state.win_y.store(sy, Ordering::Relaxed);
            let _ = win.set_position(Position::Physical(PhysicalPosition { x: sx, y: sy }));
            return;
        }
    }
    reset_pet_window_position(app);
}

pub fn broadcast_settings(app: &AppHandle, settings: &PetSettings) {
    let _ = app.emit("pet-settings", settings);
}

fn sync_cursor_from_atomics(
    state: &AppSharedState,
    agg: &mut InputAggregator,
) -> Option<(f64, f64)> {
    let (cx, cy) = platform::get_cursor_screen_pos()?;
    let wx = state.win_x.load(Ordering::Relaxed);
    let wy = state.win_y.load(Ordering::Relaxed);
    let scale = (state.win_scale_x100.load(Ordering::Relaxed).max(50) as f64) / 100.0;
    let rel_x = (cx as f64 - wx as f64) / scale;
    let rel_y = (cy as f64 - wy as f64) / scale;
    agg.on_mouse_move(rel_x, rel_y);
    Some((rel_x, rel_y))
}

fn is_cursor_in_hit_regions(rx: f64, ry: f64, regions: &[HitRegion], show_top_bar: bool) -> bool {
    if regions.is_empty() {
        return true;
    }
    // Top monochrome AF-Media-Bar-inspired media pill above the cat
    if show_top_bar && (70.0..=426.0).contains(&rx) && (2.0..=58.0).contains(&ry) {
        return true;
    }
    // Bottom glass HUD strip snugly below the keyboard (🍅, 🎵 音乐, 💬 对话, ✅ 待办, 控制面板)
    if (40.0..=460.0).contains(&rx) && (376.0..=444.0).contains(&ry) {
        return true;
    }
    const PAD: f64 = 12.0;
    regions.iter().any(|r| {
        rx >= r.x - PAD
            && rx <= r.x + r.width + PAD
            && ry >= r.y - PAD
            && ry <= r.y + r.height + PAD
    })
}

#[tauri::command]
fn get_state(state: State<'_, AppSharedState>) -> AppStateResponse {
    let settings = lock_or_recover(&state.settings).clone();
    let input = {
        let mut agg = lock_or_recover(&state.input);
        sync_cursor_from_atomics(&state, &mut agg);
        agg.snapshot(settings.paused, settings.privacy_mode, current_ms())
    };
    AppStateResponse {
        platform: if cfg!(windows) {
            "windows".to_string()
        } else if cfg!(target_os = "macos") {
            "macos".to_string()
        } else {
            "linux".to_string()
        },
        settings,
        input,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[tauri::command]
fn get_settings_state(state: State<'_, AppSharedState>) -> AppStateResponse {
    get_state(state)
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, AppSharedState>,
    patch: serde_json::Value,
) -> Result<PetSettings, String> {
    let next = {
        let mut s = lock_or_recover(&state.settings);
        let mut next = s.clone();
        next.apply_patch(patch);
        save_settings(&state.settings_path, &next)?;
        *s = next.clone();
        next
    };

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(next.always_on_top);
        if next.click_through {
            let _ = win.set_ignore_cursor_events(true);
        }
    }
    broadcast_settings(&app, &next);
    Ok(next)
}

#[tauri::command]
fn get_daily_stats(state: State<'_, AppSharedState>) -> DailyStats {
    let mut st = lock_or_recover(&state.stats);
    st.refresh_wpm(current_ms());
    st.data.clone()
}

#[tauri::command]
fn reset_daily_stats(app: AppHandle, state: State<'_, AppSharedState>) -> DailyStats {
    let data = {
        let mut st = lock_or_recover(&state.stats);
        st.reset();
        st.data.clone()
    };
    let _ = app.emit("pet-stats", &data);
    data
}

#[tauri::command]
fn get_enhancements_config(state: State<'_, AppSharedState>) -> EnhancementsConfig {
    lock_or_recover(&state.enhancements).clone()
}

#[tauri::command]
fn save_enhancements_config(
    app: AppHandle,
    state: State<'_, AppSharedState>,
    mut config: EnhancementsConfig,
) -> Result<EnhancementsConfig, String> {
    config.validate();
    {
        let mut cur = lock_or_recover(&state.enhancements);
        save_enhancements(&state.enhancements_path, &config)?;
        *cur = config.clone();
    }
    let _ = app.emit("pet-enhancements", &config);
    tray::sync_dynamic_island(&app, config.dynamic_island_enabled);
    Ok(config)
}

#[tauri::command]
fn patch_enhancements_config(
    app: AppHandle,
    state: State<'_, AppSharedState>,
    patch: serde_json::Value,
) -> Result<EnhancementsConfig, String> {
    let next = {
        let mut cur = lock_or_recover(&state.enhancements);
        let mut updated = cur.clone();
        updated.apply_patch(patch)?;
        save_enhancements(&state.enhancements_path, &updated)?;
        *cur = updated.clone();
        updated
    };
    let _ = app.emit("pet-enhancements", &next);
    tray::sync_dynamic_island(&app, next.dynamic_island_enabled);
    Ok(next)
}

#[tauri::command]
async fn open_enhancements_panel(app: AppHandle) {
    tray::open_enhancements_window(&app);
}

#[tauri::command]
fn hide_enhancements_panel(app: AppHandle, state: State<'_, AppSharedState>) {
    tray::close_or_hide_panel(&app, &state, "enhancements");
}

#[tauri::command]
async fn open_music_panel(app: AppHandle) {
    tray::open_music_window(&app);
}

#[tauri::command]
fn hide_music_panel(app: AppHandle, state: State<'_, AppSharedState>) {
    tray::close_or_hide_panel(&app, &state, "music");
}

#[tauri::command]
async fn open_chat_panel(app: AppHandle) {
    tray::open_chat_window(&app);
}

#[tauri::command]
fn hide_chat_panel(app: AppHandle, state: State<'_, AppSharedState>) {
    tray::close_or_hide_panel(&app, &state, "chat");
}

#[tauri::command]
async fn open_todo_panel(app: AppHandle) {
    tray::open_todo_window(&app);
}

#[tauri::command]
fn hide_todo_panel(app: AppHandle, state: State<'_, AppSharedState>) {
    tray::close_or_hide_panel(&app, &state, "todo");
}

#[tauri::command]
fn set_island_size(state: State<'_, AppSharedState>, width: f64, height: f64) {
    state
        .island_pill_w
        .store((width.round() as i32).clamp(180, 356), Ordering::Relaxed);
    state
        .island_pill_h
        .store((height.round() as i32).clamp(32, 180), Ordering::Relaxed);
}

#[tauri::command]
fn notify_island_alert(app: AppHandle, state: State<'_, AppSharedState>, alert: serde_json::Value) {
    if let Some(win) = app.get_webview_window("island") {
        let _ = win.show();
        let _ = app.emit_to("island", "pet-island-alert", &alert);
    } else {
        *lock_or_recover(&state.pending_island_alert) = Some(alert);
        tray::sync_dynamic_island(&app, true);
    }
}

#[tauri::command]
fn take_pending_island_alert(state: State<'_, AppSharedState>) -> serde_json::Value {
    let alert = lock_or_recover(&state.pending_island_alert).take();
    let temporary = !lock_or_recover(&state.enhancements).dynamic_island_enabled;
    serde_json::json!({
        "alert": alert,
        "temporary": temporary,
    })
}

#[tauri::command]
fn dismiss_temp_island(app: AppHandle, state: State<'_, AppSharedState>) {
    let permanent = lock_or_recover(&state.enhancements).dynamic_island_enabled;
    if !permanent {
        tray::sync_dynamic_island(&app, false);
    }
}

#[tauri::command]
fn get_pet_screen_side(state: State<'_, AppSharedState>) -> String {
    let wx = state.win_x.load(Ordering::Relaxed);
    let wy = state.win_y.load(Ordering::Relaxed);
    let (pw, ph, _, _) = physical_window_metrics(state.win_scale_x100.load(Ordering::Relaxed));
    platform::pet_away_from_edge_side(wx, wy, pw, ph).to_string()
}

#[tauri::command]
fn trigger_proactive_bubble(app: AppHandle) {
    let _ = app.emit_to("main", "pet-enhancement-action", "proactive_bubble");
}

#[tauri::command]
async fn ai_chat_complete(
    state: State<'_, AppSharedState>,
    messages: Vec<platform::ChatMessage>,
) -> Result<String, String> {
    let (api_base, api_key, model, sys_prompt) = {
        let cfg = lock_or_recover(&state.enhancements);
        (
            cfg.ai_api_base.clone(),
            cfg.ai_api_key.clone(),
            cfg.ai_model.clone(),
            cfg.ai_system_prompt.clone(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        platform::chat_complete(&api_base, &api_key, &model, &sys_prompt, &messages)
    })
    .await
    .map_err(|e| format!("任务调度失败：{e}"))?
}

#[tauri::command]
fn trigger_feed_fish(app: AppHandle) {
    let _ = app.emit_to("main", "pet-enhancement-action", "feed_fish");
}

#[tauri::command]
fn get_music_state(state: State<'_, AppSharedState>) -> MusicState {
    lock_or_recover(&state.music_state).clone()
}

#[tauri::command]
fn get_current_lyrics(state: State<'_, AppSharedState>) -> LyricsPayload {
    let enr = lock_or_recover(&state.track_enrichment);
    LyricsPayload {
        key: enr.key.clone(),
        lrc: enr.lyrics_lrc.clone(),
        source: enr.lyrics_source.clone(),
    }
}

#[tauri::command]
fn media_control(state: State<'_, AppSharedState>, action: String) {
    lock_or_recover(&state.media_cmds).push_back(format!("ctrl:{action}"));
    state.media_cv.notify_one();
}

#[tauri::command]
fn media_seek(state: State<'_, AppSharedState>, position_ms: u64) {
    state.pending_seek_ms.store(position_ms, Ordering::Relaxed);
    lock_or_recover(&state.media_cmds).push_back(format!("seek:{position_ms}"));
    state.media_cv.notify_one();
}

#[tauri::command]
fn set_master_volume(state: State<'_, AppSharedState>, volume: f32) {
    lock_or_recover(&state.audio_cmds).push_back(format!("vol:{volume}"));
}

#[tauri::command]
fn toggle_master_mute(state: State<'_, AppSharedState>) {
    lock_or_recover(&state.audio_cmds).push_back("mute".to_string());
}

#[tauri::command]
fn select_media_session(state: State<'_, AppSharedState>, session_id: String) {
    *lock_or_recover(&state.preferred_session) = session_id;
}

#[tauri::command]
fn set_panel_open(app: AppHandle, state: State<'_, AppSharedState>, open: bool) {
    state.panel_open.store(open, Ordering::Relaxed);
    if open {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.set_ignore_cursor_events(false);
        }
    }
}

#[tauri::command]
fn begin_drag(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.start_dragging();
    }
}

#[tauri::command]
fn set_hit_regions(state: State<'_, AppSharedState>, regions: Vec<HitRegion>) {
    *lock_or_recover(&state.hit_regions) = regions;
}

#[tauri::command]
fn reset_position(app: AppHandle) {
    reset_pet_window_position(&app);
}

#[tauri::command]
fn reset_window_bounds(app: AppHandle, width: Option<f64>, height: Option<f64>) {
    let _ = (width, height);
    reset_pet_window_position(&app);
}

#[tauri::command]
fn pet_hidden(state: State<'_, AppSharedState>) -> bool {
    *lock_or_recover(&state.pet_hidden)
}

#[tauri::command]
fn set_pet_hidden(app: AppHandle, state: State<'_, AppSharedState>, hidden: bool) {
    *lock_or_recover(&state.pet_hidden) = hidden;
    apply_pet_visibility(&app, hidden);
}

#[tauri::command]
fn show_pet_menu(app: AppHandle) {
    if let (Some(win), Ok(menu)) = (app.get_webview_window("main"), tray::build_pet_menu(&app)) {
        let _ = win.popup_menu(&menu);
    }
}

#[tauri::command]
fn autostart_enabled() -> bool {
    platform::is_autostart_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    platform::set_autostart_enabled(enabled)
}

#[tauri::command]
fn list_running_apps() -> Vec<RunningAppInfo> {
    platform::list_running_apps()
}

#[tauri::command]
fn pick_fullscreen_app() -> Option<RunningAppInfo> {
    None
}

#[tauri::command]
fn request_permission(_kind: String) -> bool {
    true
}

#[tauri::command]
fn open_privacy_settings(_kind: String) {}

#[tauri::command]
async fn check_update() -> Result<updater::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(updater::check_for_update)
        .await
        .map_err(|e| format!("任务调度失败：{e}"))?
}

#[tauri::command]
fn get_update_status() -> Option<updater::UpdateInfo> {
    updater::last_check()
}

#[tauri::command]
async fn download_update(
    app: AppHandle,
    file: String,
    mirrors: Option<Vec<String>>,
    version: Option<String>,
) -> Result<serde_json::Value, String> {
    let mut urls = vec![file];
    for m in mirrors.unwrap_or_default() {
        if !urls.contains(&m) {
            urls.push(m);
        }
    }
    let version = version
        .or_else(|| updater::last_check().map(|i| i.version))
        .unwrap_or_default();
    let path = tauri::async_runtime::spawn_blocking(move || {
        updater::download_installer(&app, &urls, &version)
    })
    .await
    .map_err(|e| format!("任务调度失败：{e}"))??;
    Ok(serde_json::json!({ "path": path.to_string_lossy() }))
}

#[tauri::command]
fn cancel_update() {
    updater::cancel_download();
}

#[tauri::command]
fn reveal_download(path: String) -> Result<(), String> {
    updater::reveal(&path)
}

#[tauri::command]
fn install_update(
    app: AppHandle,
    state: State<'_, AppSharedState>,
    path: String,
) -> Result<(), String> {
    updater::launch_installer(&path)?;
    let _ = lock_or_recover(&state.stats).save();
    {
        let mut s = lock_or_recover(&state.settings);
        s.window_x = Some(state.win_x.load(Ordering::Relaxed));
        s.window_y = Some(state.win_y.load(Ordering::Relaxed));
        let _ = save_settings(&state.settings_path, &s);
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        handle.exit(0);
    });
    Ok(())
}

#[tauri::command]
fn present_win7_frame() {}

#[tauri::command]
fn renderer_heartbeat(state: State<'_, AppSharedState>) {
    state
        .last_heartbeat_ms
        .store(current_ms(), Ordering::Relaxed);
}

#[tauri::command]
fn diag_note(_note: String) {}

#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if (!url.starts_with("https://") && !url.starts_with("http://"))
        || url.contains(['\r', '\n', '\0'])
    {
        return Err("Unsupported URL".to_string());
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            return Err("Failed to open link".to_string());
        }
    }
    Ok(())
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<'_, AppSharedState>) {
    let _ = lock_or_recover(&state.stats).save();
    app.exit(0);
}

pub fn run() {
    #[cfg(windows)]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGS",
            "--js-flags=--max-old-space-size=48 --disk-cache-size=2097152 --renderer-process-limit=2 --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationGuideModelDownloading,OptimizationHintsFetching,MediaRouter",
        );
    }

    if !platform::acquire_single_instance_guard() {
        return;
    }

    let settings_path = default_settings_path();
    let initial_settings = load_settings(&settings_path);
    let enhancements_path = default_enhancements_path();
    let initial_enhancements = load_enhancements(&enhancements_path);
    let stats = Arc::new(Mutex::new(StatsTracker::load(default_stats_path())));
    let hotkeys = Arc::new(Mutex::new(VecDeque::new()));
    let input = Arc::new(Mutex::new(InputAggregator::new()));

    platform::start_input_hook(input.clone(), stats.clone(), hotkeys.clone());

    let shared_state = AppSharedState {
        settings: Mutex::new(initial_settings.clone()),
        settings_path,
        settings_dirty: AtomicBool::new(false),
        enhancements: Mutex::new(initial_enhancements),
        enhancements_path,
        stats,
        music_state: Mutex::new(MusicState::default()),
        preferred_session: Mutex::new(String::new()),
        smtc_snapshot: Mutex::new(None),
        kugou_pos_ms: AtomicU64::new(0),
        pending_seek_ms: AtomicU64::new(u64::MAX),
        track_enrichment: Mutex::new(TrackEnrichment::default()),
        enrich_request: Mutex::new(None),
        enrich_busy: AtomicBool::new(false),
        media_cmds: Arc::new(Mutex::new(VecDeque::new())),
        media_cv: Arc::new(Condvar::new()),
        audio_cmds: Arc::new(Mutex::new(VecDeque::new())),
        enrich_cv: Arc::new(Condvar::new()),
        hotkeys,
        pet_hidden: Mutex::new(false),
        fullscreen_hidden: AtomicBool::new(false),
        panel_open: AtomicBool::new(false),
        panel_focus_mask: AtomicU8::new(0),
        win_x: AtomicI32::new(initial_settings.window_x.unwrap_or(100)),
        win_y: AtomicI32::new(initial_settings.window_y.unwrap_or(100)),
        win_scale_x100: AtomicI32::new(100),
        main_hwnd: AtomicIsize::new(0),
        island_win_x: AtomicI32::new(0),
        island_win_y: AtomicI32::new(0),
        island_scale_x100: AtomicI32::new(100),
        island_pill_w: AtomicI32::new(206),
        island_pill_h: AtomicI32::new(36),
        snap_pending: AtomicBool::new(false),
        last_moved_ms: AtomicU64::new(0),
        hit_regions: Mutex::new(Vec::new()),
        input,
        last_heartbeat_ms: AtomicU64::new(current_ms()),
        pending_island_alert: Mutex::new(None),
    };

    tauri::Builder::default()
        .manage(shared_state)
        .on_window_event(|win, event| match win.label() {
            "main" => match event {
                WindowEvent::Moved(pos) => {
                    let state = win.app_handle().state::<AppSharedState>();
                    state.win_x.store(pos.x, Ordering::Relaxed);
                    state.win_y.store(pos.y, Ordering::Relaxed);
                    state.last_moved_ms.store(current_ms(), Ordering::Relaxed);
                    state.snap_pending.store(true, Ordering::Relaxed);
                    state.settings_dirty.store(true, Ordering::Relaxed);
                }
                WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                    let state = win.app_handle().state::<AppSharedState>();
                    state
                        .win_scale_x100
                        .store((*scale_factor * 100.0).round() as i32, Ordering::Relaxed);
                }
                _ => {}
            },
            "enhancements" | "music" | "chat" | "todo" | "island" => match event {
                WindowEvent::Focused(focused) => {
                    let state = win.app_handle().state::<AppSharedState>();
                    state.set_panel_focused(win.label(), *focused);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    let state = win.app_handle().state::<AppSharedState>();
                    state.set_panel_focused(win.label(), false);
                    if lock_or_recover(&state.enhancements).panel_keep_alive {
                        api.prevent_close();
                        let _ = win.hide();
                    }
                }
                WindowEvent::Destroyed => {
                    let state = win.app_handle().state::<AppSharedState>();
                    state.set_panel_focused(win.label(), false);
                }
                _ => {}
            },
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            platform::wheel::wheel_config,
            platform::wheel::save_wheel,
            platform::wheel::wheel_ready,
            get_state,
            get_settings_state,
            update_settings,
            get_daily_stats,
            reset_daily_stats,
            get_enhancements_config,
            save_enhancements_config,
            patch_enhancements_config,
            open_enhancements_panel,
            hide_enhancements_panel,
            open_music_panel,
            hide_music_panel,
            open_chat_panel,
            hide_chat_panel,
            open_todo_panel,
            hide_todo_panel,
            set_island_size,
            notify_island_alert,
            take_pending_island_alert,
            dismiss_temp_island,
            get_pet_screen_side,
            trigger_proactive_bubble,
            ai_chat_complete,
            trigger_feed_fish,
            get_music_state,
            get_current_lyrics,
            media_control,
            media_seek,
            set_master_volume,
            toggle_master_mute,
            select_media_session,
            set_panel_open,
            begin_drag,
            set_hit_regions,
            reset_position,
            reset_window_bounds,
            pet_hidden,
            set_pet_hidden,
            show_pet_menu,
            autostart_enabled,
            set_autostart,
            list_running_apps,
            pick_fullscreen_app,
            request_permission,
            open_privacy_settings,
            check_update,
            get_update_status,
            download_update,
            cancel_update,
            reveal_download,
            install_update,
            present_win7_frame,
            renderer_heartbeat,
            diag_note,
            open_link,
            quit_app
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::setup_tray(&handle)?;
            if let Err(err) = platform::wheel::setup(&handle) {
                eprintln!("Window wheel: {err}");
            }
            restore_or_reset_window_position(&handle, &initial_settings);
            updater::spawn_startup_check(handle.clone());
            if lock_or_recover(&handle.state::<AppSharedState>().enhancements)
                .dynamic_island_enabled
            {
                tray::sync_dynamic_island(&handle, true);
            }
            if let Some(main_win) = handle.get_webview_window("main") {
                if let Ok(scale) = main_win.scale_factor() {
                    handle
                        .state::<AppSharedState>()
                        .win_scale_x100
                        .store((scale * 100.0).round() as i32, Ordering::Relaxed);
                }
                if let Ok(hwnd) = main_win.hwnd() {
                    let hwnd_val = hwnd.0 as isize;
                    handle
                        .state::<AppSharedState>()
                        .main_hwnd
                        .store(hwnd_val, Ordering::Relaxed);
                    platform::configure_pet_window_show_desktop(hwnd_val);
                }
            }

            // Dedicated smtc-media-host thread (AF-Media-Bar architecture: all SMTC COM calls isolated here)
            let media_handle = handle.clone();
            std::thread::Builder::new()
                .name("smtc-media-host".to_string())
                .spawn(move || {
                    #[cfg(windows)]
                    {
                        let mut reader = platform::SmtcReader::new();
                        let mut kugou_tl = platform::KuGouTimelineReader::new();
                        let mut last_enrich_key = String::new();
                        let mut last_enrich_at_ms: u64 = 0;
                        let mut enrich_retries: u8 = 0;
                        loop {
                            let state = media_handle.state::<AppSharedState>();
                            let pref = lock_or_recover(&state.preferred_session).clone();

                            // Process queued media commands immediately
                            let cmds: Vec<String> = {
                                let mut q = lock_or_recover(&state.media_cmds);
                                q.drain(..).collect()
                            };
                            for cmd in cmds {
                                if let Some(act) = cmd.strip_prefix("ctrl:") {
                                    if !reader.control(&pref, act) {
                                        platform::send_media_key(act);
                                    }
                                } else if let Some(ms_str) = cmd.strip_prefix("seek:") {
                                    if let Ok(ms) = ms_str.parse::<u64>() {
                                        let _ = reader.seek(&pref, ms);
                                    }
                                }
                            }

                            let mut snap = reader.poll(&pref);
                            let now_ms = current_ms();
                            let is_kugou = snap
                                .as_ref()
                                .map(|s| {
                                    s.source == "酷狗音乐"
                                        || s.session_id.to_lowercase().contains("kugou")
                                })
                                .unwrap_or(false);

                            if let Some(ref mut s) = snap {
                                if is_kugou && s.duration_ms == 0 {
                                    if let Some(pos) =
                                        kugou_tl.read_position_ms(s.is_playing, now_ms)
                                    {
                                        s.position_ms = pos;
                                        state.kugou_pos_ms.store(pos, Ordering::Relaxed);
                                    }
                                }
                                let key = format!("{}::{}", s.title, s.artist);
                                if !s.title.is_empty() && key != last_enrich_key {
                                    last_enrich_key = key;
                                    last_enrich_at_ms = now_ms;
                                    enrich_retries = 0;
                                    *lock_or_recover(&state.enrich_request) =
                                        Some((s.title.clone(), s.artist.clone(), true));
                                    state.enrich_cv.notify_one();
                                } else if !s.title.is_empty()
                                    && enrich_retries < 3
                                    && now_ms.saturating_sub(last_enrich_at_ms) >= 3500
                                {
                                    let (missing_cover, missing_lyrics) = {
                                        let enr = lock_or_recover(&state.track_enrichment);
                                        // Do not trust an SMTC thumbnail as proof that the
                                        // current track's art has been resolved: some players
                                        // update metadata before updating the thumbnail.
                                        let cover_miss =
                                            enr.key != key || enr.cover_data_url.is_none();
                                        let lrc_miss =
                                            enr.key != key || enr.lyrics_lrc.trim().is_empty();
                                        (cover_miss, lrc_miss)
                                    };
                                    if missing_cover || missing_lyrics {
                                        last_enrich_at_ms = now_ms;
                                        enrich_retries += 1;
                                        let mut er = lock_or_recover(&state.enrich_request);
                                        if er.is_none() {
                                            *er = Some((
                                                s.title.clone(),
                                                s.artist.clone(),
                                                missing_cover,
                                            ));
                                            state.enrich_cv.notify_one();
                                        }
                                    }
                                }
                            } else {
                                // Window-title fallback mode: only probe KuGou timeline when a player is active
                                let (running, playing) = {
                                    let ms = lock_or_recover(&state.music_state);
                                    (ms.running, ms.is_playing)
                                };
                                if running {
                                    if let Some(pos) = kugou_tl.read_position_ms(playing, now_ms) {
                                        state.kugou_pos_ms.store(pos, Ordering::Relaxed);
                                    }
                                }
                            }

                            let delay = match &snap {
                                Some(s) if s.is_playing => Duration::from_millis(150),
                                Some(_) => Duration::from_millis(450),
                                None => Duration::from_millis(1000),
                            };
                            *lock_or_recover(&state.smtc_snapshot) = snap;
                            let q = lock_or_recover(&state.media_cmds);
                            if q.is_empty() {
                                let _ = state.media_cv.wait_timeout(q, delay);
                            }
                        }
                    }
                })
                .ok();

            // Dedicated music-enricher thread: KuGou song search, official synced LRC & cover art
            let enrich_handle = handle.clone();
            std::thread::Builder::new()
                .name("music-enricher".to_string())
                .spawn(move || {
                    #[cfg(windows)]
                    {
                        let mut cache: HashMap<String, TrackEnrichment> = HashMap::new();
                        loop {
                            let req = {
                                let state = enrich_handle.state::<AppSharedState>();
                                let mut guard = lock_or_recover(&state.enrich_request);
                                while guard.is_none() {
                                    guard = state
                                        .enrich_cv
                                        .wait(guard)
                                        .unwrap_or_else(|e| e.into_inner());
                                }
                                guard.take()
                            };
                            if let Some((title, artist, need_cover)) = req {
                                let state = enrich_handle.state::<AppSharedState>();
                                state.enrich_busy.store(true, Ordering::Relaxed);
                                let key = format!("{title}::{artist}");
                                let emit_immediate_cover = |cover_str: &str| {
                                    let cover_opt = Some(cover_str.to_string());
                                    {
                                        let st = enrich_handle.state::<AppSharedState>();
                                        let is_current = lock_or_recover(&st.smtc_snapshot)
                                            .as_ref()
                                            .map(|snap| {
                                                format!("{}::{}", snap.title, snap.artist) == key
                                            })
                                            .unwrap_or(false);
                                        if is_current {
                                            let mut enr_lock =
                                                lock_or_recover(&st.track_enrichment);
                                            enr_lock.key = key.clone();
                                            enr_lock.cover_data_url = cover_opt.clone();
                                        }
                                    }
                                    let _ = enrich_handle.emit(
                                        "pet-music-cover",
                                        &CoverPayload {
                                            key: key.clone(),
                                            cover_data_url: cover_opt,
                                        },
                                    );
                                };
                                let enr = if let Some(hit) = cache.get(&key) {
                                    if !need_cover || hit.cover_data_url.is_some() {
                                        if let Some(c) = hit.cover_data_url.as_deref() {
                                            emit_immediate_cover(c);
                                        }
                                        hit.clone()
                                    } else {
                                        let fetched =
                                            platform::fetch_track_enrichment_with_cover_cb(
                                                &title,
                                                &artist,
                                                true,
                                                emit_immediate_cover,
                                            );
                                        if fetched.cover_data_url.is_some()
                                            || !fetched.lyrics_lrc.is_empty()
                                        {
                                            cache.insert(key.clone(), fetched.clone());
                                        }
                                        fetched
                                    }
                                } else {
                                    if cache.len() >= 64 {
                                        cache.clear();
                                    }
                                    let fetched = platform::fetch_track_enrichment_with_cover_cb(
                                        &title,
                                        &artist,
                                        need_cover,
                                        emit_immediate_cover,
                                    );
                                    if fetched.cover_data_url.is_some()
                                        || !fetched.lyrics_lrc.is_empty()
                                    {
                                        cache.insert(key.clone(), fetched.clone());
                                    }
                                    fetched
                                };
                                let payload = LyricsPayload {
                                    key: enr.key.clone(),
                                    lrc: enr.lyrics_lrc.clone(),
                                    source: enr.lyrics_source.clone(),
                                };
                                let cover_now = enr.cover_data_url.clone();
                                {
                                    let st = enrich_handle.state::<AppSharedState>();
                                    let is_current = lock_or_recover(&st.smtc_snapshot)
                                        .as_ref()
                                        .map(|snap| {
                                            format!("{}::{}", snap.title, snap.artist) == enr.key
                                        })
                                        .unwrap_or(false);
                                    if is_current {
                                        *lock_or_recover(&st.track_enrichment) = enr;
                                    }
                                    st.enrich_busy.store(false, Ordering::Relaxed);
                                }
                                let _ = enrich_handle.emit("pet-lyrics", &payload);
                                if cover_now.is_some() {
                                    let _ = enrich_handle.emit(
                                        "pet-music-cover",
                                        &CoverPayload {
                                            key: payload.key.clone(),
                                            cover_data_url: cover_now,
                                        },
                                    );
                                }
                            }
                        }
                    }
                })
                .ok();

            // Adaptive emitter loop (30Hz active, 12.5Hz idle): zero blocking UI-thread calls
            std::thread::Builder::new()
                .name("pet-input-emitter".to_string())
                .spawn(move || {
                    let mut last_ignore_cursor: Option<bool> = None;
                    let mut last_emitted: Option<InputFrame> = None;
                    let mut last_music_emitted: Option<MusicState> = None;
                    let mut last_cover_emitted: (String, Option<String>) = (String::new(), None);
                    let mut last_audio_active_ms: u64 = 0;
                    // Pause-freeze guard: (track key, last playing position, sampled at ms)
                    let mut last_playing_pos: Option<(String, u64, u64)> = None;
                    // (track key, frozen position, stale position reported by the player)
                    let mut paused_hold: Option<(String, u64, u64)> = None;
                    let mut cached_fallback: Option<(String, String, String)> = None;
                    let mut last_fallback_enrich_key = String::new();
                    let mut last_bg_luma: Option<f32> = None;
                    let mut last_island_ignore: Option<bool> = None;
                    let mut auto_swap_elapsed_sec: u32 = 0;
                    let mut last_auto_swap_breed = String::new();
                    let mut last_stats_sig: Option<(u64, u64, u32, u32)> = None;
                    let mut cached_vol: (f32, bool) = (1.0, false);
                    let mut vol_initialized = false;
                    let mut force_luma = true;
                    let mut last_activity_ms: u64 = current_ms();
                    let mut last_500ms: u64 = 0;
                    let mut last_1s: u64 = 0;
                    let mut last_2s: u64 = 0;
                    let mut last_3s: u64 = 0;
                    let mut last_15s: u64 = current_ms();
                    let mut last_input_emit_ms: u64 = 0;
                    let mut last_keep_vis_ms: u64 = 0;
                    let mut last_peak_emit_ms: u64 = 0;
                    #[cfg(windows)]
                    let mut audio_ctrl = platform::AudioController::new();

                    loop {
                        let idle = current_ms().saturating_sub(last_activity_ms) >= 2500;
                        std::thread::sleep(Duration::from_millis(if idle { 80 } else { 33 }));
                        let now = current_ms();
                        let due_500 = now.saturating_sub(last_500ms) >= 500;
                        let due_1s = now.saturating_sub(last_1s) >= 1000;
                        let due_2s = now.saturating_sub(last_2s) >= 2000;
                        let due_3s = now.saturating_sub(last_3s) >= 3000;
                        let due_15s = now.saturating_sub(last_15s) >= 15000;

                        let state = handle.state::<AppSharedState>();

                        // Magnetic screen-edge snap after drag release
                        if state.snap_pending.load(Ordering::Relaxed) {
                            last_activity_ms = now;
                            if !platform::is_vk_down(0x01)
                                && now.saturating_sub(state.last_moved_ms.load(Ordering::Relaxed))
                                    >= 80
                            {
                                state.snap_pending.store(false, Ordering::Relaxed);
                                force_luma = true;
                                let wx = state.win_x.load(Ordering::Relaxed);
                                let wy = state.win_y.load(Ordering::Relaxed);
                                let (pw, ph, insets, threshold) = physical_window_metrics(
                                    state.win_scale_x100.load(Ordering::Relaxed),
                                );
                                let (sx, sy) = platform::snap_window_position(
                                    wx, wy, pw, ph, insets, threshold,
                                );
                                if (sx, sy) != (wx, wy) {
                                    state.win_x.store(sx, Ordering::Relaxed);
                                    state.win_y.store(sy, Ordering::Relaxed);
                                    state.settings_dirty.store(true, Ordering::Relaxed);
                                    if let Some(win) = handle.get_webview_window("main") {
                                        let _ = win.set_position(Position::Physical(
                                            PhysicalPosition { x: sx, y: sy },
                                        ));
                                    }
                                }
                                let side = platform::pet_away_from_edge_side(sx, sy, pw, ph);
                                let _ = handle.emit_to("main", "pet-screen-side", side);
                            }
                        }

                        // Drain queued global hotkeys
                        let pending_hotkeys: Vec<&'static str> = {
                            let mut q = lock_or_recover(&state.hotkeys);
                            q.drain(..).collect()
                        };
                        for act in pending_hotkeys {
                            last_activity_ms = now;
                            tray::handle_menu_action(&handle, act);
                        }

                        let (paused, privacy_mode, click_through, always_on_top, hide_fs) = {
                            let s = lock_or_recover(&state.settings);
                            (
                                s.paused,
                                s.privacy_mode,
                                s.click_through,
                                s.always_on_top,
                                s.hide_in_fullscreen,
                            )
                        };

                        // Check password field every ~500ms (skipping own process)
                        let sys_priv = if due_500 {
                            Some(platform::is_focused_password_field())
                        } else {
                            None
                        };

                        let (frame, cursor_rel) = {
                            let mut agg = lock_or_recover(&state.input);
                            if let Some(sp) = sys_priv {
                                agg.set_system_privacy(sp);
                            }
                            agg.reconcile_physical_state(now, platform::is_vk_down);
                            let rel = sync_cursor_from_atomics(&state, &mut agg);
                            (agg.snapshot(paused, privacy_mode, now), rel)
                        };

                        // Only emit when state changed or every ~2s keepalive
                        let changed = match &last_emitted {
                            None => true,
                            Some(prev) => {
                                prev.cursor != frame.cursor
                                    || prev.keys != frame.keys
                                    || prev.buttons != frame.buttons
                                    || prev.pulses != frame.pulses
                                    || prev.typing_active != frame.typing_active
                                    || prev.privacy != frame.privacy
                                    || prev.system_privacy != frame.system_privacy
                                    || prev.paused != frame.paused
                                    || prev.caps_lock != frame.caps_lock
                            }
                        };
                        if changed {
                            last_activity_ms = now;
                        }
                        if changed || now.saturating_sub(last_input_emit_ms) >= 2000 {
                            last_input_emit_ms = now;
                            let _ = handle.emit_to("main", "pet-input", &frame);
                            last_emitted = Some(frame);
                        }

                        // Dynamic HitRegion click-through when not forced & panel closed
                        let panel_open = state.panel_open.load(Ordering::Relaxed);
                        if panel_open {
                            last_activity_ms = now;
                        }
                        let music_running = lock_or_recover(&state.music_state).running;
                        let show_top_bar = lock_or_recover(&state.enhancements).show_top_music_bar;
                        let should_ignore = if click_through {
                            true
                        } else if panel_open {
                            false
                        } else if let Some((rx, ry)) = cursor_rel {
                            let regions = lock_or_recover(&state.hit_regions);
                            !is_cursor_in_hit_regions(
                                rx,
                                ry,
                                &regions,
                                music_running && show_top_bar,
                            )
                        } else {
                            false
                        };

                        if last_ignore_cursor != Some(should_ignore) {
                            last_ignore_cursor = Some(should_ignore);
                            if let Some(win) = handle.get_webview_window("main") {
                                let _ = win.set_ignore_cursor_events(should_ignore);
                            }
                        }

                        // Dynamic click-through on fixed-size 360x190 Dynamic Island window
                        if let Some(isl_win) = handle.get_webview_window("island") {
                            let isl_ignore = if let Some((cx, cy)) =
                                platform::get_cursor_screen_pos()
                            {
                                let ix0 = state.island_win_x.load(Ordering::Relaxed);
                                let iy0 = state.island_win_y.load(Ordering::Relaxed);
                                let isc = (state.island_scale_x100.load(Ordering::Relaxed).max(50)
                                    as f64)
                                    / 100.0;
                                let rx = (cx as f64 - ix0 as f64) / isc;
                                let ry = (cy as f64 - iy0 as f64) / isc;
                                let pw = state.island_pill_w.load(Ordering::Relaxed) as f64;
                                let ph = state.island_pill_h.load(Ordering::Relaxed) as f64;
                                let half_w = pw * 0.5 + 12.0;
                                !(rx >= 180.0 - half_w
                                    && rx <= 180.0 + half_w
                                    && ry >= 0.0
                                    && ry <= 4.0 + ph + 12.0)
                            } else {
                                true
                            };
                            if last_island_ignore != Some(isl_ignore) {
                                last_island_ignore = Some(isl_ignore);
                                let _ = isl_win.set_ignore_cursor_events(isl_ignore);
                            }
                        } else {
                            last_island_ignore = None;
                        }

                        // Keep pet visible when user clicks Windows "Show Desktop" (Win+D),
                        // without stealing Z-order above visible Music / Control panels.
                        if now.saturating_sub(last_keep_vis_ms) >= 180 {
                            last_keep_vis_ms = now;
                            let user_hidden = *lock_or_recover(&state.pet_hidden);
                            let fs_hidden = state.fullscreen_hidden.load(Ordering::Relaxed);
                            let panel_focused = state.any_panel_focused();
                            if !user_hidden && !fs_hidden && !panel_focused {
                                let hwnd_val = state.main_hwnd.load(Ordering::Relaxed);
                                platform::keep_pet_visible_on_desktop(hwnd_val, always_on_top);
                            }
                        }

                        let has_smtc = lock_or_recover(&state.smtc_snapshot).is_some();
                        if has_smtc {
                            cached_fallback = None;
                        } else if due_3s {
                            #[cfg(windows)]
                            {
                                cached_fallback = platform::detect_music_player();
                            }
                        }
                        let player_present = has_smtc || cached_fallback.is_some();

                        // Sample live Windows speaker audio peak & master volume + handle volume/mute cmds
                        #[cfg(windows)]
                        let (audio_peak, beat, vol_now, muted_now) = {
                            let cmds: Vec<String> = {
                                let mut q = lock_or_recover(&state.audio_cmds);
                                q.drain(..).collect()
                            };
                            let had_cmds = !cmds.is_empty();
                            for cmd in cmds {
                                if let Some(v_str) = cmd.strip_prefix("vol:") {
                                    if let Ok(v) = v_str.parse::<f32>() {
                                        audio_ctrl.set_volume(v);
                                    }
                                } else if cmd == "mute" {
                                    audio_ctrl.toggle_mute();
                                }
                            }
                            let (p, b) = if player_present {
                                audio_ctrl.sample_peak()
                            } else {
                                (0.0, false)
                            };
                            if !vol_initialized || had_cmds || due_500 {
                                cached_vol = audio_ctrl.get_volume_and_mute();
                                vol_initialized = true;
                            }
                            (p, b, cached_vol.0, cached_vol.1)
                        };
                        #[cfg(not(windows))]
                        let (audio_peak, beat, vol_now, muted_now) = (0.0f32, false, 1.0f32, false);

                        if audio_peak > 0.008 {
                            last_audio_active_ms = now;
                        }

                        if !has_smtc {
                            if let Some((_src, title, artist)) = &cached_fallback {
                                let fk = format!("{title}::{artist}");
                                if !title.is_empty() && fk != last_fallback_enrich_key {
                                    last_fallback_enrich_key = fk;
                                    let mut er = lock_or_recover(&state.enrich_request);
                                    if er.is_none() {
                                        *er = Some((title.clone(), artist.clone(), true));
                                        state.enrich_cv.notify_one();
                                    }
                                }
                            }
                        }

                        let music_snap = {
                            let smtc_opt = lock_or_recover(&state.smtc_snapshot);
                            let enr = lock_or_recover(&state.track_enrichment);
                            let mut ms = lock_or_recover(&state.music_state);
                            if let Some(s) = &*smtc_opt {
                                ms.running = s.running;
                                ms.source = s.source.clone();
                                ms.session_id = s.session_id.clone();
                                ms.sessions = s.sessions.clone();
                                ms.title = s.title.clone();
                                ms.artist = s.artist.clone();
                                ms.album = s.album.clone();
                                ms.cover_data_url = s.cover_data_url.clone();
                                ms.is_playing = s.is_playing;
                                ms.can_seek = s.can_seek;
                                ms.position_ms = s.position_ms;
                                ms.duration_ms = s.duration_ms;
                            } else if let Some((src, title, artist)) = &cached_fallback {
                                ms.running = true;
                                ms.source = src.clone();
                                ms.session_id.clear();
                                ms.sessions.clear();
                                ms.title = title.clone();
                                ms.artist = artist.clone();
                                ms.album.clear();
                                ms.cover_data_url = None;
                                ms.is_playing = now.saturating_sub(last_audio_active_ms) < 1500;
                                ms.can_seek = false;
                                ms.position_ms = 0;
                                ms.duration_ms = 0;
                            } else {
                                ms.running = false;
                                ms.source.clear();
                                ms.session_id.clear();
                                ms.sessions.clear();
                                ms.title.clear();
                                ms.artist.clear();
                                ms.album.clear();
                                ms.cover_data_url = None;
                                ms.is_playing = false;
                                ms.can_seek = false;
                                ms.position_ms = 0;
                                ms.duration_ms = 0;
                            }
                            let cur_key = format!("{}::{}", ms.title, ms.artist);
                            if ms.running && !ms.title.is_empty() && enr.key == cur_key {
                                // Prefer the track-keyed lookup once available. SMTC can
                                // briefly report artwork belonging to the previous track.
                                if enr.cover_data_url.is_some() {
                                    ms.cover_data_url = enr.cover_data_url.clone();
                                }
                                if ms.duration_ms == 0 && enr.duration_ms > 0 {
                                    ms.duration_ms = enr.duration_ms;
                                }
                            }
                            if ms.running && ms.source == "酷狗音乐" && ms.position_ms == 0 {
                                let kg_pos = state.kugou_pos_ms.load(Ordering::Relaxed);
                                if kg_pos > 0 {
                                    ms.position_ms = if ms.duration_ms > 0 {
                                        kg_pos.min(ms.duration_ms)
                                    } else {
                                        kg_pos
                                    };
                                }
                            }
                            // Many players (KuGou / NetEase / QQ...) only refresh the SMTC timeline
                            // on track change, and KuGou's in-memory clock may reset on pause. While
                            // playing we extrapolate, but once paused the raw (stale) position would
                            // snap the progress bar & lyrics back to the start. Freeze the last
                            // playing position instead, until the player reports a real new value
                            // (e.g. a seek while paused) or playback resumes / track changes.
                            let pending_seek =
                                state.pending_seek_ms.swap(u64::MAX, Ordering::Relaxed);
                            if ms.running && !ms.title.is_empty() {
                                if pending_seek != u64::MAX {
                                    let seek_pos = if ms.duration_ms > 0 {
                                        pending_seek.min(ms.duration_ms)
                                    } else {
                                        pending_seek
                                    };
                                    if ms.is_playing {
                                        ms.position_ms = seek_pos;
                                        last_playing_pos = Some((cur_key.clone(), seek_pos, now));
                                        paused_hold = None;
                                    } else {
                                        let reported = ms.position_ms;
                                        ms.position_ms = seek_pos;
                                        paused_hold = Some((cur_key.clone(), seek_pos, reported));
                                        last_playing_pos = None;
                                    }
                                } else if ms.is_playing {
                                    last_playing_pos = Some((cur_key.clone(), ms.position_ms, now));
                                    paused_hold = None;
                                } else {
                                    let reported = ms.position_ms;
                                    let mut keep_hold = false;
                                    if let Some((hk, frozen, stale)) = &paused_hold {
                                        if *hk == cur_key && reported.abs_diff(*stale) <= 1500 {
                                            ms.position_ms = *frozen;
                                            keep_hold = true;
                                        }
                                    }
                                    if !keep_hold {
                                        paused_hold = None;
                                        if let Some((lk, lpos, lat)) = &last_playing_pos {
                                            if *lk == cur_key
                                                && now.saturating_sub(*lat) < 5000
                                                && reported.saturating_add(1500) < *lpos
                                            {
                                                let frozen = if ms.duration_ms > 0 {
                                                    (*lpos).min(ms.duration_ms)
                                                } else {
                                                    *lpos
                                                };
                                                paused_hold =
                                                    Some((cur_key.clone(), frozen, reported));
                                                ms.position_ms = frozen;
                                            }
                                        }
                                        // Only arm the freeze right after a playing -> paused edge
                                        last_playing_pos = None;
                                    }
                                }
                            } else {
                                last_playing_pos = None;
                                paused_hold = None;
                            }
                            ms.audio_peak = if ms.running && ms.is_playing {
                                audio_peak
                            } else {
                                0.0
                            };
                            ms.beat = ms.running && ms.is_playing && beat;
                            ms.volume = vol_now;
                            ms.muted = muted_now;
                            ms.clone()
                        };

                        let cur_cover_pair = (
                            format!("{}::{}", music_snap.title, music_snap.artist),
                            music_snap.cover_data_url.clone(),
                        );
                        if cur_cover_pair != last_cover_emitted {
                            last_cover_emitted = cur_cover_pair.clone();
                            let _ = handle.emit(
                                "pet-music-cover",
                                &CoverPayload {
                                    key: cur_cover_pair.0,
                                    cover_data_url: cur_cover_pair.1,
                                },
                            );
                        }

                        let music_struct_changed = match &last_music_emitted {
                            None => true,
                            Some(prev) => {
                                prev.running != music_snap.running
                                    || prev.title != music_snap.title
                                    || prev.artist != music_snap.artist
                                    || prev.is_playing != music_snap.is_playing
                                    || prev.can_seek != music_snap.can_seek
                                    || prev.position_ms != music_snap.position_ms
                                    || prev.duration_ms != music_snap.duration_ms
                                    || (prev.volume - music_snap.volume).abs() > 0.01
                                    || prev.muted != music_snap.muted
                            }
                        };
                        if music_snap.is_playing {
                            last_activity_ms = now;
                        }
                        let peak_active = music_snap.audio_peak > 0.005
                            || last_music_emitted
                                .as_ref()
                                .map(|p| p.audio_peak > 0.005)
                                .unwrap_or(false);
                        if music_struct_changed
                            || (peak_active && now.saturating_sub(last_peak_emit_ms) >= 95)
                        {
                            last_peak_emit_ms = now;
                            let mut emit_snap = music_snap.clone();
                            emit_snap.cover_data_url = None;
                            let _ = handle.emit("pet-music", &emit_snap);
                            last_music_emitted = Some(emit_snap);
                        }

                        // Every ~3s (or right after window snap): sample bg luma
                        if force_luma || due_3s {
                            force_luma = false;
                            let user_hidden = *lock_or_recover(&state.pet_hidden);
                            let fs_hidden = state.fullscreen_hidden.load(Ordering::Relaxed);
                            if !user_hidden && !fs_hidden {
                                let wx = state.win_x.load(Ordering::Relaxed);
                                let wy = state.win_y.load(Ordering::Relaxed);
                                let (pw, ph, _, _) = physical_window_metrics(
                                    state.win_scale_x100.load(Ordering::Relaxed),
                                );
                                if let Some(luma) = platform::sample_screen_luma(wx, wy, pw, ph) {
                                    if last_bg_luma
                                        .map(|p| (p - luma).abs() > 0.03)
                                        .unwrap_or(true)
                                    {
                                        last_bg_luma = Some(luma);
                                        let _ = handle.emit_to("main", "pet-bg-luma", luma);
                                    }
                                }
                            }
                        }

                        // Every ~500ms: refresh WPM, deduplicated stats emit, check fullscreen
                        if due_500 {
                            last_500ms = now;
                            let user_hidden = *lock_or_recover(&state.pet_hidden);
                            let stats_snap = {
                                let mut st = lock_or_recover(&state.stats);
                                st.refresh_wpm(now);
                                st.data.clone()
                            };
                            let sig = (
                                stats_snap.today_keys,
                                stats_snap.today_clicks,
                                stats_snap.current_wpm,
                                stats_snap.peak_wpm,
                            );
                            if last_stats_sig != Some(sig)
                                || handle.get_webview_window("enhancements").is_some()
                            {
                                last_stats_sig = Some(sig);
                                let _ = handle.emit("pet-stats", &stats_snap);
                            }

                            if !user_hidden && hide_fs {
                                let targets =
                                    lock_or_recover(&state.settings).fullscreen_targets.clone();
                                let fs_now = platform::is_foreground_fullscreen(&targets);
                                let was_fs =
                                    state.fullscreen_hidden.swap(fs_now, Ordering::Relaxed);
                                if fs_now != was_fs {
                                    apply_pet_visibility(&handle, fs_now);
                                }
                            } else if state.fullscreen_hidden.swap(false, Ordering::Relaxed)
                                && !user_hidden
                            {
                                apply_pet_visibility(&handle, false);
                            }
                        }

                        // Every ~1s: record active breed duty second & auto-swap timer
                        if due_1s {
                            last_1s = now;
                            let (breed, auto_swap, auto_swap_minutes) = {
                                let s = lock_or_recover(&state.settings);
                                (s.breed.clone(), s.auto_swap, s.auto_swap_minutes)
                            };
                            {
                                let mut st = lock_or_recover(&state.stats);
                                st.record_breed_second(&breed);
                            }
                            if !auto_swap || breed != last_auto_swap_breed {
                                auto_swap_elapsed_sec = 0;
                                last_auto_swap_breed = breed.clone();
                            }
                            if auto_swap && !paused {
                                auto_swap_elapsed_sec = auto_swap_elapsed_sec.saturating_add(1);
                                let target_sec = auto_swap_minutes.max(1).saturating_mul(60);
                                if auto_swap_elapsed_sec >= target_sec {
                                    auto_swap_elapsed_sec = 0;
                                    tray::handle_menu_action(&handle, "next_breed");
                                    last_auto_swap_breed =
                                        lock_or_recover(&state.settings).breed.clone();
                                }
                            }
                        }

                        // Every ~2s: flush window position if moved
                        if due_2s {
                            last_2s = now;
                            if state.settings_dirty.swap(false, Ordering::Relaxed) {
                                let wx = state.win_x.load(Ordering::Relaxed);
                                let wy = state.win_y.load(Ordering::Relaxed);
                                let mut s = lock_or_recover(&state.settings);
                                s.window_x = Some(wx);
                                s.window_y = Some(wy);
                                let _ = save_settings(&state.settings_path, &s);
                            }
                        }

                        if due_3s {
                            last_3s = now;
                        }

                        // Every ~15s: persist stats to disk
                        if due_15s {
                            last_15s = now;
                            let _ = lock_or_recover(&state.stats).save();
                        }
                    }
                })
                .ok();

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running MeowKeys");
}
