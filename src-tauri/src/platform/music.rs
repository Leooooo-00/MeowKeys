use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HMODULE, HWND, LPARAM, MAX_PATH};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{
    EnumProcessModules, GetModuleBaseNameW, GetModuleInformation, MODULEINFO,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionInfo {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    pub key: String,
    pub lrc: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CoverPayload {
    pub key: String,
    pub cover_data_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TrackEnrichment {
    pub key: String,
    pub duration_ms: u64,
    pub cover_data_url: Option<String>,
    pub lyrics_lrc: String,
    pub lyrics_source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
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

impl Default for MusicState {
    fn default() -> Self {
        Self {
            running: false,
            source: String::new(),
            session_id: String::new(),
            sessions: Vec::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            cover_data_url: None,
            is_playing: false,
            can_seek: false,
            position_ms: 0,
            duration_ms: 0,
            audio_peak: 0.0,
            beat: false,
            volume: 1.0,
            muted: false,
        }
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    STANDARD.encode(input)
}

pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Some(Vec::new());
    }
    STANDARD.decode(clean).ok()
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub struct AudioController {
    meter: Option<IAudioMeterInformation>,
    endpoint_vol: Option<IAudioEndpointVolume>,
    avg_peak: f32,
    init_attempted: bool,
}

impl AudioController {
    pub fn new() -> Self {
        Self {
            meter: None,
            endpoint_vol: None,
            avg_peak: 0.0,
            init_attempted: false,
        }
    }

    fn ensure_init(&mut self) {
        if self.init_attempted {
            return;
        }
        self.init_attempted = true;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                    if let Ok(meter) = device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) {
                        self.meter = Some(meter);
                    }
                    if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        self.endpoint_vol = Some(vol);
                    }
                }
            }
        }
    }

    pub fn sample_peak(&mut self) -> (f32, bool) {
        self.ensure_init();
        let peak = if let Some(meter) = &self.meter {
            unsafe { meter.GetPeakValue().unwrap_or(0.0) }.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let beat = peak > 0.06 && peak > self.avg_peak * 1.38 + 0.025;
        self.avg_peak = self.avg_peak * 0.85 + peak * 0.15;
        (peak, beat)
    }

    pub fn get_volume_and_mute(&mut self) -> (f32, bool) {
        self.ensure_init();
        if let Some(ev) = &self.endpoint_vol {
            unsafe {
                if let Ok(vol) = ev.GetMasterVolumeLevelScalar() {
                    let muted = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    return (vol.clamp(0.0, 1.0), muted);
                }
            }
            self.init_attempted = false;
            self.endpoint_vol = None;
            self.meter = None;
        }
        (1.0, false)
    }

    pub fn set_volume(&mut self, level: f32) -> f32 {
        self.ensure_init();
        let clamped = level.clamp(0.0, 1.0);
        let apply = |ev: &IAudioEndpointVolume| -> bool {
            unsafe {
                let ok = ev
                    .SetMasterVolumeLevelScalar(clamped, std::ptr::null())
                    .is_ok();
                if ok && clamped > 0.0 {
                    let _ = ev.SetMute(false, std::ptr::null());
                }
                ok
            }
        };
        let ok = self.endpoint_vol.as_ref().map(&apply).unwrap_or(false);
        if !ok {
            self.init_attempted = false;
            self.endpoint_vol = None;
            self.meter = None;
            self.ensure_init();
            if let Some(ev) = &self.endpoint_vol {
                let _ = apply(ev);
            }
        }
        clamped
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.ensure_init();
        if let Some(ev) = &self.endpoint_vol {
            unsafe {
                let cur = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let next = !cur;
                let _ = ev.SetMute(next, std::ptr::null());
                return next;
            }
        }
        false
    }
}

pub struct SmtcSnapshot {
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
}

const MUSIC_APP_KEYWORDS: &[&str] = &[
    "kugou",
    "kgmusic",
    "cloudmusic",
    "netease",
    "qqmusic",
    "kuwo",
    "kwmusic",
    "soda",
    "qishui",
    "migu",
    "spotify",
    "applemusic",
    "apple.music",
    "itunes",
    "cider",
    "yesplaymusic",
    "lx-music",
    "lxmusic",
    "listen1",
    "musicfree",
    "saltplayer",
    "foobar2000",
    "aimp",
    "musicbee",
    "mediamonkey",
    "winamp",
    "audacious",
    "strawberry",
    "clementine",
    "dopamine",
    "tidal",
    "deezer",
    "qobuz",
    "amazonmusic",
    "youtubemusic",
    "ytmdesktop",
    "zunemusic",
    "groove",
];

