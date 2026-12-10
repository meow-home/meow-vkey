//! Windows: keyboard hook toàn cục + SendInput, icon khay, tự chạy quyền Admin.
//!
//! Vì sao cần Admin để gõ trong game: Windows chặn (UIPI) không cho một tiến trình
//! quyền thường gửi phím vào cửa sổ chạy quyền cao hơn. Nhiều game/launcher chạy
//! Admin, nên bộ gõ cũng phải chạy Admin mới gõ được vào đó.

mod settings;

use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::Mutex;

use vkey::canvas::Canvas;
use vkey::config::Config;
use vkey::engine::{Action, Engine, InputMethod};
use vkey::logo::draw_tray_icon;
use vkey::hotkey::{Hotkey, HotkeyMatcher, HotkeyRecorder, Key, Mod, Mods, Recorded};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Đánh dấu phím do chính MeowVKey gửi, để hook bỏ qua.
const INJECT_TAG: usize = 0x4D45_4F57; // "MEOW"

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_SETTINGS: u32 = WM_APP + 2;
const WM_ELEVATE_RESULT: u32 = WM_APP + 3;
const WM_AUTOSTART_RESULT: u32 = WM_APP + 4;
const WM_TOGGLE: u32 = WM_APP + 5;
const WM_HOTKEY_RECORDED: u32 = WM_APP + 6;

const MAIN_CLASS: &str = "MeowVKeyMain";
const TASK_NAME: &str = "MeowVKey";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static MAIN_HWND: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static LAST_ERROR: Mutex<String> = Mutex::new(String::new());

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn main_hwnd() -> HWND {
    MAIN_HWND.load(Ordering::Relaxed)
}

