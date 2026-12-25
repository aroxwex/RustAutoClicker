use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::keys::{normalize, MAX_COMBO};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::De];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum MouseBtn {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Hold,
    Toggle,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(deserialize_with = "de_hotkey")]
    pub hotkey: Vec<u32>,
    pub mode: Mode,
    pub button: MouseBtn,
    pub cps: u32,
    pub unlimited: bool,
    pub random: bool,
    pub duty: u32,
    pub limit_enabled: bool,
    pub limit: u32,
    pub all_apps: bool,
    pub apps: Vec<String>,
    pub app_paths: BTreeMap<String, String>,
    pub autostart: bool,
    #[serde(deserialize_with = "de_lang")]
    pub lang: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: vec![0x04],
            mode: Mode::Hold,
            button: MouseBtn::Left,
            cps: 10,
            unlimited: false,
            random: false,
            duty: 50,
            limit_enabled: false,
            limit: 1000,
            all_apps: true,
            apps: Vec::new(),
            app_paths: BTreeMap::new(),
            autostart: false,
            lang: Lang::En,
        }
    }
}

fn de_hotkey<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(u32),
        Many(Vec<u32>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(0) => Vec::new(),
        OneOrMany::One(v) => vec![v],
        OneOrMany::Many(v) => v,
    })
}

fn de_lang<'de, D: Deserializer<'de>>(d: D) -> Result<Lang, D::Error> {
    let name = String::deserialize(d)?;
    Ok(if name == "De" { Lang::De } else { Lang::En })
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("RustAutoClicker")
}

fn config_path() -> PathBuf {
    config_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Settings = std::fs::read_to_string(config_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        s.sanitize();
        s
    }

    pub fn sanitize(&mut self) {
        let mut keys: Vec<u32> = Vec::new();
        for &k in &self.hotkey {
            let k = normalize(k);
            if k != 0 && k != 0x01 && k != 0x02 && !keys.contains(&k) && keys.len() < MAX_COMBO {
                keys.push(k);
            }
        }
        self.hotkey = keys;
        self.cps = self.cps.clamp(1, 5000);
        self.duty = self.duty.min(99);
        self.limit = self.limit.clamp(1, 10_000_000);
        for a in &mut self.apps {
            *a = a.trim().to_lowercase();
        }
        self.apps.retain(|a| !a.is_empty());
        self.apps.dedup();
    }

    pub fn save(&self) {
        let dir = config_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = dir.join("settings.json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, config_path());
            }
        }
    }

    pub fn filter_active(&self) -> bool {
        !self.all_apps && !self.apps.is_empty()
    }
}

pub fn key_name(vk: u32) -> String {
    match vk {
        0 => "Not set".into(),
        0x04 => "MButton".into(),
        0x05 => "XButton1".into(),
        0x06 => "XButton2".into(),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x10 => "Shift".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x13 => "Pause".into(),
        0x14 => "Caps Lock".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "Print Screen".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x5B => "LWin".into(),
        0x5C => "RWin".into(),
        0x5D => "Menu".into(),
        0x60..=0x69 => format!("Numpad {}", vk - 0x60),
        0x6A => "Numpad *".into(),
        0x6B => "Numpad +".into(),
        0x6D => "Numpad -".into(),
        0x6E => "Numpad .".into(),
        0x6F => "Numpad /".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x90 => "Num Lock".into(),
        0x91 => "Scroll Lock".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("Key 0x{:02X}", vk),
    }
}

pub fn combo_name(keys: &[u32]) -> String {
    if keys.is_empty() {
        return "Not set".into();
    }
    keys.iter()
        .map(|&k| key_name(k))
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original() {
        let s = Settings::default();
        assert_eq!(s.hotkey, vec![0x04]);
        assert_eq!(s.cps, 10);
        assert_eq!(s.duty, 50);
        assert!(s.all_apps);
        assert_eq!(s.mode, Mode::Hold);
        assert_eq!(s.lang, Lang::En);
    }

    #[test]
    fn old_single_number_hotkey_still_loads() {
        let s: Settings = serde_json::from_str(r#"{"hotkey": 117, "cps": 30}"#).unwrap();
        assert_eq!(s.hotkey, vec![117]);
        assert_eq!(s.cps, 30);
        let none: Settings = serde_json::from_str(r#"{"hotkey": 0}"#).unwrap();
        assert!(none.hotkey.is_empty());
    }

    #[test]
    fn combo_hotkey_roundtrip() {
        let mut s = Settings::default();
        s.hotkey = vec![0x11, 0x10, 0x75];
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.hotkey, vec![0x11, 0x10, 0x75]);
    }

    #[test]
    fn empty_or_broken_files_fall_back_to_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.hotkey, vec![0x04]);
        assert!(serde_json::from_str::<Settings>("not json").is_err());
    }

    #[test]
    fn unknown_languages_fall_back_to_english() {
        let s: Settings = serde_json::from_str(r#"{"lang": "Tr"}"#).unwrap();
        assert_eq!(s.lang, Lang::En);
        let s: Settings = serde_json::from_str(r#"{"lang": "De"}"#).unwrap();
        assert_eq!(s.lang, Lang::De);
    }

    #[test]
    fn sanitize_cleans_bad_values() {
        let mut s = Settings::default();
        s.hotkey = vec![0xA0, 0x10, 0x01, 0x02, 0, 0x41, 0x42, 0x43];
        s.cps = 0;
        s.duty = 500;
        s.limit = 0;
        s.apps = vec!["  Game.EXE ".into(), "".into()];
        s.sanitize();
        assert_eq!(s.hotkey, vec![0x10, 0x41, 0x42]);
        assert_eq!(s.cps, 1);
        assert_eq!(s.duty, 99);
        assert_eq!(s.limit, 1);
        assert_eq!(s.apps, vec!["game.exe".to_string()]);
    }

    #[test]
    fn single_key_hotkey_survives_sanitize() {
        let mut s = Settings::default();
        s.hotkey = vec![0x58];
        s.sanitize();
        assert_eq!(s.hotkey, vec![0x58]);
    }

    #[test]
    fn app_filter_only_applies_with_selected_apps() {
        let mut s = Settings::default();
        assert!(!s.filter_active());
        s.all_apps = false;
        assert!(!s.filter_active());
        s.apps = vec!["game.exe".into()];
        assert!(s.filter_active());
        s.all_apps = true;
        assert!(!s.filter_active());
    }

    #[test]
    fn key_names() {
        assert_eq!(combo_name(&[]), "Not set");
        assert_eq!(combo_name(&[0x04]), "MButton");
        assert_eq!(combo_name(&[0x11, 0x10, 0x75]), "Ctrl + Shift + F6");
        assert_eq!(combo_name(&[0x5B, 0x10]), "LWin + Shift");
        assert_eq!(combo_name(&[0x58]), "X");
    }
}
