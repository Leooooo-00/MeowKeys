use crate::{
    apply_pet_visibility, broadcast_settings, lock_or_recover, reset_pet_window_position,
    AppSharedState,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewUrl,
    WebviewWindowBuilder,
};

static ENHANCEMENTS_BUILDING: AtomicBool = AtomicBool::new(false);
static MUSIC_BUILDING: AtomicBool = AtomicBool::new(false);
static CHAT_BUILDING: AtomicBool = AtomicBool::new(false);
static TODO_BUILDING: AtomicBool = AtomicBool::new(false);
static ISLAND_BUILDING: AtomicBool = AtomicBool::new(false);

const BREEDS: [&str; 8] = [
    "black",
    "siamese",
    "huangzongzi",
    "wangcai",
    "tuxedo",
    "ragdoll",
    "bengal",
    "lihua",
];

pub fn open_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("enhancements") {
        let _ = win.show();
        let _ = win.set_focus();
        let _ = app.emit_to("enhancements", "pet-panel-tab", "settings");
        return;
    }
    open_enhancements_window(app);
}

fn compute_panel_position(app: &AppHandle, win_w: f64, win_h: f64) -> Option<(f64, f64)> {
    let main_win = app.get_webview_window("main")?;
    let m_pos = main_win.outer_position().ok()?;
    let scale = main_win
        .scale_factor()
        .ok()
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0);
    let mon = main_win.current_monitor().ok().flatten()?;
    let wa = mon.work_area();

    let work_left = wa.position.x as f64 / scale;
    let work_top = wa.position.y as f64 / scale;
    let work_right = work_left + wa.size.width as f64 / scale;
    let work_bottom = work_top + wa.size.height as f64 / scale;

    let mx = m_pos.x as f64 / scale;
    let my = m_pos.y as f64 / scale;
    let gap = 12.0;

    let px = if mx + 282.0 > (work_left + work_right) / 2.0 {
        (mx - win_w - gap).max(work_left + 8.0)
    } else {
        (mx + 564.0 + gap).min(work_right - win_w - 8.0)
    };
    let max_y = (work_bottom - win_h - 8.0).max(work_top + 8.0);
    let py = my.clamp(work_top + 8.0, max_y);
    Some((px, py))
}

pub fn close_or_hide_panel(app: &AppHandle, state: &AppSharedState, label: &str) {
    state.set_panel_focused(label, false);
    if let Some(win) = app.get_webview_window(label) {
        let keep_alive = lock_or_recover(&state.enhancements).panel_keep_alive;
        if keep_alive {
            let _ = win.hide();
        } else {
            let _ = win.destroy();
        }
    }
}

struct PanelSpec {
    label: &'static str,
    url: &'static str,
    title: &'static str,
    width: f64,
    height: f64,
    min_width: f64,
    min_height: f64,
    building: &'static AtomicBool,
}

const ENHANCEMENTS_PANEL: PanelSpec = PanelSpec {
    label: "enhancements",
    url: "enhancements.html",
    title: "MeowKeys 控制面板",
    width: 430.0,
    height: 540.0,
    min_width: 380.0,
    min_height: 440.0,
    building: &ENHANCEMENTS_BUILDING,
};

const MUSIC_PANEL: PanelSpec = PanelSpec {
    label: "music",
    url: "music-panel.html",
    title: "MeowKeys · 音乐面板",
    width: 380.0,
    height: 440.0,
    min_width: 360.0,
    min_height: 380.0,
    building: &MUSIC_BUILDING,
};

const CHAT_PANEL: PanelSpec = PanelSpec {
    label: "chat",
    url: "chat-panel.html",
    title: "Meow",
    width: 400.0,
    height: 520.0,
    min_width: 350.0,
    min_height: 400.0,
    building: &CHAT_BUILDING,
};

const TODO_PANEL: PanelSpec = PanelSpec {
    label: "todo",
    url: "todo-panel.html",
    title: "MeowKeys · 待办清单",
    width: 340.0,
    height: 420.0,
    min_width: 300.0,
    min_height: 320.0,
    building: &TODO_BUILDING,
};