fn is_music_player_app(app_id: &str) -> bool {
    let lower = app_id.to_lowercase();
    MUSIC_APP_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

fn friendly_source_name(app_id: &str) -> String {
    let lower = app_id.to_lowercase();
    if lower.contains("kugou") || lower.contains("kgmusic") {
        "酷狗音乐".to_string()
    } else if lower.contains("cloudmusic") || lower.contains("netease") {
        "网易云音乐".to_string()
    } else if lower.contains("qqmusic") {
        "QQ音乐".to_string()
    } else if lower.contains("kuwo") || lower.contains("kwmusic") {
        "酷我音乐".to_string()
    } else if lower.contains("soda") || lower.contains("qishui") {
        "汽水音乐".to_string()
    } else if lower.contains("migu") {
        "咪咕音乐".to_string()
    } else if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("applemusic")
        || lower.contains("apple.music")
        || lower.contains("itunes")
    {
        "Apple Music".to_string()
    } else if lower.contains("yesplaymusic") {
        "YesPlayMusic".to_string()
    } else if lower.contains("lx-music") || lower.contains("lxmusic") {
        "洛雪音乐".to_string()
    } else if lower.contains("foobar2000") {
        "foobar2000".to_string()
    } else if lower.contains("musicbee") {
        "MusicBee".to_string()
    } else if lower.contains("aimp") {
        "AIMP".to_string()
    } else if lower.contains("tidal") {
        "TIDAL".to_string()
    } else {
        app_id
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(app_id)
            .trim_end_matches(".exe")
            .to_string()
    }
}

pub struct SmtcReader {
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    last_cover_key: String,
    last_cover_data: Option<String>,
    prev_track_cover: Option<String>,
    cover_retries: u8,
    cover_poll_tick: u32,
}

impl SmtcReader {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self {
            manager: None,
            last_cover_key: String::new(),
            last_cover_data: None,
            prev_track_cover: None,
            cover_retries: 0,
            cover_poll_tick: 0,
        }
    }

    fn ensure_manager(&mut self) -> Option<&GlobalSystemMediaTransportControlsSessionManager> {
        if self.manager.is_none() {
            if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
                if let Ok(mgr) = op.join() {
                    self.manager = Some(mgr);
                }
            }
        }
        self.manager.as_ref()
    }

    fn pick_session(
        &self,
        sessions: &[GlobalSystemMediaTransportControlsSession],
        preferred_id: &str,
    ) -> Option<GlobalSystemMediaTransportControlsSession> {
        if sessions.is_empty() {
            return None;
        }
        if !preferred_id.is_empty() {
            if let Some(found) = sessions.iter().find(|s| {
                s.SourceAppUserModelId()
                    .map(|id| id.to_string() == preferred_id)
                    .unwrap_or(false)
            }) {
                return Some(found.clone());
            }
        }
        // Prioritize KuGou Music if running, otherwise playing session, otherwise first
        if let Some(kg) = sessions.iter().find(|s| {
            s.SourceAppUserModelId()
                .map(|id| id.to_string().to_lowercase().contains("kugou"))
                .unwrap_or(false)
        }) {
            return Some(kg.clone());
        }
        if let Some(playing) = sessions.iter().find(|s| {
            s.GetPlaybackInfo()
                .and_then(|p| p.PlaybackStatus())
                .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                .unwrap_or(false)
        }) {
            return Some(playing.clone());
        }
        Some(sessions[0].clone())
    }

    pub fn poll(&mut self, preferred_id: &str) -> Option<SmtcSnapshot> {
        let mgr = self.ensure_manager()?;
        let list = mgr.GetSessions().ok()?;
        let mut all_sessions = Vec::new();
        let mut session_infos = Vec::new();
        for s in list {
            let id = s
                .SourceAppUserModelId()
                .map(|h| h.to_string())
                .unwrap_or_default();
            if id.is_empty() || !is_music_player_app(&id) {
                continue;
            }
            session_infos.push(MediaSessionInfo {
                label: friendly_source_name(&id),
                id,
            });
            all_sessions.push(s);
        }

        let target = self.pick_session(&all_sessions, preferred_id)?;
        let session_id = target
            .SourceAppUserModelId()
            .map(|h| h.to_string())
            .unwrap_or_default();
        let source = friendly_source_name(&session_id);

        let playback_info = target.GetPlaybackInfo().ok();
        let is_playing = playback_info
            .as_ref()
            .and_then(|info| info.PlaybackStatus().ok())
            .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);
        let can_seek = playback_info
            .as_ref()
            .and_then(|info| info.Controls().ok())
            .and_then(|ctrl| ctrl.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false);

        let (position_ms, duration_ms) = target
            .GetTimelineProperties()
            .map(|tl| {
                let raw_pos = tl
                    .Position()
                    .map(|d| (d.Duration / 10_000).max(0) as u64)
                    .unwrap_or(0);
                let end = tl
                    .EndTime()
                    .map(|d| (d.Duration / 10_000).max(0) as u64)
                    .unwrap_or(0);
                let start = tl
                    .StartTime()
                    .map(|d| (d.Duration / 10_000).max(0) as u64)
                    .unwrap_or(0);
                let dur = end.saturating_sub(start);
                let mut pos = raw_pos.saturating_sub(start);
                if dur > 0 && is_playing {
                    if let Ok(updated) = tl.LastUpdatedTime() {
                        if updated.UniversalTime > 0 {
                            let now_100ns = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| (d.as_nanos() / 100) as i64 + 116_444_736_000_000_000i64)
                                .unwrap_or(0);
                            if now_100ns > updated.UniversalTime {
                                let elapsed_ms = ((now_100ns - updated.UniversalTime) / 10_000)
                                    .clamp(0, 3_600_000)
                                    as u64;
                                pos = pos.saturating_add(elapsed_ms).min(dur);
                            }
                        }
                    }
                }
                (pos, dur)
            })
            .unwrap_or((0, 0));

        let mut title = String::new();
        let mut artist = String::new();
        let mut album = String::new();
        let mut cover_data_url = None;

        if let Ok(op) = target.TryGetMediaPropertiesAsync() {
            if let Ok(props) = op.join() {
                title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                album = props
                    .AlbumTitle()
                    .map(|h| h.to_string())
                    .unwrap_or_default();

                let cover_key = format!("{session_id}::{title}::{artist}");
                if cover_key != self.last_cover_key {
                    self.prev_track_cover = self.last_cover_data.clone();
                    self.last_cover_key = cover_key;
                    self.cover_retries = 0;
                    self.cover_poll_tick = 0;
                    let fresh = read_thumbnail_data_url(&props);
                    self.last_cover_data = if fresh.is_some() && fresh == self.prev_track_cover {
                        None
                    } else {
                        fresh
                    };
                } else if self.last_cover_data.is_none() && self.cover_retries < 20 {
                    self.cover_poll_tick += 1;
                    if self.cover_poll_tick % 3 == 0 {
                        self.cover_retries += 1;
                        let fresh = read_thumbnail_data_url(&props);
                        if fresh.is_some()
                            && (fresh != self.prev_track_cover || self.cover_retries >= 6)
                        {
                            self.last_cover_data = fresh;
                        }
                    }
                }
                cover_data_url = self.last_cover_data.clone();
            }
        }

        Some(SmtcSnapshot {
            running: true,
            source,
            session_id,
            sessions: session_infos,
            title,
            artist,
            album,
            cover_data_url,
            is_playing,
            can_seek,
            position_ms,
            duration_ms,
        })
    }

    pub fn control(&mut self, preferred_id: &str, action: &str) -> bool {
        let Some(mgr) = self.ensure_manager() else {
            return false;
        };
        let Ok(list) = mgr.GetSessions() else {
            return false;
        };
        let all: Vec<_> = list
            .into_iter()
            .filter(|s| {
                s.SourceAppUserModelId()
                    .map(|h| is_music_player_app(&h.to_string()))
                    .unwrap_or(false)
            })
            .collect();
        let Some(target) = self.pick_session(&all, preferred_id) else {
            return false;
        };
        let res = match action {
            "prev" => target.TrySkipPreviousAsync().and_then(|op| op.join()),
            "next" => target.TrySkipNextAsync().and_then(|op| op.join()),
            "play_pause" => target.TryTogglePlayPauseAsync().and_then(|op| op.join()),
            _ => return false,
        };
        res.unwrap_or(false)
    }

    pub fn seek(&mut self, preferred_id: &str, position_ms: u64) -> bool {
        let Some(mgr) = self.ensure_manager() else {
            return false;
        };
        let Ok(list) = mgr.GetSessions() else {
            return false;
        };
        let all: Vec<_> = list
            .into_iter()
            .filter(|s| {
                s.SourceAppUserModelId()
                    .map(|h| is_music_player_app(&h.to_string()))
                    .unwrap_or(false)
            })
            .collect();
        let Some(target) = self.pick_session(&all, preferred_id) else {
            return false;
        };
        let (start_ticks, end_ticks) = target
            .GetTimelineProperties()
            .map(|tl| {
                let s = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
                let e = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
                (s, e)
            })
            .unwrap_or((0, 0));
        let mut ticks = start_ticks.saturating_add((position_ms as i64).saturating_mul(10_000));
        if end_ticks > start_ticks {
            ticks = ticks.clamp(start_ticks, end_ticks);
        }
        target
            .TryChangePlaybackPositionAsync(ticks)
            .and_then(|op| op.join())
            .unwrap_or(false)
    }
}

