# MeowVKey 🐱

Bộ gõ tiếng Việt nhỏ gọn cho **Windows, macOS và Linux**, viết bằng Rust.

- Kiểu gõ **Telex** và **VNI**, bảng mã **Unicode dựng sẵn**
- **Kiểm tra chính tả**: gõ tiếng Anh không bị biến thành tiếng Việt (`with`, `text`, `office`...)
- Bỏ dấu kiểu cũ (`hòa`, `thủy`) hoặc kiểu mới (`hoà`, `thuỷ`)
- Bỏ dấu cuối từ cũng được: `suawr` → `sửa`, `tuongwr` → `tưởng`
- Gõ xong một từ, xoá lùi về là **sửa dấu tiếp được** (`viet` ⎵ ⌫ `j` → `việt`)
- **Phím tắt bật/tắt tự chọn**, mặc định **Ctrl+Shift** (vd: `Alt+Z`, `Ctrl+Space`, `F9`)
- **Portable**: một file chạy duy nhất, không cần cài đặt, không cần .NET
- **Chạy quyền Admin để gõ được trong game** (Windows)

## Windows

Tải `meow-vkey.exe`, chạy là xong. Icon nằm dưới khay hệ thống:

| Icon | Ý nghĩa |
| --- | --- |
| Ô xanh, chữ **V** | Đang gõ tiếng Việt |
| Ô xám, chữ **E** | Đang gõ tiếng Anh |
| Thêm chấm cam | Đang chạy quyền Admin |

- **Bấm trái** vào icon: bật/tắt tiếng Việt
- **Bấm phải**: menu (Telex/VNI, chính tả, chế độ game, quyền Admin, khởi động cùng Windows, bảng cài đặt)
- **Đổi phím tắt**: mở bảng cài đặt, bấm dòng **"Phím tắt đổi ngôn ngữ"**, nhấn tổ hợp mới
  (chỉ phím bổ trợ như `Ctrl+Shift`, hoặc bổ trợ + phím như `Alt+Z`; `Esc` để huỷ)
- Cấu hình lưu ở `meow-vkey.ini` cạnh file exe

### Vì sao phải chạy quyền Admin để gõ trong game?

Windows không cho một chương trình chạy quyền thường gửi phím vào cửa sổ chạy quyền
cao hơn (cơ chế UIPI). Nhiều game và launcher chạy bằng quyền Admin, nên bộ gõ cũng
phải chạy Admin mới gõ được vào đó.

Bật **"Luôn chạy quyền Admin"** thì:

1. MeowVKey tự mở lại chính nó bằng quyền Admin (Windows hỏi UAC một lần).
2. Nếu bật thêm **"Khởi động cùng Windows"**, MeowVKey đăng ký một tác vụ Task Scheduler
   chạy quyền cao nhất lúc đăng nhập, nên **không bị hỏi UAC mỗi lần mở máy**.

**Chế độ game** gửi từng phím một và dùng scancode cho phím xoá, hợp với các game đọc phím kiểu cũ.

## macOS

Tải `meow-vkey-vX.Y.Z-macos-universal.tar.gz` (chạy được cả Apple Silicon lẫn Intel) ở trang
Releases, giải nén rồi gỡ cờ cách ly của macOS (file chưa được Apple công chứng):

```bash
tar -xzf meow-vkey-*-macos-universal.tar.gz
xattr -c meow-vkey     # không có bước này macOS sẽ chặn vì "không xác định được nhà phát triển"
./meow-vkey            # lần đầu sẽ hỏi quyền Trợ năng (Accessibility)
./meow-vkey --vni      # đổi sang VNI
./meow-vkey --autostart on
./meow-vkey --hotkey alt+z   # đổi phím tắt bật/tắt
```

macOS không cần "quyền Admin": cấp quyền **Accessibility** một lần
(System Settings › Privacy & Security › Accessibility) là gõ được mọi nơi, kể cả game.
Bật/tắt bằng phím tắt (mặc định **Ctrl+Shift**, đổi bằng `--hotkey`), có thông báo góc màn hình.

## Linux

```bash
sudo -E ./meow-vkey
sudo -E ./meow-vkey --hotkey ctrl+space   # đổi phím tắt bật/tắt
```

MeowVKey đọc bàn phím trực tiếp từ `/dev/input` và gửi phím qua bàn phím ảo `uinput`,
nên cần quyền root. Đây là "chạy quyền Admin" của Linux, và nhờ vậy gõ được cả trong game.

- **X11**: gõ chữ có dấu qua XTest, dùng tốt mọi ứng dụng.
- **Wayland**: dùng `Ctrl+Shift+U` của IBus/GTK, chỉ chạy ở ứng dụng GTK. Trên Wayland nên dùng
  [ibus-bamboo](https://github.com/BambooEngine/ibus-bamboo).

Build cần `libx11-dev` và `libxtst-dev`.

## Build từ mã nguồn

```bash
cargo test --lib          # test engine gõ
cargo build --release     # file chạy ở target/release/
```

Trên Windows có thêm test gõ nhanh thật (cần MeowVKey đang chạy, chế độ Telex):

```bash
cargo run --example typing_test
```

## Cấu trúc

| File | Nội dung |
| --- | --- |
| `src/engine.rs` | Bộ máy gõ Telex/VNI, kiểm tra chính tả, đặt dấu |
| `src/config.rs` | Đọc/ghi cấu hình |
| `src/canvas.rs`, `src/logo.rs` | Vẽ logo đầu mèo (khử răng cưa, không cần thư viện ngoài) |
| `src/platform/win/` | Windows: keyboard hook, khay hệ thống, quyền Admin, cửa sổ cài đặt |
| `src/platform/macos.rs` | macOS: CGEventTap |
| `src/platform/linux.rs` | Linux: evdev + uinput + XTest |
