# PRP: Planning interactions (kéo thả, nhân bản, phím tắt)

Status: draft (chờ owner duyệt)
PRD ref: R3 (click-kéo tạo nhanh), R4 (kéo thả), R5 (nhân bản), R6 (cảnh báo travel chồng); user story 1–4
Features: INT-1, INT-2, INT-3, INT-4, INT-5, INT-6, TRV-3 (TRV-2 chuyển sang `event-form` nếu owner đồng ý, xem `event-form` Q1; nếu không thì làm ở đây theo mục 5 của PRP đó)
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

- **Đã có**: lưới canvas với bảng hit-test (`ui/grid/hit.rs`), `OccKey`,
  `selected`, popover; `PendingWrites` + `write_driver` (lạc quan, commit,
  rollback); `save()` với `SaveOp::Edit { target, change }` (`Timing` mới) và
  `SaveOp::Create` từ `duplicate()`; REC-2 tạo override khi sửa một lần;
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
| R3 | Ghi lạc quan nhanh liên tiếp trên cùng event | Hàng đợi 1 của `PendingWrites`; test |
| Q1 | **Owner chốt**: snap về mốc :00/:15/:30/:45 (09:10 → 09:15) hay theo bước 15 phút từ giờ gốc (09:10 → 09:25)? | Về mốc tròn: lịch gọn hơn, hợp nghi thức xếp việc |
| Q2 | **Owner chốt**: có cần kéo event cả ngày giữa các ngày, hoặc kéo giữa dải cả ngày và lưới giờ? | Chưa, để sau M4 (owner ít dùng event cả ngày) |
| Q3 | `Tab` trong lưới chọn event kế tiếp: cần không? | Có (rẻ, giúp dùng chỉ bàn phím) |
| Q4 | **Owner chốt**: cần `Ctrl+Z` hoàn tác lần kéo cuối không? | Để sau; banner nổi lỗi đã đủ cho an toàn dữ liệu |
| Q5 | Double-click ô trống để tạo nhanh 1 giờ? | Có |
