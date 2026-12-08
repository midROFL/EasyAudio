use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const template: &str = r#"# EasyAudio configuration
# Restart EasyAudio after editing this file.

# Trigger key: F1-F24, A-Z, 0-9, a name (pause, scroll_lock, insert, home, end,
# page_up, page_down, caps_lock, num_lock, print_screen, right_ctrl, right_alt,
# right_shift, apps, volume_mute, volume_up, volume_down, media_play_pause...),
# or a Windows virtual-key code such as "0x7C".
# Not sure what your key sends? Run:  easyaudio.exe --detect
key = "Pause"

# Block the key from reaching other apps.
suppress_key = true

# Timing, in milliseconds.
hold_ms = 300      # press longer than this = hold
tap_gap_ms = 250   # after a release, wait this long for another tap
repeat_ms = 80     # volume repeat interval while holding

# Volume change per step, in percent. Windows moves in 2% steps, so odd
# numbers get rounded.
volume_step = 2

# Actions: play_pause, next_track, previous_track, stop, volume_up,
# volume_down, toggle_mute, none
[actions]
single_tap = "play_pause"
double_tap = "next_track"
triple_tap = "toggle_mute"   # "deafen"
hold       = "volume_up"
tap_hold   = "volume_down"
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    PlayPause,
    NextTrack,
    PreviousTrack,
    Stop,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    None,
}

impl Action {
    pub fn repeats(self) -> bool {
        matches!(self, Action::VolumeUp | Action::VolumeDown)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Actions {
    pub single_tap: Action,
    pub double_tap: Action,
    pub triple_tap: Action,
    pub hold: Action,
    pub tap_hold: Action,
}

impl Default for Actions {
    fn default() -> Self {
        Self {
            single_tap: Action::PlayPause,
            double_tap: Action::NextTrack,
            triple_tap: Action::ToggleMute,
            hold: Action::VolumeUp,
            tap_hold: Action::VolumeDown,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub key: String,
    pub suppress_key: bool,
    pub hold_ms: u64,
    pub tap_gap_ms: u64,
    pub repeat_ms: u64,
    pub volume_step: f32,
    pub actions: Actions,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            key: "Pause".into(),
            suppress_key: true,
            hold_ms: 300,
            tap_gap_ms: 250,
            repeat_ms: 80,
            volume_step: 2.0,
            actions: Actions::default(),
        }
    }
}

// config.toml lives next to the exe
pub fn path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("config.toml")
}

// writes the default config first if there is none yet
pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        std::fs::write(path, template)
            .map_err(|e| format!("could not write {}: {e}", path.display()))?;
        println!("Created default config at {}", path.display());
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))
}

// turns a key name into a Windows virtual-key code
pub fn parse_key(name: &str) -> Option<u32> {
    let s = name.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    if let Some(hex) = s.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16)
            .ok()
            .filter(|v| (1..=0xFE).contains(v));
    }
    if let Some(n) = s.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then(|| 0x70 + n - 1);
    }
    if s.len() == 1 {
        let c = s.as_bytes()[0];
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u32);
        }
    }
    if let Some(&(_, vk)) = keys.iter().find(|(n, _)| *n == s) {
        return Some(vk);
    }
    s.parse::<u32>().ok().filter(|v| (1..=0xFE).contains(v))
}

const keys: &[(&str, u32)] = &[
    ("pause", 0x13),
    ("caps_lock", 0x14),
    ("page_up", 0x21),
    ("page_down", 0x22),
    ("end", 0x23),
    ("home", 0x24),
    ("print_screen", 0x2C),
    ("insert", 0x2D),
    ("apps", 0x5D),
    ("num_lock", 0x90),
    ("scroll_lock", 0x91),
    ("right_shift", 0xA1),
    ("right_ctrl", 0xA3),
    ("right_alt", 0xA5),
    ("volume_mute", 0xAD),
    ("volume_down", 0xAE),
    ("volume_up", 0xAF),
    ("media_next", 0xB0),
    ("media_prev", 0xB1),
    ("media_stop", 0xB2),
    ("media_play_pause", 0xB3),
];

pub fn key_name(vk: u32) -> String {
    match vk {
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        _ => match keys.iter().find(|(_, v)| *v == vk) {
            Some((name, _)) => name.to_string(),
            None => "?".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(template).unwrap();
        assert_eq!(c.key, "Pause");
        assert_eq!(c.actions.triple_tap, Action::ToggleMute);
        assert_eq!(c.actions.tap_hold, Action::VolumeDown);
    }

    #[test]
    fn partial_config_uses_defaults() {
        let c: Config = toml::from_str("key = \"F14\"\n[actions]\nsingle_tap = \"none\"").unwrap();
        assert_eq!(c.key, "F14");
        assert_eq!(c.actions.single_tap, Action::None);
        assert_eq!(c.actions.double_tap, Action::NextTrack);
        assert_eq!(c.hold_ms, 300);
    }

    #[test]
    fn key_names() {
        assert_eq!(parse_key("F13"), Some(0x7C));
        assert_eq!(parse_key("f24"), Some(0x87));
        assert_eq!(parse_key("F25"), None);
        assert_eq!(parse_key("k"), Some(0x4B));
        assert_eq!(parse_key("Scroll Lock"), Some(0x91));
        assert_eq!(parse_key("0x7c"), Some(0x7C));
        assert_eq!(parse_key("nonsense"), None);
        assert_eq!(parse_key("volume_mute"), Some(0xAD));
        assert_eq!(key_name(0x7C), "F13");
        assert_eq!(key_name(0x4B), "K");
        assert_eq!(key_name(0xAD), "volume_mute");
        assert_eq!(key_name(0xFF), "?");
    }
}