pub(crate) struct App {
    pub cfg: Config,
    cfg_path: PathBuf,
    engine: Engine,
    pub elevated: bool,
    settings_hwnd: HWND,
    tray_icon: HICON,
    hk: HotkeyMatcher,
    /// Đang ghi phím tắt mới (bấm vào dòng "Phím tắt" trong cài đặt).
    pub recording: Option<HotkeyRecorder>,
    recorded: Option<Hotkey>,
    /// Số phím MeowVKey đã gửi mà chưa đi qua hook. Khi còn phím chờ, phím mới
    /// của người dùng phải xếp hàng sau, nếu không chữ sẽ bị đảo thứ tự khi gõ nhanh.
    pending: usize,
    pending_at: std::time::Instant,
    /// Phím đã được gửi lại (cả nhấn và nhả): nuốt lần nhả phím thật.
    swallow_up: Vec<u16>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub(crate) fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| {
        let mut g = a.try_borrow_mut().ok()?;
        g.as_mut().map(f)
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Cmd {
    ToggleVi,
    Method(InputMethod),
    Spell,
    Modern,
    Game,
    Admin,
    Autostart,
    Settings,
    RecordHotkey,
    Exit,
}

enum Side {
    None,
    Elevate,
    Autostart(bool, bool),
    Settings,
    Exit,
}

/// Thực hiện một lệnh từ menu / cửa sổ cài đặt / phím tắt.
pub(crate) fn exec(cmd: Cmd) {
    let side = with_app(|a| {
        let mut side = Side::None;
        match cmd {
            Cmd::ToggleVi => a.cfg.enabled = !a.cfg.enabled,
            Cmd::Method(m) => a.cfg.method = m,
            Cmd::Spell => a.cfg.spell_check = !a.cfg.spell_check,
            Cmd::Modern => a.cfg.modern_tone = !a.cfg.modern_tone,
            Cmd::Game => a.cfg.game_mode = !a.cfg.game_mode,
            Cmd::Admin => {
                a.cfg.run_as_admin = !a.cfg.run_as_admin;
                if a.cfg.run_as_admin && !a.elevated {
                    side = Side::Elevate;
                } else if a.cfg.autostart {
                    side = Side::Autostart(true, a.cfg.run_as_admin && a.elevated);
                }
            }
            Cmd::Autostart => {
                a.cfg.autostart = !a.cfg.autostart;
                side = Side::Autostart(a.cfg.autostart, a.cfg.run_as_admin && a.elevated);
            }
            Cmd::Settings => return Side::Settings,
            Cmd::RecordHotkey => {
                a.recording = if a.recording.is_some() { None } else { Some(HotkeyRecorder::default()) };
                a.refresh();
                return Side::None;
            }
            Cmd::Exit => return Side::Exit,
        }
        a.engine.set_options(a.cfg.options());
        let _ = a.cfg.save(&a.cfg_path);
        a.refresh();
        side
    })
    .unwrap_or(Side::None);

    let main = main_hwnd() as isize;
    match side {
        Side::None => {}
        Side::Elevate => {
            std::thread::spawn(move || {
                let ok = relaunch_elevated(&["--wait"]);
                unsafe { PostMessageW(main as HWND, WM_ELEVATE_RESULT, ok as usize, 0) };
            });
        }
        Side::Autostart(enable, admin) => {
            std::thread::spawn(move || {
                if let Err(e) = set_autostart(enable, admin) {
                    *LAST_ERROR.lock().unwrap() = e;
                    unsafe { PostMessageW(main as HWND, WM_AUTOSTART_RESULT, 0, 0) };
                }
            });
        }
        Side::Settings => settings::show(),
        Side::Exit => unsafe {
            DestroyWindow(main_hwnd());
        },
    }
}

impl App {
    /// Cập nhật icon khay và vẽ lại cửa sổ cài đặt sau khi đổi cấu hình.
    fn refresh(&mut self) {
        self.tray(NIM_MODIFY);
        if !self.settings_hwnd.is_null() {
            unsafe { InvalidateRect(self.settings_hwnd, null(), 0) };
        }
    }

    fn tray(&mut self, msg: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let size = GetSystemMetrics(SM_CXSMICON).max(16);
            let mut c = Canvas::new(size as usize, size as usize);
            draw_tray_icon(&mut c, 0.0, 0.0, size as f32, self.cfg.enabled, self.elevated);
            let icon = icon_from_canvas(&c);
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = main_hwnd();
            nid.uID = 1;
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = icon;
            let tip = format!(
                "MeowVKey · {} · {}{}",
                if self.cfg.enabled { "Tiếng Việt" } else { "English" },
                if self.cfg.method == InputMethod::Telex { "Telex" } else { "VNI" },
                if self.elevated { " · Admin" } else { "" }
            );
            for (i, u) in tip.encode_utf16().take(nid.szTip.len() - 1).enumerate() {
                nid.szTip[i] = u;
            }
            Shell_NotifyIconW(msg, &nid);
            if !self.tray_icon.is_null() {
                DestroyIcon(self.tray_icon);
            }
            self.tray_icon = icon;
        }
    }

    fn tray_remove(&mut self) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = main_hwnd();
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn sent(&mut self, n: usize) {
        self.pending += n;
        self.pending_at = std::time::Instant::now();
    }

    /// Đang ghi phím tắt mới: nuốt mọi phím cho tới khi có tổ hợp hợp lệ hoặc Esc.
    fn record_key(&mut self, vk: u16, down: bool) -> bool {
        let Some(rec) = self.recording.as_mut() else { return false };
        let r = match mod_of(vk) {
            Some(m) => rec.modifier(m, down),
            None if down => rec.key(key_of(vk), vk == VK_ESCAPE),
            None => Recorded::Pending,
        };
        match r {
            Recorded::Pending => {}
            Recorded::Done(h) => {
                self.recording = None;
                self.recorded = Some(h);
                unsafe { PostMessageW(main_hwnd(), WM_HOTKEY_RECORDED, 0, 0) };
            }
            Recorded::Cancel => {
                self.recording = None;
                unsafe { PostMessageW(main_hwnd(), WM_HOTKEY_RECORDED, 0, 0) };
            }
        }
        true
    }

    /// Bấm phím tắt có Alt/Win rồi nuốt phím đó: gửi thêm một phím "câm" để khi nhả
    /// Alt không mở thanh menu, nhả Win không mở Start.
    fn mask_alt_win(&mut self) {
        let m = self.hk.mods();
        if m.alt || m.meta {
            let v = [key_input(0xE8, 0, 0), key_input(0xE8, 0, KEYEVENTF_KEYUP)];
            unsafe { SendInput(2, v.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
            self.sent(2);
        }
    }

    /// Xử lý một phím từ hook. Trả về true nếu nuốt phím gốc.
    fn on_key(&mut self, vk: u16, down: bool) -> bool {
        if self.recording.is_some() {
            return self.record_key(vk, down);
        }
        // Phím nhả trên màn hình khoá (Win+L, Ctrl+Alt+Del) không báo về hook:
        // luôn lấy lại trạng thái phím bổ trợ thật trước khi so phím tắt.
        let mut actual = real_mods();
        if let Some(m) = mod_of(vk) {
            // Phím đang xử lý chưa được cập nhật vào trạng thái thật: giữ giá trị cũ của nó.
            actual.set(m, self.hk.mods().get(m));
            self.hk.sync(actual);
            if self.hk.modifier(m, down) {
                unsafe { PostMessageW(main_hwnd(), WM_TOGGLE, 0, 0) };
            }
            return false;
        }
        if !down {
            if let Some(i) = self.swallow_up.iter().position(|&k| k == vk) {
                self.swallow_up.swap_remove(i);
                return true;
            }
            return false;
        }
        self.hk.sync(actual);
        if self.hk.key(key_of(vk)) {
            // Đúng phím tắt kiểu Alt+Z: nuốt phím, bật/tắt tiếng Việt.
            self.mask_alt_win();
            self.swallow_up.push(vk);
            unsafe { PostMessageW(main_hwnd(), WM_TOGGLE, 0, 0) };
            return true;
        }
        // Phím gửi đi bị chặn (ví dụ UIPI) thì không bao giờ quay lại hook: đừng chờ mãi.
        if self.pending_at.elapsed() > std::time::Duration::from_millis(300) {
            self.pending = 0;
        }
        let swallow = self.handle_down(vk);
        if !swallow && self.pending > 0 {
            // Còn phím của MeowVKey đang chờ: gửi lại phím này phía sau chúng.
            let v = key_tap(vk, self.cfg.game_mode);
            unsafe { SendInput(2, v.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
            self.sent(2);
            self.swallow_up.push(vk);
            return true;
        }
        swallow
    }

    fn handle_down(&mut self, vk: u16) -> bool {
        if !self.cfg.enabled || matches!(vk, VK_CAPITAL | VK_NUMLOCK | VK_SCROLL) {
            return false;
        }
        let pressed = |k: u16| unsafe { GetAsyncKeyState(k as i32) } < 0;
        if pressed(VK_CONTROL) || pressed(VK_MENU) || pressed(VK_LWIN) || pressed(VK_RWIN) {
            self.engine.reset();
            return false;
        }
        if vk == VK_BACK {
            self.engine.backspace();
            return false;
        }
        let shift = pressed(VK_SHIFT);
        let caps = unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0;
        let ch = match vk {
            0x41..=0x5A => {
                let c = (b'a' + (vk - 0x41) as u8) as char;
                Some(if shift ^ caps { c.to_ascii_uppercase() } else { c })
            }
            0x30..=0x39 if !shift => Some((b'0' + (vk - 0x30) as u8) as char),
            VK_NUMPAD0..=VK_NUMPAD9 => Some((b'0' + (vk - VK_NUMPAD0) as u8) as char),
            VK_SPACE => Some(' '),
            VK_OEM_COMMA if !shift => Some(','),
            VK_OEM_PERIOD if !shift => Some('.'),
            _ => None,
        };
        let Some(c) = ch else {
            self.engine.reset();
            return false;
        };
        match self.engine.process(c) {
            Action::Pass => false,
            Action::Replace { backspaces, text } if self.cfg.game_mode => {
                // Chế độ game: game vẫn phải nhận phím gốc (Q/W/E/R ra chiêu). Gửi lại
                // phím đó bằng scancode ở đầu cùng một loạt với phần sửa dấu, để thứ tự
                // luôn đúng, rồi xoá chính nó và gõ chữ có dấu cho ô chat.
                let n = send_replace_after(Some(vk), backspaces + 1, &text, true);
                self.sent(n);
                true
            }
            Action::Replace { backspaces, text } => {
                let n = send_replace_after(None, backspaces, &text, false);
                self.sent(n);
                true
            }
        }
    }
}

/// Phím bổ trợ đang thật sự được giữ, theo Windows.
fn real_mods() -> Mods {
    let pressed = |k: u16| unsafe { GetAsyncKeyState(k as i32) } < 0;
    Mods { ctrl: pressed(VK_CONTROL), shift: pressed(VK_SHIFT), alt: pressed(VK_MENU), meta: pressed(VK_LWIN) || pressed(VK_RWIN) }
}

fn mod_of(vk: u16) -> Option<Mod> {
    match vk {
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => Some(Mod::Ctrl),
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => Some(Mod::Shift),
        VK_MENU | VK_LMENU | VK_RMENU => Some(Mod::Alt),
        VK_LWIN | VK_RWIN => Some(Mod::Meta),
        _ => None,
    }
}

fn key_of(vk: u16) -> Option<Key> {
    match vk {
        0x41..=0x5A => Some(Key::Char((b'a' + (vk - 0x41) as u8) as char)),
        0x30..=0x39 => Some(Key::Char((b'0' + (vk - 0x30) as u8) as char)),
        VK_SPACE => Some(Key::Space),
        VK_OEM_3 => Some(Key::Grave),
        VK_F1..=VK_F12 => Some(Key::F((vk - VK_F1 + 1) as u8)),
        _ => None,
    }
}

fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECT_TAG },
        },
    }
}

/// Bấm rồi nhả một phím. Chế độ game gửi bằng scancode vì nhiều game chỉ đọc scancode.
fn key_tap(vk: u16, game: bool) -> [INPUT; 2] {
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    let mut flags = if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_INSERT | VK_DELETE) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    };
    let mut wvk = vk;
    if game {
        flags |= KEYEVENTF_SCANCODE;
        wvk = 0;
    }
    [key_input(wvk, scan, flags), key_input(wvk, scan, flags | KEYEVENTF_KEYUP)]
}

