use crate::input::InputAggregator;
use crate::stats::StatsTracker;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub mod ai;
#[cfg(windows)]
pub mod music;
#[cfg(windows)]
pub mod wheel;
#[cfg(windows)]
mod windows;

pub use ai::{chat_complete, ChatMessage};
pub use music::MusicState;

#[cfg(not(windows))]
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionInfo {
    pub id: String,
    pub label: String,
}

#[cfg(not(windows))]
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MusicState {
    pub running: bool,
    pub source: String,
    pub session_id: String,
    pub sessions: Vec<MediaSessionInfo>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_data_url: Option<String>,
    pub is_playing: bool,
    pub can_seek: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub audio_peak: f32,
    pub beat: bool,
    pub volume: f32,
    pub muted: bool,
}

#[cfg(windows)]
pub use music::{
    detect_music_player, fetch_track_enrichment_with_cover_cb, send_media_key, AudioController,
    CoverPayload, KuGouTimelineReader, LyricsPayload, SmtcReader, SmtcSnapshot, TrackEnrichment,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningAppInfo {
    pub name: String,
    pub process_name: String,
}

pub fn acquire_single_instance_guard() -> bool {
    #[cfg(windows)]
    {
        windows::acquire_single_instance_guard()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn start_input_hook(
    aggregator: Arc<Mutex<InputAggregator>>,
    stats: Arc<Mutex<StatsTracker>>,
    hotkeys: Arc<Mutex<VecDeque<&'static str>>>,
) {
    #[cfg(windows)]
    windows::start_input_hook(aggregator, stats, hotkeys);
    #[cfg(not(windows))]
    {
        let _ = (stats, hotkeys);
        if let Ok(mut agg) = aggregator.lock() {
            agg.set_monitoring_connected(false);
        }
    }
}

pub fn is_vk_down(vk: u32) -> bool {
    #[cfg(windows)]
    {
        windows::is_vk_down(vk)
    }
    #[cfg(not(windows))]
    {
        let _ = vk;
        false
    }
}

pub fn is_focused_password_field() -> bool {
    #[cfg(windows)]
    {
        windows::is_focused_password_field()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn snap_window_position(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    insets: (i32, i32, i32, i32),
    threshold: i32,
) -> (i32, i32) {
    #[cfg(windows)]
    {
        windows::snap_window_position(x, y, w, h, insets, threshold)
    }
    #[cfg(not(windows))]
    {
        let _ = (w, h, insets, threshold);
        (x, y)
    }
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        windows::is_autostart_enabled()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::set_autostart_enabled(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(false)
    }
}

pub fn list_running_apps() -> Vec<RunningAppInfo> {
    #[cfg(windows)]
    {
        windows::list_running_apps()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn is_foreground_fullscreen(targets: &[String]) -> bool {
    #[cfg(windows)]
    {
        windows::is_foreground_fullscreen(targets)
    }
    #[cfg(not(windows))]
    {
        let _ = targets;
        false
    }
}

pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    #[cfg(windows)]
    {
        windows::get_cursor_screen_pos()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn configure_pet_window_show_desktop(hwnd: isize) {
    #[cfg(windows)]
    windows::configure_pet_window_show_desktop(hwnd);
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
}

pub fn keep_pet_visible_on_desktop(hwnd: isize, always_on_top: bool) {
    #[cfg(windows)]
    windows::keep_pet_visible_on_desktop(hwnd, always_on_top);
    #[cfg(not(windows))]
    {
        let _ = (hwnd, always_on_top);
    }
}

pub fn sample_screen_luma(x: i32, y: i32, w: i32, h: i32) -> Option<f32> {
    #[cfg(windows)]
    {
        windows::sample_screen_luma(x, y, w, h)
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, w, h);
        None
    }
}

pub fn pet_away_from_edge_side(x: i32, y: i32, w: i32, h: i32) -> &'static str {
    #[cfg(windows)]
    {
        windows::pet_away_from_edge_side(x, y, w, h)
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, w, h);
        "left"
    }
}
