# AGENTS.md

Hướng dẫn cho agent (Claude Code, Codex, Cursor…) làm việc trong repo MeowVKey.

## Dự án

MeowVKey là bộ gõ tiếng Việt (Telex/VNI, Unicode dựng sẵn) viết bằng Rust, một file chạy
duy nhất cho Windows, macOS và Linux. Giao diện, chú thích code và tài liệu viết bằng tiếng Việt.

| Đường dẫn | Nội dung |
| --- | --- |
| `src/engine.rs` | Bộ gõ: biến phím thô thành chữ có dấu, kiểm tra chính tả, xoá lùi về từ trước |
| `src/hotkey.rs` | Phím tắt bật/tắt (khớp phím, ghi phím mới) |
| `src/config.rs` | Đọc/ghi cấu hình `khoá = giá trị` |
| `src/canvas.rs`, `src/logo.rs` | Vẽ icon, logo đầu mèo bằng phần mềm |
| `src/platform/win/` | Windows: hook bàn phím, SendInput, khay hệ thống, bảng cài đặt, chạy quyền Admin |
| `src/platform/macos.rs` | macOS: CGEventTap |
| `src/platform/linux.rs` | Linux: evdev + uinput, XTest |
| `examples/typing_test.rs` | Test gõ nhanh thật trên Windows, trong cửa sổ riêng |

## Lệnh thường dùng

```bash
cargo test --lib                                   # test engine, hotkey, config
cargo check --target x86_64-unknown-linux-gnu      # kiểm tra bản Linux từ Windows
cargo check --target aarch64-apple-darwin          # kiểm tra bản macOS từ Windows
cargo build --release                              # target/release/meow-vkey(.exe)
cargo run --release --example typing_test          # cần MeowVKey đang chạy (Windows)
```

- Nếu MeowVKey đang chạy quyền Admin, file `target/release/meow-vkey.exe` bị khoá: build sang
  thư mục khác bằng `--target-dir target/dev2`, hoặc nhờ người dùng thoát MeowVKey từ khay.
- Sửa engine thì thêm test trong `src/engine.rs`; trước khi xong việc chạy `cargo test --lib`
  và `cargo check` cho cả hai target Linux, macOS.

## Phát hành bản mới

Bản phát hành được build tự động bởi `.github/workflows/release.yml` khi **push tag
`vX.Y.Z` lên origin**. Workflow kiểm tra tag khớp version trong `Cargo.toml`, build 3 bản
(Windows x64, Linux x64, macOS universal) rồi tạo GitHub Release kèm file, `SHA256SUMS.txt` và ghi chú lấy từ
mục tương ứng trong `CHANGELOG.md`. Bản macOS không bắt buộc: máy macOS của GitHub hay quá tải,
không nhận job thì Release vẫn ra với Windows + Linux.

Quy trình (theo [SemVer](https://semver.org/lang/vi/): sửa lỗi tăng `Z`, thêm tính năng tăng `Y`):

1. **Nâng version trong source trước**, bằng một commit riêng:
   - Sửa `version = "X.Y.Z"` trong `Cargo.toml`.
   - Thêm mục `## [X.Y.Z] - YYYY-MM-DD` ở đầu `CHANGELOG.md` (đây là ghi chú của Release).
   - Chạy `cargo check` để `Cargo.lock` cập nhật theo (workflow build với `--locked`, quên
     bước này là build lỗi).
   - Commit cả ba file: `git commit -am "chore: bump version to X.Y.Z"`.
2. Push commit đó: `git push origin main`.
3. Đánh tag có chú thích trên đúng commit đó rồi push tag:
   ```bash
   git tag -a vX.Y.Z -m "MeowVKey vX.Y.Z"
   git push origin vX.Y.Z
   ```
4. Xem tiến trình ở tab Actions; bản phát hành hiện ở trang Releases.

Lưu ý:

- Tag luôn có chữ `v` đứng trước và đủ 3 số (`v0.2.0`, không phải `0.2` hay `v0.2`).
  Tag sai dạng sẽ không kích hoạt workflow.
- Tag không khớp `Cargo.toml` thì workflow dừng ở bước kiểm tra, không có Release nào được
  tạo. Khi đó xoá tag (`git tag -d vX.Y.Z && git push origin :refs/tags/vX.Y.Z`), sửa version,
  rồi đánh tag lại.
- Không tự đánh tag hay push khi người dùng chưa yêu cầu.

## Quy ước

- Commit message tiếng Anh, dòng đầu ngắn gọn; commit nâng version dùng tiền tố `chore:`.
- Không commit, push hay mở PR khi chưa được yêu cầu.
- Không thêm dependency nặng: ưu tiên gọi thẳng API hệ điều hành (windows-sys, libc, FFI).
