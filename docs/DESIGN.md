# DESIGN: Dayflow

> Trạng thái: khung ban đầu. Cập nhật khi có quyết định mới.

## Kiến trúc

```
dayflow-app  (iced UI, binary `dayflow`)
   │  Task (async)
   ▼
dayflow-caldav  (HTTP + WebDAV/CalDAV XML, iCalendar)
   │
   ▼
dayflow-core  (Calendar, Event, AppConfig)
```

- UI theo Elm architecture của iced: `Dayflow` (state) → `Message` → `update`
  → `view`. Mọi network call chạy trong `iced::Task`, kết quả trả về dưới dạng
  `Message`, UI không bao giờ block.
- `dayflow-core` không phụ thuộc UI/network để test nhanh.

## Quyết định (ADR ngắn)

### D1. GUI framework: iced 0.14

Ứng viên: iced, Slint, egui.

- **iced** (chọn): pure Rust, render bằng wgpu, style tuỳ biến hoàn toàn nên làm
  được lịch "đẹp" theo thiết kế riêng; mô hình Elm hợp với luồng async (sync
  CalDAV); được System76 dùng cho desktop COSMIC nên phát triển tích cực.
- Slint: có Fluent style nhìn rất native Windows, nhưng UI viết bằng DSL `.slint`
  riêng và license GPLv3 hoặc royalty-free có điều kiện ghi công.
- egui: nhanh để làm tool, nhưng immediate-mode, style khó làm bóng bẩy như app
  lịch thương mại.

Đánh đổi: iced chưa có widget date picker/rich text sẵn, phải tự làm vài widget.

### D2. Lưu cấu hình và bí mật

- `%APPDATA%\Dayflow\config\config.toml`: URL server, username.
- Mật khẩu: Windows Credential Manager qua crate `keyring` (milestone PoC).
  Không bao giờ ghi mật khẩu vào file hay log.

### D3. CalDAV client tự viết, tối giản

Dùng `reqwest` + XML (PROPFIND, REPORT calendar-query, PUT/DELETE với
`If-Match` ETag) thay vì crate CalDAV có sẵn (ít được bảo trì). Parse/ghi
iCalendar bằng crate `icalendar` (dự kiến).

## UI

- Bố cục: sidebar trái (tài khoản, danh sách lịch) + vùng chính (header điều
  hướng + view lịch).
- Theme sáng "Dayflow Light", accent `#4F6BED`; toàn bộ màu ở `ui/style.rs`.
- Tuần bắt đầu thứ Hai, nhãn tiếng Việt (T2..CN).

![Skeleton](images/skeleton-month-view.png)

_TBD_: mockup chi tiết cho event chip, form tạo/sửa, dark mode.
