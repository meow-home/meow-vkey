//! Linux: đọc bàn phím trực tiếp từ /dev/input (evdev, chiếm độc quyền) rồi
//! chuyển phím qua một bàn phím ảo (uinput). Cách này cần quyền root (sudo) -
//! tương đương "chạy quyền Admin" - và hoạt động cả trong game.
//!
//! Gõ chữ có dấu: trên X11 dùng XTest (gán tạm ký tự vào một keycode trống);
//! nếu không có X (Wayland thuần) thì dùng Ctrl+Shift+U <mã hex> của IBus/GTK.

use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use std::fs::OpenOptions;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

use vkey::config::Config;
use vkey::engine::{Action, Engine, InputMethod};
use vkey::hotkey::{Hotkey, HotkeyMatcher, Key, Mod};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const KEY_BACKSPACE: u16 = 14;
const KEY_LEFTCTRL: u16 = 29;
const KEY_RIGHTCTRL: u16 = 97;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_LEFTALT: u16 = 56;
const KEY_RIGHTALT: u16 = 100;
const KEY_LEFTMETA: u16 = 125;
const KEY_RIGHTMETA: u16 = 126;
const KEY_CAPSLOCK: u16 = 58;
const KEY_SPACE: u16 = 57;
const KEY_U: u16 = 22;
const BTN_LEFT: u16 = 0x110;
const VIRTUAL_NAME: &str = "MeowVKey virtual keyboard";

const fn ioc(dir: u64, ty: u8, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | ((ty as u64) << 8) | nr
}
const fn eviocgbit(ev: u64, len: u64) -> u64 {
    ioc(2, b'E', 0x20 + ev, len)
}
const fn eviocgname(len: u64) -> u64 {
    ioc(2, b'E', 0x06, len)
}
const EVIOCGRAB: u64 = ioc(1, b'E', 0x90, 4);
const UI_SET_EVBIT: u64 = ioc(1, b'U', 100, 4);
const UI_SET_KEYBIT: u64 = ioc(1, b'U', 101, 4);
const UI_DEV_CREATE: u64 = ioc(0, b'U', 1, 0);
const UI_DEV_DESTROY: u64 = ioc(0, b'U', 2, 0);

#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    time: libc::timeval,
    kind: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
struct UinputUserDev {
    name: [u8; 80],
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    ff_effects_max: u32,
    absmax: [i32; 64],
    absmin: [i32; 64],
    absfuzz: [i32; 64],
    absflat: [i32; 64],
}

const LETTERS: [(u16, char); 26] = [
    (30, 'a'), (48, 'b'), (46, 'c'), (32, 'd'), (18, 'e'), (33, 'f'), (34, 'g'), (35, 'h'), (23, 'i'),
    (36, 'j'), (37, 'k'), (38, 'l'), (50, 'm'), (49, 'n'), (24, 'o'), (25, 'p'), (16, 'q'), (19, 'r'),
    (31, 's'), (20, 't'), (22, 'u'), (47, 'v'), (17, 'w'), (45, 'x'), (21, 'y'), (44, 'z'),
];

fn key_char(code: u16, shift: bool, caps: bool) -> Option<char> {
    if let Some(&(_, c)) = LETTERS.iter().find(|(k, _)| *k == code) {
        return Some(if shift ^ caps { c.to_ascii_uppercase() } else { c });
    }
    match code {
        2..=10 if !shift => Some((b'1' + (code - 2) as u8) as char),
        11 if !shift => Some('0'),
        KEY_SPACE => Some(' '),
        51 if !shift => Some(','),
        52 if !shift => Some('.'),
        _ => None,
    }
}

fn hex_key(d: char) -> u16 {
    match d {
        '0' => 11,
        '1'..='9' => 2 + (d as u16 - '1' as u16),
        _ => LETTERS.iter().find(|(_, c)| *c == d).map(|(k, _)| *k).unwrap_or(30),
    }
}

fn test_bit(bits: &[u8], n: u16) -> bool {
    let n = n as usize;
    n / 8 < bits.len() && bits[n / 8] & (1 << (n % 8)) != 0
}

unsafe fn ioctl(fd: c_int, req: u64, arg: *mut c_void) -> c_int {
    libc::ioctl(fd, req as _, arg)
}

// ---------- bàn phím ảo (uinput) ----------

