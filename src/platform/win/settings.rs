//! Cửa sổ cài đặt, vẽ tay theo mockup (đầu mèo, nút gạt, Telex/VNI).

use super::{exec, icon_from_canvas, wide, with_app, Cmd};
use std::ptr::{null, null_mut};
use std::sync::Once;

use vkey::canvas::{rgb, Canvas};
use vkey::config::Config;
use vkey::engine::InputMethod;
use vkey::logo::{draw_logo, LogoStyle, BLUE};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "MeowVKeySettings";
const W: f32 = 360.0;
const PAD: f32 = 16.0;

const TEXT: u32 = 0x1F1F1F;
const TEXT2: u32 = 0x5F5E5A;
const MUTED: u32 = 0x888780;
const NEUTRAL: u32 = 0xF1EFE8;
const BLUE_BG: u32 = 0xE6F1FB;
const BLUE_TEXT: u32 = 0x0C447C;
const BLUE_SUB: u32 = 0x185FA5;

type R = (f32, f32, f32, f32);

enum Op {
    RRect(R, f32, u32),
    Circle(f32, f32, f32, u32),
    Logo(f32, f32, f32, LogoStyle),
    Text { r: R, s: String, size: f32, bold: bool, color: u32, center: bool, icon: bool },
}

#[derive(Clone, Copy)]
enum Hit {
    Big,
    Method(InputMethod),
    Row(Cmd),
}

struct Ui {
    ops: Vec<Op>,
    hits: Vec<(R, Hit)>,
    height: f32,
}

fn text(r: R, s: &str, size: f32, bold: bool, color: u32) -> Op {
    Op::Text { r, s: s.into(), size, bold, color, center: false, icon: false }
}

