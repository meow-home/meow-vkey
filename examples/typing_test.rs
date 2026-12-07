//! Test gõ nhanh trên Windows (cần MeowVKey đang chạy, chế độ Telex):
//! `cargo run --example typing_test`
//!
//! Mở một cửa sổ có ô nhập văn bản của riêng nó, gửi phím thật nhanh bằng
//! SendInput rồi đọc lại chữ trong ô. Chỉ gửi phím khi cửa sổ test đang ở trên
//! cùng, để không gõ nhầm vào ứng dụng khác.

#[cfg(windows)]
fn main() {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let cases: &[(&str, &str)] = &[
        ("Tieengs Vieejt ", "Tiếng Việt "),
        ("with office nguoiwf nuwowcs text meow ", "with office người nước text meow "),
        ("xin chaof cacs banj, ddaay laf MeowVKey ", "xin chào các bạn, đây là MeowVKey "),
        ("suawr suawx muaw trangw tuongwr ", "sửa sữa mưa trăng tưởng "),
        // Bấm chiêu trong game: chữ có thể bị đổi, nhưng ở chế độ game phải nhận đủ phím.
        ("qwer wwe rrw ", "qwer wwe rrw "),
    ];
    unsafe {
        let class = wide("EDIT");
        let title = wide("MeowVKey typing test");
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE | ES_MULTILINE as u32, 200, 200, 700, 200, null_mut(), null_mut(), null_mut(), null());
        // Đếm phím chữ ô nhập nhận được: ở chế độ game, game phải nhận đủ mọi phím đã bấm.
        let letters = std::cell::Cell::new(0usize);
        let pump = |ms: u64| {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            let mut msg: MSG = std::mem::zeroed();
            while std::time::Instant::now() < end {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_KEYDOWN && (0x41..=0x5A).contains(&msg.wParam) {
                        letters.set(letters.get() + 1);
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        pump(500);
        let mut failed = 0;
        for (input, expected) in cases {
            SetWindowTextW(hwnd, wide("").as_ptr());
            pump(100);
            letters.set(0);
            for ch in input.chars() {
                if GetForegroundWindow() != hwnd {
                    eprintln!("Cửa sổ test không còn ở trên cùng, dừng để không gõ nhầm.");
                    std::process::exit(2);
                }
                let (vk, shift) = match ch {
                    'a'..='z' => (ch.to_ascii_uppercase() as u16, false),
                    'A'..='Z' => (ch as u16, true),
                    ' ' => (VK_SPACE, false),
                    ',' => (VK_OEM_COMMA, false),
                    _ => continue,
                };
                let key = |vk: u16, up: bool| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
                };
                let mut v = Vec::new();
                if shift {
                    v.push(key(VK_SHIFT, false));
                }
                v.push(key(vk, false));
                v.push(key(vk, true));
                if shift {
                    v.push(key(VK_SHIFT, true));
                }
                SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                pump(2); // gõ cực nhanh: ~2ms mỗi phím
            }
            pump(400);
            let mut buf = [0u16; 512];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let got = String::from_utf16_lossy(&buf[..n as usize]);
            let ok = got == *expected;
            if !ok {
                failed += 1;
            }
            let typed = input.chars().filter(|c| c.is_ascii_alphabetic()).count();
            println!("{} {:?} -> {:?}  (phím chữ nhận được: {}/{})", if ok { "OK  " } else { "FAIL" }, input, got, letters.get(), typed);
        }
        DestroyWindow(hwnd);
        std::process::exit(failed);
    }
}

#[cfg(not(windows))]
fn main() {}
