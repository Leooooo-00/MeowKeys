use serde::Serialize;
use std::collections::{HashMap, VecDeque};

const MAX_PRESSED_KEYS: usize = 32;
const MAX_PULSES: usize = 48;
const STUCK_FALLBACK_TTL_MS: u64 = 5_000;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CursorPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InputPulse {
    pub id: u64,
    pub code: String,
    pub at_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PermissionState {
    pub input_monitoring: bool,
    pub accessibility: bool,
    pub supported: bool,
    pub listener_running: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InputFrame {
    pub caps_lock: bool,
    pub input_layout: String,
    pub seq: u64,
    pub keys: Vec<String>,
    pub buttons: Vec<String>,
    pub cursor: CursorPoint,
    pub pulses: Vec<InputPulse>,
    pub privacy: bool,
    pub typing_active: bool,
    pub system_privacy: bool,
    pub paused: bool,
    pub permissions: PermissionState,
}

#[derive(Debug, Default)]
pub struct InputAggregator {
    pressed_keys: HashMap<String, (u32, u64)>,
    pressed_buttons: HashMap<String, (u32, u64)>,
    pulses: VecDeque<InputPulse>,
    cursor_x: f64,
    cursor_y: f64,
    seq: u64,
    pulse_id: u64,
    caps_lock: bool,
    anonymous_until_ms: u64,
    monitoring_connected: bool,
    system_privacy: bool,
}

impl InputAggregator {
    pub fn new() -> Self {
        Self {
            cursor_x: 345.0,
            cursor_y: 135.0,
            ..Default::default()
        }
    }

    pub fn set_monitoring_connected(&mut self, connected: bool) {
        self.monitoring_connected = connected;
    }

    pub fn set_caps_lock(&mut self, active: bool) {
        self.caps_lock = active;
    }

    pub fn set_system_privacy(&mut self, active: bool) {
        self.system_privacy = active;
    }

    fn push_pulse(&mut self, code: String, at_ms: u64) {
        self.pulse_id = self.pulse_id.wrapping_add(1);
        if self.pulses.len() >= MAX_PULSES {
            self.pulses.pop_front();
        }
        self.pulses.push_back(InputPulse {
            id: self.pulse_id,
            code,
            at_ms,
        });
    }

    pub fn on_key_down(&mut self, code: String, vk: u32, timestamp_ms: u64) -> bool {
        self.anonymous_until_ms = timestamp_ms.saturating_add(400);
        if let Some(entry) = self.pressed_keys.get_mut(&code) {
            entry.1 = timestamp_ms;
            return false;
        }
        if self.pressed_keys.len() >= MAX_PRESSED_KEYS {
            self.pressed_keys.clear();
        }
        self.pressed_keys.insert(code.clone(), (vk, timestamp_ms));
        self.push_pulse(code, timestamp_ms);
        true
    }

    pub fn on_key_up(&mut self, code: &str) {
        self.pressed_keys.remove(code);
    }

    pub fn on_mouse_move(&mut self, rel_x: f64, rel_y: f64) {
        if rel_x.is_finite() && rel_y.is_finite() {
            self.cursor_x = rel_x;
            self.cursor_y = rel_y;
        }
    }

    pub fn on_mouse_down(&mut self, button: &str, vk: u32, timestamp_ms: u64) -> bool {
        if let Some(entry) = self.pressed_buttons.get_mut(button) {
            entry.1 = timestamp_ms;
            return false;
        }
        self.pressed_buttons
            .insert(button.to_string(), (vk, timestamp_ms));
        self.push_pulse(button.to_string(), timestamp_ms);
        true
    }

    pub fn on_mouse_up(&mut self, button: &str) {
        self.pressed_buttons.remove(button);
    }

    pub fn on_wheel(&mut self, delta_y: i16, timestamp_ms: u64) {
        let code = if delta_y >= 0 { "WheelUp" } else { "WheelDown" };
        self.push_pulse(code.to_string(), timestamp_ms);
    }

    /// Reconciles held keys/buttons against actual OS physical key state so missed WM_KEYUP
    /// events (e.g. Win+Shift+S, UAC prompts, Alt+Tab) never leave the cat's paw stuck.
    pub fn reconcile_physical_state<F>(&mut self, now_ms: u64, is_vk_down: F)
    where
        F: Fn(u32) -> bool,
    {
        self.pressed_keys.retain(|_, &mut (vk, down_ms)| {
            if vk != 0 {
                is_vk_down(vk)
            } else {
                now_ms.saturating_sub(down_ms) < STUCK_FALLBACK_TTL_MS
            }
        });
        self.pressed_buttons.retain(|_, &mut (vk, down_ms)| {
            if vk != 0 {
                is_vk_down(vk)
            } else {
                now_ms.saturating_sub(down_ms) < STUCK_FALLBACK_TTL_MS
            }
        });
    }

    pub fn snapshot(&mut self, paused: bool, privacy_mode: bool, now_ms: u64) -> InputFrame {
        self.seq = self.seq.wrapping_add(1);
        while let Some(front) = self.pulses.front() {
            if now_ms.saturating_sub(front.at_ms) >= 1500 {
                self.pulses.pop_front();
            } else {
                break;
            }
        }

        let effective_privacy = privacy_mode || self.system_privacy;
        let scrubbed = paused || effective_privacy;
        let typing_active = effective_privacy && !paused && now_ms < self.anonymous_until_ms;

        InputFrame {
            caps_lock: !scrubbed && self.caps_lock,
            input_layout: "us".to_string(),
            seq: self.seq,
            keys: if scrubbed {
                Vec::new()
            } else {
                self.pressed_keys.keys().cloned().collect()
            },
            buttons: if scrubbed {
                Vec::new()
            } else {
                self.pressed_buttons.keys().cloned().collect()
            },
            cursor: CursorPoint {
                x: self.cursor_x,
                y: self.cursor_y,
            },
            pulses: if scrubbed {
                Vec::new()
            } else {
                self.pulses.iter().cloned().collect()
            },
            privacy: privacy_mode,
            typing_active,
            system_privacy: self.system_privacy,
            paused,
            permissions: PermissionState {
                input_monitoring: self.monitoring_connected,
                accessibility: true,
                supported: true,
                listener_running: self.monitoring_connected,
                message: String::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_auto_repeat_and_expires_pulses() {
        let mut agg = InputAggregator::new();
        agg.set_monitoring_connected(true);
        assert!(agg.on_key_down("KeyA".into(), 0x41, 1000));
        assert!(!agg.on_key_down("KeyA".into(), 0x41, 1050));

        let f1 = agg.snapshot(false, false, 1100);
        assert_eq!(f1.keys, vec!["KeyA".to_string()]);
        assert_eq!(f1.pulses.len(), 1);

        agg.on_key_up("KeyA");
        let f3 = agg.snapshot(false, false, 2600);
        assert!(f3.keys.is_empty());
        assert!(f3.pulses.is_empty());
    }

    #[test]
    fn reconcile_clears_stuck_key_when_os_reports_released() {
        let mut agg = InputAggregator::new();
        agg.on_key_down("KeyS".into(), 0x53, 1000);
        agg.on_key_down("ShiftLeft".into(), 0xA0, 1000);
        assert_eq!(agg.snapshot(false, false, 1100).keys.len(), 2);

        // Simulate OS reporting KeyS released while ShiftLeft is still down
        agg.reconcile_physical_state(1200, |vk| vk == 0xA0);
        let f = agg.snapshot(false, false, 1200);
        assert_eq!(f.keys, vec!["ShiftLeft".to_string()]);
    }

    #[test]
    fn privacy_mode_scrubs_keys_and_sets_typing_active() {
        let mut agg = InputAggregator::new();
        agg.on_key_down("KeyP".into(), 0x50, 1000);
        agg.on_mouse_down("MouseLeft", 0x01, 1000);

        let f = agg.snapshot(false, true, 1200);
        assert!(f.keys.is_empty());
        assert!(f.buttons.is_empty());
        assert!(f.pulses.is_empty());
        assert!(f.privacy);
        assert!(f.typing_active);
    }

    #[test]
    fn bounded_pulses_never_exceeds_limit() {
        let mut agg = InputAggregator::new();
        for i in 0..200 {
            agg.on_key_down(format!("Key{i}"), 0x41, 1000 + i as u64);
            agg.on_key_up(&format!("Key{i}"));
        }
        let f = agg.snapshot(false, false, 1300);
        assert_eq!(f.pulses.len(), MAX_PULSES);
    }
}
