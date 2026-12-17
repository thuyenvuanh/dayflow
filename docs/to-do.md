# To-do

Việc nhỏ owner ghi lại, **chưa** thành feature ID hay PRP. Khi bắt đầu làm,
chuyển mục sang `docs/FEATURES.md` (và PRP nếu cần), rồi xoá khỏi đây.

- **Theme cho app** (owner, 2026-12-16): hỗ trợ chọn theme ngoài sáng/tối
  hiện có (P1-DARK, `[ui] theme` = system|light|dark). Phạm vi chưa chốt: bộ
  theme có sẵn (vd. màu nhấn, high contrast, dimmed) hay theme tuỳ chỉnh.
  Token màu chỉ nằm trong `ui/kit/` (ADR D6), nên theme mới = bộ token mới.

- **Reminder/todo trên lịch** (owner, 2026-12-17): tạo và hiện reminder/todo
  (CalDAV `VTODO`) ngay trong lịch như Apple Calendar: việc có hạn (`DUE`)
  hiện trên lưới ngày/tuần, thêm việc mới từ app. Hiện app bỏ qua hẳn `VTODO`:
  discovery chỉ giữ lịch có `VEVENT` (`caldav/discover.rs`), REPORT chỉ lọc
  `VEVENT` (`caldav/query.rs`). Kiểm tra server 2026-12-17: mọi lịch đều nhận
  `VEVENT` + `VTODO`, nhưng chưa có todo nào. Câu hỏi mở:
  - Todo đang nằm ở đâu (Apple Reminders qua iCloud, app khác)? iPhone có sync
    Reminders lên Radicale không, hay Dayflow là nơi tạo đầu tiên?
  - Todo lưu chung lịch với sự kiện hay danh sách riêng (lịch chỉ `VTODO`)?
  - Hiện ở đâu: dải "cả ngày" theo `DUE`, hay chip ở đúng giờ nếu `DUE` có giờ?
    Todo không có hạn: bỏ qua, hay một panel/danh sách ở sidebar?
  - Đánh dấu xong trong app (`STATUS:COMPLETED` + `COMPLETED`)? Việc xong còn hiện
    (gạch ngang) hay ẩn? Việc quá hạn mang sang hôm nay?
  - Plan mode: todo có vào "Hôm nay"/ngày mai không? Kéo-thả đổi hạn?
  - Nhắc (`VALARM` trong `VTODO`) có đi qua toast của P1-NOTIF không?
  - Ngoài phạm vi trừ khi owner muốn: todo lặp (`RRULE`), subtask
    (`RELATED-TO`), độ ưu tiên, `VJOURNAL`.
