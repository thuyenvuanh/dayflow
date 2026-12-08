# PRP: Planning interactions (kéo thả, nhân bản, phím tắt)

Status: implemented 2026-12-08 (chờ owner kiểm trên Windows, xem "Kết quả triển khai"). Approved 2026-12-08 (owner duyệt Q1–Q7 theo cột "Đề xuất"). Đã rà lại theo code `event-form` (PR #27) ngày 2026-12-08, xem "Cập nhật sau event-form" (X1–X14, câu hỏi mới Q6–Q7)
PRD ref: R3 (click-kéo tạo nhanh), R4 (kéo thả), R5 (nhân bản), R6 (cảnh báo travel chồng); user story 1–4
Features: INT-1, INT-2, INT-3, INT-4, INT-5, INT-6, TRV-3 (TRV-2 đã chuyển sang `event-form`, owner chốt Q1 2026-12-07)
Milestone: M4 (Lên kế hoạch). Cỡ: ~2,5 tuần (FEATURES: 12–13 ngày, không cắt phạm vi), 1 PR. Cần `event-form` xong trước.

## Mục tiêu

Nghi thức buổi tối nhanh như xếp giấy note (PRD mục tiêu 1: dưới 5 phút):
chọn event và dùng phím tắt, kéo để dời giờ/ngày, kéo mép dưới để đổi thời
lượng, `Ctrl+D` / `Alt`+kéo để nhân bản, click-kéo vào ô trống để tạo, và thấy
cảnh báo khi travel time chồng lên event trước. Mọi thao tác ghi ngay (lạc
quan), lỗi thì hoàn tác và báo.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| INT-1: chọn bằng click, phím `Enter` / `Delete` / `Esc` / `N` / `Ctrl+D`, gợi ý phím tắt | Chọn nhiều event, copy/paste qua clipboard |
| INT-2: kéo dời giờ và ngày (tuần) trong lưới có giờ, snap 15 phút, tự cuộn ở mép | Kéo event cả ngày; kéo giữa dải cả ngày và lưới giờ (Q2) |
| INT-3: kéo mép dưới đổi thời lượng | Kéo mép trên |
| INT-4: `Ctrl+D` nhân bản tại chỗ, bản copy được chọn | Undo nhiều bước (`Ctrl+Z`) (Q4) |
| INT-5: `Alt` + kéo để copy | Kéo giữa hai cửa sổ |
| INT-6: click-kéo ô trống → form với khoảng giờ | Tạo không qua form (gõ tiêu đề tại chỗ) |
| TRV-3: cảnh báo travel chồng event trước | Gợi ý tự dời event (đi ngược nguyên tắc PRD) |
| Nút "Nhân bản" trong popover | |

## Bối cảnh

- **Đã có**: lưới canvas với hit-test (`ui/grid/model.rs`: `hit`, `timed_rects`), `OccKey`,
  `selected`, popover; `PendingWrites` + `write_driver` (lạc quan, commit,
  rollback); `save()` với `SaveOp::Edit { target, change }` (`Timing` mới) và
  `SaveOp::Duplicate { calendar, from, timing }` (gọi `ical::duplicate()`); REC-2 tạo override khi sửa một lần;
  banner nổi `Notice`; `KeybindingHint` trong kit; form tạo/sửa, dialog xoá.
- **Design**: `docs/images/designs/`: `INT · chọn event · light.png`/`· dark.png`,
  `INT · kéo dời.png`, `INT · kéo mép dưới.png`, `INT · Ctrl+D nhân bản.png`,
  `INT · Alt + kéo.png`, `INT · kéo vào ô trống.png`, `Lưu thất bại.png`,
  `UI-2 Week view · light.png` (cảnh báo travel T5 + tooltip).
  Brief 6.7: chip gốc mờ 40% ở chỗ cũ, bóng xem trước snap 15 phút, nhãn nổi
  "14:15 – 15:15", dải travel đi theo chip; resize có nhãn thời lượng "1 giờ
  30"; `Ctrl+D`: bản copy chồng đúng chỗ, bản copy được chọn; `Alt`+kéo: chip
  gốc giữ nguyên, con trỏ có dấu "+"; vùng chọn `bgColor-accent-muted` + viền
  accent + nhãn "10:00 – 11:30".
- **Quyết định đã chốt** (FEATURES Q1, Q2): `Ctrl+D` đặt bản copy cùng giờ cùng
  ngày, chọn sẵn để kéo; click-kéo ô trống mở form với giờ đã chọn.

### Cập nhật sau event-form (2026-12-08)

`event-form` (PR #27) đã merge. Điểm của code thật ảnh hưởng PRP này (các mục
Thiết kế bên dưới đọc **cùng** bảng này; chỗ khác nhau thì bảng này thắng):

| # | Code hiện có | Ảnh hưởng tới `planning-interactions` |
|---|---|---|
| X1 | Hit-test ở `ui/grid/model.rs` (`hit`, `timed_rects`, `chip_rect`), không có `hit.rs`. `GridMsg` chỉ có `Select(Option<(usize, Rectangle)>)`, `ExpandAllDay`, `CollapseAllDay`; chỉ số `usize` trỏ vào `m.events` và đổi sau mỗi `rebuild()` | Canvas chỉ gửi sự kiện thô đã quy về lưới: `GridMsg::Press { point, alt, ctrl }`, `Drag(point)`, `Release(point)` (point = ngày + phút, toạ độ nội dung). **State của máy trạng thái nằm trong `MainState.gesture`**, không trong `canvas::State`, vì `Esc` (bàn phím), tự cuộn (frames) và `rebuild()` đều cần đọc/sửa nó. Gesture giữ `OccKey`, không giữ chỉ số. Canvas chỉ gửi `Drag` khi gesture khác `Idle` (không tạo message mỗi lần di chuột) |
| X2 | Canvas nằm trong `scrollable`; iced 0.14 đã cộng độ cuộn vào toạ độ con trỏ trước khi đưa cho canvas, và khi con trỏ ra ngoài vùng cuộn vẫn gửi sự kiện với con trỏ "levitating" (`cursor.land().position()` còn dùng được). `m.scroll_y` đã có qua `on_scroll`; `iced::widget::operation::scroll_by` có sẵn | Spike S1 coi như đã trả lời: toạ độ nội dung dùng thẳng, không cần cộng `scroll_y`. Tự cuộn = `scroll_by(SCROLL_ID, ±8px)` mỗi frame khi con trỏ cách mép **vùng nhìn thấy** (`scroll_y` .. `scroll_y + chiều cao viewport`) < 32px. Nhả chuột ngoài lưới = thả ở vị trí preview cuối |
| X3 | `Message::Scrolled` đóng popover **và bỏ chọn** khi đang có popover | Kéo bắt đầu thì đóng popover trước, nên tự cuộn không làm mất chọn. Giữ nguyên hành vi cũ khi không kéo |
| X4 | `SaveOp::Duplicate { calendar, from: Target, timing }` đã có (`prepare` gọi `ical::duplicate`, bỏ `RRULE/RDATE/EXDATE/RECURRENCE-ID/ORGANIZER/ATTENDEE`, UID mới) | INT-4/INT-5 dùng `SaveOp::Duplicate`, **không** dựng `SaveOp::Create`. `timing` = giờ của lần đó (Ctrl+D) hoặc vị trí thả (Alt+kéo) |
| X5 | **Lỗi sẵn có (phải sửa trước INT-4):** `Writes::begin` đưa `current` (event **nguồn**) vào `pending.begin(id, current, after)`; với `Duplicate` thì `after.href` khác nguồn nên `PendingWrites` coi như `MOVE` và **ẩn event nguồn** cho tới khi ghi xong. Thêm nữa, kết quả `Conflict { fresh: None }` của một create làm `finish` gọi `sync.remove(nguồn)`, xoá nhầm event gốc khỏi cache. Nhánh "thiếu ETag → `save_op`" cũng chặn lạc quan dù `Duplicate` không cần ETag của nguồn | `Writes::begin`: với `Kind::Create` truyền `before = None` vào `PendingWrites`, luôn đi `prepare` (không cần ETag nguồn), `Job.before = None` (nguồn chỉ dùng cho `prepare` và "Thử lại"). Test: nhân bản thì nguồn vẫn hiện; create bị `412` không xoá nguồn |
| X6 | `Origin` chỉ có `Form` / `Quick`. `Reaction::Done` của `Quick` bị bỏ qua (không chọn event). Lỗi `Quick` đã có notice "Không lưu được. Đã hoàn tác." + "Thử lại" (`m.retry`), xung đột `Quick` đã có notice "Event vừa đổi trên thiết bị khác. Đã tải bản mới." | Kéo/resize/nhân bản dùng `Origin::Quick` (không thêm origin mới). Bản copy được chọn **ngay khi bắt đầu** (key = `prepared.after.href`, lạc quan); lỗi thì `rebuild()` tự bỏ chọn vì key biến mất. "Thử lại" dùng lại `m.retry` (op + ảnh chụp cũ); nếu ảnh chụp đã cũ thì server trả `412` → notice xung đột, an toàn |
| X7 | Hàng đợi `WriteQueue` có trong core nhưng **chưa được nối** vào `write_driver`; `edit_blocker` trả "Đang lưu…" khi href đang có ghi | Xem **Q6**. Đề xuất: không cho bắt đầu kéo/resize/`Ctrl+D` trên event đang lưu (con trỏ `Progress`, giống nút Sửa đang tắt); một lần ghi thường < 1 giây. R3 (xếp hàng) chuyển ra ngoài phạm vi |
| X8 | `MainState::edit_blocker(&OccKey)` gom: ngoại tuyến, sai mật khẩu, chưa tải lịch, đang lưu, chuỗi có `RANGE=THISANDFUTURE`. safe-write Q5: `zone.fallback` (không biết múi giờ PC) thì **không** cho đổi giờ / tạo | Điều kiện bắt đầu kéo, resize, `Ctrl+D`, `Alt`+kéo = `edit_blocker(key).is_none() && !zone.fallback`; tạo bằng kéo = `write_blocker(m).is_none() && !zone.fallback` (như nút "Tạo"). Con trỏ `NotAllowed`; tooltip canvas lấy đúng chuỗi lý do |
| X9 | `FocusStop::ALL` = Gear, Prev, Today, Next, Day, Week, Create, Refresh; **không** có điểm dừng cho lưới (PRP ghi nhầm là đã có) | Thêm `FocusStop::Grid` sau `Refresh`. `Tab` vào lưới chọn event đầu tiên của vùng đang xem (theo `start`), các `Tab` sau đi theo Q3, hết thì sang `Gear` (vòng). Popover không mở khi chọn bằng `Tab` (chỉ viền focus + thanh gợi ý), `Enter` mở form sửa |
| X10 | Phím: `keyboard::listen()` chỉ nhận phím **chưa bị widget bắt**, nên ô nhập đang focus tự nuốt chữ/`Delete`/`Backspace`. Đã dùng: `Enter`/`Space` = `Activate` (bấm điểm dừng đang có viền), `d`/`w`/`t` = Ngày/Tuần/Hôm nay, `Ctrl+R`, mũi tên trái/phải = tuần trước/sau. `update()` chặn `Grid`/`Create`/... khi form hoặc dialog mở | Thêm `Delete`, `Backspace`, `n`, `Ctrl+D` (không đụng `d` = Ngày). `Enter`: nếu một điểm dừng header đang có viền thì giữ hành vi cũ, ngược lại có event chọn thì mở form sửa. `N` = `Message::Create` (đã tính "mốc 15 phút kế tiếp", mục 2 không cần code mới). Thêm các message mới vào danh sách bị chặn khi modal mở |
| X11 | `open_create()` tự chọn ngày/giờ; `FormState::create(start, calendar, all_day)` chỉ nhận giờ bắt đầu (form tự đặt 1 giờ) | INT-6 cần thêm `FormState::create_range(start, end, calendar)` (hoặc tham số `end`); dùng chung cho double-click (Q5) |
| X12 | Đổi wall-clock → UTC: `FormWhen::to_timing(&Tz)` trả `None` khi giờ rơi vào khe DST | `Drop` → `FormWhen::Timed { start, end }.to_timing(tz)`; `None` thì huỷ thả + notice "Giờ này không tồn tại do đổi giờ mùa hè" (owner không có DST, chỉ là lưới an toàn) |
| X13 | `event_popover::Actions { edit, delete, reason }` | Thêm `duplicate: Option<M>`; nút "Nhân bản" tắt theo cùng `reason` |
| X14 | `mouse::Interaction` của iced 0.14 có `Grab`, `Grabbing`, `Copy`, `ResizingVertically`, `NotAllowed`, `Progress` | INT-5 dùng con trỏ `Copy` thật, không cần vẽ icon `plus` thay thế (vẫn vẽ "+" cạnh nhãn nổi như design) |

## Thiết kế

### 1. Máy trạng thái tương tác (thuần, `ui/grid/interaction.rs`)

Không phụ thuộc iced để test được: nhận sự kiện chuột đã quy về toạ độ lưới
(ngày, phút, cờ `alt`), trả state mới + `Effect`.

```rust
enum Gesture {
    Idle,
    Pressed { target: PressTarget, at: GridPoint },            // chưa vượt ngưỡng
    Moving { key, grab_offset_min: i32, preview: Span, copy: bool },
    Resizing { key, preview_end: Minute },
    Creating { day: NaiveDate, anchor: Minute, current: Minute },
}
enum PressTarget { Chip(OccKey), BottomEdge(OccKey), Empty(NaiveDate, Minute) }
enum Effect { None, Select(OccKey), Deselect, OpenPopover(OccKey),
              Commit(Drop), OpenCreateForm(Span), AutoScroll(f32) }
```

- **Ngưỡng 4px** trước khi thành kéo; nhả trước ngưỡng = click (chọn + popover
  như hiện tại; click ô trống = bỏ chọn, đóng popover).
- **Snap** (12px = 15 phút): giờ bắt đầu mới (= vị trí con trỏ − chỗ nắm)
  làm tròn về mốc :00/:15/:30/:45 gần nhất, nên event lệch như 09:10 kéo đi
  sẽ về mốc tròn. Phương án khác (giữ độ lệch, bước 15 từ giờ gốc: 09:10 →
  09:25) ở Q1.
- **Kẹp**: bắt đầu ≥ 00:00 của ngày thả, kết thúc có thể qua nửa đêm (event
  23:00–01:00 vẫn dời được); thời lượng tối thiểu 15 phút khi resize.
- **`Esc`** khi đang kéo: huỷ, chip về chỗ cũ, không ghi.
- **Thả tại chỗ cũ** (cùng giờ cùng ngày): không ghi gì.
- Kết quả thả: `Drop { key, new_start, new_end, copy }` (instant UTC theo múi
  giờ PC, giữ ngày đích theo cột).

### 2. INT-1: chọn và phím tắt

- Click chip: chọn (focus ring 2px) + popover. Lưới giữ "focus bàn phím" khi có
  event được chọn (FocusChain đã có điểm dừng cho lưới).
- Thanh gợi ý phím tắt ở góc dưới phải vùng lưới khi có chọn (theo
  `INT · chọn event · *.png`): `Enter` Sửa · `Delete` Xoá · `Ctrl D` Nhân bản ·
  `Esc` Bỏ chọn (KeybindingHint).
- Phím (chỉ khi không có Dialog/menu mở và focus không ở ô nhập):

  | Phím | Việc |
  |---|---|
  | `Enter` | Mở form sửa event đang chọn |
  | `Delete` / `Backspace` | Mở dialog xác nhận xoá (UI-8) |
  | `Esc` | Đóng popover, rồi bỏ chọn |
  | `N` | Form tạo: giờ = giờ tròn 15 phút kế tiếp của ngày đang chọn/hôm nay |
  | `Ctrl+D` | INT-4 |
  | `Tab` / `Shift+Tab` khi lưới có focus | Chọn event kế tiếp/trước theo thời gian (Q3). **Không bẫy bàn phím**: ở event cuối, `Tab` thoát lưới sang điểm dừng kế tiếp của `FocusChain` (vòng về sidebar); ở event đầu, `Shift+Tab` thoát về điểm dừng trước (nút Làm mới). Lưới không có event chọn → `Tab` đi qua như một điểm dừng thường. `Esc` bỏ chọn rồi `Tab` cũng đi tiếp |

### 3. INT-2: kéo dời

- Bắt đầu: `Pressed(Chip)` + vượt ngưỡng → `Moving`. Popover đóng.
- **Vẽ** (canvas, lớp trên cùng, không cache): chip gốc 40% opacity ở chỗ cũ;
  bóng xem trước đầy đủ (nền tint + shadow nhẹ từ kit) ở chỗ mới, rộng cả cột
  ngày (không chia cột chồng trong lúc kéo); **dải travel đi theo**; nhãn nổi
  nền `bgColor-emphasis` chữ `fgColor-onEmphasis` "14:15 – 15:15" ngay trên
  bóng. Con trỏ `Grabbing`.
- **Qua ngày** (week view): cột dưới con trỏ là ngày đích; day view chỉ dời giờ.
- **Tự cuộn**: con trỏ cách mép trên/dưới vùng cuộn < 32px → cuộn 8px mỗi frame
  (subscription `window::frames()` chỉ khi đang kéo ở mép; dùng
  `scrollable::scroll_by`). Spike S1: lấy được vị trí cuộn hiện tại để quy toạ
  độ đúng khi đang cuộn.
- **Thả**: `Timing::Timed { start, end }` → `SaveOp::Edit`:
  - Event thường: `Target::Master`.
  - Một lần trong chuỗi: `Target::Occurrence(rid)` (REC-2), không hỏi lại;
    banner nổi "Đã dời lần này. Các lần khác giữ nguyên." 4 giây để owner yên tâm.
  - Ghi **lạc quan, không chờ**: chip đứng ngay ở chỗ mới (`PendingWrites`).
  - Lỗi → chip về chỗ cũ + banner nổi "Không lưu được. Đã hoàn tác." +
    "Thử lại" (thử lại = gửi lại cùng `Drop` trên bản mới nhất).
  - Xung đột → chip về theo bản server + banner nổi "Event vừa đổi trên thiết
    bị khác. Đã tải bản mới." (không áp lại tự động; owner kéo lại nếu muốn).
- Kéo tiếp cùng event khi lần trước chưa xong: được, `PendingWrites` xếp hàng
  (safe-write mục 7), preview đi từ bản lạc quan.
- Event đang `Offline`/`AuthFailed`: không cho bắt đầu kéo (con trỏ
  `NotAllowed`, tooltip "Đang ngoại tuyến").

### 4. INT-3: kéo mép dưới

- Vùng nắm: 6px cuối chip (chip ≥ 30 phút; chip 15 phút: 4px), con trỏ
  `ResizingVertically` khi hover.
- Kéo: chỉ đổi kết thúc, snap 15 phút, tối thiểu 15 phút, không đổi ngày bắt
  đầu (kéo quá nửa đêm vẫn được, kết thúc sang ngày sau).
- Nhãn nổi: thời lượng "1 giờ 30" + giờ kết thúc (theo
  `INT · kéo mép dưới.png`). Dùng `format_duration_vi`.
- Thả → như INT-2 với `Timing { start cũ, end mới }`.

### 5. INT-4: `Ctrl+D` nhân bản

- Event đang chọn → `duplicate(source, target, timing = cùng giờ)` →
  `SaveOp::Create` vào **cùng lịch**.
- Lạc quan: bản copy hiện ngay; layout CORE-3 đặt hai chip cạnh nhau (2 cột),
  thấy rõ có 2 chip (khớp ý "lệch nhẹ" của design). Bản copy được **chọn sẵn**
  (key = href mới), nên owner kéo đi ngay.
- Bản copy của một lần trong chuỗi = event thường, không lặp, giờ của lần đó.
- Giữ: tiêu đề, thời lượng, lịch, địa điểm (kể cả bản đồ Apple), travel, ghi
  chú, nhắc nhở; UID mới (PRD R5).
- Lỗi tạo → bản copy biến mất + banner nổi "Không tạo được bản sao." + "Thử lại".
- Popover: nút "Nhân bản" (`copy`) với KeybindingHint `Ctrl D`.

### 6. INT-5: `Alt` + kéo để copy

- Giống INT-2 nhưng `copy = true`: chip gốc **giữ nguyên độ đậm**, bóng xem
  trước có dấu "+" (con trỏ `Copy` nếu iced 0.14 có; không thì vẽ icon `plus`
  nhỏ cạnh nhãn nổi).
- Trạng thái `Alt` đọc lúc **thả** (nhấn/nhả `Alt` giữa chừng đổi chế độ, cập
  nhật preview theo `ModifiersChanged`).
- Thả → `duplicate(..., timing = vị trí thả)` → `SaveOp::Create`; bản copy được
  chọn.
- Rủi ro Windows: nhấn rồi nhả `Alt` một mình có thể kích hoạt menu hệ thống
  của cửa sổ. Kiểm tay (S2); nếu bị, đề xuất thêm `Ctrl`+kéo làm phím thay thế.

### 7. INT-6: click-kéo vào ô trống

- `Pressed(Empty)` + vượt ngưỡng → `Creating`: vùng chọn từ mốc 15 phút chứa
  điểm nhấn tới mốc 15 phút ở con trỏ (kéo lên cũng được), **cùng một ngày**.
  Nền `bgColor-accent-muted`, viền 1px `borderColor-accent-emphasis`, nhãn
  "10:00 – 11:30" (theo `INT · kéo vào ô trống.png`).
- Thả → mở form Tạo với ngày/giờ đó; vùng chọn còn hiện tới khi form đóng.
- Double-click ô trống → form Tạo với khoảng 1 giờ từ mốc 15 phút đó (rẻ, quen
  tay). Q5.
- Blankslate "Tuần này chưa có gì" thêm dòng "Kéo vào lưới để tạo event."

### 8. TRV-3: cảnh báo travel chồng

- Hàm thuần `dayflow-core::layout::travel_conflicts(items) -> Vec<(OccKey, OccKey)>`:
  với mỗi event có giờ và có travel, event **trước** là event có giờ khác (lịch
  đang hiện, không phải cả ngày, không phải chính nó) mà `end > start − travel`
  và `start < start_của_mình`; chọn cái kết thúc muộn nhất. Tính trên cả ngày
  trước nếu travel vượt qua 00:00.
- Vẽ: dải travel đổi sang nền `bgColor-attention-muted`, viền nét đứt
  `borderColor-attention-emphasis`, icon `alert` + nhãn `fgColor-attention`
  (theo T5 trong `UI-2 Week view · light.png`).
- Hover dải cảnh báo → tooltip "Thời gian di chuyển chồng lên “Ăn trưa với
  An”" (vẽ trong canvas bằng màu tooltip của kit, vì dải là canvas).
- Tính lại cùng lúc với layout (mỗi lần dữ liệu đổi, kể cả preview khi kéo:
  bóng xem trước cũng đổi màu nếu vị trí mới gây chồng, để owner thấy trước khi thả).
- Plan mode (PLAN-1) dùng lại để đếm "1 cảnh báo di chuyển".

## Các bước triển khai

0. Sửa `Writes::begin` cho `Duplicate` (X5) + test.
1. `interaction.rs` máy trạng thái + test (không UI).
2. INT-1: chọn, phím, gợi ý phím tắt; nút Nhân bản trong popover.
3. INT-2 + vẽ preview + tự cuộn (spike S1); INT-3.
4. INT-4, INT-5 (spike S2 phím Alt trên Windows).
5. INT-6.
6. TRV-3 (`travel_conflicts` + vẽ + tooltip).
7. Đo: một buổi lên kế hoạch thật bằng Dayflow (mục tiêu < 5 phút); ghi kết
   quả vào PRP. Screenshot vào `docs/images/planning/`; `CLAUDE.md`, PRP → done.

## Kiểm thử

### Unit

- Máy trạng thái: click < ngưỡng = chọn; kéo dời snap về mốc 15 phút;
  qua ngày; kẹp 00:00; qua nửa đêm; `Esc` huỷ; thả tại chỗ = không ghi; resize
  tối thiểu 15 phút; `Alt` đổi giữa chừng; tạo kéo lên/xuống; event qua nửa
  đêm nắm ở phần ngày sau vẫn tính đúng độ lệch.
- `Drop` → `SaveOp`: event thường → `Target::Master`; một lần trong chuỗi →
  `Target::Occurrence`; copy → `Create` với UID mới, cùng lịch.
- `travel_conflicts`: không chồng; chồng 1 phút; event trước là cả ngày (bỏ
  qua); hai event trước (chọn cái kết thúc muộn); lịch ẩn (bỏ qua); travel qua
  00:00; tự chồng chính mình (bỏ qua).
- Hit-test mép dưới vs thân chip (chip 15 phút).
- Phím (P1, P2): `Tab` ở event cuối thoát lưới, `Shift+Tab` ở event đầu thoát
  ngược; `Delete`/`Backspace`/`Enter`/`N` **không** bị bắt khi focus ở ô nhập
  (form, Setup) hoặc khi Dialog/menu đang mở; không có event chọn thì
  `Delete`/`Backspace` không làm gì.
- `write_driver` lạc quan: thả → hiện ngay; lỗi → về chỗ cũ + notice; xung đột
  → bản server + notice khác.

### Thủ công (owner, Windows, lịch thật)

- [ ] Kéo một event sang ngày mai 14:15 → iPhone đúng giờ, travel/bản đồ còn.
- [ ] Kéo một lần của chuỗi Work → chỉ lần đó dời trên iPhone.
- [ ] Kéo mép dưới thành 1 giờ 30 → iPhone đúng.
- [ ] `Ctrl+D` rồi kéo bản copy sang ngày khác → iPhone có 2 event, cùng
      tiêu đề/địa điểm/travel.
- [ ] `Alt`+kéo → bản gốc còn, bản copy ở chỗ mới; menu cửa sổ không bật lên.
- [ ] Click-kéo 10:00–11:30 → form mở đúng giờ.
- [ ] Đặt travel 1 giờ cho event sát event trước → dải vàng + tooltip.
- [ ] Rút mạng rồi kéo: không kéo được (ngoại tuyến), không mất dữ liệu.
- [ ] Kéo gần mép dưới lưới → tự cuộn mượt; CPU về ~0 khi thôi kéo.
- [ ] Một buổi tối xếp lịch ngày mai bằng Dayflow < 5 phút.

## Tiêu chí hoàn thành

- Checklist thủ công đạt; test xanh trên CI.
- Không có thao tác nào ghi mà không qua `save()`; mọi lỗi ghi đều hoàn tác
  trên màn hình và báo.

## Rủi ro / câu hỏi mở

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | Canvas trong `scrollable`: toạ độ khi tự cuộn lúc đang kéo (S1) | Đọc offset qua `scrollable::Viewport` (`on_scroll`), giữ trong state; test tay |
| R2 | `Alt` trên Windows kích hoạt menu cửa sổ (S2) | Kiểm sớm; dự phòng `Ctrl`+kéo |
| R3 | Ghi lạc quan nhanh liên tiếp trên cùng event | Theo Q6: chặn kéo khi event đang lưu (X7) |
| Q1 | **Owner chốt**: snap về mốc :00/:15/:30/:45 (09:10 → 09:15) hay theo bước 15 phút từ giờ gốc (09:10 → 09:25)? | Về mốc tròn: lịch gọn hơn, hợp nghi thức xếp việc |
| Q2 | **Owner chốt**: có cần kéo event cả ngày giữa các ngày, hoặc kéo giữa dải cả ngày và lưới giờ? | Chưa, để sau M4 (owner ít dùng event cả ngày) |
| Q3 | `Tab` trong lưới chọn event kế tiếp: cần không? | Có (rẻ, giúp dùng chỉ bàn phím) |
| Q4 | **Owner chốt**: cần `Ctrl+Z` hoàn tác lần kéo cuối không? | Để sau; banner nổi lỗi đã đủ cho an toàn dữ liệu |
| Q5 | Double-click ô trống để tạo nhanh 1 giờ? | Có |
| Q6 | **Owner chốt** (thêm 2026-12-08, X7): kéo tiếp một event khi lần ghi trước của nó chưa xong: xếp hàng (`WriteQueue`) hay chặn tới khi lưu xong? | Chặn (con trỏ chờ, < 1 giây); xếp hàng để sau nếu thấy vướng |
| Q7 | **Owner chốt** (thêm 2026-12-08, R2): bật luôn `Ctrl`+kéo làm phím copy song song với `Alt`+kéo, khỏi chờ spike S2? | Có, bật cả hai |

## Kết quả triển khai (2026-12-08)

Code theo bảng X1–X14 và Q1–Q7 mặc định. Tóm tắt:

| Phần | Ở đâu |
|---|---|
| Máy trạng thái thuần (`Gesture`, `Outcome`, snap, `create_range`) | `ui/grid/interaction.rs` (13 test) |
| Hit-test mép dưới, `grid_point`, `span_rects` | `ui/grid/model.rs` (+3 test) |
| Canvas: `Press`/`Drag`/`Release`, double-click, preview, chip gốc mờ, nhãn nổi, vùng tạo, tooltip | `ui/grid/mod.rs`, `ui/grid/paint.rs` |
| Nối vào app: ghi lạc quan (`Origin::Quick`), `Ctrl+D`, Tab trong lưới, tự cuộn | `app/drag.rs`, test tích hợp `app/tests.rs` (11 test) |
| X5: nhân bản không ẩn/xoá event gốc | `write_driver.rs` (+2 test) |
| TRV-3 `travel_conflicts` | `dayflow-core/src/layout.rs` (+1 test nhiều ca) |
| Phím `Delete`/`Backspace`, `N`, `Ctrl+D`, `Enter`, `Esc`, thanh gợi ý | `app.rs`, `ui/shell.rs::shortcut_hint` |

Khác với mô tả ở trên (cố ý, nhỏ):

- Canvas tự nhớ "đang nhấn" (`BodyState.down`) thay vì đọc gesture của app:
  click nhanh gửi nhấn và nhả trong cùng một khung, trước khi view dựng lại
  (lỗi thấy khi chạy thật, đã sửa).
- Con trỏ `NotAllowed` + tooltip lý do chỉ hiện khi **thử kéo** event bị khoá
  (ngoại tuyến, không rõ múi giờ); hover bình thường vẫn là `Pointer` vì click
  vẫn mở popover. Event đang lưu: con trỏ `Progress`.
- `Esc` theo thứ tự: huỷ kéo → đóng popover (giữ chọn) → bỏ chọn → bỏ focus.
- Kéo mép dưới: preview giữ đúng cột của chip; nhãn "2 giờ 15 · 16:15".
- Bản copy (`Ctrl+D`, `Alt`/`Ctrl`+kéo) được chọn ngay khi bắt đầu ghi; lỗi
  thì biến mất kèm notice "Không tạo được bản sao." + "Thử lại".

Đã chạy headless với Radicale (Xvfb + lavapipe): kéo dời, kéo mép dưới, `Ctrl+D`,
`Alt`+kéo, click-kéo tạo, tự cuộn tới 23:15 – 00:15, tooltip cảnh báo travel;
server nhận đúng `DTSTART/DTEND` và `SEQUENCE`. Ảnh ở `docs/images/planning/`.

Chờ owner (Windows, lịch thật): checklist "Thủ công" ở trên, nhất là spike S2
(`Alt` một mình có bật menu cửa sổ không; nếu có thì dùng `Ctrl`+kéo) và đo
buổi xếp lịch < 5 phút.

