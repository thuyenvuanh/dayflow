# To-do

Việc nhỏ owner ghi lại, **chưa** thành feature ID hay PRP. Khi bắt đầu làm,
chuyển mục sang `docs/FEATURES.md` (và PRP nếu cần), rồi xoá khỏi đây.

## Giới hạn kích thước tối thiểu của cửa sổ

- Thêm 2026-12-08 (owner).
- Hiện cửa sổ thu nhỏ được tuỳ ý: khi hẹp, sidebar (240px) chiếm gần hết,
  cột giờ và header lịch tuần bị cắt, chữ chồng lên nhau.
- Hướng làm: đặt `min_size` trong `iced::window::Settings` (`crates/dayflow-app/src/main.rs`,
  hiện chỉ có `size: 1200x800`). Số cụ thể tính từ sidebar + cột giờ + 7 cột
  ngày tối thiểu + header (gồm cả Plan mode: cột "Hôm nay" 300px). Hằng số để
  trong `ui/kit/metrics.rs`. Cân nhắc ẩn sidebar khi hẹp thay vì chặn cứng.
- Kiểm: kéo nhỏ hết cỡ ở 100% và 150% scale trên Windows, không gì chồng nhau.

## Brief prompt để tạo App Icon

- Thêm 2026-12-08 (owner).
- Icon hiện tại là tạm (OPS-3, Q8): Octicon `calendar` trắng trên nền accent
  Primer, sinh bằng `scripts/gen-app-icon.sh`.
- Việc: viết một brief/prompt ngắn (theo kiểu `docs/design-brief.md`) để owner
  dán vào công cụ thiết kế/tạo ảnh, ra icon riêng cho Dayflow: đọc rõ ở
  16/32/48/256px, hợp Windows 11 (Fluent), tông Primer, không dùng logo/tên
  GitHub. Kèm cách đưa file ra `.ico` nhiều cỡ và thay vào `assets/`.

## Nhớ vị trí và kích thước cửa sổ

- Thêm 2026-12-10 (PRP `titlebar` Q5). Lưu vị trí/kích thước/phóng to vào `[ui]` hoặc file state riêng, khôi phục khi mở; cẩn thận màn hình bị rút ra (đưa về vùng nhìn thấy).