/// (Gửi phím `lead` nếu có,) xoá `backspaces` ký tự rồi gõ `text` bằng SendInput.
/// Trả về số sự kiện đã gửi.
fn send_replace_after(lead: Option<u16>, backspaces: usize, text: &str, game: bool) -> usize {
    let scan = unsafe { MapVirtualKeyW(VK_BACK as u32, MAPVK_VK_TO_VSC) } as u16;
    let mut v = Vec::with_capacity(2 + backspaces * 2 + text.len() * 2);
    if let Some(vk) = lead {
        v.extend(key_tap(vk, game));
    }
    for _ in 0..backspaces {
        if game {
            // Game thường đọc scancode thay vì mã phím ảo.
            v.push(key_input(0, scan, KEYEVENTF_SCANCODE));
            v.push(key_input(0, scan, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP));
        } else {
            v.push(key_input(VK_BACK, scan, 0));
            v.push(key_input(VK_BACK, scan, KEYEVENTF_KEYUP));
        }
    }
    for u in text.encode_utf16() {
        v.push(key_input(0, u, KEYEVENTF_UNICODE));
        v.push(key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    let size = std::mem::size_of::<INPUT>() as i32;
    unsafe {
        if game {
            // Gửi từng phím một: vài game bỏ sót khi nhận cả loạt cùng lúc.
            for pair in v.chunks(2) {
                SendInput(pair.len() as u32, pair.as_ptr(), size);
            }
        } else {
            SendInput(v.len() as u32, v.as_ptr(), size);
        }
    }
    v.len()
}

unsafe extern "system" fn keyboard_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lp as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo == INJECT_TAG {
            with_app(|a| a.pending = a.pending.saturating_sub(1));
        } else {
            let msg = wp as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            if with_app(|a| a.on_key(kb.vkCode as u16, down)).unwrap_or(false) {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wp as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        // Click chuột = đổi vị trí con trỏ, kết thúc từ đang gõ.
        with_app(|a| a.engine.reset());
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

/// Tạo HICON từ ảnh vẽ bằng canvas.
pub(crate) fn icon_from_canvas(c: &Canvas) -> HICON {
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = c.width as i32;
        bmi.bmiHeader.biHeight = -(c.height as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let hdc = GetDC(null_mut());
        let color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), hdc);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(c.pixels.as_ptr(), bits as *mut u32, c.pixels.len());
        let mask = CreateBitmap(c.width as i32, c.height as i32, 1, 1, null());
        let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}


fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Mở lại chính mình với quyền Admin (hiện hộp thoại UAC). true nếu thành công.
fn relaunch_elevated(args: &[&str]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe = wide(&exe.to_string_lossy());
    let params = wide(&args.join(" "));
    let verb = wide("runas");
    let r = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), exe.as_ptr(), params.as_ptr(), null(), SW_SHOWNORMAL) };
    r as isize > 32
}