fn read_thumbnail_data_url(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let total = size as usize;
    let mut bytes = Vec::with_capacity(total);
    let chunk_cap = 64 * 1024;
    while bytes.len() < total {
        let want = (total - bytes.len()).min(chunk_cap) as u32;
        let buf = Buffer::Create(want).ok()?;
        stream
            .ReadAsync(&buf, want, InputStreamOptions::None)
            .ok()?
            .join()
            .ok()?;
        let len = buf.Length().ok()? as usize;
        if len == 0 {
            break;
        }
        let reader = windows::Storage::Streams::DataReader::FromBuffer(&buf).ok()?;
        let mut chunk = vec![0u8; len];
        reader.ReadBytes(&mut chunk).ok()?;
        bytes.extend_from_slice(&chunk);
    }
    if bytes.is_empty() {
        return None;
    }
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"RIFF") && bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        return None;
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

enum ProbeState {
    Idle,
    KnownOffsets {
        sampled_at: u64,
        values: Vec<(usize, f64)>,
    },
    FullScan {
        sampled_at: u64,
        bytes: Vec<u8>,
    },
}

pub struct KuGouTimelineReader {
    handle: windows_sys::Win32::Foundation::HANDLE,
    kgplayer_base: usize,
    kgplayer_size: usize,
    pos_offset: Option<usize>,
    last_attach_ms: u64,
    last_scan_ms: u64,
    probe: ProbeState,
}