fn open_or_toggle_panel(app: &AppHandle, spec: &'static PanelSpec) {
    if let Some(win) = app.get_webview_window(spec.label) {
        let pos = compute_panel_position(app, spec.width, spec.height);
        let handle = app.clone();
        let label = spec.label;
        let win_w = spec.width;
        let win_h = spec.height;
        let _ = app.run_on_main_thread(move || {
            if win.is_visible().unwrap_or(false) {
                let state = handle.state::<AppSharedState>();
                close_or_hide_panel(&handle, &state, label);
            } else {
                let _ = win.set_size(Size::Logical(LogicalSize {
                    width: win_w,
                    height: win_h,
                }));
                if let Some((px, py)) = pos {
                    let _ = win.set_position(Position::Logical(LogicalPosition { x: px, y: py }));
                }
                let _ = win.set_always_on_top(true);
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        });
        return;
    }

    if spec.building.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let pos = compute_panel_position(&handle, spec.width, spec.height);
        let mut builder =
            WebviewWindowBuilder::new(&handle, spec.label, WebviewUrl::App(spec.url.into()))
                .title(spec.title)
                .inner_size(spec.width, spec.height)
                .min_inner_size(spec.min_width, spec.min_height)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .resizable(true);

        if let Some((x, y)) = pos {
            builder = builder.position(x, y);
        } else {
            builder = builder.center();
        }
        if let Ok(win) = builder.build() {
            let h2 = handle.clone();
            let win_w = spec.width;
            let win_h = spec.height;
            let _ = h2.run_on_main_thread(move || {
                let _ = win.set_size(Size::Logical(LogicalSize {
                    width: win_w,
                    height: win_h,
                }));
                let _ = win.set_always_on_top(true);
                let _ = win.set_focus();
            });
        }
        spec.building.store(false, Ordering::SeqCst);
    });
}

pub fn open_enhancements_window(app: &AppHandle) {
    open_or_toggle_panel(app, &ENHANCEMENTS_PANEL);
}

pub fn open_music_window(app: &AppHandle) {
    open_or_toggle_panel(app, &MUSIC_PANEL);
}

pub fn open_chat_window(app: &AppHandle) {
    open_or_toggle_panel(app, &CHAT_PANEL);
}

pub fn open_todo_window(app: &AppHandle) {
    open_or_toggle_panel(app, &TODO_PANEL);
}

fn compute_island_position(app: &AppHandle, width: f64, position: &str) -> Option<(f64, f64)> {
    let win = app
        .get_webview_window("main")
        .or_else(|| app.get_webview_window("island"));
    let mon = win
        .as_ref()
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let scale = mon.scale_factor();
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let wa = mon.work_area();
    let work_left = wa.position.x as f64 / scale;
    let work_top = wa.position.y as f64 / scale;
    let work_w = wa.size.width as f64 / scale;
    let ratio = match position {
        "left" => 0.25,
        "right" => 0.75,
        _ => 0.5,
    };
    let max_x = (work_left + work_w - width - 8.0).max(work_left + 8.0);
    let x = (work_left + work_w * ratio - width / 2.0).clamp(work_left + 8.0, max_x);
    Some((x, work_top + 4.0))
}

pub fn sync_dynamic_island(app: &AppHandle, enabled: bool) {
    if !enabled {
        if let Some(win) = app.get_webview_window("island") {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                handle
                    .state::<AppSharedState>()
                    .set_panel_focused("island", false);
                let _ = win.destroy();
            });
        }
        return;
    }

    let pos_mode = lock_or_recover(&app.state::<AppSharedState>().enhancements)
        .dynamic_island_position
        .clone();

    if let Some(win) = app.get_webview_window("island") {
        let pos = compute_island_position(app, 360.0, &pos_mode);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some((x, y)) = pos {
                let _ = win.set_position(Position::Logical(LogicalPosition { x, y }));
            }
            if let Ok(outer) = win.outer_position() {
                let st = handle.state::<AppSharedState>();
                st.island_win_x.store(outer.x, Ordering::Relaxed);
                st.island_win_y.store(outer.y, Ordering::Relaxed);
            }
            if let Ok(sf) = win.scale_factor() {
                handle
                    .state::<AppSharedState>()
                    .island_scale_x100
                    .store((sf * 100.0).round() as i32, Ordering::Relaxed);
            }
            let _ = win.set_always_on_top(true);
            let _ = win.show();
        });
        return;
    }

    if ISLAND_BUILDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let pos = compute_island_position(&handle, 360.0, &pos_mode);
        let mut builder =
            WebviewWindowBuilder::new(&handle, "island", WebviewUrl::App("island.html".into()))
                .title("MeowKeys · 灵动岛")
                .inner_size(360.0, 190.0)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .resizable(false);
        if let Some((x, y)) = pos {
            builder = builder.position(x, y);
        }
        if let Ok(win) = builder.build() {
            let h2 = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                let _ = win.set_size(Size::Logical(LogicalSize {
                    width: 360.0,
                    height: 190.0,
                }));
                let st = h2.state::<AppSharedState>();
                st.island_pill_w.store(206, Ordering::Relaxed);
                st.island_pill_h.store(36, Ordering::Relaxed);
                if let Ok(outer) = win.outer_position() {
                    st.island_win_x.store(outer.x, Ordering::Relaxed);
                    st.island_win_y.store(outer.y, Ordering::Relaxed);
                }
                if let Ok(sf) = win.scale_factor() {
                    st.island_scale_x100
                        .store((sf * 100.0).round() as i32, Ordering::Relaxed);
                }
                let _ = win.set_always_on_top(true);
            });
        }
        ISLAND_BUILDING.store(false, Ordering::SeqCst);
    });
}

