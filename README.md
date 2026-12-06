# MeowVKey 🐱

Bộ gõ tiếng Việt nhỏ gọn cho **Windows, macOS và Linux**, viết bằng Rust.

- Kiểu gõ **Telex** và **VNI**, bảng mã **Unicode dựng sẵn**
- **Kiểm tra chính tả**: gõ tiếng Anh không bị biến thành tiếng Việt (`with`, `text`, `office`...)
- Bỏ dấu kiểu cũ (`hòa`, `thủy`) hoặc kiểu mới (`hoà`, `thuỷ`)
- **Ctrl+Shift** để bật/tắt tiếng Việt
- **Portable**: một file chạy duy nhất, không cần cài đặt, không cần .NET
- **Chạy quyền Admin để gõ được trong game** (Windows)

## Windows

Tải `meow-vkey.exe`, chạy là xong. Icon đầu mèo nằm dưới khay hệ thống:

| Icon | Ý nghĩa |
| --- | --- |
| Đầu mèo đen, chữ **V** xanh | Đang gõ tiếng Việt |
| Đầu mèo xám, chữ **E** | Đang gõ tiếng Anh |
| Thêm huy hiệu cam ✓ | Đang chạy quyền Admin |

- **Bấm trái** vào icon: bật/tắt tiếng Việt
- **Bấm phải**: menu (Telex/VNI, chính tả, chế độ game, quyền Admin, khởi động cùng Windows, bảng cài đặt)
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

```bash
./meow-vkey            # lần đầu sẽ hỏi quyền Trợ năng (Accessibility)
./meow-vkey --vni      # đổi sang VNI
./meow-vkey --autostart on
```

macOS không cần "quyền Admin": cấp quyền **Accessibility** một lần
(System Settings › Privacy & Security › Accessibility) là gõ được mọi nơi, kể cả game.
Bật/tắt bằng **Ctrl+Shift**, có thông báo góc màn hình.

## Linux

```bash
sudo -E ./meow-vkey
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
