# PRP: UI kit (Primer trên iced)

Status: implemented (chờ owner kiểm tay trên Windows, xem "Kết quả triển khai")
PRD ref: R1 (form thiết lập), R2 (khung app, view), R3 (form, dialog); DESIGN D1, D4
Features: KIT-1 … KIT-8 (xem `docs/FEATURES.md`)
Milestone: M2 (Đọc). Cỡ: ~1–1,5 tuần, 1 PR (có thể tách 2: KIT-1..4, rồi KIT-5..8).

## Mục tiêu

Dựng một lần bộ "Primer cho iced" trong `crates/dayflow-app/src/ui/kit/`:
token light + dark, font, Octicons, các control và overlay mà design v1 dùng,
kèm một trang gallery chỉ cho dev. Sau PRP này, `week-view` và `event-form`
chỉ ghép component, **không tự đặt màu, cỡ chữ, viền hay shadow**.

Không có màn hình sản phẩm mới. App vẫn mở skeleton hiện tại (đổi sang token
mới cho khỏi vỡ); khung app, week view, setup là việc của `week-view`.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi (PRP khác) |
|---|---|
| KIT-1: token Primer light + dark, theme iced, pha màu lịch, test AA | Lưới giờ, event chip, dải cả ngày, travel band, đường "bây giờ" (widget canvas, `week-view` UI-2, TRV-1). KIT chỉ cấp **màu và kích thước** cho chúng |
| KIT-2: Segoe UI Variable, fallback Segoe UI, 5 kiểu chữ | Nhúng font, đổi ngôn ngữ UI |
| KIT-3: Octicons SVG nhúng, tô theo token | Icon ngoài Octicons |
| KIT-4: Button, IconButton, ButtonGroup, TextInput, Textarea, FormControl, Checkbox, Label, Banner | Date/time picker (UI-6, `event-form`) |
| KIT-5: SegmentedControl, ActionList, Select/ActionMenu | Nội dung menu cụ thể (chọn lịch, nhắc nhở, travel) |
| KIT-6: Dialog, Popover, Tooltip, một shadow | Nội dung popover chi tiết event (UI-4) |
| KIT-7: Spinner, Blankslate, KeybindingHint, banner nổi tự ẩn | Nút chuyển dark mode trong app, nhớ lựa chọn (P1-DARK) |
| KIT-8: gallery dev + screenshot light/dark | Theo theme hệ thống Windows (P1-DARK quyết) |
| Mô hình focus bàn phím dùng chung (Tab, Shift+Tab, Enter/Space, Esc) | Phím tắt nghiệp vụ (`N`, `Ctrl+D`…: INT) |

## Bối cảnh

