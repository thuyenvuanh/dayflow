# PRP: Tác vụ (todo) trên lịch

Status: implemented 2026-12-18 (PR A dữ liệu + PR B UI trong một PR, design v6). Chờ owner thử trên Windows + iPhone
PRD ref: R10, user story 9
Features: TODO-1..TODO-5; TODO-6 theo từng câu Q (phụ thuộc DAV-2/3, ICS-1..3, DAV-4, UI-2/4/7/8, INT-*, PLAN-1, P1-NOTIF)
Milestone: sau M5. Cỡ: L (~1,5–2 tuần), 2 PR (A dữ liệu, B UI).
Design: chưa có. Brief `docs/design-brief-todos.md` (owner vẽ trong Claude Design).

## Mục tiêu

Tác vụ (CalDAV `VTODO`) tạo trên iPhone hiện trong Dayflow như Apple Calendar:
việc có hạn nằm trên lưới ngày/tuần, tick để đánh dấu xong, tạo/sửa/xoá/dời
hạn ngay trong app. Ghi an toàn như sự kiện (patch lossless, `If-Match`), để
iPhone, Thunderbird và Dayflow cùng thấy một dữ liệu.

## Hiện trạng (kiểm 2026-12-17)

- Server của owner: mọi lịch nhận `VEVENT` + `VTODO`; 9 tác vụ "Đọc sách"
  (đã xong) do iPhone tạo, nằm **chung lịch "Personal" với sự kiện**,
  `DTSTART` = `DUE` có giờ (22:30 +07), `PRIORITY:9`, mỗi ngày một UID riêng.
  Thunderbird trên Windows đã thấy chúng.
- Dayflow bỏ hẳn todo: `discover.rs` chỉ giữ lịch có `VEVENT`;
  `query.rs::report_body` chỉ lọc `VEVENT`; `ical::map_resource` trả `None`
  khi không có `VEVENT`. `Calendar` không biết lịch nhận component nào.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Đọc `VTODO` có `DUE` hoặc `DTSTART` trong khoảng đang xem | Tác vụ không có hạn, màn hình Reminders riêng (Q3) |
| Hiện trên lưới: có giờ ở đúng giờ, chỉ ngày ở dải cả ngày; màu lịch | Độ ưu tiên, cờ, việc con (`RELATED-TO`), tag, vị trí |
| Tick xong / bỏ xong (`STATUS`, `COMPLETED`, `PERCENT-COMPLETE`) | Tác vụ lặp lại (Q5: owner không dùng); gặp `RRULE` thì chỉ xem |
| Popover chi tiết; tạo, sửa, xoá; chọn lịch nhận `VTODO` | `VJOURNAL` |
| Kéo để dời hạn (Q6); Plan mode (Q7) | Kéo mép đổi thời lượng (tác vụ không có thời lượng) |
| Lịch chỉ chứa `VTODO` (danh sách Reminders) hiện trong sidebar (Q2) | Đổi tên/màu/tạo danh sách |
| Nhắc `VALARM` của tác vụ qua toast P1-NOTIF (Q8) | |

## Thiết kế

### ADR D15 (ghi vào `docs/DESIGN.md` khi duyệt): tác vụ là loại resource riêng

**Bối cảnh.** Mọi đường đọc/ghi hiện xoay quanh `EventResource` (master +
overrides, recur, layout, pending, save, notify; ~80 chỗ dùng). Một `.ics`
trên CalDAV chỉ chứa một loại component (RFC 4791 §4.1).

**Quyết định.** Thêm `TodoResource` song song, **không** nhét vào
`EventResource`:

1. Core: `TodoData { summary, description, due: Option<EventTime>, start:
   Option<EventTime>, status: TodoStatus, completed: Option<DateTime<Utc>>,
   percent: Option<u8>, alarms: Vec<Alarm>, rrule: Option<String>, sequence }`
   và `TodoResource { calendar, href, etag, uid, data, raw, warnings }`. Tái dùng
   `EventTime`, `Alarm`. Hạn hiển thị = `DUE`, thiếu thì `DTSTART`.
2. `PendingWrites`/`WriteQueue` thành generic theo trait `Resource` (href,
   calendar, etag) để dùng chung overlay optimistic; save có `SaveOp` riêng cho
   tác vụ (`TodoSaveOp::{SetDone, Edit, Create, Delete}`).
3. Lưới nhận danh sách item chung `GridItem::{Event, Todo}` chỉ ở tầng
   app/layout; dữ liệu và ghi tách riêng.

**Đánh đổi.** Thêm code song song (map, cache, save), đổi lại không chạm logic
recur/edit của sự kiện vốn đã ổn định. Phương án gộp vào `EventResource` (thêm
`kind`) bị loại: mọi chỗ dùng `master/overrides/end` phải xử lý trường hợp
"không phải sự kiện".