fn run_hidden(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Tác vụ Task Scheduler chạy MeowVKey quyền cao nhất khi đăng nhập, không hỏi UAC.
fn task_xml(exe: &str) -> String {
    let user = xml_escape(&format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    ));
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>MeowVKey - bo go tieng Viet (quyen Admin)</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--autostart</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// Bật/tắt khởi động cùng Windows. `admin`: dùng Task Scheduler (quyền cao nhất,
/// không hỏi UAC mỗi lần đăng nhập); ngược lại dùng khoá Run trong registry.
fn set_autostart(enable: bool, admin: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    run_hidden("reg", &["delete", RUN_KEY, "/v", TASK_NAME, "/f"]);
    run_hidden("schtasks", &["/Delete", "/TN", TASK_NAME, "/F"]);
    if !enable {
        return Ok(());
    }
    if admin {
        let path = std::env::temp_dir().join("meow-vkey-task.xml");
        let mut bytes = vec![0xFF, 0xFE];
        for u in task_xml(&exe).encode_utf16() {
            bytes.extend(u.to_le_bytes());
        }
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        let ok = run_hidden("schtasks", &["/Create", "/TN", TASK_NAME, "/XML", &path.to_string_lossy(), "/F"]);
        let _ = std::fs::remove_file(&path);
        if !ok {
            return Err("Không tạo được tác vụ khởi động trong Task Scheduler.".into());
        }
    } else {
        let value = format!("\"{exe}\" --autostart");
        if !run_hidden("reg", &["add", RUN_KEY, "/v", TASK_NAME, "/t", "REG_SZ", "/d", &value, "/f"]) {
            return Err("Không ghi được khoá Run trong registry.".into());
        }
    }
    Ok(())
}

fn message_box(text: &str) {
    let t = wide(text);
    let c = wide("MeowVKey");
    unsafe { MessageBoxW(main_hwnd(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
}

/// Chỉ cho chạy một bản. Trả về None nếu đã có bản khác đang chạy.
fn single_instance(wait_ms: u32) -> Option<HANDLE> {
    let name = wide("Local\\MeowVKey.SingleInstance");
    let mut waited = 0;
    loop {
        unsafe {
            let h = CreateMutexW(null(), 0, name.as_ptr());
            if !h.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                return Some(h);
            }
            if !h.is_null() {
                CloseHandle(h);
            }
        }
        if waited >= wait_ms {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        waited += 100;
    }
}

fn show_menu(hwnd: HWND) {
    let Some(cfg) = with_app(|a| a.cfg.clone()) else { return };
    const ID_TOGGLE: usize = 1;
    const ID_TELEX: usize = 2;
    const ID_VNI: usize = 3;
    const ID_SPELL: usize = 4;
    const ID_MODERN: usize = 5;
    const ID_GAME: usize = 6;
    const ID_ADMIN: usize = 7;
    const ID_AUTOSTART: usize = 8;
    const ID_SETTINGS: usize = 9;
    const ID_EXIT: usize = 10;
    unsafe {
        let m = CreatePopupMenu();
        let add = |id: usize, text: &str, checked: bool| {
            let t = wide(text);
            AppendMenuW(m, MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED }, id, t.as_ptr());
        };
        let sep = || {
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        };
        add(ID_TOGGLE, &format!("Gõ tiếng Việt\t{}", cfg.hotkey.label()), cfg.enabled);
        sep();
        add(ID_TELEX, "Telex", cfg.method == InputMethod::Telex);
        add(ID_VNI, "VNI", cfg.method == InputMethod::Vni);
        sep();
        add(ID_SPELL, "Kiểm tra chính tả", cfg.spell_check);
        add(ID_MODERN, "Bỏ dấu kiểu mới (oà, uý)", cfg.modern_tone);
        add(ID_GAME, "Chế độ game", cfg.game_mode);
        sep();
        add(ID_ADMIN, "Chạy quyền Admin", cfg.run_as_admin);
        add(ID_AUTOSTART, "Khởi động cùng Windows", cfg.autostart);
        sep();
        add(ID_SETTINGS, "Mở bảng cài đặt…", false);
        add(ID_EXIT, "Thoát", false);

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, hwnd, null()) as usize;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        let cmd = match id {
            ID_TOGGLE => Cmd::ToggleVi,
            ID_TELEX => Cmd::Method(InputMethod::Telex),
            ID_VNI => Cmd::Method(InputMethod::Vni),
            ID_SPELL => Cmd::Spell,
            ID_MODERN => Cmd::Modern,
            ID_GAME => Cmd::Game,
            ID_ADMIN => Cmd::Admin,
            ID_AUTOSTART => Cmd::Autostart,
            ID_SETTINGS => Cmd::Settings,
            ID_EXIT => Cmd::Exit,
            _ => return,
        };
        exec(cmd);
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match (lp as u32) & 0xFFFF {
                WM_LBUTTONUP => exec(Cmd::ToggleVi),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_TOGGLE => {
            exec(Cmd::ToggleVi);
            0
        }
        WM_HOTKEY_RECORDED => {
            with_app(|a| {
                if let Some(h) = a.recorded.take() {
                    a.cfg.hotkey = h;
                    a.hk = HotkeyMatcher::new(h);
                    let _ = a.cfg.save(&a.cfg_path);
                }
                a.refresh();
            });
            0
        }
        WM_SHOW_SETTINGS => {
            settings::show();
            0
        }
        WM_ELEVATE_RESULT => {
            if wp != 0 {
                // Bản quyền Admin đã được mở, bản này thoát.
                DestroyWindow(hwnd);
            } else {
                with_app(|a| {
                    a.cfg.run_as_admin = false;
                    let _ = a.cfg.save(&a.cfg_path);
                    a.refresh();
                });
                message_box("Chưa được cấp quyền Admin nên MeowVKey vẫn chạy quyền thường.\nTrong game chạy Admin có thể sẽ không gõ được tiếng Việt.");
            }
            0
        }
        WM_AUTOSTART_RESULT => {
            let e = LAST_ERROR.lock().unwrap().clone();
            message_box(&e);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            // Explorer khởi động lại: thêm lại icon khay.
            with_app(|a| a.tray(NIM_ADD));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);

    let cfg_path = Config::default_path();
    let first_run = !cfg_path.exists();
    let cfg = Config::load(&cfg_path);
    let elevated = is_elevated();

    // Chế độ Admin: tự mở lại bằng quyền Admin.
    if cfg.run_as_admin && !elevated && !has("--no-elevate") {
        let mut child = vec!["--wait"];
        if has("--autostart") {
            child.push("--autostart");
        }
        if relaunch_elevated(&child) {
            return;
        }
    }

    let Some(_mutex) = single_instance(if has("--wait") { 8000 } else { 1500 }) else {
        if !has("--autostart") {
            let class = wide(MAIN_CLASS);
            unsafe {
                let h = FindWindowW(class.as_ptr(), null());
                if !h.is_null() {
                    PostMessageW(h, WM_SHOW_SETTINGS, 0, 0);
                }
            }
        }
        return;
    };

    unsafe {
        let hinst = GetModuleHandleW(null());
        let class = wide(MAIN_CLASS);
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(main_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let title = wide("MeowVKey");
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
        MAIN_HWND.store(hwnd, Ordering::Relaxed);

        let tc = wide("TaskbarCreated");
        let taskbar_created = RegisterWindowMessageW(tc.as_ptr());
        TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);
        // Khi chạy Admin, cho phép Explorer và bản quyền thường gửi tin nhắn tới.
        ChangeWindowMessageFilterEx(hwnd, taskbar_created, MSGFLT_ALLOW, null_mut());
        ChangeWindowMessageFilterEx(hwnd, WM_SHOW_SETTINGS, MSGFLT_ALLOW, null_mut());

        let opts = cfg.options();
        let hotkey = cfg.hotkey;
        let autostart = cfg.autostart;
        let admin_mode = cfg.run_as_admin;
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                cfg,
                cfg_path: cfg_path.clone(),
                engine: Engine::new(opts),
                elevated,
                settings_hwnd: null_mut(),
                tray_icon: null_mut(),
                hk: HotkeyMatcher::new(hotkey),
                recording: None,
                recorded: None,
                pending: 0,
                pending_at: std::time::Instant::now(),
                swallow_up: Vec::new(),
            })
        });
        with_app(|a| a.tray(NIM_ADD));

        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), hinst, 0);
        let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), hinst, 0);

        if first_run {
            with_app(|a| {
                let _ = a.cfg.save(&a.cfg_path);
            });
            settings::show();
        }
        // Đồng bộ lại mục khởi động (ví dụ khi đã chuyển file exe sang chỗ khác).
        if autostart && (!admin_mode || elevated) {
            let admin = admin_mode && elevated;
            std::thread::spawn(move || {
                let _ = set_autostart(true, admin);
            });
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(kb);
        UnhookWindowsHookEx(ms);
        with_app(|a| a.tray_remove());
    }
}