unsafe impl Send for KuGouTimelineReader {}

impl KuGouTimelineReader {
    pub fn new() -> Self {
        Self {
            handle: std::ptr::null_mut(),
            kgplayer_base: 0,
            kgplayer_size: 0,
            pos_offset: None,
            last_attach_ms: 0,
            last_scan_ms: 0,
            probe: ProbeState::Idle,
        }
    }

    fn detach(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
        self.kgplayer_base = 0;
        self.kgplayer_size = 0;
        self.pos_offset = None;
        self.probe = ProbeState::Idle;
    }

    fn attach(&mut self) -> bool {
        self.detach();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == -1isize as windows_sys::Win32::Foundation::HANDLE || snap.is_null() {
                return false;
            }
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut pe);
            while ok != 0 {
                let end = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..end]).to_lowercase();
                if exe == "kugou.exe" || exe == "kugoumusic.exe" {
                    let h = OpenProcess(
                        PROCESS_VM_READ | PROCESS_QUERY_INFORMATION,
                        0,
                        pe.th32ProcessID,
                    );
                    if !h.is_null() {
                        if let Some((base, size)) = find_kgplayer_module(h) {
                            self.handle = h;
                            self.kgplayer_base = base;
                            self.kgplayer_size = size;
                            CloseHandle(snap);
                            return true;
                        }
                        CloseHandle(h);
                    }
                }
                ok = Process32NextW(snap, &mut pe);
            }
            CloseHandle(snap);
        }
        false
    }

    fn read_f64(&self, offset: usize) -> Option<f64> {
        if self.handle.is_null() || offset + 8 > self.kgplayer_size {
            return None;
        }
        let mut buf = [0u8; 8];
        let mut read = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                (self.kgplayer_base + offset) as *const _,
                buf.as_mut_ptr() as *mut _,
                8,
                &mut read,
            )
        };
        if ok == 0 || read != 8 {
            return None;
        }
        Some(f64::from_le_bytes(buf))
    }

    fn read_module_bytes(&self) -> Option<Vec<u8>> {
        if self.handle.is_null() || self.kgplayer_size == 0 {
            return None;
        }
        let len = self.kgplayer_size.min(8 * 1024 * 1024);
        let mut buf = vec![0u8; len];
        let mut read = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                self.kgplayer_base as *const _,
                buf.as_mut_ptr() as *mut _,
                len,
                &mut read,
            )
        };
        if ok == 0 || read == 0 {
            return None;
        }
        buf.truncate(read);
        Some(buf)
    }

    pub fn read_position_ms(&mut self, is_playing: bool, now_ms: u64) -> Option<u64> {
        if self.handle.is_null() {
            if now_ms.saturating_sub(self.last_attach_ms) < 2000 {
                return None;
            }
            self.last_attach_ms = now_ms;
            if !self.attach() {
                return None;
            }
        }

        if let Some(off) = self.pos_offset {
            match self.read_f64(off) {
                Some(v) if v.is_finite() && (0.0..86_400.0).contains(&v) => {
                    return Some((v * 1000.0).round() as u64);
                }
                Some(_) => {
                    self.pos_offset = None;
                }
                None => {
                    self.detach();
                    return None;
                }
            }
        }

        if !is_playing {
            self.probe = ProbeState::Idle;
            return None;
        }

        // Complete a previously started non-blocking probe on a subsequent tick
        let prev_probe = std::mem::replace(&mut self.probe, ProbeState::Idle);
        match prev_probe {
            ProbeState::KnownOffsets { sampled_at, values } => {
                let elapsed = now_ms.saturating_sub(sampled_at);
                if elapsed < 220 {
                    self.probe = ProbeState::KnownOffsets { sampled_at, values };
                    return None;
                }
                if elapsed <= 1200 {
                    let min_delta = (elapsed as f64 / 1000.0) * 0.5;
                    let max_delta = (elapsed as f64 / 1000.0) * 1.8;
                    for (off, v1) in values {
                        if let Some(v2) = self.read_f64(off) {
                            let d = v2 - v1;
                            if d >= min_delta && d <= max_delta {
                                self.pos_offset = Some(off);
                                return Some((v2 * 1000.0).round() as u64);
                            }
                        }
                    }
                }
                if let Some(bytes) = self.read_module_bytes() {
                    self.probe = ProbeState::FullScan {
                        sampled_at: now_ms,
                        bytes,
                    };
                }
                return None;
            }
            ProbeState::FullScan {
                sampled_at,
                bytes: b1,
            } => {
                let elapsed = now_ms.saturating_sub(sampled_at);
                if elapsed < 220 {
                    self.probe = ProbeState::FullScan {
                        sampled_at,
                        bytes: b1,
                    };
                    return None;
                }
                if elapsed <= 1200 {
                    if let Some(b2) = self.read_module_bytes() {
                        let limit = b1.len().min(b2.len());
                        let min_delta = (elapsed as f64 / 1000.0) * 0.5;
                        let max_delta = (elapsed as f64 / 1000.0) * 1.8;
                        let mut candidates: Vec<(usize, f64)> = Vec::new();
                        let mut off = 0usize;
                        while off + 8 <= limit {
                            let v1 = f64::from_le_bytes(b1[off..off + 8].try_into().unwrap());
                            let v2 = f64::from_le_bytes(b2[off..off + 8].try_into().unwrap());
                            if v1.is_finite() && v2.is_finite() && v1 > 0.2 && v1 < 86_400.0 {
                                let d = v2 - v1;
                                if d >= min_delta && d <= max_delta {
                                    candidates.push((off, v2));
                                }
                            }
                            off += 8;
                        }
                        if !candidates.is_empty() {
                            // KuGou stores (cumulative_session_clock, current_track_pos) in adjacent 8-byte slots
                            let chosen = candidates
                                .windows(2)
                                .find(|w| w[1].0 == w[0].0 + 8)
                                .map(|w| w[1])
                                .unwrap_or_else(|| {
                                    *candidates
                                        .iter()
                                        .min_by(|a, b| a.1.total_cmp(&b.1))
                                        .unwrap()
                                });
                            self.pos_offset = Some(chosen.0);
                            return Some((chosen.1 * 1000.0).round() as u64);
                        }
                    }
                }
                return None;
            }
            ProbeState::Idle => {}
        }

        if now_ms.saturating_sub(self.last_scan_ms) < 2000 {
            return None;
        }
        self.last_scan_ms = now_ms;

        // Fast-path known kgplayer.dll offsets across recent KuGou builds
        let mut known_vals = Vec::new();
        for &off in &[0x38F958usize, 0x3929D8usize, 0x3949F8usize] {
            if let Some(v1) = self.read_f64(off) {
                if v1.is_finite() && (0.0..86_400.0).contains(&v1) {
                    known_vals.push((off, v1));
                }
            }
        }
        if !known_vals.is_empty() {
            self.probe = ProbeState::KnownOffsets {
                sampled_at: now_ms,
                values: known_vals,
            };
            return None;
        }

        if let Some(b1) = self.read_module_bytes() {
            self.probe = ProbeState::FullScan {
                sampled_at: now_ms,
                bytes: b1,
            };
        }
        None
    }
}