/// Dựng giao diện (đơn vị DIP, 96 dpi).
fn build(cfg: &Config, elevated: bool, recording: bool) -> Ui {
    let mut ops = Vec::new();
    let mut hits = Vec::new();
    let inner = W - PAD * 2.0;

    // Đầu trang: logo, tên app, huy hiệu quyền
    ops.push(Op::Logo(PAD, 16.0, 42.0, LogoStyle { vietnamese: true, admin: false, tile: true, bold: false }));
    ops.push(text((68.0, 17.0, 180.0, 22.0), "MeowVKey", 16.0, true, TEXT));
    ops.push(text((68.0, 39.0, 200.0, 18.0), "Bộ gõ tiếng Việt · v0.1", 12.0, false, TEXT2));
    let (badge, bg, fg) = if elevated { ("Admin", 0xFAEEDA, 0x633806) } else { ("Quyền thường", NEUTRAL, TEXT2) };
    let bw = if elevated { 80.0 } else { 122.0 };
    let bx = W - PAD - bw;
    ops.push(Op::RRect((bx, 26.0, bw, 24.0), 12.0, bg));
    ops.push(Op::Text { r: (bx + 10.0, 26.0, 14.0, 24.0), s: "\u{EA18}".into(), size: 11.0, bold: false, color: fg, center: true, icon: true });
    ops.push(text((bx + 28.0, 26.0, bw - 32.0, 24.0), badge, 12.0, true, fg));

    // Thẻ lớn bật/tắt tiếng Việt
    let vi = cfg.enabled;
    let big = (PAD, 74.0, inner, 68.0);
    ops.push(Op::RRect(big, 12.0, if vi { BLUE_BG } else { NEUTRAL }));
    ops.push(Op::Logo(28.0, 86.0, 44.0, LogoStyle { vietnamese: vi, admin: false, tile: false, bold: false }));
    ops.push(text((84.0, 86.0, inner - 80.0, 22.0), if vi { "Đang gõ tiếng Việt" } else { "Đang gõ English" }, 15.0, true, if vi { BLUE_TEXT } else { TEXT }));
    ops.push(text((84.0, 108.0, inner - 80.0, 18.0), &format!("Bấm vào đây hoặc {} để đổi", cfg.hotkey.label()), 12.0, false, if vi { BLUE_SUB } else { TEXT2 }));
    hits.push((big, Hit::Big));

    // Telex / VNI
    let seg = (PAD, 154.0, inner, 36.0);
    ops.push(Op::RRect(seg, 10.0, NEUTRAL));
    let half = (inner - 6.0) / 2.0;
    for (i, (name, m)) in [("Telex", InputMethod::Telex), ("VNI", InputMethod::Vni)].into_iter().enumerate() {
        let r = (PAD + 3.0 + half * i as f32, 157.0, half, 30.0);
        let on = cfg.method == m;
        if on {
            ops.push(Op::RRect(r, 8.0, BLUE_BG));
        }
        ops.push(Op::Text { r, s: name.into(), size: 13.0, bold: on, color: if on { BLUE_TEXT } else { TEXT2 }, center: true, icon: false });
        hits.push((r, Hit::Method(m)));
    }
    ops.push(text((PAD, 196.0, inner, 18.0), "Bảng mã: Unicode dựng sẵn", 12.0, false, MUTED));

    // Các dòng cài đặt
    let rows: [(&str, &str, Option<&str>, bool, Cmd); 5] = [
        ("\u{E8FB}", "Kiểm tra chính tả", None, cfg.spell_check, Cmd::Spell),
        ("\u{E8D2}", "Bỏ dấu kiểu mới (oà, uý)", None, cfg.modern_tone, Cmd::Modern),
        ("\u{E7FC}", "Chế độ game", Some("Gửi từng phím, hợp với game hơn"), cfg.game_mode, Cmd::Game),
        (
            "\u{EA18}",
            "Luôn chạy quyền Admin",
            Some(if cfg.run_as_admin && !elevated { "Chưa có quyền Admin, bấm 2 lần để thử lại" } else { "Để gõ được trong game, app chạy Admin" }),
            cfg.run_as_admin,
            Cmd::Admin,
        ),
        ("\u{E7E8}", "Khởi động cùng Windows", None, cfg.autostart, Cmd::Autostart),
    ];
    let mut y = 220.0;

    // Phím tắt đổi ngôn ngữ: bấm vào để ghi tổ hợp mới
    {
        let h = 58.0;
        let pw = 128.0;
        ops.push(Op::RRect((PAD, y, inner, 1.0), 0.0, 0xECEBE6));
        ops.push(Op::Text { r: (PAD, y, 22.0, h), s: "\u{E765}".into(), size: 15.0, bold: false, color: TEXT2, center: true, icon: true });
        ops.push(text((PAD + 32.0, y + 9.0, inner - pw - 40.0, 22.0), "Phím tắt đổi ngôn ngữ", 14.0, false, TEXT));
        let sub = if recording { "Nhấn tổ hợp mới, Esc để huỷ" } else { "Bấm để đổi" };
        ops.push(text((PAD + 32.0, y + 31.0, inner - pw - 40.0, 18.0), sub, 12.0, false, if recording { BLUE_SUB } else { TEXT2 }));
        let pill = (W - PAD - pw, y + h / 2.0 - 14.0, pw, 28.0);
        ops.push(Op::RRect(pill, 14.0, if recording { BLUE_BG } else { NEUTRAL }));
        let label = if recording { "Nhấn phím…".to_string() } else { cfg.hotkey.label() };
        ops.push(Op::Text { r: pill, s: label, size: 12.0, bold: true, color: if recording { BLUE_TEXT } else { TEXT }, center: true, icon: false });
        hits.push(((PAD, y, inner, h), Hit::Row(Cmd::RecordHotkey)));
        y += h;
    }

    for (icon, title, sub, on, cmd) in rows {
        let h = if sub.is_some() { 58.0 } else { 46.0 };
        ops.push(Op::RRect((PAD, y, inner, 1.0), 0.0, 0xECEBE6));
        ops.push(Op::Text { r: (PAD, y, 22.0, h), s: icon.into(), size: 15.0, bold: false, color: TEXT2, center: true, icon: true });
        match sub {
            Some(s) => {
                ops.push(text((PAD + 32.0, y + 9.0, inner - 90.0, 22.0), title, 14.0, false, TEXT));
                ops.push(text((PAD + 32.0, y + 31.0, inner - 90.0, 18.0), s, 12.0, false, TEXT2));
            }
            None => ops.push(text((PAD + 32.0, y, inner - 90.0, h), title, 14.0, false, TEXT)),
        }
        let (sx, sy) = (W - PAD - 36.0, y + h / 2.0 - 10.0);
        ops.push(Op::RRect((sx, sy, 36.0, 20.0), 10.0, if on { BLUE & 0xFFFFFF } else { 0xD3D1C7 }));
        ops.push(Op::Circle(if on { sx + 26.0 } else { sx + 10.0 }, sy + 10.0, 8.0, 0xFFFFFF));
        hits.push(((PAD, y, inner, h), Hit::Row(cmd)));
        y += h;
    }
    ops.push(Op::Text { r: (PAD, y + 10.0, inner, 18.0), s: "meow~ gõ vui nhé".into(), size: 12.0, bold: false, color: MUTED, center: true, icon: false });
    Ui { ops, hits, height: y + 40.0 }
}

fn colorref(c: u32) -> u32 {
    ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF)
}

