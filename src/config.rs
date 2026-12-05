use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    En,
    Id,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Id => "Bahasa Indonesia",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnchorSide {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

impl AnchorSide {
    pub fn toggled(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RemainingMode {
    #[default]
    Focus,
    Split,
}

impl RemainingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Focus => "Focus",
            Self::Split => "Split",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ManageMode {
    #[default]
    AllExceptIgnored,
    OnlyWhitelisted,
}

impl ManageMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::AllExceptIgnored => "All except ignored",
            Self::OnlyWhitelisted => "Only whitelisted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
            Self::System => Self::Light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "Follow Windows",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub enabled: bool,
    pub language: Language,
    pub tile_without_pin: bool,
    pub pause_on_fullscreen: bool,
    pub show_osd: bool,
    pub gap_px: i32,
    pub anchor_side: AnchorSide,
    pub anchor_size_percent: u8,
    pub remaining_mode: RemainingMode,
    pub manage_mode: ManageMode,
    pub theme: ThemeMode,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            language: Language::En,
            tile_without_pin: false,
            pause_on_fullscreen: true,
            show_osd: true,
            gap_px: 0,
            anchor_side: AnchorSide::Left,
            anchor_size_percent: 30,
            remaining_mode: RemainingMode::Focus,
            manage_mode: ManageMode::AllExceptIgnored,
            theme: ThemeMode::Light,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeysConfig {
    pub pin_left: String,
    pub pin_right: String,
    pub unpin: String,
    pub toggle_pause: String,
    pub retile: String,
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        Self {
            pin_left: "Super+Alt+Left".to_string(),
            pin_right: "Super+Alt+Right".to_string(),
            unpin: "Super+Alt+U".to_string(),
            toggle_pause: "Super+Alt+P".to_string(),
            retile: "Super+Alt+T".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoRule {
    pub name: String,
    pub process: String,
    pub title_contains: Option<String>,
    pub side: AnchorSide,
    pub size_percent: u8,
    pub enabled: bool,
}

impl Default for AutoRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            process: String::new(),
            title_contains: None,
            side: AnchorSide::Left,
            size_percent: 30,
            enabled: true,
        }
    }
}

impl AutoRule {
    pub fn matches(&self, process_name: &str, title: &str) -> bool {
        if !self.enabled || self.process.trim().is_empty() {
            return false;
        }
        let proc_matches = process_name.eq_ignore_ascii_case(self.process.trim());
        if !proc_matches {
            return false;
        }
        match self.title_contains.as_deref().map(str::trim) {
            Some(substr) if !substr.is_empty() => {
                title.to_lowercase().contains(&substr.to_lowercase())
            }
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcessListConfig {
    pub processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub hotkeys: HotkeysConfig,
    pub rules: Vec<AutoRule>,
    pub ignore: ProcessListConfig,
    pub whitelist: ProcessListConfig,
    pub displays: BTreeMap<String, DisplayConfig>,
    pub preferred_display: Option<String>,
    pub onboarding_complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    pub anchor_side: AnchorSide,
    pub anchor_size_percent: u8,
    pub gap_px: i32,
    pub remaining_mode: RemainingMode,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            anchor_side: AnchorSide::Left,
            anchor_size_percent: 30,
            gap_px: 0,
            remaining_mode: RemainingMode::Focus,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            displays: BTreeMap::new(),
            preferred_display: None,
            onboarding_complete: false,
            hotkeys: HotkeysConfig::default(),
            rules: vec![AutoRule {
                name: "WhatsApp Call".to_string(),
                process: "WhatsApp.exe".to_string(),
                title_contains: Some("Call".to_string()),
                side: AnchorSide::Left,
                size_percent: 30,
                enabled: true,
            }],
            ignore: ProcessListConfig {
                processes: vec![
                    "Taskmgr.exe".to_string(),
                    "SnippingTool.exe".to_string(),
                    "CalculatorApp.exe".to_string(),
                    "ApplicationFrameHost.exe".to_string(),
                ],
            },
            whitelist: ProcessListConfig {
                processes: vec![
                    "Code.exe".to_string(),
                    "chrome.exe".to_string(),
                    "msedge.exe".to_string(),
                    "explorer.exe".to_string(),
                ],
            },
        }
    }
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        if let Some(base) = BaseDirs::new() {
            base.config_dir().join("pinflow").join("config.toml")
        } else {
            PathBuf::from("config.toml")
        }
    }

    pub fn normalize(&mut self) {
        for display in self.displays.values_mut() {
            display.gap_px = display.gap_px.clamp(0, 48);
            display.anchor_size_percent = display.anchor_size_percent.clamp(15, 70);
        }
        self.general.gap_px = self.general.gap_px.clamp(0, 48);
        self.general.anchor_size_percent = self.general.anchor_size_percent.clamp(15, 70);
        for rule in &mut self.rules {
            rule.size_percent = rule.size_percent.clamp(15, 70);
            if let Some(t) = &rule.title_contains {
                if t.trim().is_empty() {
                    rule.title_contains = None;
                }
            }
        }
    }

    pub fn load_or_create(path: &Path) -> Result<(Self, bool), String> {
        if path.exists() {
            let raw = fs::read_to_string(path)
                .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
            let mut cfg: AppConfig = toml::from_str(&raw)
                .map_err(|e| format!("Invalid TOML in {}: {e}", path.display()))?;
            cfg.normalize();
            Ok((cfg, false))
        } else {
            let mut cfg = AppConfig::default();
            cfg.normalize();
            cfg.save(path)?;
            Ok((cfg, true))
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
        let mut copy = self.clone();
        copy.normalize();
        let serialized = toml::to_string_pretty(&copy)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let write_result = (|| -> Result<(), String> {
            use std::io::Write;
            let mut file = fs::File::create(&temporary).map_err(|e| e.to_string())?;
            file.write_all(serialized.as_bytes())
                .map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            drop(file);
            let from: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
            let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            unsafe {
                windows::Win32::Storage::FileSystem::MoveFileExW(
                    windows::core::PCWSTR(from.as_ptr()),
                    windows::core::PCWSTR(to.as_ptr()),
                    windows::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING
                        | windows::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
                )
            }
            .map_err(|e| e.to_string())?;
            Ok(())
        })();
        if let Err(err) = write_result {
            let _ = fs::remove_file(&temporary);
            return Err(format!("Failed to save {}: {err}", path.display()));
        }
        Ok(())
    }

    pub fn display_settings(&self, name: &str) -> DisplayConfig {
        self.displays.get(name).cloned().unwrap_or(DisplayConfig {
            anchor_side: self.general.anchor_side,
            anchor_size_percent: self.general.anchor_size_percent,
            gap_px: self.general.gap_px,
            remaining_mode: self.general.remaining_mode,
        })
    }

    pub fn is_ignored(&self, process_name: &str) -> bool {
        self.ignore
            .processes
            .iter()
            .any(|p| p.eq_ignore_ascii_case(process_name))
    }

    pub fn is_whitelisted(&self, process_name: &str) -> bool {
        self.whitelist
            .processes
            .iter()
            .any(|p| p.eq_ignore_ascii_case(process_name))
    }

    pub fn allows_remaining_window(&self, process_name: &str) -> bool {
        match self.general.manage_mode {
            ManageMode::AllExceptIgnored => !self.is_ignored(process_name),
            ManageMode::OnlyWhitelisted => self.is_whitelisted(process_name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.general.language = Language::Id;
        let raw = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: AppConfig = toml::from_str(&raw).expect("deserialize");
        assert_eq!(parsed.general.language, Language::Id);
        assert_eq!(parsed.general.gap_px, 0);
        assert_eq!(parsed.rules.len(), 1);
        assert!(parsed.rules[0].matches("WhatsApp.exe", "WhatsApp - Voice Call"));
        assert!(!parsed.rules[0].matches("WhatsApp.exe", "Chats"));
    }

    #[test]
    fn legacy_config_loads_and_display_settings_roundtrip() {
        let legacy = "[general]\nanchor_size_percent = 40\nremaining_mode = 'split'\n";
        let mut cfg: AppConfig = toml::from_str(legacy).unwrap();
        assert_eq!(cfg.general.language, Language::En);
        assert!(!cfg.general.tile_without_pin);
        assert!(cfg.general.pause_on_fullscreen);
        assert_eq!(cfg.display_settings("Display A").anchor_size_percent, 40);
        assert_eq!(
            cfg.display_settings("Display A").remaining_mode,
            RemainingMode::Split
        );
        cfg.displays.insert(
            "Display B".into(),
            DisplayConfig {
                anchor_size_percent: 65,
                gap_px: 99,
                ..Default::default()
            },
        );
        cfg.normalize();
        let encoded = toml::to_string_pretty(&cfg).unwrap();
        let decoded: AppConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.display_settings("Display B").anchor_size_percent,
            65
        );
        assert_eq!(decoded.display_settings("Display B").gap_px, 48);
        assert_eq!(
            decoded.display_settings("Display A").anchor_size_percent,
            40
        );
    }

    #[test]
    fn manage_mode_filtering() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.allows_remaining_window("Taskmgr.exe"));
        assert!(cfg.allows_remaining_window("Code.exe"));
        assert!(cfg.allows_remaining_window("notepad.exe"));

        cfg.general.manage_mode = ManageMode::OnlyWhitelisted;
        assert!(cfg.allows_remaining_window("Code.exe"));
        assert!(!cfg.allows_remaining_window("notepad.exe"));
    }
}