impl Drop for KuGouTimelineReader {
    fn drop(&mut self) {
        self.detach();
    }
}

unsafe fn find_kgplayer_module(
    proc_handle: windows_sys::Win32::Foundation::HANDLE,
) -> Option<(usize, usize)> {
    let mut mods = [0isize as HMODULE; 512];
    let mut needed = 0u32;
    if EnumProcessModules(
        proc_handle,
        mods.as_mut_ptr(),
        (mods.len() * std::mem::size_of::<HMODULE>()) as u32,
        &mut needed,
    ) == 0
    {
        return None;
    }
    let count = ((needed as usize) / std::mem::size_of::<HMODULE>()).min(mods.len());
    let mut name_buf = [0u16; MAX_PATH as usize];
    for &m in &mods[..count] {
        let len = GetModuleBaseNameW(proc_handle, m, name_buf.as_mut_ptr(), name_buf.len() as u32);
        if len > 0 {
            let name = String::from_utf16_lossy(&name_buf[..len as usize]);
            if name.eq_ignore_ascii_case("kgplayer.dll") {
                let mut info: MODULEINFO = std::mem::zeroed();
                if GetModuleInformation(
                    proc_handle,
                    m,
                    &mut info,
                    std::mem::size_of::<MODULEINFO>() as u32,
                ) != 0
                {
                    return Some((info.lpBaseOfDll as usize, info.SizeOfImage as usize));
                }
            }
        }
    }
    None
}

fn http_get_bytes_with_proxy(url: &str, max_bytes: usize, use_proxy: bool) -> Option<Vec<u8>> {
    let (https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.split_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (host_port, if https { 443 } else { 80 }),
    };

    let ua: Vec<u16> = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)\0"
        .encode_utf16()
        .collect();
    let host_w: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();

    unsafe {
        let session = if use_proxy {
            let s = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if s.is_null() {
                WinHttpOpen(
                    ua.as_ptr(),
                    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                )
            } else {
                s
            }
        } else {
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if session.is_null() {
            return None;
        }
        WinHttpSetTimeouts(session, 2500, 2500, 2500, 3500);
        let conn = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }
        let flags = if https { WINHTTP_FLAG_SECURE } else { 0 };
        let req = WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return None;
        }

        let mut result = None;
        if WinHttpSendRequest(req, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(req, std::ptr::null_mut()) != 0
        {
            let mut status: u32 = 200;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            let status_ok = WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut _,
                &mut status_len,
                std::ptr::null_mut(),
            ) == 0
                || (200..300).contains(&status);
            if status_ok {
                let mut out = Vec::new();
                loop {
                    let mut avail = 0u32;
                    if WinHttpQueryDataAvailable(req, &mut avail) == 0 || avail == 0 {
                        break;
                    }
                    let want = (avail as usize).min(max_bytes.saturating_sub(out.len()));
                    if want == 0 {
                        break;
                    }
                    let mut buf = vec![0u8; want];
                    let mut read = 0u32;
                    if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, want as u32, &mut read) == 0
                        || read == 0
                    {
                        break;
                    }
                    out.extend_from_slice(&buf[..read as usize]);
                    if out.len() >= max_bytes {
                        break;
                    }
                }
                if !out.is_empty() {
                    result = Some(out);
                }
            }
        }
        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        result
    }
}