struct Uinput {
    fd: OwnedFd,
}

impl Uinput {
    fn create() -> std::io::Result<Self> {
        let f = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/uinput")?;
        let fd = f.as_raw_fd();
        unsafe {
            ioctl(fd, UI_SET_EVBIT, EV_KEY as usize as *mut c_void);
            ioctl(fd, UI_SET_EVBIT, EV_SYN as usize as *mut c_void);
            for k in 1..256usize {
                ioctl(fd, UI_SET_KEYBIT, k as *mut c_void);
            }
            let mut dev: UinputUserDev = std::mem::zeroed();
            dev.name[..VIRTUAL_NAME.len()].copy_from_slice(VIRTUAL_NAME.as_bytes());
            dev.bustype = 0x03; // BUS_USB
            dev.vendor = 0x4D56;
            dev.product = 0x4B59;
            dev.version = 1;
            let bytes = std::slice::from_raw_parts(&dev as *const _ as *const u8, std::mem::size_of::<UinputUserDev>());
            if libc::write(fd, bytes.as_ptr() as *const c_void, bytes.len()) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if ioctl(fd, UI_DEV_CREATE, std::ptr::null_mut()) < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(Uinput { fd: f.into() })
    }

    fn emit(&self, kind: u16, code: u16, value: i32) {
        let ev = InputEvent { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, kind, code, value };
        unsafe {
            libc::write(self.fd.as_raw_fd(), &ev as *const _ as *const c_void, std::mem::size_of::<InputEvent>());
        }
    }

    fn key(&self, code: u16, value: i32) {
        self.emit(EV_KEY, code, value);
        self.emit(EV_SYN, 0, 0);
    }

    fn tap(&self, code: u16) {
        self.key(code, 1);
        self.key(code, 0);
    }

    /// Gõ ký tự Unicode bằng Ctrl+Shift+U <hex> dấu cách (IBus/GTK).
    fn unicode(&self, c: char) {
        self.key(KEY_LEFTCTRL, 1);
        self.key(KEY_LEFTSHIFT, 1);
        self.tap(KEY_U);
        self.key(KEY_LEFTSHIFT, 0);
        self.key(KEY_LEFTCTRL, 0);
        for d in format!("{:x}", c as u32).chars() {
            self.tap(hex_key(d));
        }
        self.tap(KEY_SPACE);
    }
}

impl Drop for Uinput {
    fn drop(&mut self) {
        unsafe { ioctl(self.fd.as_raw_fd(), UI_DEV_DESTROY, std::ptr::null_mut()) };
    }
}

// ---------- X11 / XTest ----------

#[link(name = "X11")]
extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XKeysymToKeycode(d: *mut c_void, keysym: c_ulong) -> u8;
    fn XDisplayKeycodes(d: *mut c_void, min: *mut c_int, max: *mut c_int) -> c_int;
    fn XGetKeyboardMapping(d: *mut c_void, first: u8, count: c_int, per: *mut c_int) -> *mut c_ulong;
    fn XChangeKeyboardMapping(d: *mut c_void, first: c_int, per: c_int, syms: *const c_ulong, n: c_int) -> c_int;
    fn XSync(d: *mut c_void, discard: c_int) -> c_int;
    fn XFree(p: *mut c_void) -> c_int;
}

#[link(name = "Xtst")]
extern "C" {
    fn XTestFakeKeyEvent(d: *mut c_void, keycode: c_uint, press: c_int, delay: c_ulong) -> c_int;
}

struct XOut {
    dpy: *mut c_void,
    scratch: Vec<u8>,
    backspace: u8,
}

