//! Cấu hình dạng `khoá = giá trị`, lưu cạnh file exe (Windows, portable)
//! hoặc ở ~/.config/meow-vkey/config.ini (macOS, Linux).

use crate::engine::{InputMethod, Options};
use crate::hotkey::Hotkey;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub method: InputMethod,
    pub spell_check: bool,
    pub modern_tone: bool,
    pub game_mode: bool,
    pub run_as_admin: bool,
    pub autostart: bool,
    /// Phím tắt bật/tắt tiếng Việt.
    pub hotkey: Hotkey,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            method: InputMethod::Telex,
            spell_check: true,
            modern_tone: false,
            game_mode: false,
            run_as_admin: false,
            autostart: false,
            hotkey: Hotkey::default(),
        }
    }
}

impl Config {
    pub fn options(&self) -> Options {
        Options { method: self.method, spell_check: self.spell_check, modern_tone: self.modern_tone }
    }

    pub fn default_path() -> PathBuf {
        if cfg!(windows) {
            let exe = std::env::current_exe().unwrap_or_default();
            exe.parent().map(Path::to_path_buf).unwrap_or_default().join("meow-vkey.ini")
        } else {
            let base = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
                .unwrap_or_else(|| PathBuf::from("."));
            base.join("meow-vkey").join("config.ini")
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut c = Config::default();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
            let b = matches!(v.as_str(), "1" | "true" | "yes" | "on");
            match k.as_str() {
                "enabled" => c.enabled = b,
                "method" => c.method = if v == "vni" { InputMethod::Vni } else { InputMethod::Telex },
                "spell_check" => c.spell_check = b,
                "modern_tone" => c.modern_tone = b,
                "game_mode" => c.game_mode = b,
                "run_as_admin" => c.run_as_admin = b,
                "autostart" => c.autostart = b,
                "hotkey" => c.hotkey = Hotkey::parse(&v).unwrap_or_default(),
                _ => {}
            }
        }
        c
    }

    pub fn to_text(&self) -> String {
        format!(
            "# MeowVKey\nenabled = {}\nmethod = {}\nspell_check = {}\nmodern_tone = {}\ngame_mode = {}\nrun_as_admin = {}\nautostart = {}\nhotkey = {}\n",
            self.enabled,
            if self.method == InputMethod::Vni { "vni" } else { "telex" },
            self.spell_check,
            self.modern_tone,
            self.game_mode,
            self.run_as_admin,
            self.autostart,
            self.hotkey.to_config()
        )
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let c = Config {
            method: InputMethod::Vni,
            run_as_admin: true,
            game_mode: true,
            hotkey: Hotkey::parse("alt+z").unwrap(),
            ..Config::default()
        };
        assert_eq!(Config::parse(&c.to_text()), c);
    }
}