fn http_get_bytes(url: &str, max_bytes: usize) -> Option<Vec<u8>> {
    let is_domestic = url.contains("kugou.com") || url.contains("gtimg.cn");
    if is_domestic {
        http_get_bytes_with_proxy(url, max_bytes, false)
            .or_else(|| http_get_bytes_with_proxy(url, max_bytes, true))
    } else {
        http_get_bytes_with_proxy(url, max_bytes, true)
            .or_else(|| http_get_bytes_with_proxy(url, max_bytes, false))
    }
}

fn http_get_json(url: &str) -> Option<serde_json::Value> {
    let bytes = http_get_bytes(url, 512 * 1024)?;
    serde_json::from_slice(&bytes).ok()
}

fn download_cover_data_url(url: &str) -> Option<String> {
    let bytes = http_get_bytes(url, 1536 * 1024)?;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"RIFF") && bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return None;
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn clean_search_query(title: &str, artist: &str) -> (String, String) {
    let clean_artist = artist.replace(['、', '/'], " ");
    let full = format!("{} {}", title.trim(), clean_artist.trim())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let short_title = title
        .split(['(', '（'])
        .next()
        .unwrap_or(title)
        .trim()
        .to_string();
    (full, short_title)
}

fn search_kugou_song(keyword: &str, title_low: &str, artist_low: &str) -> (String, String, u64) {
    let enc = url_encode(keyword);
    let url = format!(
        "http://mobilecdn.kugou.com/api/v3/search/song?format=json&keyword={enc}&page=1&pagesize=5"
    );
    let Some(json) = http_get_json(&url) else {
        return (String::new(), String::new(), 0);
    };
    let Some(list) = json.pointer("/data/info").and_then(|v| v.as_array()) else {
        return (String::new(), String::new(), 0);
    };
    let best = list
        .iter()
        .find(|item| {
            let sn = item
                .get("songname")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            let sg = item
                .get("singername")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            (sn.contains(title_low) || title_low.contains(&sn))
                && (artist_low.is_empty() || sg.contains(artist_low))
        })
        .or_else(|| list.first());
    let Some(hit) = best else {
        return (String::new(), String::new(), 0);
    };
    let song_hash = hit
        .get("hash")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut album_id = hit
        .get("album_id")
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    if album_id.is_empty() || album_id == "0" {
        for item in list {
            let cand_id = item
                .get("album_id")
                .and_then(|v| {
                    v.as_str()
                        .map(|s| s.to_string())
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .unwrap_or_default();
            if !cand_id.is_empty() && cand_id != "0" {
                album_id = cand_id;
                break;
            }
        }
    }
    let dur_sec = hit.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
    let dur_ms = if dur_sec > 0 && dur_sec < 86_400 {
        dur_sec * 1000
    } else {
        0
    };
    (song_hash, album_id, dur_ms)
}

fn fetch_cover_art(
    full_query: &str,
    short_title: &str,
    song_hash: &str,
    album_id: &str,
) -> Option<String> {
    if !album_id.is_empty() && album_id != "0" {
        let album_url = format!(
            "http://mobilecdn.kugou.com/api/v3/album/info?albumid={}",
            url_encode(album_id)
        );
        if let Some(json) = http_get_json(&album_url) {
            if let Some(tpl) = json
                .pointer("/data/imgurl")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                for sz in ["400", "240"] {
                    if let Some(d) = download_cover_data_url(&tpl.replace("{size}", sz)) {
                        return Some(d);
                    }
                }
            }
        }
    }

    if !song_hash.is_empty() {
        let info_url = format!(
            "http://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash={}",
            url_encode(song_hash)
        );
        if let Some(info) = http_get_json(&info_url) {
            let mut candidates: Vec<&str> = Vec::new();
            for key in ["album_img", "imgUrl"] {
                if let Some(tpl) = info
                    .get(key)
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                {
                    candidates.push(tpl);
                }
            }
            if let Some(avatar) = info
                .pointer("/authors/0/avatar")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                candidates.push(avatar);
            }
            for tpl in candidates {
                for sz in ["400", "240"] {
                    if let Some(d) = download_cover_data_url(&tpl.replace("{size}", sz)) {
                        return Some(d);
                    }
                }
            }
        }
    }

    // iTunes fallback (CN store first)
    for q in [full_query, short_title] {
        if q.is_empty() {
            continue;
        }
        let itunes_url = format!(
            "https://itunes.apple.com/search?term={}&country=CN&media=music&entity=song&limit=1",
            url_encode(q)
        );
        if let Some(json) = http_get_json(&itunes_url) {
            if let Some(art) = json
                .pointer("/results/0/artworkUrl100")
                .and_then(|v| v.as_str())
            {
                let hi_res = art.replace("100x100bb", "300x300bb");
                if let Some(d) = download_cover_data_url(&hi_res) {
                    return Some(d);
                }
            }
        }
    }

    None
}