impl XOut {
    fn open() -> Option<Self> {
        // Chạy bằng sudo thường mất biến môi trường X: đoán lại cho người dùng.
        if std::env::var_os("DISPLAY").is_none() {
            std::env::set_var("DISPLAY", ":0");
        }
        if std::env::var_os("XAUTHORITY").is_none() {
            if let Ok(u) = std::env::var("SUDO_USER") {
                std::env::set_var("XAUTHORITY", format!("/home/{u}/.Xauthority"));
            }
        }
        unsafe {
            let dpy = XOpenDisplay(std::ptr::null());
            if dpy.is_null() {
                return None;
            }
            let (mut min, mut max) = (0, 0);
            XDisplayKeycodes(dpy, &mut min, &mut max);
            let mut per = 0;
            let count = max - min + 1;
            let map = XGetKeyboardMapping(dpy, min as u8, count, &mut per);
            let mut scratch = Vec::new();
            if !map.is_null() {
                for kc in (min..=max).rev() {
                    let base = ((kc - min) * per) as usize;
                    let empty = (0..per as usize).all(|i| *map.add(base + i) == 0);
                    if empty {
                        scratch.push(kc as u8);
                        if scratch.len() >= 8 {
                            break;
                        }
                    }
                }
                XFree(map as *mut c_void);
            }
            if scratch.is_empty() {
                return None;
            }
            let backspace = XKeysymToKeycode(dpy, 0xFF08);
            Some(XOut { dpy, scratch, backspace })
        }
    }

    fn send(&mut self, backspaces: usize, text: &str) {
        unsafe {
            for _ in 0..backspaces {
                XTestFakeKeyEvent(self.dpy, self.backspace as c_uint, 1, 0);
                XTestFakeKeyEvent(self.dpy, self.backspace as c_uint, 0, 0);
            }
            let chars: Vec<char> = text.chars().collect();
            for chunk in chars.chunks(self.scratch.len()) {
                for (i, &c) in chunk.iter().enumerate() {
                    let cp = c as c_ulong;
                    let ks: c_ulong = if cp < 0x100 { cp } else { 0x0100_0000 | cp };
                    let syms = [ks, ks];
                    XChangeKeyboardMapping(self.dpy, self.scratch[i] as c_int, 2, syms.as_ptr(), 1);
                }
                XSync(self.dpy, 0);
                for i in 0..chunk.len() {
                    XTestFakeKeyEvent(self.dpy, self.scratch[i] as c_uint, 1, 0);
                    XTestFakeKeyEvent(self.dpy, self.scratch[i] as c_uint, 0, 0);
                }
                XSync(self.dpy, 0);
                std::thread::sleep(Duration::from_millis(8));
            }
            XSync(self.dpy, 0);
        }
    }
}

impl Drop for XOut {
    fn drop(&mut self) {
        unsafe {
            let none = [0 as c_ulong, 0];
            for &kc in &self.scratch {
                XChangeKeyboardMapping(self.dpy, kc as c_int, 2, none.as_ptr(), 1);
            }
            XSync(self.dpy, 0);
        }
    }
}

// ---------- vòng lặp chính ----------

struct Device {
    fd: OwnedFd,
    keyboard: bool,
}

fn open_devices() -> Vec<Device> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/dev/input") else { return out };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let Ok(f) = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(e.path()) else { continue };
        let fd = f.as_raw_fd();
        let mut dev_name = [0u8; 256];
        let mut keys = [0u8; 96];
        unsafe {
            ioctl(fd, eviocgname(dev_name.len() as u64), dev_name.as_mut_ptr() as *mut c_void);
            ioctl(fd, eviocgbit(EV_KEY as u64, keys.len() as u64), keys.as_mut_ptr() as *mut c_void);
        }
        let dev_name = String::from_utf8_lossy(&dev_name).trim_end_matches('\0').to_string();
        if dev_name.contains("MeowVKey") {
            continue;
        }
        if test_bit(&keys, 30) && test_bit(&keys, 44) && test_bit(&keys, KEY_SPACE) {
            out.push(Device { fd: f.into(), keyboard: true });
        } else if test_bit(&keys, BTN_LEFT) {
            out.push(Device { fd: f.into(), keyboard: false });
        }
    }
    out
}

const MODIFIERS: [(u16, Mod); 8] = [
    (KEY_LEFTCTRL, Mod::Ctrl),
    (KEY_RIGHTCTRL, Mod::Ctrl),
    (KEY_LEFTSHIFT, Mod::Shift),
    (KEY_RIGHTSHIFT, Mod::Shift),
    (KEY_LEFTALT, Mod::Alt),
    (KEY_RIGHTALT, Mod::Alt),
    (KEY_LEFTMETA, Mod::Meta),
    (KEY_RIGHTMETA, Mod::Meta),
];

