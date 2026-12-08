# PRP: Event form (tạo, sửa, xoá)

Status: implemented 2026-12-07 (chờ owner kiểm trên Windows, xem "Kết quả triển khai"). Approved 2026-12-07 (owner merge PR #25 và bảo implement; Q1–Q10 theo cột "Đề xuất"). Đã rà lại theo code `safe-write` (PR #24) ngày 2026-12-07, xem "Cập nhật sau safe-write"
PRD ref: R3 (tạo/sửa/xoá), R6 (chọn travel time), R7 (sửa/xoá một lần), R8 (xung đột); trường hợp biên "xung đột ETag", "lưu thất bại"
Features: UI-6, UI-7, UI-8, OPS-3, TRV-2 (chuyển từ `planning-interactions`, Q1); UI của DAV-5
Milestone: M3 (Sửa an toàn). Cỡ: ~2 tuần (FEATURES: 8–10 ngày + dialog xung đột + TRV-2), 1 PR. Cần `safe-write` xong trước.

## Mục tiêu

Owner tạo, sửa, xoá event trong Dayflow qua một `Dialog` 480px, kể cả sửa hoặc
xoá **một lần** trong chuỗi lặp cũ, và đặt travel time. Mọi lần lưu đi qua tầng
`safe-write`: chỉ đổi đúng dòng, có `If-Match`, xung đột thì báo và giữ nguyên
chỉnh sửa trong form. Kết thúc M3: Dayflow thay Thunderbird cho việc sửa lịch.

Kèm OPS-3: bản `dayflow.exe` dùng hằng ngày được (không console, có icon,
metadata phiên bản), vì từ đây owner bắt đầu dùng thật.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| UI-6: ô chọn ngày (lịch tháng nhỏ trong popover) và ô giờ (gõ tay, bước 15 phút) | Chọn múi giờ cho event |
| UI-7: form tạo/sửa đủ trường: tiêu đề, bắt đầu/kết thúc, cả ngày, lịch, travel, địa điểm, nhắc nhở, ghi chú | Tạo chuỗi lặp, mời người khác |
| TRV-2 (đề xuất, Q1): menu travel time + tuỳ chỉnh, "Xuất phát lúc 13:30" | Cảnh báo travel chồng (TRV-3, `planning-interactions`) |
| UI-8: xoá có xác nhận; event lặp chỉ "Xoá lần này" | Xoá cả chuỗi |
| Dialog xung đột (UI của DAV-5), banner nổi "Không lưu được. Đã hoàn tác." | Xung đột khi kéo thả (`planning-interactions`) |
| Nối CORE-2 (`PendingWrites`) và `save` vào app; nút "Tạo" ở header bật; nút Sửa/Xoá trong popover | Phím tắt `Enter`/`Delete`/`N` (INT-1), kéo tạo nhanh (INT-6) |
| OPS-3: không console, icon, metadata | Bộ cài, tự chạy cùng Windows (OPS-4, P1) |

## Bối cảnh

- **Đã có sau `week-view` + `safe-write`** (tên thật, xem bảng dưới):
  lưới, popover chỉ đọc, `OccKey`, `SyncState` (+ `upsert`/`remove`) trong
  app; `core::change` (`EditableFields`, `FormWhen`, `EventChange::diff`,
  `apply_to_fields`, `reminder_state`, `conflict_rows`), `core::pending`
  (`PendingWrites`, `WriteQueue`); `dayflow_caldav::{prepare, SaveOp, SaveCtx,
  Prepared, Saved, SaveError, NewEvent}` và `CalDavClient::save` / `save_op`.
  App **không** dùng `dayflow-ical` (chỉ dev-dependency).
- **Kit**: `Dialog`, `FormControl`, `TextInput`, `Textarea`, `Checkbox`,
  `Select`/`ActionMenu` (`anchored.rs`, `step_menu`), `Banner`, `Notice`,
  `Button` (`loading`), `Popover` + `place`, `FocusChain`.
  `main.rs` đã có `windows_subsystem = "windows"` cho bản release.
- **Design**: `docs/images/designs/`: `Form · tạo mới.png`, `Form · sửa.png`,
  `Form · sửa một lần trong chuỗi.png`, `Form · lỗi kiểm tra.png`,
  `Form · đang lưu.png`, `TRV-2 · menu travel time.png`, `TRV-2 · tuỳ chỉnh.png`,
  `UI-6 Form dạng Dialog 480 · light (chọn).png`, `UI-6 Form dạng Dialog · dark.png`,
  `Xác nhận xoá (event lặp).png`, `Xung đột khi lưu · *.png`, `Lưu thất bại.png`.
  Đã chốt `Dialog` 480px, không dùng panel phải.
- **Design còn thiếu** (FEATURES mục UI): menu chọn lịch đang mở, và dialog xoá
  event thường. PRP này mô tả bằng chữ bên dưới để không chặn; owner vẽ thêm
  nếu muốn (Q2).

### Cập nhật sau safe-write (2026-12-07)

`safe-write` (PR #24) đã merge. Điểm của code thật ảnh hưởng PRP này (đã sửa
vào các mục bên dưới):

| # | Code hiện có | Ảnh hưởng tới `event-form` |
|---|---|---|
| V1 | Lưu = hai bước: `prepare(current, &op, &ctx) -> Prepared { after, href, calendar, source_calendar }` (thuần) rồi `client.save(&prepared) -> Result<Saved { fresh, needs_reload }, SaveError>`. `save_op` gộp hai bước và `GET` lại khi bản cache thiếu ETag. `SaveCtx { now, local_tz }` | `write_driver`: `op = pending.next_op()` → `prepare` → `pending.begin(op, before, prepared.after.clone())` → `Task::perform(client.save(&prepared))` (mục 7) |
| V2 | `prepare` patch đúng bản `current` được đưa vào, dùng ETag của bản đó | Form giữ **ảnh chụp `EventResource`** (raw + ETag) lúc mở, và lưu bằng ảnh chụp đó, **không** lấy bản mới nhất trong cache. Nếu refresh 5 phút mang bản mới về trong lúc form mở, lưu sẽ ra `412` → dialog xung đột, thay vì ghi đè im lặng thay đổi từ iPhone (mục 2) |
| V3 | `DisplayEvent.data` của một lần **chưa có override** là `EventData` của **master** (`DTSTART` = lần đầu của chuỗi); giờ của lần đó chỉ nằm ở `DisplayEvent.start/end` | Form, `diff` và `conflict_rows` cần `EventData` **của lần đó**. Thêm hàm thuần trong core: `EventResource::occurrence_data(&OccKey, &Tz) -> Option<EventData>` (master + `start/end` của lần đó, `recurrence_id`, bỏ `rrule/rdates/exdates`; có override thì trả override). Không có hàm này, sửa tiêu đề một lần sẽ sinh `timing` sai |
| V4 | `Target::from(&OccKey)`; `Target::Master` trên chuỗi có `RRULE`/`RDATE` → `EditError::WholeSeries` | Form luôn dựng `Target` từ `OccKey`; `WholeSeries` chỉ xảy ra khi có bug → log + banner lỗi chung |
| V5 | `EventData.range_this_and_future`; `apply_change`/`delete_occurrence` trên resource có override `RANGE=THISANDFUTURE` → `UnsupportedRange` | Biết trước được: popover **tắt** "Sửa"/"Xoá" của mọi lần trong resource đó, tooltip "Chuỗi này được sửa kiểu 'các lần sau' trên iPhone, hãy sửa trên iPhone". Nhánh `UnsupportedRange` ở mục 7 chỉ còn là lưới an toàn |
| V6 | `EditableFields { summary, location, description, when: FormWhen, travel, reminder }`, `EditableFields::from_data`, `EventChange::diff(before, &fields, tz)`, `apply_to_fields`; `reminder_state` → `Editable(Option<TimeDelta>)` / `Locked(Multiple \| Unsupported)` | `FormState` parse ra `EditableFields` rồi gọi `diff`; không tự viết lại logic so sánh. `ReminderChoice` dựng từ `ReminderState`. `diff` đã tự bỏ qua nhắc nhở khi `Locked` |
| V7 | `timing_change` trả `None` khi giờ gõ không quy được ra UTC (giờ rơi vào khe DST) → giờ mới **bị bỏ im lặng**. Không có hàm công khai `FormWhen` → `Timing` cho `NewEvent` | Thêm `FormWhen::to_timing(&Tz) -> Option<Timing>` (pub, core); `validate` báo lỗi "Giờ này không tồn tại do đổi giờ mùa hè" khi `None`. Zone của owner không có DST, nhưng đường này phải đúng |
| V8 | `prepare` với change rỗng → `Err(Edit(Invalid("no changes")))` | Form kiểm `change.is_empty()` **trước** `prepare`: rỗng thì đóng form, không gửi |
| V9 | `SaveOp::Move { dest }` chạy được (safe-write Q2 giữ nguyên); Radicale bỏ qua `If-Match` trên `MOVE` nên `move_to` tự `GET` kiểm ETag. `MOVE` `412` (đích đã có file) → `Dav(Rejected { status: 412 })`, không phải `Conflict` | Đổi lịch **kèm** sửa trường khác = hai thao tác nối tiếp: `Edit` trước, rồi `Move` với bản `Saved.fresh` (ETag mới). `Move` lỗi sau khi `Edit` đạt: giữ phần đã sửa, banner trong form "Đã lưu thay đổi nhưng chưa chuyển được sang lịch “{tên}”." + "Thử lại". Xem Q9 |
| V10 | `Saved.needs_reload = true`: ghi đã lên server nhưng `GET` lại lỗi; `fresh` = bản đã gửi, `etag: None` | App vẫn `upsert(fresh)` (không nhảy ngược) rồi gọi `sync.refresh(false)`. Lần lưu kế trên href thiếu ETag phải đi `save_op` (tự `GET` trước); đi `prepare` + `save` sẽ ra `NoEtag` |
| V11 | `SaveError::Conflict { fresh: Option<Box<EventResource>> }`; lỗi mạng/server nằm trong `Dav(Error)`: `Forbidden`, `Rejected { status }`, `NoEtag` cùng `ErrorKind::Rejected`; `Unauthorized` → `Auth` | Mục 7 phân nhánh theo **biến thể** (`Forbidden` khác `Rejected`), không chỉ theo `kind()` |
| V12 | `SyncState` không có hàm báo lỗi đăng nhập từ đường ghi (`on_error` gắn với generation của fetch/list) | Thêm `SyncState::on_write_auth_failed()` (đặt `auth_blocked`, trạng thái `AuthFailed`) trong `dayflow-caldav::sync`, có test |
| V13 | `delete` coi `404` là đã xoá (`Ok`). `update` lên resource đã mất có thể ra `404` → `Dav(NotFound)` (kind `Config`) thay vì `412` | Xoá: `Ok` → `sync.remove`, không báo gì. Sửa: `Dav(NotFound)` xử lý như `Conflict { fresh: None }`, **không** đẩy sync sang lỗi cấu hình |
| V14 | `PendingWrites::begin(op, before, after)`, `commit(op)` / `rollback(op) -> bool`; app tự `upsert`/`remove`. `WriteQueue<T>` có sẵn | Move thành công: `sync.remove(&prepared.source_calendar, old_href)` + `upsert(fresh)`. Khi `pending.is_pending(href)`: nút Sửa/Xoá của event đó tắt (form chờ kết quả nên M3 chưa cần `WriteQueue`; kéo thả ở `planning-interactions` sẽ dùng) |
| V15 | `display::build(m.sync.resources(), …)` trong `app.rs::rebuild()`; danh sách `m.events` dựng sẵn, không tự cập nhật | Nối `pending.overlay(m.sync.resources())` vào `rebuild()` và gọi `rebuild()` sau mỗi `begin`/`commit`/`rollback` (U7 của safe-write) |
| V16 | Phát hiện ở `week-view`: đổi số con của `stack` làm `scrollable` mất vị trí cuộn, nên `stack` luôn có đúng hai con | Dialog form/xoá/xung đột đặt vào **cùng lớp overlay** đã có (popover hoặc dialog, không thêm con thứ ba); test cuộn giữ nguyên sau khi mở/đóng form |
| V17 | `LocalZone.fallback` (safe-write Q5 đã chốt): không xác định được zone PC | Nút "Tạo" tắt; trong form sửa, ô ngày/giờ/Cả ngày tắt, các trường khác sửa được; Banner warning trong form "Chưa xác định được múi giờ của máy. Đặt `[ui] timezone` trong cài đặt để đổi giờ." |

Việc sót từ `safe-write` cho owner: test file thật
`DAYFLOW_REAL_ICS=… cargo test -p dayflow-ical --test edit -- --ignored`
hiện **bỏ qua chuỗi lặp** (sửa `Target::Master` trên chuỗi giờ là
`WholeSeries`). Bước 1 thêm nhánh: với file có `RRULE`, sửa tiêu đề của **lần
thứ hai** (`Target::Occurrence`), kiểm chỉ thêm một `VEVENT` override, master
giữ nguyên byte, mọi `X-*`/`VALARM` còn đủ.

## Thiết kế

### 1. Module

```
crates/dayflow-app/src/
  ui/form/mod.rs        FormState, view, validate, to_change / to_new
  ui/form/date_field.rs UI-6: ô ngày + lịch tháng nhỏ
  ui/form/time_field.rs UI-6: ô giờ, parse + bước 15 phút
  ui/form/travel.rs     TRV-2
  ui/confirm_delete.rs  UI-8
  ui/conflict.rs        dialog DAV-5
  write_driver.rs       SaveOp -> Task; kết quả -> PendingWrites + SyncState
  ui/event_popover.rs   + nút Sửa, Xoá
build.rs + assets/dayflow.ico + dayflow.rc   OPS-3

crates/dayflow-core/src/
  model.rs   + EventResource::occurrence_data (V3), đếm alarm hỏng (bước 1)
  change.rs  + FormWhen::to_timing (V7)
crates/dayflow-caldav/src/
  sync.rs    + SyncState::on_write_auth_failed (V12)
```

Logic thuần (parse giờ, validate, dựng change) nằm trong hàm không phụ thuộc
iced để test được.

### 2. FormState

```rust
struct FormState {
    mode: FormMode,              // Create | Edit { key: OccKey, snapshot: EventResource, base: EventData }
                                 // (lần trong chuỗi: key.recurrence_id = Some, base = occurrence_data, V2/V3)
    title: String,
    start_date: NaiveDate, start_time: TimeField,   // TimeField giữ chuỗi gõ + giá trị đã parse
    end_date: NaiveDate,   end_time: TimeField,
    all_day: bool,
    calendar: Url,
    travel: TravelChoice,        // None | Preset(TimeDelta) | Custom { text }
    location: String,
    reminder: ReminderChoice,    // None | AtStart | Before(TimeDelta) | Locked(Multiple)
    notes: text_editor::Content,
    errors: FormErrors,
    saving: bool,
    open_menu: Option<FormMenu>, // calendar | travel | reminder | date picker
}
```

**Mở form:**

- "Tạo" ở header: hôm nay (hoặc ngày đầu đang xem nếu không có hôm nay), giờ
  tròn 15 phút kế tiếp, dài 1 giờ, lịch mặc định (Q3), travel Không, nhắc nhở
  theo mặc định (Q3).
- "Sửa" trong popover: điền từ `EventData` của lần đó. Event lặp → mode
  `EditOccurrence`, Banner info trên cùng: "Bạn đang sửa một lần trong chuỗi
  lặp" + "Thay đổi chỉ áp dụng cho lần Thứ Năm 10/12. Các lần khác giữ nguyên."
- Đang `Offline`/`AuthFailed`: nút Tạo, Sửa, Xoá tắt (tooltip "Đang ngoại
  tuyến"), theo safe-write mục 8.

**Lưu:** `validate` → `EditableFields` → nếu sửa:
`EventChange::diff(&base, &fields, &zone.tz)`; change rỗng (và lịch không đổi)
→ đóng form, không gửi gì (V8). Sửa: `SaveOp::Edit { target: Target::from(&key),
change }`, thêm `SaveOp::Move` nếu đổi lịch (V9). Tạo: `SaveOp::Create {
calendar, event: NewEvent { …, timing: fields.when.to_timing(tz)? } }`. Rồi
`write_driver` (mục 7), luôn với `snapshot` làm `current`.

### 3. UI-7: bố cục và trường

Theo `Form · tạo mới.png`. Header "Tạo event" / "Sửa event" + nút `x`. Footer
phải: "Huỷ", "Lưu" (primary). Sửa: footer trái nút invisible danger `trash`
"Xoá" ("Xoá lần này" với event lặp).

| Trường | Control | Ghi chú |
|---|---|---|
| Tiêu đề | TextInput, autofocus, placeholder "Thêm tiêu đề" | Trống khi lưu → lưu "(Không có tiêu đề)"? Xem Q4 |
| Thời gian | Hàng "Bắt đầu": ô ngày + ô giờ; hàng "Kết thúc" tương tự; Checkbox "Cả ngày" | Cả ngày bật → ẩn ô giờ |
| Lịch | Select có chấm màu (mục 4) | Một lần trong chuỗi: tắt (luôn cùng lịch với chuỗi) |
| Thời gian di chuyển | Select icon `clock` (mục 5) | |
| Địa điểm | TextInput "Thêm địa điểm" | |
| Nhắc nhở | Select icon `bell`: Không, Lúc bắt đầu, 5 / 15 / 30 phút trước, 1 giờ trước, 1 ngày trước. **Cả ngày**: chỉ Không, Lúc bắt đầu (00:00), 1 ngày trước | `ReminderChoice::Locked` (Select tắt) khi event có > 1 nhắc nhở thấy được ("Nhiều nhắc nhở, sửa trên iPhone") hoặc nhắc nhở kiểu Dayflow không hỗ trợ: trigger dương như `PT9H` (event cả ngày của Apple), `RELATED=END`, giờ tuyệt đối ("Nhắc nhở đặt trên iPhone, sửa trên iPhone"). Khoá thì không ghi gì vào alarm (safe-write mục 3) |
| Ghi chú | Textarea "Thêm ghi chú", cao tối thiểu 72 | |

- **Đổi giờ bắt đầu giữ nguyên thời lượng** (kết thúc dời theo), giống
  Apple/Google. Đổi kết thúc chỉ đổi kết thúc.
- **Validate** (`Form · lỗi kiểm tra.png`): kết thúc ≤ bắt đầu → lỗi dưới hàng
  Kết thúc "Giờ kết thúc phải sau giờ bắt đầu (14:00)."; giờ gõ không hiểu →
  "Nhập giờ dạng 09:30"; travel tuỳ chỉnh không phải số 1–720 → "Nhập số phút
  từ 1 đến 720". Nút Lưu vẫn bấm được; bấm thì focus vào lỗi đầu tiên.
- **Đang lưu** (`Form · đang lưu.png`): "Lưu" thành `loading` "Đang lưu…",
  mọi trường tắt, Esc không đóng.
- Tab order: Tiêu đề → ngày BĐ → giờ BĐ → ngày KT → giờ KT → Cả ngày → Lịch →
  Travel (→ ô phút) → Địa điểm → Nhắc nhở → Ghi chú → Xoá → Huỷ → Lưu.
  `Ctrl+Enter` = Lưu ở mọi ô (Enter trong Ghi chú là xuống dòng). `Esc` = Huỷ;
  có thay đổi chưa lưu thì vẫn đóng (Q5).

### 4. Menu chọn lịch (design còn thiếu)

`ActionMenu` mở dưới nút: mỗi mục chấm màu 10px + tên lịch, mục đang chọn có
`check` ở đầu; chỉ liệt kê lịch không ẩn **và** server cho ghi (lịch chỉ đọc
như "Ngày lễ" nếu có `current-user-privilege-set` không có `write`: không có
dữ liệu này hiện tại, nên ở M3 liệt kê mọi lịch, `403` khi ghi là `Error::Forbidden` (đường ghi riêng, safe-write mục 5) và
hiện "Lịch này chỉ đọc", **không** chuyển sync sang lỗi đăng nhập). Tuỳ chọn
(E1, không bắt buộc ở M3): đọc `current-user-privilege-set` ngay ở discovery
để ẩn lịch chỉ đọc khỏi menu từ đầu. Đổi lịch khi sửa → `SaveOp::Move` (test
`MOVE` của safe-write đã đạt, nên ô Lịch **bật** với event thường; tắt với một
lần trong chuỗi). Kèm sửa trường khác: `Edit` rồi `Move` (V9, Q9).

### 5. TRV-2: travel time

Theo `TRV-2 · menu travel time.png`, `TRV-2 · tuỳ chỉnh.png`.

- Menu: Không, 5 phút, 15 phút, 30 phút, 1 giờ, 1 giờ 30, 2 giờ, Tuỳ chỉnh….
- Tuỳ chỉnh: hiện ô số 120px có hậu tố "phút" ngay dưới, autofocus.
- Dưới cùng: `arrow-up-right` + "Xuất phát lúc 13:15" (bắt đầu − travel), chỉ
  khi có travel và không phải cả ngày (cả ngày: tắt Select, Apple cũng vậy).
- Event đọc vào có travel không trùng preset (vd. 45 phút từ iPhone) → hiện là
  Tuỳ chỉnh với số phút đó.
- Ghi: `EventChange.travel` → safe-write ghi `X-APPLE-TRAVEL-DURATION` +
  `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED`.

### 6. UI-6: ô ngày và ô giờ

**Ô giờ** (`time_field.rs`, parse thuần):

- Nhận: `9`, `09`, `930`, `0930`, `9:30`, `9.30`, `21h`, `21h30`; ra `09:30`.
  Không làm tròn khi gõ tay (gõ 09:10 thì giữ 09:10).
- `↑`/`↓` cộng/trừ 15 phút (làm tròn tới mốc 15 trước); mất focus thì chuẩn hoá
  hiển thị `HH:MM`.
- Không có dropdown giờ (iced không có sẵn; gõ + phím mũi tên đủ nhanh). Q6.

**Ô ngày** (`date_field.rs`):

- Hiển thị "Th 6, 11/12/2026" + icon `calendar`. Gõ tay được: `11/12`,
  `11/12/2026`, `11-12`; năm thiếu = năm của giá trị hiện tại.
- Click / `Alt+↓` mở popover lịch tháng nhỏ (7 cột T2..CN, 6 hàng; ‹ › đổi
  tháng; hôm nay viền accent; ngày chọn nền `bgColor-accent-emphasis`).
  Phím: mũi tên đổi ngày, `PageUp/PageDown` đổi tháng, Enter chọn, Esc đóng.
  Dựng bằng `anchored` của kit + `Button` invisible cỡ 32; thêm token/kích
  thước vào `kit` nếu thiếu (vd. `kit::date_picker`), không đặt px ở `ui/form`.
- Hàm thuần: lưới ngày của một tháng (bắt đầu thứ Hai), parse ngày, định dạng
  "Th 6, 11/12/2026".

### 7. Nối ghi vào app (`write_driver.rs`)

1. `ctx = SaveCtx { now: Utc::now(), local_tz: zone.tz }`. Nếu
   `snapshot.etag` có: `prepared = prepare(Some(&snapshot), &op, &ctx)?`,
   `op_id = pending.next_op()`, `pending.begin(op_id, Some(&snapshot),
   prepared.after.clone())`, `rebuild()` (V15) → view cập nhật ngay. Nếu
   `snapshot.etag` là `None` (sau `needs_reload`, V10): bỏ lớp chờ, gọi
   `client.save_op(Some(&snapshot), &op, &ctx)`. Lỗi của `prepare` (`Edit(…)`)
   về form ngay, không gửi gì.
   Đóng form? **Không**: form chờ kết quả (giữ "Đang lưu…") để khi xung đột
   còn chỉnh sửa trong form. Popover/chip đã hiện bản mới phía sau. (Kéo thả ở
   PRP sau thì không chờ.)
2. `Task::perform(client.save(&prepared))`, kết quả → `Message::Saved { op_id, result }`:
   - `Ok(Saved { fresh: Some(f), needs_reload })` → `pending.commit(op_id)`,
     `sync.upsert(f)`; Move: thêm `sync.remove(&prepared.source_calendar,
     old_href)` (V14); `needs_reload` → `sync.refresh(false)` (V10). Còn `Move`
     xếp sau `Edit` (V9) thì chạy tiếp với `f` làm `current`. Xong: đóng form,
     chọn event vừa lưu (`OccKey` với `f.href`).
   - `Ok(Saved { fresh: None, .. })` (xoá) → `commit`, `sync.remove(calendar, href)`.
   - `Err(Conflict { fresh })` → `pending.rollback`, `sync.upsert(*fresh)` (hoặc
     `sync.remove` khi `None`), mở dialog xung đột (mục 8); form giữ nguyên
     dữ liệu owner nhập.
   - `Err(Dav(Error::Forbidden))` → rollback; form mở, banner "Lịch này chỉ
     đọc. Chọn lịch khác." (sync không đổi trạng thái).
   - `Err(Dav(Error::Rejected { status: 412 }))` (chỉ từ `Move`) → banner "Lịch
     “{tên}” đã có event này." Các `Rejected`/`NoEtag` khác → banner "Server
     không nhận bản ghi (HTTP {status})." Cả hai không đổi trạng thái sync.
   - `Err(Dav(Error::NotFound { .. }))` khi sửa → như `Conflict { fresh: None }` (V13).
   - `Err(Dav(e))` với `e.kind()` là `Offline`/`Server`/`Config` → rollback;
     form vẫn mở với Banner critical "Không lưu được: {lý do ngắn}" + "Thử lại".
   - `Err(Dav(Error::Unauthorized))` → rollback; giữ form, banner "Server từ
     chối mật khẩu"; `sync.on_write_auth_failed()` (V12).
   - `Err(Edit(MultipleAlarms | UnsupportedAlarm | OccurrenceGone))` → như xung
     đột (tải bản mới bằng refresh); không xảy ra nếu form khoá đúng.
   - `Err(Edit(UnsupportedRange))` → banner "Chuỗi này được sửa theo kiểu 'các
     lần sau' trên iPhone, hãy sửa trên iPhone."; form mở, không ghi. Bình
     thường không tới vì nút Sửa đã tắt (V5).
   - `Err(Edit(WholeSeries | NoEvent | Invalid(_)))` → bug: `tracing::error!`,
     banner "Không lưu được. Đã ghi log."
   - `op_id` cũ (`commit`/`rollback` trả `false`) → bỏ qua kết quả.
3. Banner nổi "Không lưu được. Đã hoàn tác." + "Thử lại" (`Lưu thất bại.png`)
   dùng cho thao tác **không có form** (xoá từ popover; kéo thả ở PRP sau).

### 8. Dialog xung đột (UI của DAV-5)

Theo `Xung đột khi lưu · light.png`:

- Tiêu đề "Event vừa được sửa trên thiết bị khác".
- Mô tả: "“{tiêu đề}” đã đổi trên server sau khi bạn mở form. Chỉnh sửa của
  bạn vẫn còn nguyên trong form."
- Bảng 3 cột (Trường, Bản mới trên server, Chỉnh sửa của bạn) từ
  `conflict_rows`: chỉ các trường owner đã sửa hoặc server đã đổi; ô khác nhau
  nền `bgColor-attention-muted`. Caption: "Ô vàng là chỗ khác nhau. “Áp lại và
  lưu” đặt chỉnh sửa của bạn lên bản mới nhất rồi lưu." (đổi khi test PR #27)
- Nút: "Xem bản mới" (đóng dialog + form, chọn event, mở popover bản mới) và
  "Áp lại chỉnh sửa của tôi" (primary: form nạp `fresh` làm `snapshot`,
  `base` = `fresh.occurrence_data(&key)` (V3), `fields =
  EditableFields::from_data(&base)` rồi `mine.apply_to_fields(&mut fields)`,
  rồi lưu ngay với ETag mới; owner chốt 2026-12-07 khi test PR #27, nút đổi tên
  thành "Áp lại và lưu"). **Không có nút ghi đè.**
- Hàng của bảng: `conflict_rows(&mine, &base_cũ, &base_mới, &zone.tz)`, cả hai
  `base` đều là dữ liệu **của lần đó** (V3). Lần đó không còn trong `fresh`
  (bị xoá một lần trên iPhone) → xử lý như `fresh = None` bên dưới.
- Event đã bị xoá trên thiết bị khác (`fresh = None`): "Event đã bị xoá trên
  thiết bị khác." + nút "Đóng" và "Tạo lại từ chỉnh sửa của tôi" (mở form Tạo
  với dữ liệu form hiện tại). Q7.

### 9. UI-8: xoá

- Từ footer form hoặc nút "Xoá" trong popover (invisible danger).
- **Event thường** (design còn thiếu; theo mẫu `Xác nhận xoá (event lặp).png`):
  Dialog "Xoá “{tiêu đề}”?" + "Event sẽ bị xoá trên mọi thiết bị." + "Huỷ" /
  "Xoá" (danger). Gửi `SaveOp::Delete`.
- **Event lặp**: "Xoá lần này của “Chạy bộ”?" + "Chỉ lần Thứ Năm 10/12 bị xoá.
  Các lần khác giữ nguyên." + "Huỷ" / "Xoá lần này" (danger). Không có "Xoá tất
  cả". `SaveOp::DeleteOccurrence`.
- Xoá lạc quan (chip biến mất ngay qua `PendingWrites`); lỗi → chip quay lại +
  banner nổi "Không lưu được. Đã hoàn tác." + "Thử lại"; xung đột → chip quay
  lại + banner nổi "Event vừa đổi trên thiết bị khác. Đã tải bản mới." (không
  xoá). Banner nổi = `kit::notice::Notices` (có `action` cho "Thử lại").
- Event đã bị xoá ở nơi khác: `DELETE` gặp `404` được coi là xoá xong (V13),
  không báo gì. Xoá lần này mà `delete_occurrence` trả `DeleteResource` (lần
  cuối còn lại) → `prepare` tự gửi `DELETE` cả resource, app xử lý như xoá thường.

### 10. Popover chi tiết: thêm hàng nút

Theo `Popover · thường.png`: "Sửa" (default, `pencil`), "Xoá" (invisible
danger, `trash`). "Nhân bản" (`copy`, gợi ý `Ctrl D`) thêm ở
`planning-interactions`.

### 11. OPS-3: exe dùng hằng ngày

- Console: đã ẩn ở release (`windows_subsystem`); kiểm lại log vẫn ghi file.
- Icon + metadata: `build.rs` dùng crate `winresource` (chỉ khi target Windows):
  `assets/dayflow.ico` (16/24/32/48/256), `ProductName` "Dayflow",
  `FileDescription`, `FileVersion` = `CARGO_PKG_VERSION`, `LegalCopyright`.
  Icon cửa sổ: `window::icon::from_file_data` cùng file `.ico`/PNG.
- Icon: owner cung cấp hoặc tạm dùng Octicon `calendar` trên nền accent (Q8).
- CI: artifact `dayflow.exe` có icon và version (kiểm bằng Properties trên
  Windows).

## Các bước triển khai

1. Hàm thuần: parse giờ, parse/định dạng ngày, lưới tháng, validate, dựng
   `EventChange`/`NewEvent` từ form + test.
   Kèm 2 việc hoãn từ review `safe-write` (PR #24):
   - **Alarm hỏng**: `VALARM` có `ACTION` khác `NONE` mà không map được
     (thiếu/hỏng `TRIGGER`) hiện bị bỏ qua, nên form mở ô nhắc nhở và đặt
     nhắc nhở sẽ thêm alarm thứ hai. Sửa: `EventData` đếm số alarm thấy được
     bị bỏ qua; `reminder_state` trả `Locked(Unsupported)` khi số đó > 0, và
     `patch_reminder` trả `EditError::UnsupportedAlarm` (cùng kiểm tra).
   - **`VTIMEZONE` cho zone có DST**: thêm một `STANDARD` mở đầu
     (`DTSTART:19700101T000000`, `TZOFFSETFROM` = `TZOFFSETTO` = offset trước
     lần đổi giờ đầu tiên) để giờ trước lần đổi đó có offset xác định. Zone của
     owner (`Asia/Ho_Chi_Minh`) không bị ảnh hưởng.
   Và các hàm core/caldav mới của mục "Cập nhật sau safe-write":
   `EventResource::occurrence_data` (V3), `FormWhen::to_timing` (V7),
   `SyncState::on_write_auth_failed` (V12); nhánh chuỗi lặp cho test
   `DAYFLOW_REAL_ICS` (sửa một lần, không sửa master).
2. `time_field`, `date_field` (popover lịch tháng) + kit bổ sung nếu cần.
3. Form: bố cục, mở/đóng, Tab order, Ctrl+Enter/Esc; TRV-2.
4. `write_driver` + `PendingWrites` trong app (`overlay` trong `rebuild()`,
   V15); nút Tạo, Sửa, Xoá (tắt khi offline, `pending.is_pending`, `RANGE` V5,
   `LocalZone.fallback` V17).
5. Dialog xoá, dialog xung đột, banner lỗi trong form, banner nổi.
6. OPS-3 (`build.rs`, icon).
7. Screenshot light/dark các trạng thái form vào `docs/images/event-form/`;
   cập nhật `CLAUDE.md`, PRP → done.

## Kiểm thử

### Unit

- Parse giờ: mọi dạng ở mục 6, giờ sai (`25:00`, `9:75`, chữ), `↑`/`↓` qua
  00:00 và 23:45.
- Parse ngày (`11/12`, `11/12/2026`, `31/2` sai), lưới tháng (tháng bắt đầu
  Chủ nhật, tháng 2 năm nhuận), định dạng "Th 6, 11/12/2026".
- Validate (kết thúc trước bắt đầu, cả ngày cùng ngày hợp lệ, travel tuỳ chỉnh).
- Form → `EventChange`: chỉ đổi tiêu đề → change chỉ có `summary`; đổi giờ BĐ
  giữ thời lượng; cả ngày → `Timing::AllDay { first, last }` đúng; travel
  preset/tuỳ chỉnh/không; nhắc nhở; form không đổi gì → change rỗng.
- Form từ `EventData`: travel 45 phút → Tuỳ chỉnh 45; nhiều alarm → `Locked`;
  alarm `PT9H` của event cả ngày, `RELATED=END`, tuyệt đối → `Locked`;
  alarm hỏng (`TRIGGER` không đọc được) → `Locked`, ghi nhắc nhở → `UnsupportedAlarm`.
- `VTIMEZONE` của `Europe/Berlin`: có `STANDARD` mở đầu, giờ 01/01 năm trước có offset `+0100`.
- Focus (E2): mở popover ngày trong Dialog rồi `Esc`/chọn ngày → focus về ô
  ngày; đóng Dialog → focus về nút đã mở nó (`FocusChain::open_dialog` xếp chồng).
- `conflict_rows` → hàng hiển thị (ô khác nhau đánh dấu).
- `occurrence_data` (V3): lần thứ 3 của chuỗi chưa override → `start/end` của
  lần đó, `recurrence_id` đúng; có override → trả override. Form mở lần thứ 3,
  chỉ đổi tiêu đề → `diff` chỉ có `summary` (không có `timing`).
- `FormWhen::to_timing` (V7): `Europe/Berlin` 29/3 02:30 → `None` → lỗi validate.
- Ảnh chụp (V2): cache đổi ETag sau khi mở form → lưu vẫn dùng ETag cũ
  (wiremock trả `412` → dialog xung đột).
- Nút tắt đúng: resource có override `RANGE` (V5), `is_pending`, offline,
  `LocalZone.fallback` (V17: Tạo tắt, ô giờ tắt khi sửa).
- `write_driver` với `save` giả (wiremock như test `save.rs`): OK → commit +
  upsert; `needs_reload` → upsert + refresh; Move → remove href cũ + upsert;
  Edit + Move: Move lỗi → giữ Edit, banner; Conflict → rollback + mở dialog;
  `Forbidden` / `Rejected` / `Unauthorized` / `NotFound` đúng nhánh mục 7; lỗi
  mạng → rollback + banner; form không đóng khi lỗi; kết quả `op_id` cũ bị bỏ.
- `SyncState::on_write_auth_failed` → `AuthFailed`, refresh tự động dừng.
- Overlay giữ cuộn (V16): mở/đóng form không làm lưới nhảy vị trí cuộn.

### Tích hợp (Radicale local)

- Luồng đầy đủ không có UI đã test ở `safe-write`. Ở đây kiểm tay với Radicale
  local: tạo, sửa, sửa một lần, xoá, xoá một lần; sửa file trực tiếp trên
  Radicale (curl) trong khi form mở → dialog xung đột.

### Thủ công (owner, Windows, lịch thật)

- [ ] Tạo event có travel 30 phút, nhắc 15 phút → iPhone: đúng giờ, travel, nhắc nhở.
- [ ] Sửa tiêu đề event tạo từ iPhone có bản đồ → iPhone: bản đồ, nhắc nhở còn.
- [ ] Sửa một lần trong chuỗi Work → chỉ lần đó đổi trên iPhone.
- [ ] Xoá một lần, xoá event thường → iPhone khớp.
- [ ] Mở form, sửa cùng event trên iPhone, bấm Lưu → dialog xung đột; "Áp lại và
      lưu" → form đóng, iPhone có cả hai thay đổi ở trường không trùng.
- [ ] Rút mạng khi đang lưu → banner lỗi, form còn nguyên, chip quay lại.
- [ ] Chỉ bàn phím: tạo event từ đầu tới Lưu không dùng chuột.
- [ ] `dayflow.exe` release: không console, có icon ở taskbar và Explorer,
      Properties có version.

## Kết quả triển khai (2026-12-07)

Code trên cloud (rule mới của owner), một PR. Đã chạy: `cargo test --workspace`,
clippy `-D warnings`, chạy app với Radicale local qua Xvfb + lavapipe (wgpu):
tạo, sửa, sửa + đổi lịch (Edit rồi Move, giữ VALARM/travel), xoá, xung đột
(curl sửa file khi form mở → dialog → "Áp lại" → lưu, `SEQUENCE` tăng),
validation, "Bỏ thay đổi?". Ảnh: `docs/images/event-form/` (chỉ light: app
chưa có dark mode, P1-DARK).

Đã làm theo PRP, gồm 2 mục hoãn từ safe-write: VALARM hỏng (không TRIGGER,
TRIGGER sai) → `broken_alarms`, nhắc nhở khoá (Unsupported/Multiple), patcher
cũng từ chối; VTIMEZONE vùng có DST có `STANDARD` mở đầu từ 1970. Test file
thật (`DAYFLOW_REAL_ICS`) giờ sửa lần thứ 2 của mỗi chuỗi lặp.

Lệch / quyết định nhỏ (theo PRP khi không rõ):

- Xoá từ chân form: đóng form rồi xoá như từ popover (lỗi hiện ở notice có "Thử lại").
- "Xem bản mới" (dialog xung đột): đóng form, chọn event nhưng không mở popover
  (popover cần toạ độ ô trên lưới, lúc này không có).
- Esc trên dialog xung đột: đóng dialog, form còn nguyên. Esc bị text field
  nuốt nên app nghe thêm `event::listen_with` khi form/dialog mở.
- Ô ngày: click icon lịch (hoặc `Alt+↓`) mở lịch tháng; click phần chữ để gõ.
- OPS-3: `build.rs` + `winresource` (chỉ khi build trên Windows): icon, version,
  "All rights reserved."; icon cửa sổ từ `assets/dayflow-64.rgba`;
  tạo lại icon: `scripts/gen-app-icon.sh`.
- Sửa thêm khi chạy thử: lịch tháng chiếm cả chiều ngang (thiếu width cố định).
- Sửa lỗi owner thấy khi test PR (có từ week-view): cuộn lưới xuống thì vài chip
  mất nền và vạch màu, chỉ còn chữ. Nguyên nhân: sọc travel vẽ bằng
  `with_clip` thành mesh riêng; iced_wgpu 0.14.0 khi bỏ qua mesh nằm ngoài vùng
  thấy thì không tăng `index_offset`, các mesh sau (nền chip) đọc sai index.
  Cách sửa: cắt sọc travel bằng tay (`paint::hatch_segments`), canvas không còn
  mesh có clip riêng. Đừng dùng lại `Frame::with_clip` cho hình (chữ thì được).
- Sửa lỗi owner thấy khi test PR: "Áp lại chỉnh sửa của tôi" xung đột mãi. Lưu
  xong, app đọc lại event bằng `GET` nhưng nhận bản cũ (travel vẫn 15 phút, ETag
  cũ) nên mọi lần lưu sau đều `412`. Trên Radicale local không tái hiện được:
  nghi proxy trước server của owner cache `GET`. Cách sửa: `CalDavClient::get`
  đọc một resource bằng `calendar-multiget` `REPORT` (không bị cache); không
  còn request `GET` nào.
- Owner chốt (2026-12-07): "Áp lại và lưu" lưu luôn, không cần bấm Lưu lần
  hai (bảng khác biệt đã là bước xem lại). Kiểm tra local: `412` rồi `204`, form
  đóng sau một lần bấm.

Ghi chú môi trường: renderer phần mềm `tiny-skia` (máy không có GPU) vẽ bóng
của dialog cao đè lên nội dung (iced 0.14 vẽ shadow bỏ qua clip). Trên Windows
dùng wgpu thì không bị; nếu owner thấy vệt tối quanh form thì báo lại.

## Tiêu chí hoàn thành

- Checklist thủ công đạt; test xanh trên CI.
- Không đường nào trong app gửi ghi mà không qua `save()`.
- `docs/FEATURES.md` cập nhật nếu TRV-2 chuyển sang PRP này (Q1).

## Rủi ro / câu hỏi mở

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | Popover lịch tháng trong Dialog: hai lớp overlay, focus phức tạp | `anchored` của kit đã cho overlay lồng; FocusChain có chế độ "giữ trong overlay"; test thuần |
| R2 | `text_editor` của iced 0.14 thiếu vài phím quen thuộc (Ctrl+Backspace…) | Chấp nhận; ghi chú ngắn, không phải chức năng chính |
| Q1 | **Owner chốt**: chuyển TRV-2 (chọn travel trong form) từ `planning-interactions` sang PRP này? Form trong design đã có trường này | Chuyển; `planning-interactions` còn TRV-3 |
| Q2 | **Owner chốt**: có vẽ thêm 2 màn hình thiếu (menu chọn lịch, xoá event thường) trước khi code, hay dùng mô tả mục 4 và 9? | Dùng mô tả; chụp screenshot sau khi code để owner duyệt |
| Q3 | **Owner chốt**: lịch mặc định khi tạo (lịch dùng gần nhất / lịch đầu tiên / chọn trong cài đặt) và nhắc nhở mặc định (Không / 15 phút trước như design)? | Lịch dùng gần nhất (lưu trong `[ui]`), nhắc nhở Không |
| Q4 | **Owner chốt**: tiêu đề trống: không cho lưu, hay lưu "(Không có tiêu đề)" như iPhone? | Không cho lưu, lỗi "Nhập tiêu đề" |
| Q5 | **Owner chốt**: Esc/Huỷ khi đã sửa: đóng luôn hay hỏi "Bỏ thay đổi?" | Hỏi, chỉ khi có thay đổi (một Dialog xác nhận nhỏ) |
| Q6 | Ô giờ chỉ gõ + mũi tên, không có dropdown giờ. Đủ chưa? | Đủ cho M3; thêm dropdown nếu owner thấy chậm |
| Q7 | Event bị xoá trên thiết bị khác khi đang sửa: có nút "Tạo lại từ chỉnh sửa của tôi"? | Có (rẻ, tránh mất công nhập) |
| Q8 | **Owner chốt**: icon app: owner tự vẽ hay dùng tạm Octicon `calendar`? | Tạm Octicon, đổi sau |
| Q9 | **Owner chốt** (mới, V9): sửa event **và** đổi lịch trong cùng một lần Lưu: cho phép (hai bước `Edit` rồi `Move`, nếu `Move` lỗi thì phần sửa vẫn giữ và có "Thử lại"), hay chỉ cho đổi lịch khi không sửa gì khác? | Cho phép, hai bước như V9 |
| Q10 | **Owner chốt** (mới, V2): form mở lâu, refresh 5 phút mang về bản mới từ iPhone. Lưu bằng ảnh chụp lúc mở (ra dialog xung đột) hay âm thầm áp lên bản mới? | Ảnh chụp lúc mở; owner luôn thấy dialog khi có thay đổi từ nơi khác |

**Owner đã chốt 2026-12-07: Q1–Q10 đều theo cột "Đề xuất".** TRV-2 thuộc PRP này;
không vẽ thêm màn hình; lịch dùng gần nhất + không nhắc; tiêu đề trống không
cho lưu; Esc hỏi "Bỏ thay đổi?"; ô giờ không dropdown; có "Tạo lại"; icon tạm
Octicon; sửa + đổi lịch = `Edit` rồi `Move`; lưu bằng ảnh chụp lúc mở form.

### Owner trả lời theo số

Trả lời kiểu "Q3: lịch đầu tiên" hoặc "tất cả theo đề xuất". Mặc định nếu
không nói gì: cột "Đề xuất".

1. Q1: chuyển TRV-2 sang PRP này? Đề xuất: **chuyển**.
2. Q2: vẽ thêm 2 màn hình thiếu? Đề xuất: **không vẽ**, duyệt qua screenshot.
3. Q3: lịch/nhắc nhở mặc định khi tạo? Đề xuất: **lịch dùng gần nhất, không nhắc**.
4. Q4: tiêu đề trống? Đề xuất: **không cho lưu**.
5. Q5: Esc khi có thay đổi chưa lưu? Đề xuất: **hỏi "Bỏ thay đổi?"**.
6. Q6: ô giờ không có dropdown? Đề xuất: **đủ cho M3**.
7. Q7: event bị xoá khi đang sửa có nút "Tạo lại"? Đề xuất: **có**.
8. Q8: icon app? Đề xuất: **tạm Octicon `calendar`**.
9. Q9: sửa + đổi lịch cùng lúc? Đề xuất: **cho phép, hai bước**.
10. Q10: lưu bằng ảnh chụp lúc mở form? Đề xuất: **có (ra dialog xung đột)**.