pub fn fetch_track_enrichment_with_cover_cb<F>(
    title: &str,
    artist: &str,
    need_cover: bool,
    mut on_cover: F,
) -> TrackEnrichment
where
    F: FnMut(&str),
{
    let key = format!("{title}::{artist}");
    let mut out = TrackEnrichment {
        key,
        ..Default::default()
    };
    if title.trim().is_empty() {
        return out;
    }

    let (full_query, short_title) = clean_search_query(title, artist);
    let enc_q = url_encode(&full_query);
    let title_low = title.trim().to_lowercase();
    let artist_low = artist.trim().to_lowercase();

    // 1. KuGou Song Search -> hash + album_id + duration
    let (mut song_hash, mut album_id, mut dur_ms) =
        search_kugou_song(&full_query, &title_low, &artist_low);
    if song_hash.is_empty() && !short_title.is_empty() && short_title != full_query {
        let (h2, a2, d2) = search_kugou_song(&short_title, &short_title.to_lowercase(), "");
        if !h2.is_empty() {
            song_hash = h2;
            album_id = a2;
            dur_ms = d2;
        }
    }
    out.duration_ms = dur_ms;

    // 2. Fetch Cover Art IMMEDIATELY before lyrics and notify UI at once
    if need_cover {
        if let Some(cover) = fetch_cover_art(&full_query, &short_title, &song_hash, &album_id) {
            on_cover(&cover);
            out.cover_data_url = Some(cover);
        }
    }

    // 3. KuGou Official Synced LRC (PC endpoint -> mobi short-title fallback)
    let enc_short = url_encode(&short_title);
    let mut lrc_search_urls = vec![format!(
        "https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={enc_q}&duration={}&hash={}",
        out.duration_ms,
        url_encode(&song_hash)
    )];
    if !enc_short.is_empty() {
        lrc_search_urls.push(format!(
            "http://krcs.kugou.com/search?ver=1&man=yes&client=mobi&keyword={enc_short}&duration={}&hash={}",
            out.duration_ms,
            url_encode(&song_hash)
        ));
        lrc_search_urls.push(format!(
            "http://krcs.kugou.com/search?ver=1&man=yes&client=mobi&keyword={enc_short}"
        ));
    }
    for lrc_search_url in lrc_search_urls {
        let Some(json) = http_get_json(&lrc_search_url) else {
            continue;
        };
        let Some(cands) = json.get("candidates").and_then(|v| v.as_array()) else {
            continue;
        };
        let usable: Vec<&serde_json::Value> = cands
            .iter()
            .filter(|c| {
                c.get("id")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.is_empty())
                    && c.get("accesskey")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.is_empty())
            })
            .collect();
        let chosen = if out.duration_ms > 0 {
            usable.into_iter().min_by_key(|c| {
                let cd = c.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
                cd.abs_diff(out.duration_ms)
            })
        } else {
            usable.into_iter().next()
        };
        if let Some(cand) = chosen {
            let id = cand.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let key_str = cand.get("accesskey").and_then(|v| v.as_str()).unwrap_or("");
            let dl_url = format!(
                "https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
                url_encode(id),
                url_encode(key_str)
            );
            if let Some(dl_json) = http_get_json(&dl_url) {
                if let Some(b64) = dl_json.get("content").and_then(|v| v.as_str()) {
                    if let Some(raw) = decode_base64(b64) {
                        let text = String::from_utf8_lossy(&raw)
                            .trim_start_matches('\u{feff}')
                            .to_string();
                        if !text.trim().is_empty() {
                            out.lyrics_lrc = text;
                            out.lyrics_source = "酷狗歌词".to_string();
                            break;
                        }
                    }
                }
            }
        }
    }

    // 4. LRCLIB fallback
    if out.lyrics_lrc.is_empty() {
        let lrclib_url = format!("https://lrclib.net/api/search?q={enc_q}");
        if let Some(serde_json::Value::Array(items)) = http_get_json(&lrclib_url) {
            if let Some(hit) = items.into_iter().find(|it| {
                it.get("syncedLyrics")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.trim().is_empty())
            }) {
                out.lyrics_lrc = hit["syncedLyrics"].as_str().unwrap_or("").to_string();
                out.lyrics_source = "LRCLIB".to_string();
                if out.duration_ms == 0 {
                    if let Some(d) = hit.get("duration").and_then(|v| v.as_f64()) {
                        if d > 0.0 && d < 86_400.0 {
                            out.duration_ms = (d * 1000.0).round() as u64;
                        }
                    }
                }
            }
        }
    }

    out
}

