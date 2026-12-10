# CLAUDE.md

Toàn bộ hướng dẫn cho repo này nằm trong AGENTS.md (dùng chung cho mọi agent):

@AGENTS.md

## Ghi chú riêng cho Claude Code

- Khi người dùng nhờ "ra bản mới" / "release": làm đúng mục **Phát hành bản mới** trong
  AGENTS.md: commit `chore: bump version to X.Y.Z` (Cargo.toml + Cargo.lock) trước, rồi mới
  đánh tag `vX.Y.Z` và push tag. Hỏi người dùng số version nếu họ chưa nói.
- Không dùng công cụ điều khiển máy tính để gõ phím vào ứng dụng của người dùng khi test bộ gõ;
  dùng `examples/typing_test.rs` (chỉ gõ vào cửa sổ riêng của nó).