### Phần thuần

- `dayflow-core::model`: `TodoData`, `TodoResource`, `TodoStatus`
  (`NeedsAction | InProcess | Completed | Cancelled`), `Calendar.supports:
  Components { events, todos }`.
- `dayflow-core::todo` (mới): `todo_slot(data, tz) -> Option<TodoSlot>` (ngày
  + giờ hoặc cả ngày; `None` khi không có hạn), `is_overdue(data, now)`,
  `set_done(done, now) -> TodoChange`. Test được không cần IO.
- `dayflow-core::layout`: nhận item có giờ "không thời lượng" (chiếm khung ảo
  `TODO_SLOT_MINUTES` = 20 để chia cột khi chồng với sự kiện) và item cả ngày.

### iCalendar (`dayflow-ical`)

- `map.rs`: `parse_resource` trả `Parsed::{Event(EventResource),
  Todo(TodoResource), Other}`; một hàm map `VTODO`. Gặp `RRULE` (owner không
  dùng, Q5): map hạn đầu tiên, đánh dấu `locked` (chỉ xem), không mở rộng.
- `edit.rs`: `apply_todo_change` patch lossless: `STATUS`, `COMPLETED`,
  `PERCENT-COMPLETE`, `SUMMARY`, `DESCRIPTION`, `DUE`/`DTSTART`, `VALARM`, cập
  nhật `LAST-MODIFIED`/`DTSTAMP`; `SEQUENCE` làm theo cách iPhone (spike S2);
  giữ nguyên `X-APPLE-*` và dòng lạ.
  Dời hạn khi có cả `DTSTART` và `DUE`: dời cả hai cùng độ lệch (như iPhone).
- `create.rs`: `new_todo(NewTodo, ctx)`: `UID`, `DTSTAMP`, `CREATED`,
  `LAST-MODIFIED`, `SUMMARY`, `DUE` (+ `DTSTART` = `DUE` theo cách iPhone ghi,
  spike S2), `STATUS:NEEDS-ACTION`, `VALARM` nếu có; `VTIMEZONE` khi có giờ.
- Fixture ẩn danh: tác vụ kiểu iPhone (có giờ, cả ngày, đã xong; một mẫu có `RRULE` để test khoá),
  kiểu Thunderbird; test round-trip byte-identical và patch chỉ đổi đúng dòng.

### CalDAV (`dayflow-caldav`)

- `discover.rs`: giữ lịch có `VEVENT` **hoặc** `VTODO`; ghi `supports` vào
  `Calendar`. Picker lịch của form sự kiện chỉ lấy lịch nhận `VEVENT`; form lời
  nhắc chỉ lấy lịch nhận `VTODO`.
- `query.rs`: `fetch_todos(calendar, range)`: REPORT thứ hai với
  `comp-filter VTODO` + `time-range` (RFC 4791 §9.9: todo không có ngày nào
  cũng khớp, nên lọc bỏ ở mapping và đếm vào log). Chỉ gọi cho lịch
  `supports.todos`. Hai REPORT chạy song song, cùng generation.
- `sync.rs`: `CalendarCache` thêm `todos: HashMap<Url, TodoResource>`; `on_todos`,
  `upsert_todo`, `remove_todo` cùng cơ chế guard/tombstone. Lịch chỉ có `VTODO`
  bỏ qua REPORT sự kiện.
- `save.rs`: `prepare_todo(ctx, op)` như `prepare` (If-Match, `412` → Conflict,
  `403` → Forbidden). Xung đột khi tick: tải lại rồi áp lại thay đổi nếu chỉ
  khác `STATUS` (thao tác nhanh, như `Origin::Quick`), còn lại báo như sự kiện.

### App (`dayflow-app`)

- `app/todo.rs` (mới): message `TodoToggle(href)`, `TodoOpen(href)`,
  `TodoNew(prefill)`, `TodoSave`, `TodoDelete`, `TodoDrag`. Tick = optimistic
  `Origin::Quick` qua `write_driver` (notice khi lỗi, rollback).
- Lưới (`ui/grid/`): vẽ hàng tác vụ (canvas), hit-test ô tick riêng với phần
  thân; gesture machine thêm "kéo tác vụ" = chỉ move (không resize, không
  copy). Tab đi qua sự kiện + tác vụ theo thời gian; `Space` tick.
- `ui/event_popover.rs` → thêm biến thể tác vụ; `ui/form/`: form tác vụ
  (tái dùng date/time field, select lịch). Header "Tạo" chọn loại theo design;
  phím `R` = tác vụ mới (`N` giữ cho sự kiện).
- Kit: `kit::todo_check` (ô tick, màu lịch, trạng thái hover/xong/khoá), metric
  hàng tác vụ; mục gallery.