pub fn parse_player_title(proc_lower: &str, raw_title: &str) -> Option<(String, String, String)> {
    let trimmed = raw_title.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (source, cleaned) = if proc_lower == "kugou.exe" {
        if trimmed == "酷狗音乐" || trimmed.starts_with("酷狗音乐 ") {
            return Some(("酷狗音乐".into(), String::new(), String::new()));
        }
        let s = trimmed
            .strip_suffix(" - 酷狗音乐")
            .or_else(|| trimmed.strip_suffix(" - KuGou"))
            .unwrap_or(trimmed);
        ("酷狗音乐".to_string(), s.trim())
    } else if proc_lower == "cloudmusic.exe" {
        if trimmed == "网易云音乐" {
            return Some(("网易云音乐".into(), String::new(), String::new()));
        }
        let s = trimmed.strip_suffix(" - 网易云音乐").unwrap_or(trimmed);
        ("网易云音乐".to_string(), s.trim())
    } else if proc_lower == "qqmusic.exe" {
        if trimmed == "QQ音乐" {
            return Some(("QQ音乐".into(), String::new(), String::new()));
        }
        let s = trimmed.strip_suffix(" - QQ音乐").unwrap_or(trimmed);
        ("QQ音乐".to_string(), s.trim())
    } else {
        return None;
    };

    if cleaned.is_empty() {
        return Some((source, String::new(), String::new()));
    }

    if let Some((left, right)) = cleaned.split_once(" - ") {
        let l = left.trim();
        let r = right.trim();
        if proc_lower == "kugou.exe" {
            Some((source, r.to_string(), l.to_string()))
        } else {
            Some((source, l.to_string(), r.to_string()))
        }
    } else {
        Some((source, cleaned.to_string(), String::new()))
    }
}

pub fn detect_music_player() -> Option<(String, String, String)> {
    struct Ctx {
        best: Option<(u8, String, String, String)>,
        seen_hwnd: HashSet<isize>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut Ctx);
        if !ctx.seen_hwnd.insert(hwnd as isize) || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let Some(proc_lower) =
            super::windows::process_name_for_hwnd(hwnd).map(|s| s.to_lowercase())
        else {
            return 1;
        };
        let prio = match proc_lower.as_str() {
            "kugou.exe" => 3,
            "cloudmusic.exe" => 2,
            "qqmusic.exe" => 1,
            _ => return 1,
        };
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let raw_title = String::from_utf16_lossy(&buf[..copied as usize]);
        if let Some((source, title, artist)) = parse_player_title(&proc_lower, &raw_title) {
            let replace = match &ctx.best {
                None => true,
                Some((bp, _, bt, _)) => {
                    prio > *bp || (prio == *bp && bt.is_empty() && !title.is_empty())
                }
            };
            if replace {
                ctx.best = Some((prio, source, title, artist));
            }
        }
        1
    }

    let mut ctx = Ctx {
        best: None,
        seen_hwnd: HashSet::new(),
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut Ctx as LPARAM);
    }
    ctx.best.map(|(_, src, t, a)| (src, t, a))
}

pub fn send_media_key(action: &str) {
    let vk: u16 = match action {
        "prev" => 0xB1,
        "next" => 0xB0,
        "play_pause" => 0xB3,
        _ => return,
    };

    unsafe {
        let mut inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: 0,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        SendInput(2, inputs.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kugou_window_titles() {
        assert_eq!(
            parse_player_title("kugou.exe", "周杰伦 - 晴天 - 酷狗音乐"),
            Some(("酷狗音乐".into(), "晴天".into(), "周杰伦".into()))
        );
        assert_eq!(
            parse_player_title("kugou.exe", "酷狗音乐"),
            Some(("酷狗音乐".into(), String::new(), String::new()))
        );
        assert_eq!(parse_player_title("notepad.exe", "README.md"), None);
    }

    #[test]
    fn encodes_and_decodes_base64_cleanly() {
        assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
        assert_eq!(encode_base64(b""), "");
        assert_eq!(decode_base64("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(decode_base64(""), Some(Vec::new()));
    }

    #[test]
    fn url_encodes_utf8_cleanly() {
        assert_eq!(url_encode("a b"), "a%20b");
        assert_eq!(url_encode("阴天"), "%E9%98%B4%E5%A4%A9");
    }

    #[test]
    fn music_player_whitelist_filters_browsers_and_video() {
        assert!(is_music_player_app("kugou.exe"));
        assert!(is_music_player_app("cloudmusic.exe"));
        assert!(is_music_player_app("QQMusic.exe"));
        assert!(is_music_player_app("Spotify.exe"));
        assert!(is_music_player_app(
            "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App"
        ));
        assert!(!is_music_player_app("msedge.exe"));
        assert!(!is_music_player_app("chrome.exe"));
        assert!(!is_music_player_app("PotPlayerMini64.exe"));
        assert!(!is_music_player_app("vlc.exe"));
        assert!(!is_music_player_app("WeChat.exe"));
    }
}
