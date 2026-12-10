//! Phím tắt bật/tắt tiếng Việt, đặt được tuỳ ý.
//!
//! Hai kiểu phím tắt:
//! - chỉ gồm phím bổ trợ (ít nhất 2 phím, ví dụ Ctrl+Shift): kích hoạt khi nhả
//!   ra mà giữa chừng không bấm phím nào khác;
//! - phím bổ trợ + một phím (ví dụ Alt+Z, Ctrl+Space): kích hoạt khi bấm phím đó.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// a-z hoặc 0-9 (chữ thường)
    Char(char),
    Space,
    Grave,
    F(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Ctrl,
    Shift,
    Alt,
    Meta,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Mods {
    pub fn set(&mut self, m: Mod, v: bool) {
        match m {
            Mod::Ctrl => self.ctrl = v,
            Mod::Shift => self.shift = v,
            Mod::Alt => self.alt = v,
            Mod::Meta => self.meta = v,
        }
    }
    pub fn get(&self, m: Mod) -> bool {
        match m {
            Mod::Ctrl => self.ctrl,
            Mod::Shift => self.shift,
            Mod::Alt => self.alt,
            Mod::Meta => self.meta,
        }
    }
    fn count(&self) -> usize {
        [self.ctrl, self.shift, self.alt, self.meta].iter().filter(|&&b| b).count()
    }
    fn is_empty(&self) -> bool {
        self.count() == 0
    }
    fn within(&self, o: &Mods) -> bool {
        (!self.ctrl || o.ctrl) && (!self.shift || o.shift) && (!self.alt || o.alt) && (!self.meta || o.meta)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub mods: Mods,
    pub key: Option<Key>,
}

impl Default for Hotkey {
    fn default() -> Self {
        Hotkey { mods: Mods { ctrl: true, shift: true, ..Mods::default() }, key: None }
    }
}

const META_NAME: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else if cfg!(windows) {
    "Win"
} else {
    "Super"
};

impl Hotkey {
    /// Tổ hợp có dùng được không (không chặn việc gõ chữ bình thường).
    pub fn is_valid(&self) -> bool {
        match self.key {
            None => self.mods.count() >= 2,
            Some(Key::F(_)) => true,
            // Shift + chữ là gõ chữ hoa, nên cần Ctrl, Alt hoặc Win/Cmd.
            Some(_) => self.mods.ctrl || self.mods.alt || self.mods.meta,
        }
    }

    /// Đọc dạng "ctrl+shift", "alt+z", "ctrl+space", "f9".
    pub fn parse(s: &str) -> Option<Self> {
        let mut h = Hotkey { mods: Mods::default(), key: None };
        for part in s.split('+').map(|p| p.trim().to_ascii_lowercase()) {
            match part.as_str() {
                "ctrl" | "control" => h.mods.ctrl = true,
                "shift" => h.mods.shift = true,
                "alt" | "option" => h.mods.alt = true,
                "win" | "cmd" | "command" | "meta" | "super" => h.mods.meta = true,
                "space" => h.key = Some(Key::Space),
                "`" | "grave" => h.key = Some(Key::Grave),
                p if p.len() == 1 && p.chars().all(|c| c.is_ascii_alphanumeric()) => {
                    h.key = Some(Key::Char(p.chars().next()?))
                }
                p if p.starts_with('f') && p.len() <= 3 => {
                    let n: u8 = p[1..].parse().ok()?;
                    if !(1..=12).contains(&n) {
                        return None;
                    }
                    h.key = Some(Key::F(n));
                }
                _ => return None,
            }
        }
        h.is_valid().then_some(h)
    }

    fn parts(&self, meta: &str, sep: &str, upper: bool) -> String {
        let mut v: Vec<String> = Vec::new();
        let name = |s: &str| if upper { s.to_string() } else { s.to_ascii_lowercase() };
        if self.mods.ctrl {
            v.push(name("Ctrl"));
        }
        if self.mods.alt {
            v.push(name("Alt"));
        }
        if self.mods.shift {
            v.push(name("Shift"));
        }
        if self.mods.meta {
            v.push(name(meta));
        }
        if let Some(k) = self.key {
            v.push(match k {
                Key::Char(c) => if upper { c.to_ascii_uppercase() } else { c }.to_string(),
                Key::Space => name("Space"),
                Key::Grave => "`".into(),
                Key::F(n) => name(&format!("F{n}")),
            });
        }
        v.join(sep)
    }

    /// Dạng lưu vào cấu hình: "ctrl+shift".
    pub fn to_config(&self) -> String {
        self.parts("meta", "+", false)
    }

    /// Dạng hiển thị: "Ctrl + Shift".
    pub fn label(&self) -> String {
        self.parts(META_NAME, " + ", true)
    }
}

/// Theo dõi phím để biết lúc nào phím tắt được bấm.
#[derive(Default)]
pub struct HotkeyMatcher {
    pub hotkey: Hotkey,
    down: Mods,
    armed: bool,
}

impl HotkeyMatcher {
    pub fn new(hotkey: Hotkey) -> Self {
        HotkeyMatcher { hotkey, down: Mods::default(), armed: false }
    }

    pub fn mods(&self) -> Mods {
        self.down
    }

    /// Đồng bộ với trạng thái phím thật. Cần khi có lúc không nhận được sự kiện nhả phím,
    /// ví dụ Win+L khoá màn hình: Win được nhả trên màn hình khoá nên không ai báo lại.
    pub fn sync(&mut self, actual: Mods) {
        if actual != self.down {
            self.down = actual;
            self.armed = false;
        }
    }

    /// Phím bổ trợ đổi trạng thái. true = phím tắt (kiểu chỉ phím bổ trợ) vừa kích hoạt.
    pub fn modifier(&mut self, m: Mod, down: bool) -> bool {
        self.down.set(m, down);
        if self.hotkey.key.is_some() {
            return false;
        }
        if down {
            if self.down == self.hotkey.mods {
                self.armed = true;
            } else if !self.down.within(&self.hotkey.mods) {
                self.armed = false;
            }
            false
        } else {
            std::mem::take(&mut self.armed)
        }
    }

    /// Một phím thường được bấm. true = đúng phím tắt (nên nuốt phím này).
    pub fn key(&mut self, k: Option<Key>) -> bool {
        self.armed = false;
        matches!((self.hotkey.key, k), (Some(a), Some(b)) if a == b && self.down == self.hotkey.mods)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Recorded {
    Pending,
    Done(Hotkey),
    Cancel,
}

/// Ghi lại tổ hợp phím người dùng nhấn để đặt phím tắt mới.
#[derive(Default)]
pub struct HotkeyRecorder {
    down: Mods,
    peak: Mods,
}

impl HotkeyRecorder {
    pub fn modifier(&mut self, m: Mod, down: bool) -> Recorded {
        self.down.set(m, down);
        if down {
            self.peak.set(m, true);
        } else if self.down.is_empty() {
            let h = Hotkey { mods: std::mem::take(&mut self.peak), key: None };
            if h.is_valid() {
                return Recorded::Done(h);
            }
        }
        Recorded::Pending
    }

    pub fn key(&mut self, k: Option<Key>, escape: bool) -> Recorded {
        if escape && self.down.is_empty() {
            return Recorded::Cancel;
        }
        if let Some(k) = k {
            let h = Hotkey { mods: self.down, key: Some(k) };
            if h.is_valid() {
                return Recorded::Done(h);
            }
        }
        Recorded::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format() {
        let h = Hotkey::parse("Alt+Z").unwrap();
        assert_eq!(h.to_config(), "alt+z");
        assert_eq!(h.label(), "Alt + Z");
        assert_eq!(Hotkey::parse("ctrl + shift").unwrap(), Hotkey::default());
        assert_eq!(Hotkey::parse("ctrl+space").unwrap().label(), "Ctrl + Space");
        assert_eq!(Hotkey::parse("f9").unwrap().key, Some(Key::F(9)));
        assert!(Hotkey::parse("shift+a").is_none()); // chặn gõ chữ hoa
        assert!(Hotkey::parse("ctrl").is_none()); // 1 phím bổ trợ là quá dễ bấm nhầm
        assert!(Hotkey::parse("ctrl+banana").is_none());
        for s in ["ctrl+shift", "alt+shift", "alt+z", "ctrl+alt+v", "meta+space", "ctrl+`", "f12"] {
            assert_eq!(Hotkey::parse(&Hotkey::parse(s).unwrap().to_config()), Hotkey::parse(s), "{s}");
        }
    }

    #[test]
    fn modifier_only() {
        let mut m = HotkeyMatcher::new(Hotkey::default());
        assert!(!m.modifier(Mod::Ctrl, true));
        assert!(!m.modifier(Mod::Shift, true));
        assert!(m.modifier(Mod::Shift, false)); // nhả: kích hoạt
        assert!(!m.modifier(Mod::Ctrl, false)); // không kích hoạt 2 lần
        // Ctrl+Shift+A: không kích hoạt
        m.modifier(Mod::Ctrl, true);
        m.modifier(Mod::Shift, true);
        assert!(!m.key(Some(Key::Char('a'))));
        assert!(!m.modifier(Mod::Shift, false));
        m.modifier(Mod::Ctrl, false);
        // Ctrl+Shift+Alt: thừa phím, không kích hoạt
        m.modifier(Mod::Ctrl, true);
        m.modifier(Mod::Shift, true);
        m.modifier(Mod::Alt, true);
        assert!(!m.modifier(Mod::Alt, false));
    }

    #[test]
    fn with_key() {
        let mut m = HotkeyMatcher::new(Hotkey::parse("alt+z").unwrap());
        assert!(!m.key(Some(Key::Char('z'))));
        m.modifier(Mod::Alt, true);
        assert!(m.key(Some(Key::Char('z'))));
        assert!(!m.key(Some(Key::Char('x'))));
        m.modifier(Mod::Shift, true);
        assert!(!m.key(Some(Key::Char('z')))); // Alt+Shift+Z khác Alt+Z
    }

    #[test]
    fn lost_key_up_after_lock() {
        let mut m = HotkeyMatcher::new(Hotkey::default());
        // Win+L: khoá màn hình, không bao giờ nhận được sự kiện nhả Win.
        m.modifier(Mod::Meta, true);
        assert!(!m.key(Some(Key::Char('l'))));
        // Quay lại: thật ra không còn giữ phím nào.
        m.sync(Mods::default());
        assert!(!m.modifier(Mod::Ctrl, true));
        assert!(!m.modifier(Mod::Shift, true));
        assert!(m.modifier(Mod::Shift, false));
    }

    #[test]
    fn recorder() {
        let mut r = HotkeyRecorder::default();
        assert_eq!(r.modifier(Mod::Alt, true), Recorded::Pending);
        assert_eq!(r.key(Some(Key::Char('z')), false), Recorded::Done(Hotkey::parse("alt+z").unwrap()));

        let mut r = HotkeyRecorder::default();
        r.modifier(Mod::Ctrl, true);
        r.modifier(Mod::Shift, true);
        assert_eq!(r.modifier(Mod::Shift, false), Recorded::Pending);
        assert_eq!(r.modifier(Mod::Ctrl, false), Recorded::Done(Hotkey::default()));

        let mut r = HotkeyRecorder::default();
        r.modifier(Mod::Ctrl, true);
        assert_eq!(r.modifier(Mod::Ctrl, false), Recorded::Pending); // 1 phím: chưa đủ
        assert_eq!(r.key(Some(Key::Char('a')), false), Recorded::Pending); // chữ không kèm bổ trợ
        assert_eq!(r.key(None, true), Recorded::Cancel);
    }
}
