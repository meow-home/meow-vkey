//! macOS: chặn phím bằng CGEventTap, gửi chữ bằng CGEventKeyboardSetUnicodeString.
//!
//! macOS không có khái niệm "chạy quyền Admin" như Windows: chỉ cần cấp quyền
//! Trợ năng (Accessibility) một lần là gõ được ở mọi ứng dụng, kể cả game.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use vkey::config::Config;
use vkey::engine::{Action, Engine};
use vkey::hotkey::{Hotkey, HotkeyMatcher, Key, Mod};

type CFTypeRef = *const c_void;
type CGEventRef = *mut c_void;
type CGEventTapProxy = *mut c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CGEventSourceRef = *mut c_void;
type TapCallback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

#[repr(C)]
struct CFDictionaryCallBacks {
    _private: [u8; 0],
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: TapCallback, info: *mut c_void) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventTapPostEvent(proxy: CGEventTapProxy, event: CGEventRef);
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    fn CGEventSetIntegerValueField(event: CGEventRef, field: u32, value: i64);
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventKeyboardGetUnicodeString(event: CGEventRef, max: usize, actual: *mut usize, buf: *mut u16);
    fn CGEventKeyboardSetUnicodeString(event: CGEventRef, len: usize, buf: *const u16);
    fn CGEventCreateKeyboardEvent(source: CGEventSourceRef, keycode: u16, down: bool) -> CGEventRef;
    fn CGEventSourceCreate(state: i32) -> CGEventSourceRef;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFMachPortCreateRunLoopSource(alloc: CFTypeRef, port: CFMachPortRef, order: isize) -> CFRunLoopSourceRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();
    fn CFRelease(cf: CFTypeRef);
    fn CFDictionaryCreate(
        alloc: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: isize,
        key_cb: *const CFDictionaryCallBacks,
        value_cb: *const CFDictionaryCallBacks,
    ) -> CFDictionaryRef;
    static kCFRunLoopCommonModes: CFStringRef;
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: CFDictionaryCallBacks;
    static kCFTypeDictionaryValueCallBacks: CFDictionaryCallBacks;
}

const SESSION_TAP: u32 = 1;
const HEAD_INSERT: u32 = 0;
const TAP_DEFAULT: u32 = 0;
const EV_LEFT_DOWN: u32 = 1;
const EV_RIGHT_DOWN: u32 = 3;
const EV_KEY_DOWN: u32 = 10;
const EV_FLAGS_CHANGED: u32 = 12;
const EV_OTHER_DOWN: u32 = 25;
const EV_TAP_DISABLED_TIMEOUT: u32 = 0xFFFF_FFFE;
const EV_TAP_DISABLED_USER: u32 = 0xFFFF_FFFF;
const FIELD_KEYCODE: u32 = 9;
const FIELD_USER_DATA: u32 = 42;
const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CONTROL: u64 = 0x0004_0000;
const FLAG_ALT: u64 = 0x0008_0000;
const FLAG_COMMAND: u64 = 0x0010_0000;
const KEY_DELETE: i64 = 51;
const SOURCE_PRIVATE: i32 = -1;
const MAGIC: i64 = 0x4D45_4F57;

struct State {
    cfg: Config,
    cfg_path: PathBuf,
    engine: Engine,
    hk: HotkeyMatcher,
    tap: CFMachPortRef,
    mods: [bool; 4],
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn notify(msg: &str) {
    println!("MeowVKey: {msg}");
    let _ = std::process::Command::new("osascript")
        .args(["-e", &format!("display notification \"{msg}\" with title \"MeowVKey\"")])
        .spawn();
}

impl State {
    fn toggle(&mut self) {
        self.cfg.enabled = !self.cfg.enabled;
        self.engine.reset();
        let _ = self.cfg.save(&self.cfg_path);
        notify(if self.cfg.enabled { "Tiếng Việt" } else { "English" });
    }

