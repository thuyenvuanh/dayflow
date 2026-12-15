# PRP: Lịch tháng nhỏ ở sidebar (UI-12)

Status: implemented 2026-12-15 (chờ owner thử trên Windows). Approved 2026-12-15 (owner "okay": Q1–Q8 theo đề xuất)
PRD ref: R9, user story 8
Features: UI-12 (phụ thuộc UI-1, UI-10, KIT-*)
Milestone: sau M5. Cỡ: S–M, 1 PR.
Design: v4 của owner, `docs/design/v4/MiniCal*.dc.html` (`MiniCalSpec` = kích
thước, token, phím; `MiniWeek[Dark]`, `MiniDay`, `MiniNextMonth`,
`MiniCollapsed[Dark]`, `MiniSide200/360`, `MiniLow[Dark]`, `MiniCalStates`). Brief:
`docs/design-brief-minimonth.md`.

## Mục tiêu

Một lưới tháng thu nhỏ giữa tên app và danh sách "Lịch": click một ngày thì lưới
chính nhảy tới đó, và nhìn là biết tuần đang xem nằm ở đâu trong tháng. Chỉ để
**điều hướng**: không hiện event, không tải thêm dữ liệu.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Khối lịch nhỏ trong `shell::sidebar` (tiêu đề, ‹ ›, hàng thứ, lưới 6×7, nút thu gọn) | Chấm/gạch báo event, tô theo mật độ bận (cần tải cả tháng) |
| Click ngày → `anchor` (Ngày/Tuần giữ nguyên); ngày ngoài tháng → đổi cả tháng hiển thị | Chọn khoảng nhiều ngày, kéo thả event vào lịch nhỏ, số tuần, ngày lễ |
| Tô tuần (Tuần) / ô (Ngày) đang xem; chấm tròn hôm nay | Nút "Hôm nay" riêng, chọn năm |
| Thu gọn/mở, nhớ trong `[ui] mini_month_collapsed` | Thêm mục vào Cài đặt (có thể làm sau) |
| Bàn phím theo `MiniCalSpec` (Tab, mũi tên, Enter/Space, PageUp/PageDown) | |
| Plan mode: lịch nhỏ mờ 50%, không bấm được (Q2) | |
| Sidebar cuộn phần danh sách Lịch khi thấp | |

## Thiết kế

### Phần thuần (`dayflow-core`, `view.rs`)

Đã có `month_grid` (42 ngày, thứ Hai đầu) trong `ui/form/date_field.rs` cho
date picker UI-6. **Chuyển sang `dayflow_core::view`** để hai nơi dùng chung,
cùng với:

- `month_grid(month: NaiveDate) -> [NaiveDate; 42]`
- `step_month(day: NaiveDate, delta: i32) -> NaiveDate` (giữ cùng ngày trong
  tháng, 31 → ngày cuối tháng; PageUp/PageDown)
- `viewed_range(view, anchor) -> (NaiveDate, NaiveDate)` hoặc dùng
  `visible_days` để tô.

### Trạng thái (`MainState`, `app/mini_month.rs` mới)

- `mini_month: NaiveDate` (ngày 1 của tháng đang hiện). Đồng bộ lại về tháng của
  `anchor` **mỗi khi `anchor` đổi** (Prev/Next/Today/SetView/phím tắt/click ngày),
  trong `after_navigation()`. Bấm ‹ › lịch nhỏ chỉ đổi `mini_month`; phần tô
  không đổi và có thể ngoài tháng đang hiện (đúng spec).
- `mini_cursor: NaiveDate`: ô có focus phím. Lấy theo spec: ngày đang xem nếu nằm
  trong tháng, không thì hôm nay, không thì ngày 1. Mũi tên chỉ dời
  `mini_cursor` (ra khỏi 6 hàng thì `mini_month` đổi theo), **không** nhảy lưới
  chính (spec: tránh tải liên tục khi giữ phím). Enter/Space → chọn.
- Message: `MiniPick(NaiveDate)`, `MiniMonth(i32)`, `MiniCursor(Dir)`,
  `MiniToggle`. `MiniPick` = đặt `anchor`, `after_navigation()` (đường fetch
  sẵn có của Prev/Next; **không** thêm đường fetch mới).
- Qua 00:00: chấm "hôm nay" dời theo `self.today` (đã được cập nhật chỗ khác),
  ngày đang xem không đổi.
- Config: `UiState.mini_month_collapsed: bool`, `skip_serializing_if = Not::not`.

### UI (`ui/kit/mini_month.rs`, nối ở `ui/shell.rs`)

- Component kit thuần hiển thị (theo quy ước: màu/px chỉ trong `kit/`), nhận
  `MiniMonth { month, today, viewed: (from,to) hoặc 1 ngày, cursor, focused,
  collapsed, dimmed }` và các message. Tái dùng `icon_button`, `ring`, tooltip.
- Kích thước theo `MiniCalSpec`: khối rộng = sidebar − 32; cao cố định 244 (mở) /
  52 (thu gọn); tiêu đề 32 (16/24 semibold, 14/20 khi khối < 180); ‹ › 28×28; hàng
  thứ 24; ô 28 cao, cột chia đều 7; chấm hôm nay Ø24; bo 6; focus 2px vẽ vào
  trong. Đường kẻ `border_muted` + 12px trước nhãn "Lịch".
- Tô tuần: một khối liền bo 6 hai đầu hàng; ngày ngoài tháng vẫn được tô, chữ
  nhạt. Hôm nay đè lên nền tô.
