# PRP: Event form (tạo, sửa, xoá)

Status: draft (chờ owner duyệt)
PRD ref: R3 (tạo/sửa/xoá), R6 (chọn travel time), R7 (sửa/xoá một lần), R8 (xung đột); trường hợp biên "xung đột ETag", "lưu thất bại"
Features: UI-6, UI-7, UI-8, OPS-3; đề xuất kéo TRV-2 từ `planning-interactions` sang đây (Q1); UI của DAV-5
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

- **Đã có sau `week-view` + `safe-write`**: lưới, popover chỉ đọc, `OccKey`,
  `SyncState` trong app; `EventChange::diff`, `apply_change`, `new_event`,
  `delete_occurrence`, `save()` trả `Saved`/`SaveError::Conflict { fresh }`,
  `PendingWrites`, `conflict_rows`; `ErrorKind::Conflict`.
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
```

Logic thuần (parse giờ, validate, dựng change) nằm trong hàm không phụ thuộc
iced để test được.

### 2. FormState

```rust
struct FormState {
    mode: FormMode,              // Create | Edit { key: OccKey, base: EventData, etag } | EditOccurrence { … }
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

**Lưu:** `validate` → nếu sửa: `EventChange::diff(base, fields)`; change rỗng
→ đóng form, không gửi gì. Nếu tạo: `NewEvent` → `new_event`. Rồi
`write_driver` (mục 6).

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
để ẩn lịch chỉ đọc khỏi menu từ đầu. Đổi lịch khi sửa → `SaveOp::Move` nếu test
`MOVE` của safe-write đạt; không thì ô Lịch tắt khi sửa (safe-write Q2).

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

1. Dựng `SaveOp` + `after` (resource đã parse lại từ body mới) →
   `pending.begin(op, before, after)` → view cập nhật ngay → đóng form? **Không**:
   form chờ kết quả (giữ "Đang lưu…") để khi xung đột còn chỉnh sửa trong
   form. Popover/chip đã hiện bản mới phía sau. (Kéo thả ở PRP sau thì không
   chờ.)
2. `Task::perform(save(..))`:
   - `Ok(Saved { fresh })` → `pending.commit`, `sync.upsert(fresh)` (hoặc đánh
     dấu lịch stale nếu `fresh = None`), đóng form, chọn event vừa lưu.
   - `Err(Conflict { fresh })` → `pending.rollback`, `sync.upsert(fresh)`, mở
     dialog xung đột (mục 8); form giữ nguyên dữ liệu owner nhập.
   - `Err(Dav(Forbidden))` → rollback; form mở, banner "Lịch này chỉ đọc. Chọn
     lịch khác." (sync không đổi trạng thái).
   - `Err(Dav(kind Offline/Server/…))` → `pending.rollback`; form vẫn mở với
     Banner critical "Không lưu được: {lý do ngắn}" + nút "Thử lại".
   - `Err(Dav(Auth))` → rollback, đóng form? Không: giữ form, banner "Server từ
     chối mật khẩu"; sync chuyển `AuthFailed`.
   - `Err(Edit(MultipleAlarms | UnsupportedAlarm | OccurrenceGone))` → như xung
     đột (tải bản mới); không xảy ra nếu form khoá đúng.
   - `Err(Edit(UnsupportedRange))` → banner "Chuỗi này được sửa theo kiểu 'các
     lần sau' trên iPhone, hãy sửa trên iPhone."; form mở, không ghi.
3. Banner nổi "Không lưu được. Đã hoàn tác." + "Thử lại" (`Lưu thất bại.png`)
   dùng cho thao tác **không có form** (xoá từ popover; kéo thả ở PRP sau).

### 8. Dialog xung đột (UI của DAV-5)

Theo `Xung đột khi lưu · light.png`:

- Tiêu đề "Event vừa được sửa trên thiết bị khác".
- Mô tả: "“{tiêu đề}” đã đổi trên server sau khi bạn mở form. Chỉnh sửa của
  bạn vẫn còn nguyên trong form."
- Bảng 3 cột (Trường, Bản mới trên server, Chỉnh sửa của bạn) từ
  `conflict_rows`: chỉ các trường owner đã sửa hoặc server đã đổi; ô khác nhau
  nền `bgColor-attention-muted`. Caption: "Ô vàng là chỗ khác nhau. “Áp lại”
  đặt chỉnh sửa của bạn lên bản mới nhất để bạn xem lại trước khi lưu."
- Nút: "Xem bản mới" (đóng dialog + form, chọn event, mở popover bản mới) và
  "Áp lại chỉnh sửa của tôi" (primary: form nạp `fresh` làm `base`, áp lại các
  trường owner đã sửa, owner bấm Lưu lần nữa). **Không có nút ghi đè.**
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
  xoá).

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
2. `time_field`, `date_field` (popover lịch tháng) + kit bổ sung nếu cần.
3. Form: bố cục, mở/đóng, Tab order, Ctrl+Enter/Esc; TRV-2.
4. `write_driver` + `PendingWrites` trong app; nút Tạo, Sửa, Xoá.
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
- `write_driver` với `save` giả: OK → commit + upsert; Conflict → rollback + mở
  dialog; lỗi mạng → rollback + banner; form không đóng khi lỗi.

### Tích hợp (Radicale local)

- Luồng đầy đủ không có UI đã test ở `safe-write`. Ở đây kiểm tay với Radicale
  local: tạo, sửa, sửa một lần, xoá, xoá một lần; sửa file trực tiếp trên
  Radicale (curl) trong khi form mở → dialog xung đột.

### Thủ công (owner, Windows, lịch thật)

- [ ] Tạo event có travel 30 phút, nhắc 15 phút → iPhone: đúng giờ, travel, nhắc nhở.
- [ ] Sửa tiêu đề event tạo từ iPhone có bản đồ → iPhone: bản đồ, nhắc nhở còn.
- [ ] Sửa một lần trong chuỗi Work → chỉ lần đó đổi trên iPhone.
- [ ] Xoá một lần, xoá event thường → iPhone khớp.
- [ ] Mở form, sửa cùng event trên iPhone, bấm Lưu → dialog xung đột; "Áp lại"
      rồi Lưu → iPhone có cả hai thay đổi ở trường không trùng.
- [ ] Rút mạng khi đang lưu → banner lỗi, form còn nguyên, chip quay lại.
- [ ] Chỉ bàn phím: tạo event từ đầu tới Lưu không dùng chuột.
- [ ] `dayflow.exe` release: không console, có icon ở taskbar và Explorer,
      Properties có version.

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