pub fn build_pet_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let toggle_panel = MenuItem::with_id(
        app,
        "toggle_panel",
        "控制面板 (Ctrl+Alt+E)",
        true,
        None::<&str>,
    )?;
    let toggle_music = MenuItem::with_id(app, "toggle_music", "音乐面板", true, None::<&str>)?;
    let toggle_chat = MenuItem::with_id(app, "toggle_chat", "AI 对话面板", true, None::<&str>)?;
    let toggle_todo = MenuItem::with_id(app, "toggle_todo", "待办清单", true, None::<&str>)?;
    let toggle_island = MenuItem::with_id(app, "toggle_island", "灵动岛", true, None::<&str>)?;
    let feed_fish = MenuItem::with_id(app, "feed_fish", "喂小鱼干 🐟", true, None::<&str>)?;
    let next_breed = MenuItem::with_id(
        app,
        "next_breed",
        "下一只猫咪 (Ctrl+Alt+N)",
        true,
        None::<&str>,
    )?;
    let toggle_vis = MenuItem::with_id(
        app,
        "visibility",
        "显示 / 隐藏桌宠 (Ctrl+Alt+C)",
        true,
        None::<&str>,
    )?;
    let toggle_pause = MenuItem::with_id(app, "pause", "暂停 / 恢复同步", true, None::<&str>)?;
    let toggle_click = MenuItem::with_id(
        app,
        "clickthrough",
        "切换完全穿透 (Ctrl+Alt+T)",
        true,
        None::<&str>,
    )?;
    let reset_pos = MenuItem::with_id(app, "reset", "重置桌宠位置", true, None::<&str>)?;
    let open_settings = MenuItem::with_id(app, "settings", "设置…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &toggle_panel,
            &toggle_music,
            &toggle_chat,
            &toggle_todo,
            &toggle_island,
            &feed_fish,
            &next_breed,
            &toggle_vis,
            &toggle_pause,
            &toggle_click,
            &reset_pos,
            &open_settings,
            &quit,
        ],
    )
}

pub fn handle_menu_action(app: &AppHandle, id: &str) {
    let state = app.state::<AppSharedState>();
    match id {
        "toggle_panel" => {
            open_enhancements_window(app);
        }
        "toggle_music" => {
            open_music_window(app);
        }
        "toggle_chat" => {
            open_chat_window(app);
        }
        "toggle_todo" => {
            open_todo_window(app);
        }
        "toggle_island" => {
            let next_cfg = {
                let mut cur = lock_or_recover(&state.enhancements);
                cur.dynamic_island_enabled = !cur.dynamic_island_enabled;
                let _ = crate::enhancements::save_enhancements(&state.enhancements_path, &cur);
                cur.clone()
            };
            sync_dynamic_island(app, next_cfg.dynamic_island_enabled);
            let _ = app.emit("pet-enhancements", &next_cfg);
        }
        "feed_fish" => {
            let _ = app.emit_to("main", "pet-enhancement-action", "feed_fish");
        }
        "next_breed" => {
            let next = {
                let mut s = lock_or_recover(&state.settings);
                let idx = BREEDS.iter().position(|&b| b == s.breed).unwrap_or(0);
                s.breed = BREEDS[(idx + 1) % BREEDS.len()].to_string();
                let _ = crate::settings::save_settings(&state.settings_path, &s);
                s.clone()
            };
            broadcast_settings(app, &next);
        }
        "visibility" => {
            let next_hidden = {
                let mut hidden = lock_or_recover(&state.pet_hidden);
                *hidden = !*hidden;
                *hidden
            };
            apply_pet_visibility(app, next_hidden);
        }
        "pause" => {
            let next = {
                let mut s = lock_or_recover(&state.settings);
                s.paused = !s.paused;
                let _ = crate::settings::save_settings(&state.settings_path, &s);
                s.clone()
            };
            broadcast_settings(app, &next);
        }
        "clickthrough" => {
            let next = {
                let mut s = lock_or_recover(&state.settings);
                s.click_through = !s.click_through;
                s.clone()
            };
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_ignore_cursor_events(next.click_through);
            }
            broadcast_settings(app, &next);
        }
        "reset" => {
            reset_pet_window_position(app);
            let _ = app.emit("pet-action", "reset");
        }
        "settings" => {
            open_settings_window(app);
        }
        "quit" => {
            let _ = lock_or_recover(&state.stats).save();
            app.exit(0);
        }
        _ => {}
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_pet_menu(app)?;
    let icon = app.default_window_icon().cloned();

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("MeowKeys")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            handle_menu_action(app, event.id.as_ref());
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_settings_window(tray.app_handle());
            }
        });

    if let Some(ic) = icon {
        builder = builder.icon(ic);
    }

    builder.build(app)?;
    Ok(())
}