- Sidebar: lịch chỉ `VTODO` có dấu riêng theo design; công tắc "Hiện tác vụ
  đã xong" lưu `[ui] show_completed_todos`, mặc định tắt (Q4).
- Plan mode: tác vụ ở cả hai cột; kéo hôm nay → mai = dời hạn (Q7).
- Notify (Q8): `core::notify` thêm alarm của tác vụ chưa xong; fetch riêng
  của notify thêm REPORT `VTODO`.

## Các bước triển khai

**PR A: dữ liệu (không UI).**

1. Spike S2 trên lịch nháp của owner (xem Rủi ro), ghi kết quả vào PRP.
2. Core: model, `core::todo`, `Calendar.supports`, test.
3. ical: map `VTODO`, `apply_todo_change`, `new_todo`, fixture + test.
4. caldav: discovery, `fetch_todos`, cache, `prepare_todo`; test Radicale (đọc
   theo khoảng, todo không ngày bị lọc, tick với `If-Match`, `412`, tạo, xoá).
   Ví dụ `probe` in thêm số tác vụ.
5. ADR D15 vào `DESIGN.md`.

**PR B: UI (sau khi có design).**

6. Kit `todo_check` + gallery; layout item không thời lượng.
7. Lưới: vẽ, hit-test, tick, popover, Tab/Space; ẩn/hiện việc đã xong.
8. Form + "Tạo" + phím `R`; xoá có xác nhận.
9. Kéo dời hạn; Plan mode.
10. Notify (nếu Q8 = có).
11. Cập nhật CLAUDE.md (Status/Layout), FEATURES.md, PRP → done.

## Kiểm thử

- Unit core: `todo_slot` (chỉ `DUE`, chỉ `DTSTART`, cả hai, `DATE`, floating,
  `TZID`, qua nửa đêm theo múi giờ hiển thị), `is_overdue`, `set_done` (đặt và
  xoá `COMPLETED`), layout chồng với sự kiện.
- Unit ical: round-trip byte-identical cho mọi fixture; tick/bỏ tick chỉ đổi
  `STATUS`, `COMPLETED`, `PERCENT-COMPLETE`, `LAST-MODIFIED`, `DTSTAMP`; dời hạn
  giữ khoảng `DTSTART`–`DUE`; `X-APPLE-*` còn nguyên; todo lặp bị khoá.
- Radicale (`#[ignore]`, CI job có sẵn): như bước 4.
- App (`app/tests.rs`): tick optimistic + rollback khi lỗi; tác vụ đang lưu
  không kéo được; phím `R`, `Space`; ẩn việc đã xong; Plan mode kéo = dời.
- Thủ công trên Windows + iPhone (CI artifact): tạo trên Dayflow → thấy trên
  iPhone Reminders và Calendar (và ngược lại); tick trên Dayflow → iPhone thấy
  xong; tick trên iPhone → Dayflow cập nhật sau làm mới; Thunderbird vẫn đọc
  được; light/dark; 960×640; scale 125–150%.

## Rủi ro / câu hỏi mở

**Spike trước khi code (PR A, bước 1):**

- **S2. Cách iPhone đọc tác vụ Dayflow tạo.** Thử `DUE` chỉ có ngày, `DUE` có
  giờ + `DTSTART`, có/không `VTIMEZONE`; xem iPhone Reminders và Calendar hiện
  đúng ngày/giờ không, và trường nào iPhone ghi lại khi sửa.

Rủi ro khác: (1) REPORT thứ hai tăng thời gian sync (đo bằng log `fetched`,
mục tiêu < +30%); (2) Tab/Space trên lưới mới không được tranh với phím của
gesture machine; (3) hàng tác vụ ở cột 80px chỉ đủ ô tick + vài chữ.

**Owner chốt** 2026-12-17 (cột cuối là quyết định):

| # | Câu hỏi | Quyết định |
|---|---|---|
| Q1 | Tên trong UI | **"Tác vụ"** (owner đổi từ đề xuất "Lời nhắc") |
| Q2 | Lịch chỉ chứa tác vụ (danh sách Reminders tạo trên iPhone) | Hiện trong danh sách Lịch, có dấu riêng, bật/tắt như lịch thường |
| Q3 | Tác vụ không có hạn | Không hiện (Apple Calendar cũng không); PRP riêng nếu cần |
| Q4 | Tác vụ đã xong | Hiện mờ + gạch ngang khi bật công tắc "Hiện tác vụ đã xong"; công tắc **mặc định tắt** (owner đổi) |
| Q5 | Tác vụ lặp lại | Owner không dùng: ngoài phạm vi, không spike. Gặp `RRULE` thì chỉ xem (an toàn dữ liệu) |
| Q6 | Kéo thả | Kéo = dời hạn; thả vào lưới giờ = có giờ, thả vào dải cả ngày = chỉ ngày |
| Q7 | Plan mode | Tác vụ hiện ở cả hai cột; kéo hôm nay → mai = dời hạn (không nhân bản) |
| Q8 | Nhắc (toast) cho tác vụ có `VALARM` | Có, qua P1-NOTIF, bước cuối PR B |
| Q9 | Thiết kế vẽ trên v5 hay chờ v6 (redesign) | Chờ v6; PR A (dữ liệu) làm trước, không cần design |
| Q10 | Tác vụ quá hạn chưa xong | Ở nguyên ngày hạn, giờ hạn tô đỏ; không tự mang sang hôm nay (cần tải thêm dữ liệu) |