/// Mã phím evdev → phím dùng cho phím tắt.
fn linux_key(code: u16) -> Option<Key> {
    match code {
        57 => Some(Key::Space),
        41 => Some(Key::Grave),
        2..=10 => Some(Key::Char((b'1' + (code - 2) as u8) as char)),
        11 => Some(Key::Char('0')),
        59..=68 => Some(Key::F((code - 58) as u8)),
        87 => Some(Key::F(11)),
        88 => Some(Key::F(12)),
        _ => LETTERS.iter().find(|(k, _)| *k == code).map(|&(_, c)| Key::Char(c)),
    }
}

struct State {
    cfg: Config,
    cfg_path: std::path::PathBuf,
    engine: Engine,
    hk: HotkeyMatcher,
    ui: Uinput,
    x: Option<XOut>,
    /// Phím bổ trợ đang giữ, theo thứ tự của MODIFIERS.
    held: [bool; 8],
    caps: bool,
    swallowed: Vec<u16>,
}

impl State {
    fn forward(&self, ev: &InputEvent) {
        self.ui.emit(ev.kind, ev.code, ev.value);
    }

    fn replace(&mut self, backspaces: usize, text: &str) {
        match self.x.as_mut() {
            Some(x) => {
                std::thread::sleep(Duration::from_millis(3)); // để X xử lý xong phím trước đó
                x.send(backspaces, text);
            }
            None => {
                for _ in 0..backspaces {
                    self.ui.tap(KEY_BACKSPACE);
                }
                for c in text.chars() {
                    if c.is_ascii() {
                        if let Some(&(k, _)) = LETTERS.iter().find(|(_, l)| *l == c.to_ascii_lowercase()) {
                            if c.is_ascii_uppercase() {
                                self.ui.key(KEY_LEFTSHIFT, 1);
                            }
                            self.ui.tap(k);
                            if c.is_ascii_uppercase() {
                                self.ui.key(KEY_LEFTSHIFT, 0);
                            }
                            continue;
                        }
                        if c == ' ' {
                            self.ui.tap(KEY_SPACE);
                            continue;
                        }
                    }
                    self.ui.unicode(c);
                }
            }
        }
    }

    fn mod_down(&self, m: Mod) -> bool {
        MODIFIERS.iter().zip(self.held).any(|(&(_, mm), h)| h && mm == m)
    }

    fn toggle(&mut self) {
        self.cfg.enabled = !self.cfg.enabled;
        self.engine.reset();
        let _ = self.cfg.save(&self.cfg_path);
        println!("MeowVKey: {}", if self.cfg.enabled { "Tiếng Việt" } else { "English" });
    }

    fn key_event(&mut self, ev: &InputEvent) {
        let (code, value) = (ev.code, ev.value);
        let down = value != 0;
        if let Some(i) = MODIFIERS.iter().position(|&(k, _)| k == code) {
            let m = MODIFIERS[i].1;
            let before = self.mod_down(m);
            self.held[i] = down;
            let now = self.mod_down(m);
            if value != 2 && now != before && self.hk.modifier(m, now) {
                self.toggle();
            }
            self.forward(ev);
            return;
        }
        if value == 0 {
            if let Some(i) = self.swallowed.iter().position(|&k| k == code) {
                self.swallowed.swap_remove(i);
                return;
            }
            self.forward(ev);
            return;
        }
        if value == 2 {
            // phím giữ lặp lại
            if !self.swallowed.contains(&code) {
                self.engine.reset();
                self.forward(ev);
            }
            return;
        }
        if self.hk.key(linux_key(code)) {
            self.swallowed.push(code);
            self.toggle();
            return;
        }
        if code == KEY_CAPSLOCK {
            self.caps = !self.caps;
            self.forward(ev);
            return;
        }
        let modded = self.mod_down(Mod::Ctrl) || self.mod_down(Mod::Alt) || self.mod_down(Mod::Meta);
        if !self.cfg.enabled || modded {
            self.engine.reset();
            self.forward(ev);
            return;
        }
        if code == KEY_BACKSPACE {
            self.engine.backspace();
            self.forward(ev);
            return;
        }
        let shift = self.mod_down(Mod::Shift);
        match key_char(code, shift, self.caps).map(|c| self.engine.process(c)) {
            Some(Action::Replace { backspaces, text }) => {
                self.swallowed.push(code);
                self.replace(backspaces, &text);
            }
            Some(Action::Pass) => self.forward(ev),
            None => {
                self.engine.reset();
                self.forward(ev);
            }
        }
    }
}

