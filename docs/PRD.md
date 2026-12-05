# PRD: Dayflow

> Trạng thái: bản nháp, cần owner bổ sung/duyệt.

## Vấn đề

Owner dùng một CalDAV server riêng (nhiều khả năng là Radicale) để đồng bộ lịch
giữa Windows, iPhone và các thiết bị khác. Trên PC thiếu một app lịch native,
đẹp, kết nối thẳng tới CalDAV server để xem và sửa lịch.

## Mục tiêu

- App desktop native cho Windows, viết bằng Rust.
- Kết nối CalDAV server: liệt kê lịch, đọc sự kiện, tạo/sửa sự kiện.
- UI đẹp, nhanh, dễ dùng hằng ngày.

## Ngoài phạm vi (hiện tại)

- Nhiều tài khoản cùng lúc, CardDAV (danh bạ), offline-first sync phức tạp.
- macOS/Linux (code vẫn cross-platform nhưng không test/đóng gói).

## Milestones

1. **Setup codebase** (xong): workspace, khung UI, CI, tài liệu.
2. **PoC**: cấu hình server + mật khẩu, liệt kê lịch, hiển thị sự kiện trên
   lịch tháng, tạo/sửa sự kiện đơn giản.
3. _TBD_: tuần/ngày view, sự kiện lặp (RRULE), xoá, nhắc nhở, đóng gói installer.

## User stories (PoC)

- _TBD — owner điền / duyệt._
- Là owner, tôi nhập URL server + username + password một lần, app nhớ (mật khẩu
  trong Windows Credential Manager).
- Là owner, tôi thấy danh sách lịch với màu của từng lịch, bật/tắt hiển thị.
- Là owner, tôi xem sự kiện theo tháng và chuyển tháng.
- Là owner, tôi tạo hoặc sửa một sự kiện (tiêu đề, thời gian, cả ngày, địa điểm,
  ghi chú) và thấy nó trên iPhone sau khi đồng bộ.

## Câu hỏi mở

- Server cụ thể là gì (Radicale?), có HTTPS không, URL dạng nào?
- Có sự kiện lặp lại nhiều không (ảnh hưởng ưu tiên hỗ trợ RRULE)?
- Ngôn ngữ UI: tiếng Việt hay tiếng Anh?
