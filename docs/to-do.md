# To-do

Việc nhỏ owner ghi lại, **chưa** thành feature ID hay PRP. Khi bắt đầu làm,
chuyển mục sang `docs/FEATURES.md` (và PRP nếu cần), rồi xoá khỏi đây.

- **Theme cho app** (owner, 2026-12-16, viết lại 2026-12-17): làm app đổi được
  theme, rồi sau này thêm nhiều theme. Theme **khác** chế độ sáng/tối
  (P1-DARK, `[ui] theme` = system|light|dark): mỗi theme là một giao diện riêng,
  màu sắc và kiểu dáng khác hẳn (không chỉ đổi màu nhấn). Sáng/tối là biến
  thể bên trong mỗi theme: **mỗi theme có bộ sáng + tối riêng** (owner chốt
  2026-12-17). Việc cần làm trước: tách "theme" khỏi "chế độ"
  trong config (vd. `[ui] theme` = tên theme, `[ui] mode` = system|light|dark)
  và để kit (`ui/kit/`, ADR D6) đọc mọi thứ từ một bộ theme chọn lúc chạy:
  token màu, và cả hình dáng (bo góc, viền, bóng, cỡ chữ, khoảng cách, metric
  control). Theme **chỉ khác token**, bố cục và component giữ nguyên (owner
  chốt 2026-12-17). Liên quan bản thiết kế lại v6 (token theo vai trò). Câu hỏi mở:
  - Theme đầu tiên ngoài Primer là gì?
  - Theme chỉ có sẵn trong app, hay owner/người dùng tự thêm (file theme)?
  - Đổi theme áp dụng ngay (như sáng/tối) hay khởi động lại?
