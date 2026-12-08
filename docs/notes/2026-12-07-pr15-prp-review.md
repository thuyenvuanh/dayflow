# Ghi chú: review 5 PRP còn lại (PR #15)

> Ngày: 2026-12-07. Nguồn: comment review của owner trên
> [PR #15](https://github.com/thuyenvuanh/dayflow/pull/15) và commit sửa
> `1308d82`. Đọc file này trước khi implement `week-view`, `safe-write`,
> `event-form`, `planning-interactions`, `plan-mode`.

## Kết luận review

| PRP | Verdict lúc review | Sau khi sửa |
|---|---|---|
| `week-view` | Đủ, kèm ghi chú W1–W3 | Đã thêm W1–W3 |
| `safe-write` | Cần sửa S1–S3 trước khi code | Đã sửa S1–S8 |
| `event-form` | Đủ sau khi sửa `safe-write`; làm rõ E1–E2 | Đã thêm |
| `planning-interactions` | Đủ; làm rõ P1–P2 | Đã thêm |
| `plan-mode` | Đủ (P1, gate bằng Q5) | Không đổi |

`week-view` không phụ thuộc `safe-write`, nên có thể bắt đầu ngay sau khi owner
chốt các câu hỏi của nó.

## Lưu ý kỹ thuật (đã ghi vào PRP)

### Lỗi chặn ở `safe-write`

- **S1. Đường ghi không dùng `send_dav`.** `send_dav` (`dayflow-caldav/src/http.rs`)
  chỉ nhận `207`, luôn gửi `Depth` + `application/xml`, và map `403` thành
  `Unauthorized`. Nếu dùng cho `PUT`, ghi vào lịch chỉ đọc sẽ thành
  `ErrorKind::Auth`, sync dừng và báo sai mật khẩu. Cách làm: tách helper
  redirect, viết `send_write` riêng (`text/calendar`, `If-Match` /
  `If-None-Match`, nhận `201/204`). Map status: `403 → Forbidden` (kind
  `Rejected`, không bao giờ `Auth`), `412 → Conflict`, `401 → Unauthorized`.
  Có test wiremock cho từng status, làm trước `save.rs`.
- **S2. `X-APPLE-STRUCTURED-LOCATION`.** Spec và bảng test theo mặc định Q1:
  địa điểm đổi → xoá dòng bản đồ; không đổi → giữ nguyên byte.
- **S3. Fetch cũ hồi sinh event vừa xoá.** `on_events` chỉ `insert`, nên cần
  tombstone theo href trong `SyncState::remove`. Có test cho xoá event và xoá
  một lần (REC-3).

### Làm rõ khác

- **S4.** `EditableFields` / `FormWhen` đã định nghĩa. `diff` so **instant**
  (cùng giờ nhưng zone khác thì là không đổi). Event cả ngày: `last` tính cả
  ngày đó, DTEND = `last` + 1.
- **S5.** Chỉ hỗ trợ alarm tính từ giờ bắt đầu với offset ≤ 0. Alarm khác
  (`PT9H` của event cả ngày Apple, `RELATED=END`, giờ tuyệt đối) trả
  `UnsupportedAlarm`, form khoá ô (`ReminderChoice::Locked`). Event cả ngày chỉ
  có: Không / Lúc bắt đầu / 1 ngày trước.
- **S6.** Một thao tác đang xếp hàng mà thiếu ETag (do `GET` sau `PUT` lỗi)
  thì phải `GET` lại trước khi patch.
- **S7.** Chưa có bằng chứng Radicale hỗ trợ `MOVE`. Test `MOVE` là bước đầu
  của PR B. Không chạy thì khoá ô Lịch khi sửa.
- **S8.** `RECURRENCE-ID;RANGE=THISANDFUTURE`: đọc được nhưng không ghi
  (`UnsupportedRange`), REC-1 chỉ ghi warning.
- **E1.** (Tuỳ chọn) đọc `current-user-privilege-set` lúc discovery để biết
  trước lịch nào chỉ đọc.
- **E2.** Test: đóng popover ngày thì focus về ô ngày; đóng Dialog thì focus về
  nút đã mở nó.
- **W1.** Trên Windows, `iana-time-zone` có thể trả `Asia/Bangkok` thay vì
  `Asia/Ho_Chi_Minh`. Spike S3 in tên zone trên máy owner; có thể ghi đè bằng
  `[ui] timezone` trong config.
- **W2.** Canvas tách hai lớp ngay từ đầu. Lớp có cache: nền + chip + travel.
  Lớp không cache: hover, chọn, đường "bây giờ", bóng khi kéo.
- **W3.** Lịch ẩn vẫn được tải về, chỉ không vẽ.
- **P1.** Không bẫy bàn phím: ở event cuối, `Tab` thoát khỏi lưới; ở event
  đầu, `Shift+Tab` thoát ngược ra.
- **P2.** Test phím: `Delete`/`Backspace`/`Enter`/`N` không bị bắt khi focus ở
  ô nhập hoặc khi Dialog/menu đang mở.

### Cỡ ước lượng

Cập nhật theo tổng cỡ trong `FEATURES.md`, không cắt phạm vi:

| PRP | Cỡ | PR |
|---|---|---|
| `week-view` | ~3,5 tuần | 2 (A dữ liệu + setup, B giao diện) |
| `safe-write` | ~3 tuần | 2 (A không cần mạng, B CalDAV) |
| `event-form` | ~2 tuần | 1 |
| `planning-interactions` | ~2,5 tuần | 1 |
| `plan-mode` | ~1 tuần | 1 |

## Câu hỏi owner cần chốt

Cột "Đề xuất" là mặc định: người implement làm theo cột này nếu owner chưa
trả lời. Câu trả lời của owner ghi vào PRP tương ứng.

### `week-view` (đã chốt 2026-12-07: tất cả theo đề xuất, PRP approved)

| # | Câu hỏi | Quyết định |
|---|---|---|
| Q1 | Chia 2 PR hay 1 PR? | 2 PR |
| Q2 | Nút "Tạo" ở M2: hiện nhưng tắt, hay ẩn? | Hiện nhưng tắt |
| Q3 | Cuộn khi mở: luôn 08:00, hay 1 giờ trước "bây giờ" khi mở sau 17:00? | Theo giờ |
| Q4 | Dải cả ngày quá 3 hàng: bấm "+N" để mở rộng, hay chỉ tooltip? | Bấm mở rộng |
| Q5 | Lịch bỏ chọn ở màn hình thiết lập có ghi vào `hidden_calendars`? | Có |

### `safe-write` (đã chốt 2026-12-07: tất cả theo đề xuất, PRP approved)

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Đổi địa điểm thì xoá `X-APPLE-STRUCTURED-LOCATION`? | Xoá khi đổi, giữ khi không đổi |
| Q2 | Đổi lịch của event đã có: dùng `MOVE` hay khoá ô Lịch? | `MOVE` nếu test Radicale đạt, không thì khoá |
| Q3 | Bỏ "index theo ngày" khỏi CORE-2 tới khi đo thấy chậm? | Bỏ |
| Q4 | `SEQUENCE` tăng với mọi thay đổi hay chỉ khi đổi giờ? | Mọi thay đổi |
| Q5 | (thêm 2026-12-07 sau week-view) Không xác định được múi giờ PC (đang hiện `UTC`): cho tạo event / đổi giờ không? | Không; vẫn cho sửa chữ |

### `event-form`

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Chuyển TRV-2 (chọn travel time) sang `event-form`? | Chuyển |
| Q2 | Vẽ thêm 2 màn hình còn thiếu, hay code theo mô tả trong PRP? | Theo mô tả, owner duyệt qua screenshot |
| Q3 | Lịch và nhắc nhở mặc định khi tạo event? | Lịch dùng gần nhất, không nhắc |
| Q4 | Tiêu đề trống thì làm gì? | Không cho lưu |
| Q5 | Esc/Huỷ khi đã sửa: hỏi "Bỏ thay đổi?" không? | Hỏi, chỉ khi có thay đổi |
| Q6 | Ô giờ chỉ gõ + phím mũi tên, không có dropdown: đủ chưa? | Đủ cho M3 |
| Q7 | Có nút "Tạo lại từ chỉnh sửa của tôi" khi event bị xoá ở thiết bị khác? | Có |
| Q8 | Icon app? | Tạm dùng Octicon `calendar` |

### `planning-interactions` (đã chốt 2026-12-08: tất cả theo đề xuất, PRP approved)

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Kéo thả: snap về mốc tròn :00/:15/:30/:45, hay bước 15 phút tính từ giờ gốc? | Mốc tròn |
| Q2 | Kéo được event cả ngày? | Chưa, để sau M4 |
| Q3 | `Tab` trong lưới chọn event kế tiếp? | Có |
| Q4 | Có `Ctrl+Z`? | Để sau |
| Q5 | Double-click ô trống để tạo nhanh event 1 giờ? | Có |
| Q6 | (thêm 2026-12-08) Kéo event đang lưu: chặn hay xếp hàng? | Chặn |
| Q7 | (thêm 2026-12-08) Bật cả `Ctrl`+kéo để copy? | Có |

### `plan-mode` (đã chốt 2026-12-08: tất cả theo đề xuất, Q5 = có làm, PRP approved)

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Phím vào Plan mode? | `P` |
| Q2 | Trước 04:00 vẫn tính là "hôm nay" cũ? | Có, 04:00 |
| Q3 | "Đã xếp" tính hợp các khoảng thời gian, không tính travel? | Có |
| Q4 | Giờ nhắc chỉnh bằng file config? | Có, tạm thời |
| Q5 | Sau M4 còn cần Plan mode? | Hỏi lại trước khi làm |
| Q6 | (thêm 2026-12-08) Event cả ngày trong Plan hiện ở đâu? | Dải mỏng dưới tiêu đề mỗi cột |
| Q7 | (thêm 2026-12-08) Nhắc giờ: banner nằm yên hay notice 6 giây? | Banner nằm yên |

## Chưa thuộc PRP nào

P1-NOTIF (toast nhắc nhở), P1-DARK (nút chuyển dark mode), OPS-4 (bộ cài, tự
chạy cùng Windows).
