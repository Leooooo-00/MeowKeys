use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

const WPM_WINDOW_MS: u64 = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DailyStats {
    pub date: String,
    pub today_keys: u64,
    pub today_clicks: u64,
    pub peak_wpm: u32,
    pub current_wpm: u32,
    pub breed_seconds: HashMap<String, u64>,
}

#[derive(Debug)]
pub struct StatsTracker {
    pub data: DailyStats,
    recent_key_ms: VecDeque<u64>,
    storage_path: PathBuf,
}

pub fn today_date_string() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut st) };
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
    #[cfg(not(windows))]
    {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let days = secs.div_euclid(86_400);
        // Howard Hinnant's civil-from-days algorithm
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        format!("{year:04}-{m:02}-{d:02}")
    }
}

pub fn default_stats_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata)
            .join("com.clackclack.dev")
            .join("stats.json")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join(".config")
            .join("com.clackclack.dev")
            .join("stats.json")
    } else {
        PathBuf::from("stats.json")
    }
}

impl StatsTracker {
    pub fn load(path: PathBuf) -> Self {
        let today = today_date_string();
        let mut data = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<DailyStats>(&raw).ok())
            .unwrap_or_default();
        if data.date != today {
            data = DailyStats {
                date: today,
                ..Default::default()
            };
        }
        data.current_wpm = 0;
        Self {
            data,
            recent_key_ms: VecDeque::new(),
            storage_path: path,
        }
    }

    fn ensure_today(&mut self) {
        let today = today_date_string();
        if self.data.date != today {
            self.data = DailyStats {
                date: today,
                ..Default::default()
            };
            self.recent_key_ms.clear();
        }
    }

    pub fn record_key(&mut self, now_ms: u64) {
        self.ensure_today();
        self.data.today_keys += 1;
        self.recent_key_ms.push_back(now_ms);
        self.refresh_wpm(now_ms);
    }

    pub fn record_click(&mut self) {
        self.ensure_today();
        self.data.today_clicks += 1;
    }

    pub fn record_breed_second(&mut self, breed: &str) {
        self.ensure_today();
        *self
            .data
            .breed_seconds
            .entry(breed.to_string())
            .or_insert(0) += 1;
    }

    pub fn refresh_wpm(&mut self, now_ms: u64) {
        while let Some(&front) = self.recent_key_ms.front() {
            if now_ms.saturating_sub(front) > WPM_WINDOW_MS {
                self.recent_key_ms.pop_front();
            } else {
                break;
            }
        }
        // Standard WPM = (chars / 5) / (window_minutes)
        let keys_in_window = self.recent_key_ms.len() as f64;
        let wpm = ((keys_in_window / 5.0) * (60_000.0 / WPM_WINDOW_MS as f64)).round() as u32;
        self.data.current_wpm = wpm;
        if wpm > self.data.peak_wpm {
            self.data.peak_wpm = wpm;
        }
    }

    pub fn reset(&mut self) {
        self.data = DailyStats {
            date: today_date_string(),
            ..Default::default()
        };
        self.recent_key_ms.clear();
        let _ = self.save();
    }

    pub fn save(&self) -> Result<(), String> {
        save_stats(&self.storage_path, &self.data)
    }
}

fn save_stats(path: &Path, data: &DailyStats) -> Result<(), String> {
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    crate::settings::write_file_atomic(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_wpm_and_resets_cleanly() {
        let path = std::env::temp_dir().join("clack_clack_dev_stats_test.json");
        let _ = fs::remove_file(&path);
        let mut tracker = StatsTracker::load(path.clone());
        // 50 keys inside 10s window => (50/5) * 6 = 60 WPM
        for i in 0..50 {
            tracker.record_key(10_000 + i * 100);
        }
        assert_eq!(tracker.data.today_keys, 50);
        assert_eq!(tracker.data.current_wpm, 60);
        assert_eq!(tracker.data.peak_wpm, 60);

        tracker.reset();
        assert_eq!(tracker.data.today_keys, 0);
        assert_eq!(tracker.data.current_wpm, 0);
        let _ = fs::remove_file(&path);
    }
}
