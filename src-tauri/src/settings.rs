use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PetSettings {
    pub language: String,
    pub keyboard_sound: bool,
    pub mouse_sound: bool,
    pub keyboard_tone: String,
    pub mouse_tone: String,
    pub keyboard_volume: u8,
    pub mouse_volume: u8,
    pub keyboard_layout: String,
    pub breed: String,
    pub breed_names: HashMap<String, String>,
    pub handover_animation: bool,
    pub duel_voice: bool,
    pub auto_swap: bool,
    pub auto_swap_minutes: u32,
    pub scale: f64,
    pub mirror_mode: bool,
    pub show_key_labels: bool,
    pub show_key_bubbles: bool,
    pub privacy_mode: bool,
    pub paused: bool,
    pub click_through: bool,
    pub stream_background: String,
    pub always_on_top: bool,
    pub show_on_all_spaces: bool,
    pub reduced_motion: bool,
    pub hide_in_fullscreen: bool,
    pub fullscreen_targets: Vec<String>,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
}

impl Default for PetSettings {
    fn default() -> Self {
        Self {
            language: "auto".to_string(),
            keyboard_sound: false,
            mouse_sound: false,
            keyboard_tone: "mx-blue".to_string(),
            mouse_tone: "crisp".to_string(),
            keyboard_volume: 100,
            mouse_volume: 100,
            keyboard_layout: "auto".to_string(),
            breed: "black".to_string(),
            breed_names: HashMap::new(),
            handover_animation: true,
            duel_voice: true,
            auto_swap: false,
            auto_swap_minutes: 30,
            scale: 1.0,
            mirror_mode: false,
            show_key_labels: true,
            show_key_bubbles: true,
            privacy_mode: false,
            paused: false,
            click_through: false,
            stream_background: "transparent".to_string(),
            always_on_top: true,
            show_on_all_spaces: true,
            reduced_motion: false,
            hide_in_fullscreen: true,
            fullscreen_targets: Vec::new(),
            window_x: None,
            window_y: None,
        }
    }
}

impl PetSettings {
    pub fn apply_patch(&mut self, patch: serde_json::Value) {
        if let Ok(mut current) = serde_json::to_value(&*self) {
            if let (Some(dst), Some(src)) = (current.as_object_mut(), patch.as_object()) {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
            }
            if let Ok(mut updated) = serde_json::from_value::<PetSettings>(current) {
                updated.scale = updated.scale.clamp(0.5, 2.0);
                updated.keyboard_volume = updated.keyboard_volume.min(100);
                updated.mouse_volume = updated.mouse_volume.min(100);
                updated.auto_swap_minutes = updated.auto_swap_minutes.clamp(1, 240);
                *self = updated;
            }
        }
    }
}

pub fn default_settings_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata)
            .join("com.clackclack.dev")
            .join("settings.json")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join(".config")
            .join("com.clackclack.dev")
            .join("settings.json")
    } else {
        PathBuf::from("settings.json")
    }
}

pub fn load_settings(path: &Path) -> PetSettings {
    let mut settings = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<PetSettings>(&raw).ok())
        .unwrap_or_default();
    // Never persist click-through across restarts so users can always interact with the pet.
    settings.click_through = false;
    settings
}

pub(crate) fn write_file_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, path).is_err() {
        let res = fs::write(path, data).map_err(|e| e.to_string());
        let _ = fs::remove_file(&tmp);
        return res;
    }
    Ok(())
}

pub fn save_settings(path: &Path, settings: &PetSettings) -> Result<(), String> {
    let mut to_save = settings.clone();
    to_save.click_through = false;
    let json = serde_json::to_string_pretty(&to_save).map_err(|e| e.to_string())?;
    write_file_atomic(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch_clamps_bounds() {
        let mut s = PetSettings::default();
        s.apply_patch(serde_json::json!({
            "breed": "ragdoll",
            "scale": 4.5,
            "keyboardVolume": 150,
            "autoSwapMinutes": 0
        }));
        assert_eq!(s.breed, "ragdoll");
        assert!((s.scale - 2.0).abs() < f64::EPSILON);
        assert_eq!(s.keyboard_volume, 100);
        assert_eq!(s.auto_swap_minutes, 1);
    }

    #[test]
    fn load_settings_resets_click_through() {
        let dir = std::env::temp_dir().join("clack_clack_dev_test_settings");
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("settings.json");
        let mut s = PetSettings::default();
        s.click_through = true;
        s.breed = "siamese".to_string();
        fs::write(&file, serde_json::to_string(&s).unwrap()).unwrap();

        let loaded = load_settings(&file);
        assert!(!loaded.click_through);
        assert_eq!(loaded.breed, "siamese");
        let _ = fs::remove_dir_all(&dir);
    }
}
