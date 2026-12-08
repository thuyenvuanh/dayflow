# PRP: Plan mode (hôm nay → ngày mai)

Status: implemented 2026-12-08 (chờ owner kiểm trên Windows, xem "Kết quả triển khai"). Approved 2026-12-08 (owner duyệt Q1–Q7 theo cột "Đề xuất"; Q5 = có làm). Đã rà lại theo code `planning-interactions` (PR #28) ngày 2026-12-08, xem "Cập nhật sau planning-interactions" (Y1–Y14, câu hỏi mới Q6–Q7). P1: làm sau khi M2–M4 xong và owner đã dùng thật một thời gian.
PRD ref: P1 "Plan mode"; user story 7; định vị "nghi thức lên kế hoạch buổi tối"
Features: PLAN-1, PLAN-2, PLAN-3, PLAN-4
Milestone: M5 (P1). Cỡ: ~1 tuần, 1 PR. Cần `planning-interactions` xong trước.

## Mục tiêu

Một màn hình riêng cho nghi thức buổi tối: nhìn lại **hôm nay** (chỉ xem) và
xếp **ngày mai** (lưới đầy đủ, mọi thao tác của M3–M4), không sidebar, ít
chrome. Kéo event từ hôm nay sang mai = nhân bản. Thấy ngay ngày mai đã xếp bao
nhiêu giờ, bao nhiêu thời gian di chuyển, có cảnh báo travel nào không.

Nguyên tắc PRD vẫn giữ: nhanh nhưng không thay owner suy nghĩ. Không tự chép
lịch hôm nay sang mai, không gợi ý xếp việc.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| PLAN-1: màn hình hai cột, vào bằng phím tắt / nút, thoát `Esc` / "Xong"; cột hôm nay thu gọn được | Ghi chú/nhật ký cuối ngày, đánh dấu việc đã xong |
| PLAN-2: kéo từ hôm nay sang mai = nhân bản | Kéo từ mai về hôm nay; dời event của hôm nay |
| PLAN-3: "Đã xếp 6 giờ 15 · Di chuyển 1 giờ", "1 cảnh báo di chuyển" | Thống kê theo tuần, biểu đồ |
| PLAN-4: chuyển "Ngày mai" / "3 ngày tới"; nhắc mở Plan mode giờ cố định (mặc định tắt) khi app đang mở | Toast Windows khi app đóng (cần P1-NOTIF + OPS-4) |

## Bối cảnh

- **Đã có sau M4**: lưới canvas (`ui/grid/`) với hit-test, máy trạng thái
  tương tác (kéo, resize, `Alt`+kéo copy, tạo bằng kéo), `duplicate()`,
  `travel_conflicts()`, `format_duration_vi`, form, popover, `PendingWrites`.
- **Design**: `docs/images/designs/PLAN-1 · light.png`, `PLAN-1 · dark.png`,
  `PLAN-1 · thu gọn Hôm nay.png`. Header: "Lên kế hoạch" + "Thứ Tư 9/12 →
  Thứ Năm 10/12", bên phải gợi ý "Kéo từ Hôm nay sang Ngày mai để nhân bản" và
  nút "Xong" kèm `Esc`. Cột trái ~360px "Hôm nay · Thứ Tư 9" / "Chỉ xem" + nút
  `chevron-left` thu gọn; thu gọn thành dải ~44px chữ dọc "Hôm nay · Thứ Tư 9"
  + `chevron-right`. Cột phải "Ngày mai · Thứ Năm 10", `calendar` + "Đã xếp 6
  giờ 15 · Di chuyển 1 giờ", bên phải `alert` "1 cảnh báo di chuyển". Đang kéo
  từ hôm nay: con trỏ có dấu "+", nhãn nổi giờ.
- Ghi chú: lưới hai cột **không đều nhau** và kéo **xuyên cột**, nên cần một
  canvas duy nhất cho cả hai cột (mục 2).

### Cập nhật sau planning-interactions (2026-12-08)

`planning-interactions` (PR #28) đã code. Điểm của code thật ảnh hưởng PRP này
(bảng này thắng khi khác các mục bên dưới):

| # | Code hiện có | Ảnh hưởng tới `plan-mode` |
|---|---|---|
| Y1 | Lưới chia cột bằng `Cols { width, ndays }` (`ui/grid/model.rs`): một cột giờ bên trái rồi `ndays` cột bằng nhau. Mọi hàm hình học (`chip_rect`, `travel_rect`, `grid_point`, `press_hit`, `span_rects`, `all_day_rects`) nhận `Cols` | Mục 2: tổng quát `Cols` thành danh sách cột `ColumnSpec { date, x, width, editable }` (+ vị trí cột giờ), giữ `Cols::uniform(width, ndays)` cho week/day view để test hiện có không đổi. Design PLAN-1 có **cột giờ riêng cho từng cột** (hôm nay và ngày mai đều có nhãn 07:00…), nên `ColumnSpec` cần cả `gutter_x` |
| Y2 | Máy trạng thái `ui/grid/interaction.rs`: `GridPoint { date, minute, x, y }`, `Gesture::press(target, at, anchor, lock, double)`; `lock` biến một lần kéo thành `Refused` | PLAN-2: thêm `GridPoint.editable` và cờ `copy_only` khi nhấn ở cột chỉ xem: kéo chip → `Moving { copy: true }` bất kể phím; thả vào cột chỉ xem → `Outcome::None`; mép dưới ở cột chỉ xem = thân chip; nhấn ô trống ở cột chỉ xem → `lock = "Chỉ xem"` (không tạo). Test thêm vào `interaction.rs` |
| Y3 | Copy = `SaveOp::Duplicate { calendar, from, timing }` (X4), bản copy được chọn ngay (`start_write`, `Origin::Quick`); X5 đã sửa nên nguồn không bị ẩn | Mục 4: dùng `SaveOp::Duplicate`, không phải `Create`. "Nhân bản sang mai" = `Duplicate` với `timing` = giờ đó + 1 ngày (`FormWhen::to_timing`) |
| Y4 | `event_popover::Actions { edit, delete, duplicate, reason }`; nhãn nút cố định "Nhân bản" | Popover ở cột hôm nay: `edit = None`, `delete = None`, `duplicate = Some(DuplicateTo(ngày mai))`; thêm trường nhãn (`duplicate_label`) để hiện "Nhân bản sang mai" |
| Y5 | `layout::travel_conflicts(items) -> Vec<(K, K)>` (TRV-3); `MainState.warnings`; `format_duration_vi` cho "6 giờ 15", "45 phút" | `day_summary` gọi `travel_conflicts` rồi đếm cặp có event bắt đầu trong ngày; tính trên `items` đã gồm bản lạc quan, và trên vị trí preview khi đang kéo (như `draw_preview` đang làm) |
| Y6 | Phím: `t`/`d`/`w`/`n`, `Ctrl+D`, `Ctrl+R`, `Delete`/`Backspace`, `Enter`, `Esc` (huỷ kéo → đóng popover → bỏ chọn → bỏ focus), mũi tên trái/phải = tuần trước/sau, `Tab` đi qua event (`FocusStop::Grid`) | `P` (Q1) còn trống. Trong Plan: `Esc` thêm một bậc cuối "thoát Plan" sau "bỏ chọn"; mũi tên trái/phải, `d`/`w`/`t` **tắt** (Plan không điều hướng tuần); `1`/`3`/`[` còn trống. Plan có `FocusChain` riêng (thu gọn, segmented, Xong, lưới) |
| Y7 | `Dayflow.mode` đã là theme (`Mode::Light/Dark`) | Đổi tên trong PRP: `MainState.plan: Option<PlanState>` thay cho `MainState.mode` |
| Y8 | `MainState.days` + `after_navigation()` → `sync.set_view(time_range(days))` + `rebuild()`; `layout::layout(items, days)` chạy trên ngày liên tiếp | Vào Plan: lưu `(anchor, view)` cũ, đặt `days = [hôm nay, mai(, +2, +3)]`, gọi đúng đường `set_view`. Không cần đường sync mới |
| Y9 | `Dayflow.today = today_in(tz)` (nửa đêm) dùng cho nút "Hôm nay" và đường "bây giờ" | Hàm thuần mới `plan_today(now, cutoff = 04:00)`; chỉ Plan dùng, week view giữ nửa đêm |
| Y10 | `Notices` tự tắt sau `TTL` 6 giây (giữ khi hover); một notice thay notice trước | Nhắc giờ (PLAN-4) **không** dùng notice (6 giây là dễ lỡ): dùng `Banner` Info dưới header, có "Mở" và nút đóng, tới khi owner bấm hoặc nửa đêm |
| Y11 | `UiState` có `#[serde(default)]` | Thêm `plan_today_collapsed: bool`, `plan_days: u8` (1 hoặc 3) vào `UiState`; `[plan] reminder` thành `AppConfig.plan: PlanConfig` cũng `#[serde(default)]`, nên file config cũ vẫn đọc được. Test round-trip |
| Y12 | Header canvas vẽ tên ngày + dải cả ngày cho cả lưới | Design PLAN-1 **không có dải cả ngày** (event cả ngày không thấy đâu). Xem **Q6** |
| Y13 | Khoá kéo: `drag_blocker` (ngoại tuyến, đang lưu, chuỗi `RANGE`, không rõ múi giờ), `MainState.locks` theo event | Dùng lại nguyên; cột hôm nay thêm lý do "Chỉ xem" chỉ cho dời/resize, còn copy vẫn theo `drag_blocker` |
| Y14 | Kéo copy hiện preview cùng ngày với con trỏ; vị trí bắt đầu = con trỏ − chỗ nắm | Mục 4 "mặc định cùng giờ ở ngày đích" là tự nhiên: kéo ngang sang cột mai giữ nguyên giờ, không cần code riêng |

## Thiết kế

### 1. Vào / ra

- `MainState.mode: Calendar | Plan(PlanState)`. Vào bằng phím `P` (Q1) hoặc
  nút trong header ("Lên kế hoạch", icon `calendar`, cạnh "Tạo"). Ra bằng
  `Esc` (khi không có popover/form/menu mở) hoặc "Xong"; quay lại đúng view và
  tuần trước đó.
- Ẩn sidebar và header thường; banner trạng thái (ngoại tuyến, lỗi đăng nhập)
  vẫn hiện dưới header Plan, vì ghi vẫn bị khoá khi ngoại tuyến.
- **"Hôm nay" là ngày nào**: ngày theo giờ PC, nhưng trước 04:00 vẫn tính là
  hôm trước (lên kế hoạch lúc 00:30 vẫn là "tối nay → mai"). Q2.
- Khoảng sync: `set_view(hôm nay 00:00 → ngày cuối 24:00)`.

### 2. Lưới nhiều cột không đều (refactor nhỏ trong `ui/grid/`)

Tổng quát hoá `Program` của week view từ "N ngày chia đều" thành danh sách
`ColumnSpec { date, width: Length, editable: bool, role: Today | Plan }`. Week
view = 7 cột đều, `editable = true`; day view = 1 cột; Plan = hôm nay
(`editable = false`, 360px) + 1 hoặc 3 cột kế hoạch (chia phần còn lại). Hit-test
và máy trạng thái nhận `ColumnSpec` để biết cột nào được thả/sửa.

Cột hôm nay thu gọn: không vẽ lưới (widget dải dọc riêng), canvas chỉ còn cột
kế hoạch; không kéo được từ hôm nay.

### 3. PLAN-1: cột hôm nay (chỉ xem)

- Chip vẽ như week view (gồm travel, cảnh báo, đường "bây giờ"). Click → popover
  chỉ có nút "Nhân bản sang mai" (thay Sửa/Xoá), để giữ "chỉ xem".
- Không resize, không tạo bằng kéo, không dời trong cột hôm nay.
- Cuộn: hai cột dùng **chung một thanh cuộn** (cùng canvas), cuộn tới 1 giờ
  trước event đầu tiên của ngày mai (hoặc 08:00 nếu ngày mai trống).
- Trạng thái thu gọn nhớ trong `[ui] plan_today_collapsed` (CFG-3).

### 4. PLAN-2: kéo hôm nay → mai = nhân bản

- Bắt đầu kéo một chip ở cột hôm nay → luôn là `Moving { copy: true }` (không
  cần `Alt`), con trỏ copy / dấu "+", chip gốc giữ nguyên.
- Thả vào cột kế hoạch → `duplicate(source, target, timing = vị trí thả)` →
  `SaveOp::Create` cùng lịch; bản copy được chọn. Thả lại vào cột hôm nay hoặc
  ra ngoài → huỷ.
- Mặc định vị trí xem trước = **cùng giờ** ở ngày đích (owner thường lặp lại
  việc cùng giờ), rồi đi theo con trỏ với snap 15 phút.
- "Nhân bản sang mai" trong popover = như thả cùng giờ vào ngày mai.
- Bản copy của một lần trong chuỗi = event thường (như INT-4).

### 5. PLAN-3: tổng của ngày kế hoạch

Hàm thuần `day_summary(items, day) -> DaySummary { scheduled, travel, travel_warnings }`
trong `dayflow-core::layout`:

- `scheduled` = **hợp** các khoảng `[start, end)` của event có giờ trong ngày
  (lịch đang hiện, cắt theo ngày), nên hai event chồng nhau không bị cộng đôi.
  Không tính event cả ngày, không tính travel. Q3.
- `travel` = tổng travel của các event bắt đầu trong ngày.
- `travel_warnings` = số cặp từ `travel_conflicts` (TRV-3) trong ngày.
- Hiển thị: `calendar` + "Đã xếp 6 giờ 15 · Di chuyển 1 giờ" (bỏ phần di chuyển
  khi bằng 0; "Chưa xếp gì" khi trống). Cảnh báo: `alert` + "1 cảnh báo di
  chuyển" (`fgColor-attention`), click → cuộn tới dải cảnh báo đầu tiên và
  nháy viền 1 lần.
- Cập nhật ngay theo bản lạc quan (kể cả khi đang kéo: tính trên vị trí xem trước).

### 6. PLAN-4: "3 ngày tới" và nhắc giờ cố định

- `SegmentedControl` nhỏ ở header Plan: "Ngày mai" | "3 ngày tới". 3 ngày: cột
  kế hoạch chia 3, mỗi cột có tổng riêng (PLAN-3). Nhớ lựa chọn trong `[ui]`.
- Nhắc mở Plan mode: `config.toml`

  ```toml
  [plan]
  reminder = "21:00"     # bỏ trống = tắt (mặc định)
  ```

  Khi app đang mở và tới giờ: banner nổi "Đến giờ lên kế hoạch cho ngày mai" +
  "Mở" (không tự mở, không âm thanh), một lần mỗi ngày. App đóng thì không nhắc
  (cần P1-NOTIF + tự chạy cùng Windows OPS-4, ngoài PRP này). Chưa có màn hình
  cài đặt: sửa bằng file (Q4).

### 7. Phím tắt trong Plan mode

`Esc` thoát (sau khi đóng popover/menu), `1`/`3` đổi "Ngày mai"/"3 ngày tới",
`[` thu gọn/mở cột hôm nay; mọi phím INT-1 (`Enter`, `Delete`, `N`, `Ctrl+D`)
hoạt động trên cột kế hoạch; `N` tạo ở ngày mai.

## Các bước triển khai

1. Refactor `ColumnSpec` trong `ui/grid/` (week/day view không đổi hình; kiểm
   bằng screenshot trước/sau).
2. `day_summary` + test.
3. Màn hình Plan: header, hai cột, thu gọn, vào/ra, phím.
4. PLAN-2 (kéo copy xuyên cột, popover "Nhân bản sang mai").
5. PLAN-4 (3 ngày, nhắc giờ).
6. Screenshot light/dark (so với 3 ảnh PLAN-1); `CLAUDE.md`, PRP → done.

## Kiểm thử

### Unit

- `day_summary`: trống; 2 event rời; 2 event chồng (hợp); event qua nửa đêm (cắt
  theo ngày); event cả ngày (bỏ); lịch ẩn (bỏ); travel cộng; cảnh báo đếm.
- "Hôm nay" trước/sau 04:00.
- Máy trạng thái với `ColumnSpec`: kéo từ cột không sửa được luôn là copy; thả
  vào cột không sửa được = huỷ; resize/tạo bị chặn ở cột hôm nay.
- Định dạng "6 giờ 15", "45 phút", "Chưa xếp gì".
- Nhắc giờ: đúng một lần mỗi ngày, tắt khi trống, giờ sai định dạng → bỏ qua + log.

### Thủ công (owner, một tuần dùng thật)

- [ ] Mở Plan mode buổi tối, kéo 3 việc từ hôm nay sang mai, chỉnh giờ, thêm 1
      event mới: dưới 5 phút; iPhone thấy đủ.
- [ ] Tổng "Đã xếp" và "Di chuyển" khớp tính tay.
- [ ] Thu gọn hôm nay, đóng app, mở lại Plan: vẫn thu gọn.
- [ ] 3 ngày tới: tổng từng cột đúng.
- [ ] Đặt `reminder`, để app mở: banner hiện đúng giờ, một lần.
- [ ] Ghi lại cảm nhận: Plan mode có thay được week view cho nghi thức tối không.

## Tiêu chí hoàn thành

- Checklist thủ công đạt; test xanh; week/day view không đổi hình sau refactor.
- PRD mục 6 "Sớm": owner lên kế hoạch bằng Dayflow ≥ 5/7 tối trong tuần đầu.

## Rủi ro / câu hỏi mở

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | Refactor lưới làm vỡ week view | Làm bước 1 riêng, so screenshot trước/sau |
| R2 | Canvas rất rộng (3 cột kế hoạch ở 1440px) chip quá rộng, khó đọc | Giới hạn bề rộng chữ trong chip; chip vẫn trải hết cột như design |
| Q1 | **Owner chốt**: phím vào Plan mode: `P`, `Ctrl+P`, hay `F2`? | `P` (một phím, không trùng `N`, `D`, `W`, `T`) |
| Q2 | **Owner chốt**: trước 04:00 vẫn tính là "hôm nay" cũ? Giờ ranh giới bao nhiêu? | Có, 04:00 |
| Q3 | **Owner chốt**: "Đã xếp" tính hợp các khoảng (event chồng không cộng đôi) hay cộng thẳng thời lượng? Có tính travel vào "Đã xếp" không? | Hợp các khoảng, không tính travel (đã có số riêng) |
| Q4 | Nhắc giờ cố định chỉ chỉnh bằng file config được không, hay cần màn hình cài đặt? | File config trước; màn hình cài đặt khi có thêm P1-DARK |
| Q5 | **Owner chốt**: sau khi dùng M4 một thời gian, Plan mode vẫn cần không, hay week view + phím tắt đã đủ? | Hỏi lại trước khi bắt đầu PRP này |
| Q6 | **Owner chốt** (thêm 2026-12-08, Y12): design PLAN-1 không có dải "Cả ngày". Event cả ngày (sinh nhật, nghỉ phép) của hôm nay/mai hiện ở đâu? | Một dải "Cả ngày" mỏng dưới tiêu đề mỗi cột (như week view, tối đa 2 hàng + "+N"); không tính vào "Đã xếp" |
| Q7 | **Owner chốt** (thêm 2026-12-08, Y10): nhắc giờ lên kế hoạch hiện bằng banner nằm yên tới khi bấm, thay vì notice tự tắt 6 giây? | Banner nằm yên |

## Kết quả triển khai (2026-12-08)

Code theo bảng Y1–Y14 và Q1–Q7 mặc định. Tóm tắt:

| Phần | Ở đâu |
|---|---|
| `plan_today` (ranh giới 04:00), `day_summary` (hợp khoảng, travel, cảnh báo), nhãn "Đã xếp…", `parse_reminder`/`reminder_due` | `dayflow-core/src/plan.rs` (6 test) |
| `[ui] plan_today_collapsed`, `plan_days`; `[plan] reminder` (không ghi ra file khi trống) | `dayflow-core/src/config.rs` (+1 test) |
| Lưới chia cột không đều: `Cols::plan` (cột "Hôm nay" 300px có cột giờ riêng), `editable`, `column_at`; dải cả ngày tách ở cột giờ thứ hai | `ui/grid/model.rs` (+2 test) |
| Cột chỉ xem trong máy trạng thái: kéo ra = copy, thả vào = huỷ, mép dưới = thân chip, ô trống = "Chỉ xem" | `ui/grid/interaction.rs` (+1 test) |
| Vào/ra, ngày, phím `P`/`1`/`3`/`[`/`Esc`, focus riêng, cuộn tới 1 giờ trước event đầu của mai, `Ctrl+D` hôm nay → mai, chặn Sửa/Xoá ở hôm nay, banner nhắc giờ | `app/plan.rs` (+2 test), test tích hợp `app/tests.rs` (+5 test) |
| Header Plan, tiêu đề cột + tổng (cập nhật theo preview khi kéo), dải "Hôm nay" thu gọn chữ dọc, banner nhắc | `ui/plan.rs` (+1 test) |
| Nút "Lên kế hoạch" ở header; popover "Nhân bản sang mai"; thanh gợi ý phím cho event chỉ xem | `ui/shell.rs`, `ui/event_popover.rs` |

Khác với mô tả ở trên (cố ý, nhỏ):

- Cột "Hôm nay" rộng **300px** (theo ảnh design 1440px), không phải 360px.
- "Đã xếp" chỉ tính lịch đang hiện (lịch bị ẩn ở sidebar không tính).
- Bấm "N cảnh báo di chuyển" cuộn tới dải travel đầu tiên; **chưa** nháy viền.
- `P` khi đang ở Plan = thoát (như "Xong"). Trong Plan: mũi tên trái/phải,
  `T`/`D`/`W` không làm gì. `N` tạo ở ngày mai 09:00.
- Event bắt đầu trước 00:00 ngày mai = "của hôm nay": popover chỉ có
  "Nhân bản sang mai", `Enter`/`Delete` bị bỏ qua, `Ctrl+D` copy sang mai cùng giờ.
- Nhắc giờ: kiểm mỗi phút và lúc mở app; banner Info dưới header tuần, có "Mở"
  và nút đóng, tự ẩn sau nửa đêm; đang ở Plan lúc tới giờ thì coi như đã nhắc.
  Giờ sai định dạng: bỏ qua và ghi log.
- Chưa chụp được bản dark: app chưa có công tắc theme (P1-DARK).

Đã chạy headless với Radicale (Xvfb + lavapipe): vào bằng `P` và nút banner,
"3 ngày tới", thu gọn/mở "Hôm nay", kéo từ hôm nay sang mai (tổng cập nhật
khi đang kéo), "Nhân bản sang mai" trong popover, `Esc` về đúng tuần; server
nhận đúng hai bản copy. Ảnh ở `docs/images/plan/`.

Chờ owner (Windows, lịch thật): checklist "Thủ công" ở trên (một tuần dùng thật).
