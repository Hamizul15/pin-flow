use crate::config::HotkeysConfig;
use crate::state::{EngineCommand, HotkeyBindingStatus};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use std::collections::HashMap;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    PinLeft,
    PinRight,
    Unpin,
    TogglePause,
    Retile,
}

impl HotkeyAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::PinLeft => "Pin Active Window Left",
            Self::PinRight => "Pin Active Window Right",
            Self::Unpin => "Unpin Active Anchor",
            Self::TogglePause => "Pause / Resume Auto-Layout",
            Self::Retile => "Re-tile All Windows",
        }
    }
}

pub struct HotkeyController {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
    id_map: HashMap<u32, HotkeyAction>,
}

impl HotkeyController {
    pub fn new() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|e| format!("Failed to initialize global hotkey manager: {e}"))?;
        Ok(Self {
            manager,
            registered: Vec::new(),
            id_map: HashMap::new(),
        })
    }

    pub fn suspend(&mut self) {
        let _ = self.manager.unregister_all(&self.registered);
        self.registered.clear();
        self.id_map.clear();
    }

    pub fn apply_config(&mut self, cfg: &HotkeysConfig) -> Vec<HotkeyBindingStatus> {
        if !self.registered.is_empty() {
            let _ = self.manager.unregister_all(&self.registered);
            self.registered.clear();
            self.id_map.clear();
        }

        let entries = [
            (HotkeyAction::PinLeft, cfg.pin_left.as_str()),
            (HotkeyAction::PinRight, cfg.pin_right.as_str()),
            (HotkeyAction::Unpin, cfg.unpin.as_str()),
            (HotkeyAction::TogglePause, cfg.toggle_pause.as_str()),
            (HotkeyAction::Retile, cfg.retile.as_str()),
        ];

        let mut statuses = Vec::with_capacity(entries.len());
        for (action, raw_shortcut) in entries {
            let trimmed = raw_shortcut.trim();
            if trimmed.is_empty() {
                statuses.push(HotkeyBindingStatus {
                    action_label: action.label().to_string(),
                    shortcut: "(Unbound)".to_string(),
                    registered: false,
                    error: Some("No shortcut configured".to_string()),
                });
                continue;
            }

            match parse_hotkey(trimmed) {
                Ok(hk) => {
                    match self.manager.register(hk) {
                        Ok(()) => {
                            self.id_map.insert(hk.id(), action);
                            self.registered.push(hk);
                            statuses.push(HotkeyBindingStatus {
                                action_label: action.label().to_string(),
                                shortcut: trimmed.to_string(),
                                registered: true,
                                error: None,
                            });
                        }
                        Err(e) => {
                            tracing::warn!("Shortcut registration failed for {trimmed}: {e}");
                            statuses.push(HotkeyBindingStatus {
                            action_label: action.label().to_string(),
                            shortcut: trimmed.to_string(),
                            registered: false,
                            error: Some("Already in use or blocked by Windows. Choose another shortcut.".to_string()),
                        });
                        }
                    }
                }
                Err(e) => {
                    statuses.push(HotkeyBindingStatus {
                        action_label: action.label().to_string(),
                        shortcut: trimmed.to_string(),
                        registered: false,
                        error: Some(e),
                    });
                }
            }
        }

        statuses
    }

    pub fn action_for_id(&self, id: u32) -> Option<HotkeyAction> {
        self.id_map.get(&id).copied()
    }
}

impl Drop for HotkeyController {
    fn drop(&mut self) {
        if !self.registered.is_empty() {
            let _ = self.manager.unregister_all(&self.registered);
        }
    }
}

pub fn command_for_hotkey_action(action: HotkeyAction) -> EngineCommand {
    match action {
        HotkeyAction::PinLeft => EngineCommand::PinForeground {
            side: crate::config::AnchorSide::Left,
        },
        HotkeyAction::PinRight => EngineCommand::PinForeground {
            side: crate::config::AnchorSide::Right,
        },
        HotkeyAction::Unpin => EngineCommand::UnpinForeground,
        HotkeyAction::TogglePause => EngineCommand::TogglePause,
        HotkeyAction::Retile => EngineCommand::Retile,
    }
}

pub fn parse_hotkey(raw: &str) -> Result<HotKey, String> {
    let mut mods = Modifiers::empty();
    let mut key_code: Option<Code> = None;

    for token in raw.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match token.to_ascii_lowercase().as_str() {
            "super" | "win" | "meta" | "cmd" => mods |= Modifiers::SUPER,
            "alt" => mods |= Modifiers::ALT,
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            other => {
                let parsed = parse_key_code(other)?;
                if key_code.is_some() {
                    return Err(format!("Multiple non-modifier keys in '{raw}'"));
                }
                key_code = Some(parsed);
            }
        }
    }

    let code = key_code.ok_or_else(|| format!("Missing key in shortcut '{raw}'"))?;
    let mods_opt = if mods.is_empty() { None } else { Some(mods) };
    Ok(HotKey::new(mods_opt, code))
}

fn parse_key_code(token: &str) -> Result<Code, String> {
    let mapped = match token {
        "left" | "arrowleft" => Code::ArrowLeft,
        "right" | "arrowright" => Code::ArrowRight,
        "up" | "arrowup" => Code::ArrowUp,
        "down" | "arrowdown" => Code::ArrowDown,
        "space" => Code::Space,
        "enter" | "return" => Code::Enter,
        "tab" => Code::Tab,
        "escape" | "esc" => Code::Escape,
        "backspace" => Code::Backspace,
        "delete" | "del" => Code::Delete,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        other if other.len() == 1 => {
            let ch = other.chars().next().unwrap();
            if ch.is_ascii_alphabetic() {
                let name = format!("Key{}", ch.to_ascii_uppercase());
                Code::from_str(&name).map_err(|_| format!("Unsupported key '{token}'"))?
            } else if ch.is_ascii_digit() {
                let name = format!("Digit{ch}");
                Code::from_str(&name).map_err(|_| format!("Unsupported key '{token}'"))?
            } else {
                return Err(format!("Unsupported key '{token}'"));
            }
        }
        other if !other.is_ascii() => return Err(format!("Unsupported key '{token}'")),
        other => Code::from_str(other)
            .or_else(|_| {
                let titled = format!(
                    "{}{}",
                    other[..1].to_ascii_uppercase(),
                    other[1..].to_ascii_lowercase()
                );
                Code::from_str(&titled)
            })
            .map_err(|_| format!("Unsupported key '{token}'"))?,
    };
    Ok(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcuts() {
        assert!(parse_hotkey("Super+Alt+Left").is_ok());
        assert!(parse_hotkey("Super+Alt+Right").is_ok());
        assert!(parse_hotkey("Super+Alt+Down").is_ok());
        assert!(parse_hotkey("Super+Alt+P").is_ok());
        assert!(parse_hotkey("Ctrl+Shift+R").is_ok());
        assert!(parse_hotkey("Alt+F4").is_ok());
        assert!(parse_hotkey("Super+Alt").is_err());
    }
}