const HELP: &str = "MeowVKey - bộ gõ tiếng Việt cho Linux

Cách dùng: sudo -E meow-vkey [tuỳ chọn]
  --telex | --vni     chọn kiểu gõ (lưu vào cấu hình)
  --hotkey <tổ hợp>   phím tắt bật/tắt, vd: ctrl+shift, alt+z, super+space, f9
  --help              hiện hướng dẫn này

Cần quyền root (hoặc thuộc nhóm 'input' và có quyền ghi /dev/uinput).
Phím tắt mặc định: Ctrl+Shift (bấm rồi thả). Ctrl+C: thoát.
Gõ chữ có dấu dùng X11 (XTest); trên Wayland thuần sẽ dùng Ctrl+Shift+U của IBus.";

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
            "--telex" => cfg.method = InputMethod::Telex,
            "--vni" => cfg.method = InputMethod::Vni,
            "--hotkey" => {
                i += 1;
                match args.get(i).and_then(|s| Hotkey::parse(s)) {
                    Some(h) => cfg.hotkey = h,
                    None => eprintln!("Phím tắt không hợp lệ (vd: ctrl+shift, alt+z, f9)."),
                }
            }
            other => eprintln!("Bỏ qua tuỳ chọn không rõ: {other}"),
        }
        i += 1;
    }
    let _ = cfg.save(&cfg_path);

    let ui = match Uinput::create() {
        Ok(u) => u,
        Err(e) => {
            eprintln!("Không mở được /dev/uinput ({e}).");
            eprintln!("Hãy chạy bằng quyền root: sudo -E {}", std::env::args().next().unwrap_or_default());
            std::process::exit(1);
        }
    };
    let x = XOut::open();
    if x.is_none() {
        eprintln!("Không kết nối được X11: sẽ gõ dấu bằng Ctrl+Shift+U (cần IBus/GTK).");
    }

    // Đợi người dùng nhả phím Enter vừa bấm để chạy lệnh, rồi mới chiếm bàn phím.
    std::thread::sleep(Duration::from_millis(600));
    let devices = open_devices();
    let mut grabbed = 0;
    for d in devices.iter().filter(|d| d.keyboard) {
        if unsafe { ioctl(d.fd.as_raw_fd(), EVIOCGRAB, 1usize as *mut c_void) } == 0 {
            grabbed += 1;
        }
    }
    if grabbed == 0 {
        eprintln!("Không tìm thấy hoặc không chiếm được bàn phím nào trong /dev/input.");
        std::process::exit(1);
    }

    let opts = cfg.options();
    println!(
        "MeowVKey đang chạy ({} bàn phím, {}, {}). {} để bật/tắt, Ctrl+C để thoát.",
        grabbed,
        if cfg.enabled { "Tiếng Việt" } else { "English" },
        if cfg.method == InputMethod::Vni { "VNI" } else { "Telex" },
        cfg.hotkey.label()
    );
    let hotkey = cfg.hotkey;
    let mut st = State {
        cfg,
        cfg_path,
        engine: Engine::new(opts),
        hk: HotkeyMatcher::new(hotkey),
        ui,
        x,
        held: [false; 8],
        caps: false,
        swallowed: Vec::new(),
    };

    let mut fds: Vec<libc::pollfd> = devices.iter().map(|d| libc::pollfd { fd: d.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
    let ev_size = std::mem::size_of::<InputEvent>();
    loop {
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, -1) } < 0 {
            continue;
        }
        for (i, p) in fds.iter_mut().enumerate() {
            if p.revents & libc::POLLIN == 0 {
                continue;
            }
            p.revents = 0;
            let mut ev: InputEvent = unsafe { std::mem::zeroed() };
            while unsafe { libc::read(p.fd, &mut ev as *mut _ as *mut c_void, ev_size) } == ev_size as isize {
                if !devices[i].keyboard {
                    if ev.kind == EV_KEY && ev.value == 1 {
                        st.engine.reset(); // click chuột: kết thúc từ
                    }
                    continue;
                }
                match ev.kind {
                    EV_KEY => st.key_event(&ev),
                    EV_SYN => st.forward(&ev),
                    _ => {}
                }
            }
        }
    }
}