fn state() -> Option<(Config, bool, bool)> {
    with_app(|a| (a.cfg.clone(), a.elevated, a.recording.is_some()))
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let (w, h) = (rc.right.max(1), rc.bottom.max(1));
    let s = GetDpiForWindow(hwnd) as f32 / 96.0;
    let Some((cfg, elevated, recording)) = state() else {
        EndPaint(hwnd, &ps);
        return;
    };
    let ui = build(&cfg, elevated, recording);

    // 1) Hình khối: vẽ bằng canvas (khử răng cưa)
    let mut cv = Canvas::new(w as usize, h as usize);
    cv.clear(rgb(0xFFFFFF));
    for op in &ui.ops {
        match op {
            Op::RRect((x, y, ww, hh), r, c) => cv.fill_round_rect(x * s, y * s, ww * s, hh * s, r * s, rgb(*c)),
            Op::Circle(x, y, r, c) => cv.fill_circle(x * s, y * s, r * s, rgb(*c)),
            Op::Logo(x, y, size, st) => draw_logo(&mut cv, x * s, y * s, size * s, *st),
            Op::Text { .. } => {}
        }
    }
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        EndPaint(hwnd, &ps);
        return;
    }
    std::ptr::copy_nonoverlapping(cv.pixels.as_ptr(), bits as *mut u32, cv.pixels.len());
    let mem = CreateCompatibleDC(hdc);
    let old = SelectObject(mem, bmp);

    // 2) Chữ: vẽ bằng GDI (ClearType, hỗ trợ tiếng Việt)
    SetBkMode(mem, TRANSPARENT as _);
    let ui_face = wide("Segoe UI");
    let icon_face = wide("Segoe MDL2 Assets");
    for op in &ui.ops {
        if let Op::Text { r, s: t, size, bold, color, center, icon } = op {
            let font = CreateFontW(
                -((size * s).round() as i32),
                0,
                0,
                0,
                if *bold { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                OUT_DEFAULT_PRECIS as _,
                CLIP_DEFAULT_PRECIS as _,
                CLEARTYPE_QUALITY as _,
                (DEFAULT_PITCH | FF_DONTCARE) as _,
                if *icon { icon_face.as_ptr() } else { ui_face.as_ptr() },
            );
            let of = SelectObject(mem, font);
            SetTextColor(mem, colorref(*color));
            let mut rect = RECT {
                left: (r.0 * s).round() as i32,
                top: (r.1 * s).round() as i32,
                right: ((r.0 + r.2) * s).round() as i32,
                bottom: ((r.1 + r.3) * s).round() as i32,
            };
            let mut buf: Vec<u16> = t.encode_utf16().collect();
            let fmt = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | if *center { DT_CENTER } else { DT_LEFT };
            DrawTextW(mem, buf.as_mut_ptr(), buf.len() as i32, &mut rect, fmt);
            SelectObject(mem, of);
            DeleteObject(font);
        }
    }

    BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

unsafe fn hit_at(hwnd: HWND, x: i32, y: i32) -> Option<Hit> {
    let s = GetDpiForWindow(hwnd) as f32 / 96.0;
    let (x, y) = (x as f32 / s, y as f32 / s);
    let (cfg, elevated, recording) = state()?;
    build(&cfg, elevated, recording)
        .hits
        .into_iter()
        .find(|((rx, ry, rw, rh), _)| x >= *rx && x < rx + rw && y >= *ry && y < ry + rh)
        .map(|(_, h)| h)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONUP => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            match hit_at(hwnd, x, y) {
                Some(Hit::Big) => exec(Cmd::ToggleVi),
                Some(Hit::Method(m)) => exec(Cmd::Method(m)),
                Some(Hit::Row(c)) => exec(c),
                None => {}
            }
            0
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            ScreenToClient(hwnd, &mut p);
            let cur = if hit_at(hwnd, p.x, p.y).is_some() { IDC_HAND } else { IDC_ARROW };
            SetCursor(LoadCursorW(null_mut(), cur));
            1
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CLOSE => {
            // Đóng cửa sổ chỉ ẩn đi, app vẫn chạy dưới khay.
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

static REGISTER: Once = Once::new();

/// Mở (hoặc đưa lên trước) cửa sổ cài đặt.
pub fn show() {
    unsafe {
        let existing = with_app(|a| a.settings_hwnd).unwrap_or(null_mut());
        if !existing.is_null() {
            ShowWindow(existing, SW_SHOW);
            SetForegroundWindow(existing);
            InvalidateRect(existing, null(), 0);
            return;
        }
        let hinst = GetModuleHandleW(null());
        let class = wide(CLASS);
        REGISTER.call_once(|| {
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
        });
        let Some((cfg, elevated, recording)) = state() else { return };
        let dpi = GetDpiForSystem();
        let s = dpi as f32 / 96.0;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: (W * s).round() as i32, bottom: (build(&cfg, elevated, recording).height * s).round() as i32 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        // Đặt ở góc dưới phải, cạnh khay hệ thống.
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut core::ffi::c_void, 0);
        let margin = (12.0 * s) as i32;
        let (x, y) = (work.right - ww - margin, work.bottom - wh - margin);
        let title = wide("MeowVKey");
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, ww, wh, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        for (size, kind) in [(32.0 * s, ICON_BIG), (16.0 * s, ICON_SMALL)] {
            let mut c = Canvas::new(size as usize, size as usize);
            draw_logo(&mut c, 0.0, 0.0, size.floor(), LogoStyle { vietnamese: true, admin: false, tile: true, bold: kind == ICON_SMALL });
            SendMessageW(hwnd, WM_SETICON, kind as usize, icon_from_canvas(&c) as isize);
        }
        with_app(|a| a.settings_hwnd = hwnd);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}
