//! MeowVKey: phần dùng chung cho mọi nền tảng.

pub mod canvas;
pub mod config;
pub mod engine;
pub mod logo;

/// Logic phím tắt Ctrl+Shift (bấm rồi thả, không kèm phím khác) để bật/tắt tiếng Việt.
#[derive(Default)]
pub struct ToggleHotkey {
    ctrl: bool,
    shift: bool,
    armed: bool,
}

impl ToggleHotkey {
    /// Gọi khi phím Ctrl/Shift đổi trạng thái. Trả về true nếu cần bật/tắt.
    pub fn modifier(&mut self, is_ctrl: bool, down: bool) -> bool {
        if is_ctrl {
            self.ctrl = down;
        } else {
            self.shift = down;
        }
        if down {
            if self.ctrl && self.shift {
                self.armed = true;
            }
            false
        } else {
            std::mem::take(&mut self.armed)
        }
    }

    /// Gọi khi có phím khác được bấm.
    pub fn other_key(&mut self) {
        self.armed = false;
    }
}
