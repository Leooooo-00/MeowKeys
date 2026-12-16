use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnhancementsConfig {
    pub glasses: bool,
    pub headphones: bool,
    pub hat: String,
    pub bowtie: bool,
    pub coffee: bool,
    pub theme: String,
    pub wpm_effects_enabled: bool,
    pub rage_threshold_wpm: u32,
    pub music_bounce_enabled: bool,
    pub music_nod_scale: f32,
    pub show_music_notes: bool,
    pub show_lyrics: bool,
    pub show_top_music_bar: bool,
    pub music_bar_opacity: f32,
    pub pomodoro_work_min: u32,
    pub pomodoro_break_min: u32,
    pub water_reminder_min: u32,
    pub proactive_bubble_enabled: bool,
    pub proactive_bubble_interval_min: u32,
    pub ai_api_base: String,
    pub ai_api_key: String,
    pub ai_model: String,
    pub ai_system_prompt: String,
    pub panel_keep_alive: bool,
    pub dynamic_island_enabled: bool,
    pub dynamic_island_position: String,
    pub custom_breed_presets: Vec<serde_json::Value>,
}

impl Default for EnhancementsConfig {
    fn default() -> Self {
        Self {
            glasses: false,
            headphones: false,
            hat: "none".to_string(),
            bowtie: false,
            coffee: false,
            theme: "default".to_string(),
            wpm_effects_enabled: true,
            rage_threshold_wpm: 70,
            music_bounce_enabled: true,
            music_nod_scale: 1.0,
            show_music_notes: true,
            show_lyrics: true,
            show_top_music_bar: true,
            music_bar_opacity: 0.58,
            pomodoro_work_min: 25,
            pomodoro_break_min: 5,
            water_reminder_min: 45,
            proactive_bubble_enabled: true,
            proactive_bubble_interval_min: 10,
            ai_api_base: "https://api.openai.com/v1".to_string(),
            ai_api_key: String::new(),
            ai_model: "gpt-4o-mini".to_string(),
            ai_system_prompt:
                "你是一只陪伴用户办公的桌面小猫，说话简洁温暖、有帮助，偶尔带一点可爱的猫猫语气。"
                    .to_string(),
            panel_keep_alive: false,
            dynamic_island_enabled: false,
            dynamic_island_position: "center".to_string(),
            custom_breed_presets: Vec::new(),
        }
    }
}

impl EnhancementsConfig {
    pub fn validate(&mut self) {
        self.music_bar_opacity = finite_clamp(self.music_bar_opacity, 0.58, 0.2, 0.9);
        self.music_nod_scale = finite_clamp(self.music_nod_scale, 1.0, 0.5, 2.5);
        self.rage_threshold_wpm = self.rage_threshold_wpm.clamp(10, 300);
        self.pomodoro_work_min = self.pomodoro_work_min.clamp(1, 120);
        self.pomodoro_break_min = self.pomodoro_break_min.clamp(1, 60);
        self.water_reminder_min = self.water_reminder_min.min(240);
        self.proactive_bubble_interval_min = self.proactive_bubble_interval_min.clamp(1, 180);
        self.ai_api_base = self.ai_api_base.trim().chars().take(2048).collect();
        self.ai_api_key = self.ai_api_key.trim().chars().take(4096).collect();
        self.ai_model = self.ai_model.trim().chars().take(200).collect();
        self.ai_system_prompt = self.ai_system_prompt.chars().take(8000).collect();
        if !matches!(
            self.dynamic_island_position.as_str(),
            "center" | "left" | "right"
        ) {
            self.dynamic_island_position = "center".to_string();
        }
        self.custom_breed_presets.truncate(32);
    }

    pub fn apply_patch(&mut self, patch: serde_json::Value) -> Result<(), String> {
        let mut current = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        if let (Some(dst), Some(src)) = (current.as_object_mut(), patch.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        let mut updated: EnhancementsConfig =
            serde_json::from_value(current).map_err(|e| e.to_string())?;
        updated.validate();
        *self = updated;
        Ok(())
    }
}

fn finite_clamp(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enhancement_values_are_bounded_and_finite() {
        let mut cfg = EnhancementsConfig::default();
        cfg.music_bar_opacity = f32::NAN;
        cfg.music_nod_scale = 99.0;
        cfg.pomodoro_work_min = 0;
        cfg.pomodoro_break_min = 999;
        cfg.water_reminder_min = 999;
        cfg.proactive_bubble_interval_min = 0;
        cfg.validate();
        assert_eq!(cfg.music_bar_opacity, 0.58);
        assert_eq!(cfg.music_nod_scale, 2.5);
        assert_eq!(cfg.pomodoro_work_min, 1);
        assert_eq!(cfg.pomodoro_break_min, 60);
        assert_eq!(cfg.water_reminder_min, 240);
        assert_eq!(cfg.proactive_bubble_interval_min, 1);
    }

    #[test]
    fn partial_patch_preserves_untouched_fields() {
        let mut cfg = EnhancementsConfig::default();
        cfg.ai_api_key = "sk-secret-key".to_string();
        cfg.theme = "sakura".to_string();
        cfg.apply_patch(serde_json::json!({
            "showLyrics": false,
            "musicBarOpacity": 0.75
        }))
        .unwrap();
        assert!(!cfg.show_lyrics);
        assert!((cfg.music_bar_opacity - 0.75).abs() < 0.001);
        assert_eq!(cfg.ai_api_key, "sk-secret-key");
        assert_eq!(cfg.theme, "sakura");
    }
}

pub fn default_enhancements_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata)
            .join("com.clackclack.dev")
            .join("enhancements.json")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join(".config")
            .join("com.clackclack.dev")
            .join("enhancements.json")
    } else {
        PathBuf::from("enhancements.json")
    }
}

pub fn load_enhancements(path: &Path) -> EnhancementsConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<EnhancementsConfig>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_enhancements(path: &Path, cfg: &EnhancementsConfig) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    crate::settings::write_file_atomic(path, json.as_bytes())
}