## Kết quả triển khai (2026-12-18)

Design v6 (`docs/design/v6/`, các artboard `Rem*`, đặc tả ở `RemSpec`). Chỉ nhập thư mục `v6`
từ `feature/icon-design`; **không** gộp phần xoá v1–v5 vì test token của kit đọc `docs/design/v1`.
UI gọi là **"Tác vụ"** (Q1) dù artboard v6 ghi "Lời nhắc".

Đã làm:
- Dữ liệu: `core::todo` (`TodoData`/`TodoResource`/`TodoChange`/`NewTodo`), `Calendar.components`,
  `ical::todo` (parse, patch lossless tick/untick/đổi hạn/nhắc, `new_todo`), `caldav` (REPORT
  `VTODO` riêng, `SyncState` lưu todo cạnh event, `save_todo`: `If-Match`, 412 → bản mới). Todo không
  hạn bị lọc phía client, todo lặp (RRULE) chỉ đọc (`EditError::WholeSeries`).
- Lưới: hàng 22px (ô tick, tiêu đề, "· HH:MM", gạch ngang khi xong, giờ đỏ khi quá hạn) trên nền lưới,
  chiếm ô 30 phút, chia cột như event; dải cả ngày (chữ "Quá hạn"); click ô tick = xong/bỏ xong, lạc quan
  tức thì, lỗi thì trả lại + thông báo; popover (Đã xong / Sửa / Xoá); `Space` tick, `Enter` sửa, `R` tạo.
- Form tạo/sửa (tiêu đề, hạn, "Có giờ", lịch, nhắc trước, ghi chú), xác nhận xoá, "Tạo" là nút chia đôi
  (Sự kiện / Tác vụ), sidebar có mục "Tác vụ" + "Hiện tác vụ đã xong" (mặc định tắt; ô vừa tick vẫn ở lại
  tới khi đổi trang), `[ui] hidden_task_calendars`, `show_completed_todos`.
  Mục "Tác vụ" luôn hiện như "Lịch" và liệt kê mọi lịch nhận `VTODO`, kể cả khi chưa có tác vụ nào
  (owner chốt 2026-12-21).
- Kéo hàng tác vụ = đổi hạn (snap 15 phút, không resize, không nhân bản); trong Plan mode kéo từ "Hôm nay"
  sang mai = dời hạn. Tác vụ không tính vào "giờ bận" của Plan và không gây cảnh báo di chuyển.
- Test: unit (core, ical, caldav wiremock, display, form, app) + 4 test Radicale (`mod tasks`); chạy thử
  app headless với Radicale: tick, sửa, tạo đều ghi đúng lên server.

Chưa làm (ghi lại để owner quyết):
- Toast cho tác vụ có `VALARM` (Q8): `core::notify` + fetch của `app/notify` mới đọc event.
- Gom ≥3 tác vụ cùng ô 15 phút thành "N tác vụ"; thả hàng vào dải cả ngày / từ dải xuống lưới (đổi
  có giờ ↔ cả ngày chỉ qua form); Alt+↑/↓/←/→ dời hạn; biểu tượng ↻ trên tác vụ lặp; vòng rỗng Ø10 cho lịch
  chỉ có VTODO trong sidebar (đang dùng chấm màu); spinner 12px trong hàng đang lưu (đang mờ 60%).

## Thủ công (Windows + iPhone)

1. Tạo tác vụ có giờ và cả ngày trên iPhone → hiện đúng chỗ trong Dayflow sau đồng bộ.
2. Tick trong Dayflow → iPhone Reminders thấy đã xong; bỏ tick → thấy chưa xong.
3. Tạo (nút ▾ → Tác vụ, phím `R`), sửa, đổi "Có giờ", xoá trong Dayflow → iPhone khớp.
4. Kéo tác vụ sang giờ/ngày khác; Plan mode: kéo từ "Hôm nay" sang mai.
5. Bật "Hiện tác vụ đã xong" → 9 tác vụ "Đọc sách" cũ hiện, gạch ngang.
6. Tác vụ lặp lại (nếu có): chỉ đọc, hiện ghi chú "đánh dấu xong trên iPhone".
7. Cửa sổ 960×640 và DPI 125–150%: header (nút "Tạo" chia đôi) không bị ép.