    unsafe fn handle(&mut self, proxy: CGEventTapProxy, etype: u32, ev: CGEventRef) -> bool {
        match etype {
            EV_LEFT_DOWN | EV_RIGHT_DOWN | EV_OTHER_DOWN => {
                self.engine.reset();
                false
            }
            EV_FLAGS_CHANGED => {
                let f = CGEventGetFlags(ev);
                let now = [f & FLAG_CONTROL != 0, f & FLAG_SHIFT != 0, f & FLAG_ALT != 0, f & FLAG_COMMAND != 0];
                let mut toggle = false;
                for (i, m) in [Mod::Ctrl, Mod::Shift, Mod::Alt, Mod::Meta].into_iter().enumerate() {
                    if now[i] != self.mods[i] {
                        toggle |= self.hk.modifier(m, now[i]);
                    }
                }
                self.mods = now;
                if toggle {
                    self.toggle();
                }
                false
            }
            EV_KEY_DOWN => {
                let code = CGEventGetIntegerValueField(ev, FIELD_KEYCODE);
                if self.hk.key(mac_key(code)) {
                    self.toggle();
                    return true;
                }
                if !self.cfg.enabled {
                    return false;
                }
                let f = CGEventGetFlags(ev);
                if f & (FLAG_COMMAND | FLAG_CONTROL | FLAG_ALT) != 0 {
                    self.engine.reset();
                    return false;
                }
                if code == KEY_DELETE {
                    self.engine.backspace();
                    return false;
                }
                let mut buf = [0u16; 4];
                let mut len = 0usize;
                CGEventKeyboardGetUnicodeString(ev, buf.len(), &mut len, buf.as_mut_ptr());
                // Mũi tên, Home/End, PageUp/Down, F1-F12... trả về ký tự trong vùng
                // U+F700-U+F8FF: đó là phím điều hướng, không phải chữ, nên xoá trạng thái
                // (không để bộ gõ coi là dấu ngăn cách từ rồi xoá lùi nhầm chỗ).
                let ch = if len == 1 { char::from_u32(buf[0] as u32) } else { None };
                let Some(c) = ch.filter(|c| !('\u{F700}'..='\u{F8FF}').contains(c)) else {
                    self.engine.reset();
                    return false;
                };
                match self.engine.process(c) {
                    Action::Pass => false,
                    Action::Replace { backspaces, text } => {
                        post(proxy, backspaces, &text);
                        true
                    }
                }
            }
            _ => false,
        }
    }
}

/// Mã phím (bàn phím ANSI) → phím dùng cho phím tắt.
fn mac_key(code: i64) -> Option<Key> {
    const LETTERS: [(i64, char); 36] = [
        (0, 'a'), (11, 'b'), (8, 'c'), (2, 'd'), (14, 'e'), (3, 'f'), (5, 'g'), (4, 'h'), (34, 'i'),
        (38, 'j'), (40, 'k'), (37, 'l'), (46, 'm'), (45, 'n'), (31, 'o'), (35, 'p'), (12, 'q'), (15, 'r'),
        (1, 's'), (17, 't'), (32, 'u'), (9, 'v'), (13, 'w'), (7, 'x'), (16, 'y'), (6, 'z'),
        (29, '0'), (18, '1'), (19, '2'), (20, '3'), (21, '4'), (23, '5'), (22, '6'), (26, '7'), (28, '8'), (25, '9'),
    ];
    const FKEYS: [i64; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
    match code {
        49 => Some(Key::Space),
        50 => Some(Key::Grave),
        _ => LETTERS
            .iter()
            .find(|(c, _)| *c == code)
            .map(|&(_, ch)| Key::Char(ch))
            .or_else(|| FKEYS.iter().position(|&c| c == code).map(|i| Key::F(i as u8 + 1))),
    }
}

unsafe fn post_one(proxy: CGEventTapProxy, src: CGEventSourceRef, keycode: u16, down: bool, text: Option<&[u16]>) {
    let e = CGEventCreateKeyboardEvent(src, keycode, down);
    if e.is_null() {
        return;
    }
    CGEventSetFlags(e, 0);
    if let Some(t) = text {
        CGEventKeyboardSetUnicodeString(e, t.len(), t.as_ptr());
    }
    CGEventSetIntegerValueField(e, FIELD_USER_DATA, MAGIC);
    CGEventTapPostEvent(proxy, e);
    CFRelease(e as CFTypeRef);
}

unsafe fn post(proxy: CGEventTapProxy, backspaces: usize, text: &str) {
    let src = CGEventSourceCreate(SOURCE_PRIVATE);
    for _ in 0..backspaces {
        post_one(proxy, src, KEY_DELETE as u16, true, None);
        post_one(proxy, src, KEY_DELETE as u16, false, None);
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    for chunk in units.chunks(16) {
        post_one(proxy, src, 0, true, Some(chunk));
        post_one(proxy, src, 0, false, Some(chunk));
    }
    if !src.is_null() {
        CFRelease(src as CFTypeRef);
    }
}

extern "C" fn callback(proxy: CGEventTapProxy, etype: u32, ev: CGEventRef, _info: *mut c_void) -> CGEventRef {
    unsafe {
        if etype == EV_TAP_DISABLED_TIMEOUT || etype == EV_TAP_DISABLED_USER {
            STATE.with(|s| {
                if let Some(s) = s.borrow().as_ref() {
                    CGEventTapEnable(s.tap, true);
                }
            });
            return ev;
        }
        if CGEventGetIntegerValueField(ev, FIELD_USER_DATA) == MAGIC {
            return ev;
        }
        let swallow = STATE.with(|s| match s.try_borrow_mut() {
            Ok(mut g) => g.as_mut().map(|st| st.handle(proxy, etype, ev)).unwrap_or(false),
            Err(_) => false,
        });
        if swallow {
            null_mut()
        } else {
            ev
        }
    }
}

fn accessibility_trusted(prompt: bool) -> bool {
    unsafe {
        if !prompt {
            return AXIsProcessTrustedWithOptions(null());
        }
        let keys = [kAXTrustedCheckOptionPrompt as CFTypeRef];
        let values = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(null(), keys.as_ptr(), values.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        let ok = AXIsProcessTrustedWithOptions(dict);
        if !dict.is_null() {
            CFRelease(dict);
        }
        ok
    }
}

fn launch_agent_path() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/LaunchAgents/com.meowvkey.plist")
}

fn set_autostart(enable: bool) -> std::io::Result<()> {
    let path = launch_agent_path();
    if !enable {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.meowvkey</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><false/>
</dict>
</plist>
"#,
        exe.display()
    );
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, plist)
}

const HELP: &str = "MeowVKey - bộ gõ tiếng Việt cho macOS

Cách dùng: meow-vkey [tuỳ chọn]
  --telex | --vni         chọn kiểu gõ (lưu vào cấu hình)
  --autostart on|off      tự chạy khi đăng nhập (LaunchAgent)
  --hotkey <tổ hợp>       phím tắt bật/tắt, vd: ctrl+shift, alt+z, cmd+space, f9
  --help                  hiện hướng dẫn này

Phím tắt mặc định: Ctrl+Shift (bấm rồi thả).
Cấu hình: ~/.config/meow-vkey/config.ini";

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg_path = Config::default_path();
    let mut cfg = Config::load(&cfg_path);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                return;
            }
            "--telex" => cfg.method = vkey::engine::InputMethod::Telex,
            "--vni" => cfg.method = vkey::engine::InputMethod::Vni,
            "--hotkey" => {
                i += 1;
                match args.get(i).and_then(|s| Hotkey::parse(s)) {
                    Some(h) => cfg.hotkey = h,
                    None => eprintln!("Phím tắt không hợp lệ (vd: ctrl+shift, alt+z, f9)."),
                }
            }
            "--autostart" => {
                i += 1;
                let on = args.get(i).map(|s| s == "on").unwrap_or(true);
                cfg.autostart = on;
                match set_autostart(on) {
                    Ok(()) => println!("Đã {} tự chạy khi đăng nhập.", if on { "bật" } else { "tắt" }),
                    Err(e) => eprintln!("Lỗi: {e}"),
                }
                let _ = cfg.save(&cfg_path);
                return;
            }
            other => eprintln!("Bỏ qua tuỳ chọn không rõ: {other}"),
        }
        i += 1;
    }
    let _ = cfg.save(&cfg_path);

    if !accessibility_trusted(true) {
        println!("MeowVKey cần quyền Trợ năng (Accessibility).");
        println!("Mở System Settings > Privacy & Security > Accessibility, bật cho meow-vkey (hoặc Terminal).");
        println!("Đang chờ cấp quyền...");
        while !accessibility_trusted(false) {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }

    unsafe {
        let mask = (1u64 << EV_KEY_DOWN) | (1 << EV_FLAGS_CHANGED) | (1 << EV_LEFT_DOWN) | (1 << EV_RIGHT_DOWN) | (1 << EV_OTHER_DOWN);
        let tap = CGEventTapCreate(SESSION_TAP, HEAD_INSERT, TAP_DEFAULT, mask, callback, null_mut());
        if tap.is_null() {
            eprintln!("Không tạo được event tap. Kiểm tra quyền Accessibility và Input Monitoring.");
            std::process::exit(1);
        }
        let opts = cfg.options();
        println!(
            "MeowVKey đang chạy ({}, {}). {} để bật/tắt, Ctrl+C để thoát.",
            if cfg.enabled { "Tiếng Việt" } else { "English" },
            if cfg.method == vkey::engine::InputMethod::Vni { "VNI" } else { "Telex" },
            cfg.hotkey.label()
        );
        let hotkey = cfg.hotkey;
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                cfg,
                cfg_path,
                engine: Engine::new(opts),
                hk: HotkeyMatcher::new(hotkey),
                tap,
                mods: [false; 4],
            })
        });
        let source = CFMachPortCreateRunLoopSource(null(), tap, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap, true);
        CFRunLoopRun();
    }
}