- **Code hiện có** (master sau PR #12): `ui/style.rs` có theme "Dayflow Light"
  (accent `#4F6BED`) và 3 style container; `ui/month.rs`, `ui/sidebar.rs` là
  skeleton. iced 0.14.0, workspace chỉ bật feature `tokio`.
- **Nguồn design**: `docs/design/v1/` (export từ Claude Design, design system
  "GitHub Primer"):
  - `ds/primer/tokens.json`: nguồn giá trị token (`@primer/primitives` 11.10.0,
    Octicons 19.43.0), 169 token màu, có `light`/`dark`.
  - `dayflow.css`: cách app dùng token (lớp `df-*`), là spec chi tiết nhất cho
    từng component. `Spec.dc.html` mục 3–4: bảng token theo thành phần và bảng
    tương phản.
  - File `.dc.html` cần runtime của Claude Design nên không mở được từ repo.
    Ảnh PNG export (2880×1800, tức 1440×900 @2x) nằm ở `docs/images/designs/`,
    tên theo artboard. Ảnh tham chiếu chính cho KIT:
    - `Spec · token cho chip, travel, đường bây giờ.png`: token, tương phản.
    - `UI-2 Week view · light.png` / `· dark.png`: Button, ButtonGroup,
      SegmentedControl, ActionList + Checkbox, Tooltip, trạng thái sync.
    - `UI-6 Form dạng Dialog 480 · light (chọn).png` / `UI-6 Form dạng Dialog · dark.png`:
      Dialog, FormControl, TextInput, Textarea, Select, Checkbox.
    - `CFG-1 · *.png`: TextInput lỗi, nút hiện mật khẩu, Button `loading`, Banner.
    - `Popover · thường.png`, `UI-4 Chi tiết event · *.png`: Popover.
    - `Mất kết nối · *.png`, `Lỗi đăng nhập.png`, `Lưu thất bại.png`: Banner, Notice.
    - `Tuần trống.png`, `Đang tải lần đầu.png`: Blankslate, Spinner.
    - `Xác nhận xoá (event lặp).png`: Dialog xác nhận, Button danger.
- **Quyết định design v1 đã chốt** (FEATURES mục UI, Spec mục 4):
  - Chip đang chọn: giữ nền alpha + outline focus 2px (nền đặc chữ trắng chỉ đạt
    3,2–3,3:1 với vàng, xanh lá, cam, xám).
  - Hover chip: chỉ thêm viền trong 1px màu lịch (alpha 50% light / 60% dark),
    không tăng alpha nền.
  - Form tạo/sửa: `Dialog` 480px.
  - Font Segoe UI Variable, fallback Segoe UI trên Windows 10, không nhúng font.
- **Giới hạn của iced 0.14** (ảnh hưởng thiết kế):
  - `button`, `checkbox` **không có trạng thái focus bàn phím**; chỉ
    `text_input`/`text_editor` có focus. Không có Tab giữa các nút.
  - Không có widget popover/anchored overlay chung (chỉ `tooltip`, `pick_list`,
    `combo_box` tự có overlay). Có `stack`, `opaque`, `pin` (đặt widget ở toạ độ
    tuyệt đối), `float`, `mouse_area`.
  - `container::Style` có **một** `Shadow`; Primer `shadow-floating-small` có 3
    lớp.
  - `pick_list` chỉ hiện chuỗi, không vẽ được chấm màu trong mục.
  - Có API `Animation` (0.14) cho spinner.

## Thiết kế

### 1. Module

```
crates/dayflow-app/src/ui/kit/
  mod.rs          re-export; tài liệu cách dùng ngắn
  tokens.rs       struct Tokens + 2 hằng LIGHT, DARK (chỉ token app dùng)
  theme.rs        Theme iced cho 2 mode; tokens(&Theme) -> &'static Tokens
  calendar.rs     parse màu lịch, pha alpha, palette mặc định, contrast (thuần)
  typography.rs   chọn font, 5 kiểu chữ
  icon.rs         enum Icon + SVG nhúng
  focus.rs        FocusChain (thuần) + vẽ focus ring
  button.rs, input.rs, checkbox.rs, label.rs, banner.rs
  segmented.rs, action_list.rs, select.rs
  dialog.rs, popover.rs, tooltip.rs
  spinner.rs, blankslate.rs, keybinding.rs, notice.rs
  gallery.rs      chỉ cfg(debug_assertions)
  icons/*.svg     Octicons 16px + LICENSE (MIT)
```

`ui/style.rs` bị xoá; skeleton (`month.rs`, `sidebar.rs`) đổi sang `kit`.
Quy ước mới (ghi vào CLAUDE.md khi implement): **màu, chữ, kích thước chỉ nằm
trong `ui/kit/`**; view khác không được dùng `color!` hay số px của control.

API theo kiểu iced: hàm trả `Element`/widget có builder, state nằm ở `app`.
Ví dụ hình dạng (không phải code chốt):
`kit::button("Lưu").primary().icon(Icon::Check).on_press(Msg::Save)`,
`kit::dialog(title, body, footer).on_close(Msg::Close)`.

### 2. Token và theme (KIT-1) — đề xuất ADR D6

**Vấn đề.** Style closure của iced nhận `&Theme`; cần chọn token light/dark từ
đó mà không dùng biến global.

**Chọn:** `Theme::custom("Dayflow Light" | "Dayflow Dark", palette)` với
`Palette` dựng từ token (để widget iced mặc định cũng đúng màu), và
`kit::tokens(theme)` trả `&LIGHT` hoặc `&DARK` theo
`theme.extended_palette().is_dark`. Không tự viết kiểu `Theme` riêng (phải cài
`Catalog` cho mọi widget, nhiều code, ít lợi).

**Token viết tay, kiểm bằng test.** `tokens.rs` chỉ chứa ~45 token app dùng
(bảng dưới), tên hằng bám tên Primer (`fgColor-muted` → `fg_muted`). Một test
đọc `docs/design/v1/ds/primer/tokens.json` (dev-dependency `serde_json`) và so
từng giá trị light/dark, nên không lệch design mà không cần build script.

| Nhóm | Token |
|---|---|
| Nền | `bgColor-default`, `-muted`, `-inset`, `-emphasis`, `-neutral-muted`, `-accent-emphasis`, `-accent-muted`, `-attention-muted`, `-danger-muted`, `-danger-emphasis`, `-success-muted`, `-disabled` |
| Chữ | `fgColor-default`, `-muted`, `-disabled`, `-onEmphasis`, `-accent`, `-attention`, `-danger`, `-success` |
| Viền | `borderColor-default`, `-muted`, `-accent-emphasis`, `-attention-emphasis`, `-danger-emphasis` |
| Control | `control-bgColor-rest`, `-hover`, `-active`, `-disabled`, `control-borderColor-rest`, `-emphasis`; `button-primary-*`, `button-danger-*` (rest/hover/disabled, fg/bg/border) |
| Khác | `focus-outlineColor`, `shadow-floating-small` (rút gọn, xem dưới) |
| Kích thước | `borderRadius-small` 3, `-medium` 6, `-large` 12; control `small` 28, `medium` 32; spacing 4/8/12/16 |

- **Overlay**: nền = `bgColor-default` (light) / `bgColor-muted` (dark), như
  `--df-overlay` trong `dayflow.css`.
- **Shadow một lớp**: lấy lớp lớn nhất của `shadow-floating-small`
  (`0 6px 18px` màu `#25292e1f` light / `#01040966` dark); lớp viền
  `0 0 0 1px` chuyển thành `border` 1px của container.
- **Hằng của lưới** (cho `week-view` dùng, chưa vẽ ở đây): 1 giờ 48px, snap 12px,
  cột giờ 56px, sidebar 240px, header 56px, hàng thứ 48px, thanh màu chip 3px.

### 3. Màu lịch (`calendar.rs`, thuần, có test)

- `parse_color(&str) -> Option<Color>`: nhận `#RGB`, `#RRGGBB`, `#RRGGBBAA`
  (iPhone gửi `#RRGGBBFF`), bỏ alpha. Sai định dạng → `None`.
- Lịch không có màu/không parse được: lấy theo thứ tự ổn định (hash URL lịch)
  từ 6 màu `data-{blue,green,orange,purple,yellow,gray}-color-emphasis` **bản
  light** (giống Spec; màu lịch không đổi theo theme).
- `CalendarPaint::new(color, mode)` trả: `bar` (đặc), `tint` (alpha 0x29 light
  / 0x3d dark), `hover_line` (0x80 / 0x99), `stripe` travel (0x1a), và màu
  "lịch ẩn" (`bgColor-neutral-muted` + `fgColor-disabled`).
- **Bảo đảm AA cho mọi màu, không chỉ 6 màu mẫu.** Màu lịch rất tối (vd.
  `#000080`) pha 16% có thể kéo `fgColor-muted` xuống dưới 4,5:1. Quy tắc: thử
  alpha chuẩn; nếu chữ phụ (`fgColor-muted` trên `tint` đã ghép với
  `bgColor-default`) < 4,5:1 thì giảm alpha từng bước 1/255 tới khi đạt. Hàm
  `contrast(fg, bg)` và `composite(over, under)` theo WCAG 2.x.

### 4. Font và kiểu chữ (KIT-2)

- Chọn họ font lúc khởi động: nếu có `C:\Windows\Fonts\SegUIVar.ttf` (Windows
  11) dùng `"Segoe UI Variable Text"`, không thì `"Segoe UI"`. Hàm chọn nhận
  closure "file tồn tại?" để test được. Ngoài Windows (dev Linux) dùng font mặc
  định của iced. Đặt bằng `application().default_font(..)`.
- Weight 600: Segoe UI Variable là font variable; cần spike S1 xem cosmic-text
  có chọn đúng instance Semibold không. Nếu không, dùng họ `"Segoe UI
  Semibold"` (file tĩnh, có cả Win10/11) cho chữ 600.
- 5 kiểu (cỡ / line-height / weight), từ token Primer:

| Kiểu | Dùng cho | Giá trị |
|---|---|---|
| `title_medium` | Tháng/năm ở header, tiêu đề dialog | 20 / 28 / 600 |
| `title_small` | Tiêu đề popover, Blankslate | 16 / 24 / 600 |
| `body_medium` (mặc định) | Form, sidebar, menu, nút | 14 / 20 / 400 (nút, label 500–600) |
| `body_small` | Chip, nhãn giờ, metadata | 12 / 15 (chip) hoặc 16 / 400–600 |
| `caption` | Caption dưới input, KeybindingHint | 12 / 16 / 400 |

- Số giờ "tabular": chữ số của Segoe UI vốn cùng bề rộng; iced 0.14 không bật
  được OpenType feature. Spike S1 kiểm "09:00" và "11:11" rộng bằng nhau; nếu
  không, nhãn giờ đặt trong ô rộng cố định, căn phải.

### 5. Octicons (KIT-3)

- Nhúng SVG 16px từ `@primer/octicons` 19.43.0 bằng `include_bytes!`, kèm
  `icons/LICENSE` (MIT). Bật feature `svg` của iced. Tô màu qua
  `svg::Style { color }` theo token; cỡ 12 (trong chip, travel) và 16.
- Bộ ban đầu (từ design v1): `plus`, `chevron-left`, `chevron-right`,
  `triangle-down`, `check`, `check-circle`, `x`, `x-circle`, `alert`, `sync`,
  `clock`, `calendar`, `bell`, `gear`, `lock`, `eye`, `eye-closed`, `stop`,
  `arrow-up-right`, `location`, `note`, `trash`, `pencil`, `copy`. Thêm icon =
  thêm file + biến thể enum.
- `chevron-left` dùng file riêng (không lật như `.df-flip` trong CSS).

### 6. Focus và bàn phím (điểm khó nhất)

iced 0.14 không cho nút nhận focus, nên KIT tự quản focus ở mức app:

- **`FocusChain` (thuần, có test):** danh sách `FocusId` theo thứ tự Tab của
  màn hình hiện tại; `next()`, `prev()` xoay vòng; khi `Dialog` mở thì chain
  chỉ gồm control trong dialog (giữ focus trong dialog), đóng thì trả focus về
  control đã mở nó.
- **App** nghe `keyboard` (subscription): Tab/Shift+Tab đổi focus; Enter/Space
  kích hoạt control đang focus (gửi cùng `Message` như click); Esc đóng overlay
  trên cùng. Click chuột đặt focus vào control đó nhưng **không** vẽ focus ring
  (giống `:focus-visible`): ring chỉ hiện sau khi dùng bàn phím.
- **Component nhận `focused: bool`** và tự vẽ ring: outline 2px
  `focus-outlineColor`, cách 1px (nút, checkbox, chip) hoặc vào trong 2px
  (SegmentedControl, Select, theo `dayflow.css`). Dựng bằng container ngoài có
  viền 2px + padding 1px trong suốt, nên layout không nhảy khi focus đổi
  (container luôn chừa chỗ).
- `TextInput`/`Textarea` dùng focus thật của iced; khi chain tới chúng thì gọi
  `text_input::focus(id)`, rời đi thì `unfocus`.

KIT chỉ cấp cơ chế và cách vẽ. Mỗi màn hình (`week-view`, `event-form`) khai báo
thứ tự Tab của mình.

### 7. Component (KIT-4 … KIT-7)

Kích thước control mặc định `medium` (32px), radius medium. Mọi control có
rest, hover, active (nhấn), focus, disabled. Chi tiết màu lấy theo lớp tương
ứng trong `dayflow.css` và Primer.

| Component | Dựng từ (iced) | Biến thể / trạng thái | Ghi chú |
|---|---|---|---|
| `Button` | `button` + style | primary, default, danger, invisible; icon trái; `loading` (Spinner thay icon, giữ bề rộng, không bấm được) | "Kiểm tra kết nối" dùng `loading` |
| `IconButton` | `button` vuông 32 | default, invisible; **bắt buộc** có nhãn → Tooltip | |
| `ButtonGroup` | `row` + radius từng góc | Trước / Hôm nay / Sau | viền chồng 1px (`margin-left:-1`) làm bằng cách bỏ viền trái nút sau |
| `TextInput` | `text_input` | rest, focus, error (viền danger), disabled; `secure` + nút `eye`/`eye-closed` | |
| `Textarea` | `text_editor` | như TextInput, cao tối thiểu 72 | |
| `FormControl` | `column` | label (14/600), input, caption muted, lỗi danger + icon `alert` | lỗi thay caption, không đẩy layout lung tung |
| `Checkbox` | `button` tự vẽ 16px | checked (nền accent + `check` trắng), unchecked, disabled | không dùng `checkbox` của iced vì cần focus ring và kích thước đúng |
| `Label` | `container` bo tròn | default, accent, attention | badge "lặp" |
| `Banner` | `container` | info, warning, critical; icon, tiêu đề, mô tả, 1 nút hành động, nút đóng tuỳ chọn | dưới header, trên card setup |
| `SegmentedControl` | `row` nút trong nền `bgColor-neutral-muted` | mục chọn: nền default, viền `control-borderColor-emphasis`, chữ 600 | Ngày / Tuần |
| `ActionList` | `column` mục 32px | leading: checkbox, chấm màu 10px, icon; trailing; hover nền `control-bgColor-hover`; mục chọn; mục disabled | danh sách lịch ở sidebar |
| `Select` / `ActionMenu` | nút `.df-select` + menu là ActionList trong Popover | mở/đóng, mục đang chọn có `check`, ↑/↓/Enter/Esc trong menu | không dùng `pick_list` (không vẽ được chấm màu) |
| `Dialog` | `stack![nền, opaque(backdrop + dialog)]` | 480px, header (title-medium + nút `x`), body cuộn, footer phải; backdrop `bgColor-neutral-muted`; Esc đóng; giữ focus | xác nhận xoá dùng footer Button danger |
| `Popover` | `stack` + `pin` tại toạ độ tính sẵn | radius large, shadow, nền overlay | xem mục 8 |
| `Tooltip` | `tooltip` của iced + style, `delay` | nền `bgColor-emphasis`, chữ `fgColor-onEmphasis` 12px | |
| `Spinner` | `canvas` cung tròn quay (`Animation`) | 16, 32 | dừng vẽ khi ẩn để không tốn frame |
| `Blankslate` | `column` | icon 24, tiêu đề title-small, mô tả muted, nút tuỳ chọn | lịch trống, chưa cấu hình |
| `KeybindingHint` | `container` viền | 12px, `Ctrl` `D` tách ô | |
| `Notice` (banner nổi) | `Banner` nhỏ 400px ở góc dưới phải, trong `stack` gốc | tự ẩn sau 6 s; hover không ẩn; có nút hành động ("Thử lại") | thay Toast. Hàng đợi `Notices` thuần: id tăng dần, thông báo mới thay cũ, hết hạn bằng `Task` hẹn giờ mang id (id cũ bị bỏ qua) |

### 8. Overlay và vị trí

- Chip là canvas (không phải widget), nên popover chi tiết event không neo vào
  widget được. KIT nhận **hình chữ nhật neo** (toạ độ trong vùng chính, do lưới
  tính) và hàm thuần `place(anchor, popover_size, viewport) -> Point`: ưu tiên
  bên phải anchor, hết chỗ thì bên trái, rồi kẹp trong viewport với lề 8px. Vẽ
  bằng `stack` + `pin`.
- Menu của `Select` cần vị trí của nút. Spike S2: (a) widget nhỏ tự cài
  `Widget::overlay` (feature `advanced`), menu mở ngay dưới nút như
  `pick_list`; (b) lấy bounds nút bằng `sensor`/operation rồi dùng chung
  `place`. Chọn (a) nếu dưới ~200 dòng, vì vị trí luôn đúng khi cuộn.
- Một lúc chỉ có một overlay mở (trừ Tooltip, Notice). App giữ `Overlay` enum;
  click ra ngoài hoặc Esc đóng.

### 9. Gallery (KIT-8)

- Chạy bằng `cargo run -- --gallery`, chỉ có trong bản debug
  (`cfg(debug_assertions)`), không vào release.
- Một trang cuộn: mọi component ở mọi trạng thái (gồm focus, disabled,
  loading, error), bảng màu lịch 6 màu mẫu + vài màu khó (navy, đen, vàng
  nhạt), mẫu chữ, toàn bộ icon. Nút chuyển light/dark.
- Trạng thái hover/focus vẽ cố định (truyền cờ) để screenshot thấy được.
- Screenshot bằng Xvfb (lệnh trong CLAUDE.md) lưu
  `docs/images/kit/gallery-light.png`, `gallery-dark.png`, để owner so với
  design.

### 10. Thay đổi dependency

- `iced`: thêm feature `svg`, `canvas`, `advanced` (nếu S2 chọn a).
- `dayflow-app` dev-dependency: `serde_json` (test token).
- Không thêm crate UI bên ngoài (iced_aw…): ít bảo trì, style khác Primer.

## Các bước triển khai

1. **Spike S1, S2** (nửa ngày, ghi kết quả vào PRP): S1 font trên Windows
   (Variable, Semibold, chữ số đều); S2 cách làm menu `Select`.
2. KIT-1: `tokens.rs`, `theme.rs`, `calendar.rs` + test token/AA. Đổi
   skeleton sang token, xoá `style.rs`.
3. KIT-2, KIT-3: font, kiểu chữ, icon.
4. `focus.rs` (FocusChain + ring) và nối Tab/Esc vào `app.rs` cho skeleton.
5. KIT-4: control cơ bản.
6. KIT-5, KIT-6: chọn, overlay.
7. KIT-7: phản hồi, `Notices`.
8. KIT-8: gallery, screenshot.
9. Ghi D6 vào `docs/DESIGN.md`, cập nhật quy ước trong `CLAUDE.md` (màu chỉ ở
   `ui/kit/`), Status PRP → done.

## Kiểm thử

### Unit (CI Windows)

- Token: mỗi hằng trong `LIGHT`/`DARK` khớp `tokens.json`.
- Màu lịch: `parse_color` (3/6/8 chữ số, sai định dạng); palette mặc định ổn
  định theo URL; với 6 màu mẫu, alpha giữ nguyên chuẩn và số tương phản khớp
  bảng Spec (±0,1); quét lưới màu (mỗi kênh 0..255 bước 17, cả 2 theme): chữ
  chính và chữ phụ trên `tint` luôn ≥ 4,5:1.
- `contrast`, `composite`: giá trị chuẩn WCAG (đen/trắng = 21:1…).
- Chọn font: có/không có `SegUIVar.ttf`.
- `FocusChain`: xoay vòng, Shift+Tab, giữ trong dialog, trả focus khi đóng.
- `place`: phải, lật trái, kẹp mép trên/dưới, viewport nhỏ hơn popover.
- `Notices`: thông báo mới thay cũ, hết hạn đúng id, id cũ không xoá cái mới.

### Thủ công (Windows, owner)

- [ ] Gallery light + dark nhìn khớp design (so với ảnh ở `docs/images/designs/`, danh sách ở mục Bối cảnh).
- [ ] Windows 11: chữ là Segoe UI Variable, 600 đậm thật. Nếu có máy Win10:
      fallback Segoe UI.
- [ ] Scale 125% và 150%: chữ, icon, viền 1px sắc, không vỡ layout.
- [ ] Chỉ bàn phím: Tab đi qua mọi control theo thứ tự, ring rõ; Enter/Space
      bấm được; Esc đóng Dialog/menu; focus không thoát khỏi Dialog.
- [ ] Click chuột không hiện focus ring.
- [ ] Spinner quay mượt, CPU về ~0 khi không có spinner.

## Kết quả triển khai (2026-12-06)

Đã làm đủ KIT-1…8 + FocusChain; skeleton (`month.rs`, `sidebar.rs`, `app.rs`)
đã chuyển sang `kit`, `ui/style.rs` đã xoá. 43 unit test (token khớp
`tokens.json`, quét lưới màu AA, FocusChain, `place`, `Notices`, font, spinner).
Screenshot gallery: `docs/images/kit/gallery-{light,dark}.png` (chụp bằng Xvfb,
renderer phần mềm, font mặc định của iced vì không phải Windows).

**Spike**

- **S1 (font, cần Windows): một phần (DE001, 2026-12-07).** Trên Windows 11,
  Segoe UI Variable vẽ đúng 400 và 600 nhưng vẽ sai glyph ở 500;
  `typography::safe_weight` đổi 500 (và mọi weight khác) về 400/600 khi dùng
  font này (`docs/bugs/DE001.md`). Còn phải kiểm: chữ số đều. Ghi chú gốc: Code chọn `Segoe UI Variable Text` /
  `Segoe UI` và đặt weight bằng `Font { weight }`. Owner kiểm: chữ 600 có đậm
  thật không, "09:00" và "11:11" có rộng bằng nhau không. Nếu weight sai, đổi
  `typography::font()` sang họ `"Segoe UI Semibold"` cho Semibold/Medium.
- **S2 (menu Select): chọn (a).** `kit/anchored.rs` là widget bọc ~230 dòng
  (hơi quá ngưỡng 200 nhưng gọn): overlay ngay dưới nút, rộng ≥ nút, lật lên
  trên nếu hết chỗ, click ngoài gửi `on_dismiss`. Chạy đúng trong gallery
  (`DAYFLOW_GALLERY_MENU=1`).

**Lệch khỏi plan**

- **Focus ring vẽ vào trong** bounds control (2px, `stack` + container viền)
  thay vì ngoài với offset 1px: không cần chừa 3px quanh mọi nút nên layout
  không đổi. Khác design vài px ở Button, Checkbox, chip; SegmentedControl,
  Select đúng như design (ring trong).
- **ButtonGroup**: một viền ngoài 1px + vạch ngăn 1px giữa các nút (nút không
  có viền riêng), thay cho `margin-left:-1`.
- **Spinner** dùng `SpinnerClock` (góc quay tính từ `Instant`) thay vì `Animation`.
  Mỗi màn hình tự suy ra `needs_frames()` từ state và chỉ đăng ký
  `window::frames()` khi `true` (gallery: nút "Bật/tắt spinner" để đo CPU).
- **Icon trong Button** không đổi màu theo hover của iced (SVG không biết
  status). Danger đổi trắng khi hover bằng `hover()` vẽ bản thứ hai; các
  variant khác dùng màu cố định theo variant, disabled xử lý lúc dựng.
- **Textarea** không có `resize` (iced không hỗ trợ), chỉ `min_height 72`.
- **Select ↑/↓/Enter**: kit cấp hàm thuần `select::step_menu` (có test); nối
  phím vào menu là việc của từng màn hình (như Tab), chưa nối trong skeleton.
- **Banner/Notice**: Notice dùng nền banner ghép lên `overlay` để đục (màu muted
  của dark mode là alpha).
- Gallery: thêm biến môi trường dev `DAYFLOW_GALLERY_DARK`, `_DIALOG`, `_MENU`
  để chụp overlay mà không cần bấm. Tab/Enter/Esc trong gallery thử bằng
  `xdotool` không ổn định trên Xvfb (không có window manager), nên phần phím
  chỉ được kiểm bằng unit test `FocusChain` + kiểm tay trên Windows.
- **Notice**: `view()` nhận `on_hover` và bọc card bằng `mouse_area`; `push`/`dismiss` reset cờ hover.
- **Select**: menu có `scrollable`, giới hạn chiều cao theo cửa sổ, lật lên khi hết chỗ dưới.
- Tooltip chưa chụp được (cần rê chuột); kiểm tay.

## Rủi ro / câu hỏi mở

- **Q1 (đã xong, 2026-12-06):** owner đã export ảnh vào `docs/images/designs/`.
  Gallery so với các ảnh liệt kê ở mục Bối cảnh.
- **R1. Focus tự quản** là phần tốn công nhất và dễ sót. Giảm rủi ro: logic thuần
  có test; mỗi màn hình khai báo thứ tự Tab ở một chỗ.
- **R2. Font variable** có thể không ra weight 600 (S1). Phương án dự phòng
  Segoe UI Semibold có sẵn.
- **R3. iced 0.14 thiếu anchored overlay** (S2). Phương án dự phòng: `pin` với
  vị trí tính tay.
- **R4. Shadow 1 lớp** nhạt hơn design một chút. Chấp nhận (brief cho phép một
  shadow đơn giản).
- **R5. Lệch giữa token viết tay và design** khi owner đổi design system: test
  token sẽ fail khi `tokens.json` được export lại, nhắc cập nhật.