- Vẽ bằng widget iced thường (`container`/`button` trong `row`/`column`, như
  `date_picker.rs`), không cần canvas; ô co theo bề rộng bằng `Length::FillPortion`.
- Sidebar: phần trên (brand + lịch nhỏ) cố định, **danh sách Lịch bọc
  `scrollable`** (spec: ở 640px còn ≈ 7 mục, từ mục 8 cuộn).
- Focus: thêm `FocusStop::MiniPrev`, `MiniNext`, `MiniGrid`, `MiniToggle` vào
  `MAIN` (đầu danh sách, trước `Theme`? Spec: sau tên app, trước danh sách Lịch,
  nên đặt trước `Theme`); lưới là một điểm dừng Tab. Plan mode: các stop này
  không vào `PLAN`.

## Các bước triển khai

1. Core: chuyển `month_grid`, thêm `step_month`, test; `date_field.rs` dùng lại.
2. Config `mini_month_collapsed` + test serde.
3. `app/mini_month.rs`: state, message, đồng bộ trong `after_navigation`, phím.
4. `kit/mini_month.rs` + nối `shell::sidebar` + `scrollable` cho danh sách Lịch;
   mục gallery (`--gallery`) cho light/dark và các trạng thái.
5. Focus chain, Plan mode mờ, headless screenshot so với `MiniWeek*`/`MiniSide*`.
6. Cập nhật CLAUDE.md (Status/Layout), FEATURES.md, PRP này → done.

## Kiểm thử

- Unit (core): `month_grid` (tháng bắt đầu Chủ nhật, tháng 28 ngày, tháng cần 6
  tuần, ranh giới năm), `step_month` (31 → 30/28/29, qua năm).
- Unit (app, `app/tests.rs`): `MiniPick` đặt `anchor` và giữ `view`; click ngày
  ngoài tháng đổi `mini_month`; ‹ › không đổi `anchor`; `anchor` đổi (Prev/Next,
  Today) kéo `mini_month` theo; mũi tên không đổi `anchor`, Enter thì đổi; Plan
  mode bỏ qua `MiniPick`; thu gọn lưu config.
- Không phát sinh sync: test `MiniMonth`/`MiniCursor` không tạo `Task` fetch.
- Thủ công trên Windows (CI artifact): sidebar 200/240/360; cửa sổ 960×640 với
  nhiều lịch (cuộn); light/dark; scale 125–150%; Tab/mũi tên/PageUp/PageDown; qua
  0h; tuần vắt hai tháng; nhớ trạng thái thu gọn; tiêu đề không bị cắt ở 200px
  (font Segoe UI, spike S1 của design).

## Rủi ro / câu hỏi mở

Rủi ro: (1) tiêu đề "Tháng 12, 2026" bị cắt ở sidebar 200px, spec chuyển 14px khi
< 212px, cần kiểm với Segoe UI thật; (2) focus giữa nhiều stop mới trong
`FocusChain` (lưới có phím mũi tên riêng, phải không tranh với mũi tên của lưới
giờ); (3) dark: tô tuần accent-muted chỉ 10%, nhạt hơn hover; design đã ghi,
nếu khó thấy thì đổi token đậm hơn (sửa trong `kit/`).

**Owner chốt** (mỗi câu có đề xuất mặc định):

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Chấm báo event trong lịch nhỏ | Không (cần tải cả tháng); thêm sau nếu muốn, PRP riêng |
| Q2 | Plan mode | Lịch nhỏ mờ 50%, không bấm được |
| Q3 | Thu gọn | Có, nhớ trong `[ui] mini_month_collapsed` (mặc định mở) |
| Q4 | Mũi tên trên lưới | Chỉ dời focus; Enter/Space mới nhảy lưới chính (theo design) |
| Q5 | Tháng hiển thị | Theo ngày đang xem; ‹ › đổi tạm cho tới khi ngày đang xem đổi |
| Q6 | Tuần vắt hai tháng | Hiện tháng của ngày đang xem, ngày bên kia vẫn tô (chữ nhạt) |
| Q7 | Chuyển `month_grid` từ `date_field.rs` sang core | Có, dùng chung với date picker |
| Q8 | Danh sách Lịch khi cửa sổ thấp | Cuộn riêng danh sách; lịch nhỏ không cuộn |

## Kết quả triển khai

- `month_grid`, `shift_month`, `shift_day_by_month` chuyển sang `dayflow_core::view` (date picker dùng lại).
- `app/mini_month.rs` (state, `MiniMsg`), `ui/kit/mini_month.rs` (view thuần), `kit::metrics::mini`, icon chevron-up/down, `icon_button_sized`.
- `FocusStop::{MiniPrev, MiniNext, MiniGrid, MiniToggle}` nằm đầu chuỗi Tab của `MAIN`; `FocusStop::main_ids(collapsed)` bỏ lưới khi thu gọn. Mũi tên và PageUp/PageDown chỉ bị lịch nhỏ chặn khi vòng focus phím đang hiện ở khối đó (click rồi bấm mũi tên vẫn điều hướng lưới chính).
- Danh sách Lịch bọc `scrollable`; vạch ngăn `border_muted`.
- Đã chụp headless (Xvfb + Radicale) ở 1440×900: khớp `MiniWeek`; còn lại thử trên Windows: sidebar 200px (tiêu đề 14px), 960×640 nhiều lịch, dark, scale 125–150%, Plan mode mờ.
