# Nhật ký thay đổi

Mọi thay đổi đáng chú ý của MeowVKey được ghi ở đây. Định dạng theo
[Keep a Changelog](https://keepachangelog.com/vi/1.1.0/), đánh số theo
[SemVer](https://semver.org/lang/vi/).

## [0.1.2] - 2026-12-25

### Sửa lỗi

- Không gõ được chữ "thuở" (ra "thưở"). Giờ `thuowr` (Telex) hoặc `thuo73` (VNI) ra "thuở";
  tương tự với "huơ", "khuơ". Các chữ như "thương", "hương", "hươu" vẫn gõ như cũ.

## [0.1.1] - 2026-12-11

### Thêm

- Bản build sẵn cho **macOS** (một file chạy cho cả Apple Silicon và Intel) trong trang Releases.
  Tải về xong, mở Terminal và chạy:
  `tar -xzf meow-vkey-*-macos-universal.tar.gz && xattr -c meow-vkey && ./meow-vkey`
- Trang giới thiệu: <https://meow-home.github.io/meow-vkey/>

### Sửa lỗi

- macOS: phím mũi tên, Home/End, PageUp/PageDown và F1–F12 bị coi như ký tự ngăn cách từ.
  Bấm mũi tên rồi xoá lùi có thể sửa dấu nhầm chỗ; khi bật kiểm tra chính tả, phím mũi tên
  có thể bị nuốt mất. Giờ các phím này xoá trạng thái bộ gõ như trên Windows.

## [0.1.0] - 2026-12-10

Bản phát hành đầu tiên.

- Bộ gõ Telex và VNI, Unicode dựng sẵn, cho Windows, macOS và Linux.
- Kiểm tra chính tả: gõ tiếng Anh không bị biến thành tiếng Việt.
- Bỏ dấu cuối từ, dấu kiểu cũ hoặc mới.
- Xoá lùi về từ trước để sửa dấu tiếp.
- Phím tắt bật/tắt tự chọn (mặc định Ctrl+Shift).
- Windows: icon khay hệ thống, bảng cài đặt, chạy quyền Admin để gõ trong game, chế độ game,
  khởi động cùng Windows không hỏi UAC.
- Sửa: phím tắt bật/tắt không hoạt động sau khi khoá màn hình (Windows).

[0.1.2]: https://github.com/meow-home/meow-vkey/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/meow-home/meow-vkey/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/meow-home/meow-vkey/releases/tag/v0.1.0
