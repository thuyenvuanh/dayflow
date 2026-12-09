# PRP: Giao diện tối (dark mode)

Status: implemented 2026-12-09 (chờ owner thử trên Windows). Approved 2026-12-09 (owner chốt Q1–Q7 theo cột "Đề xuất")
PRD ref: P1 "Dark mode" (làm sau bộ cài, owner chốt 2026-12-08)
Features: P1-DARK (phụ thuộc KIT-1 token light+dark, UI-*; đã xong)
Milestone: M5. Cỡ: ~1 ngày, 1 PR. Không phụ thuộc PRP nào khác.

## Mục tiêu

Dayflow có giao diện tối, mặc định **theo chế độ sáng/tối của Windows**, đổi
được tay (Theo hệ thống / Sáng / Tối), lựa chọn nhớ trong config và áp dụng
ngay không cần khởi động lại. Màu lịch từ server vẫn đọc rõ trên nền tối.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| `ThemePref` (system / light / dark) trong `[ui] theme` của config | Theme tuỳ biến, nhiều bảng màu, high-contrast |
| Đọc chế độ của Windows lúc mở và khi đổi (iced `system::theme` / `theme_changes`) | Hẹn giờ tự chuyển sáng/tối |
| Nút chọn ở cuối sidebar, cạnh nút Cài đặt (popover 3 lựa chọn) | Màn hình Settings đầy đủ (chưa có; Settings hiện chỉ là tài khoản) |
| Chuyển nóng: canvas lưới, popover, dialog, banner, màn Setup | Sửa màu lịch trên server (không bao giờ ghi ngược) |
| Rà toàn bộ view: không còn màu cố định ngoài `ui/kit/` | Title bar tối tuỳ biến (thuộc UI-9, xem Q4) |
| Ảnh chụp headless light + dark, test token/tương phản cả hai theme | Cài đặt bộ cài hỏi theme |

## Bối cảnh (đã kiểm trong code 2026-12-09)

- Token **đã đủ** cả hai theme: `ui/kit/tokens.rs` có `LIGHT` và `DARK`, test
  `export_test` so từng giá trị với `docs/design/v1/ds/primer/tokens.json`
  (ADR D6). `kit::theme::Mode` (`Light`/`Dark`, `toggled`, `tokens`) và
  `kit::theme(mode)` đã có; `kit::theme::tokens(&Theme)` chọn bảng theo
  `extended_palette().is_dark`. Gallery đã xem được dark (`DAYFLOW_GALLERY_DARK=1`).
- `Dayflow` giữ `mode: Mode` nhưng **cứng `Mode::Light`** (`app.rs`, `new()`);
  `Dayflow::theme()` trả `kit::theme(self.mode)`. Chưa có đường nào đổi `mode`.
- Màu lịch: `CalendarPaint` đã rẽ nhánh theo `t.is_dark` (alpha nền chip, màu
  hover, test AA quét lưới màu ở cả hai theme, ADR/KIT-1). `banner.rs` đã dùng
  nền đặc vì tint trong suốt ở dark.
- Chỗ **chưa chắc dark đúng** (phải rà, mục Thiết kế §4): lưới là
  `canvas::Cache` (`ui/grid/mod.rs`, vẽ nền + travel strip + chip) nên **không
  tự vẽ lại khi đổi theme**; vài icon dùng `Color::BLACK` làm mặt nạ SVG rồi
  nhuộm bằng style (ổn, nhưng phải xác nhận `tinted` đọc token theo theme);
  `checkbox.rs` dùng `Color::WHITE` cho dấu tick trên nền accent (ổn cả hai
  theme, ghi lại); `grid/paint.rs` (hatch, đường "bây giờ", cột cuối tuần).
- Design v1 có mockup dark cho: Week view, Day view, Chi tiết event, Form
  (Dialog), Xung đột khi lưu, Plan mode, CFG-1, Mất kết nối, chọn event
  (`docs/images/designs/* · dark.png`). **Chưa có** mockup cho nút chọn theme và
  cho popover chọn; đề xuất dưới đây dùng lại `ActionList` + `Popover` của kit.
- `UiState` (core, `config.rs`) đã lưu `view`, `hidden_calendars`, `timezone`,
  `plan_*`; thêm `theme` theo cùng kiểu (`serde(default)`, không ghi khi là
  mặc định).
- iced 0.14.0 có `iced::system::theme() -> Task<theme::Mode>` và
  `theme_changes() -> Subscription<theme::Mode>` (`Mode::{None, Light, Dark}`),
  đã xác nhận trong source `iced_runtime-0.14.0/src/system.rs`.
- Cảnh báo Windows: title bar là của hệ điều hành (D4), không do iced vẽ.

## Thiết kế

### 1. Core: `ThemePref`

`dayflow-core/src/config.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref { #[default] System, Light, Dark }
```

`UiState.theme: ThemePref` với `#[serde(skip_serializing_if = "ThemePref::is_system")]`
(config cũ không đổi, đọc lại đúng). Giá trị lạ trong file: bỏ qua, dùng
`System` và log cảnh báo (cùng cách `plan_days`). Không thêm dependency.

### 2. App: quyết định mode

- `Dayflow` đổi `mode: Mode` thành hai trường nhỏ: `system: Mode` (do Windows
  báo, mặc định `Light` cho tới khi có câu trả lời) và dùng
  `config.ui.theme`. Hàm thuần
  `fn resolve(pref: ThemePref, system: Mode) -> Mode` (`System` -> `system`,
  còn lại theo pref) nằm ở `kit/theme.rs`, có unit test.
- `Dayflow::theme()` = `kit::theme(resolve(self.config.ui.theme, self.system))`.
- Message mới: `SystemTheme(iced::theme::Mode)` (`None` -> giữ nguyên giá trị
  trước), `SetTheme(ThemePref)`, `ToggleThemeMenu`.
- `new()` trả thêm `iced::system::theme().map(Message::SystemTheme)` để biết
  chế độ ngay từ frame đầu; `subscription()` thêm
  `iced::system::theme_changes().map(Message::SystemTheme)`.
- `SetTheme(p)`: gán `config.ui.theme = p`, `save_config()` (dùng đường sẵn
  có như `SetView`), đóng popover. Mọi nơi đổi theme (hệ thống hay tay) qua
  hàm `on_mode_changed()` để dọn cache (mục 3).
- Chống nhấp nháy lúc mở: nếu `System`, chờ tối đa tới khi `SystemTheme` đầu
  tiên về (cỡ vài ms, trước khi cửa sổ vẽ xong); không đọc registry thêm.
  Nếu spike S1 cho thấy iced trả `Mode::None` hoặc về chậm gây loé sáng, dự
  phòng: đọc `HKCU\...\Themes\Personalize\AppsUseLightTheme` (xem Rủi ro).

### 3. Chuyển nóng

- `on_mode_changed()` gọi `.clear()` cho mọi `canvas::Cache` (lưới tuần/ngày,
  cột Plan, cột giờ) vì `Cache` chỉ vẽ lại khi bị xoá hoặc đổi kích thước.
  Đây là chỗ dễ sót nhất: thêm test `mode_change_clears_grid_cache` (hoặc, nếu
  `Cache` không kiểm tra được, đóng gói việc xoá trong một hàm duy nhất và
  test nó được gọi từ cả `SystemTheme` lẫn `SetTheme`).
- Các view còn lại là iced widget, style closure nhận `&Theme` mỗi lần
  `view()` nên tự đúng.
- Popover/dialog đang mở khi đổi theme: giữ nguyên trạng thái, chỉ đổi màu.

### 4. Rà màu (không còn màu cứng ngoài kit)

Chạy `rg 'color!|Color::(from_|WHITE|BLACK)'` ngoài `ui/kit/` (hiện chỉ thấy
`gallery.rs`, là code dev). Việc cần kiểm từng chỗ, không đoán:

1. Mọi `Canvas` (`grid/mod.rs`, `grid/paint.rs`, `plan.rs`): nền, đường giờ,
   cột cuối tuần, đường "bây giờ", viền chọn, hatch travel, "+N" đều lấy từ
   `tokens(theme)`; không có hằng RGB.
2. Chip: chữ `fg_default` trên nền pha alpha ~24% (dark) vẫn đạt AA với
   **mọi** màu lịch; test sẵn quét lưới màu, mở rộng thêm: màu lịch rất tối
   (`#000`, navy) và rất sáng (`#fff`, vàng nhạt) trên nền dark, kiểm cả
   thanh màu đặc bên trái chip có phân biệt được với nền (tỉ lệ >= 3:1 theo
   WCAG 1.4.11; nếu màu lịch quá tối, nâng sáng thanh màu — xem Q3).
3. Banner/Notice/Blankslate: nền đặc ở dark (đã có ở banner); kiểm `notice`.
4. Shadow: ở dark, shadow nhạt gần vô hình; dùng token `shadow`/`border`
   của DARK, popover/dialog phải tách khỏi nền bằng viền (đã là `overlay`
   + viền). Kiểm bằng ảnh chụp.
5. Icon: svg tint theo token của theme hiện tại (kiểm `tinted`, `icon_button`).
6. Màn Setup (chưa có lịch): theme áp dụng như main; dùng `System` mặc định
   cho người dùng mới.
7. Spinner, focus ring (accent), selection, scrollbar: đủ tương phản trên
   `bg_default` dark.

### 5. UI chọn theme

- Nút icon ở **cuối sidebar, bên trái nút Cài đặt** (`Icon::Sun`/`Icon::Moon`
  hiển thị theo mode đang áp dụng; tooltip "Giao diện"). Bấm mở popover neo
  trên nút, `ActionList` 3 dòng chọn đơn: **Theo hệ thống** (icon
  `device-desktop`), **Sáng**, **Tối**, dòng đang chọn có dấu tick. Chọn xong
  đóng popover.
- Icon mới (Octicons, MIT, cùng LICENSE trong `kit/icons/`): `sun.svg`,
  `moon.svg`, `device-desktop.svg`, thêm vào `kit/icon.rs`.
- Bàn phím: thêm `FocusStop::Theme` vào chuỗi Tab của sidebar (trước `Gear`);
  `Enter`/`Space` mở popover, mũi tên chọn, `Esc` đóng. Không thêm phím tắt
  toàn cục (hỏi ở Q5).
- Chữ UI (tiếng Việt, ngắn): nhãn menu "Theo hệ thống / Sáng / Tối", tooltip
  "Giao diện". Kiểm lại bằng `design:ux-copy` khi làm.
- Mockup: chưa có. Đề xuất dựng thẳng từ kit rồi chụp ảnh gửi owner xem;
  nếu owner muốn vẽ trong Claude Design thì làm trước khi code (Q6).

### 6. Title bar Windows

Title bar gốc do Windows vẽ. winit 0.30 trên Windows mặc định theo chế độ
hệ thống, nên khi pref = "Theo hệ thống" thì title bar khớp. Khi owner ép
"Tối" trong lúc Windows đang sáng (hoặc ngược lại) title bar sẽ lệch màu với
nội dung. Cách xử lý đề xuất ở Q4; việc vẽ title bar riêng là UI-9.

## Các bước triển khai

1. Core: `ThemePref`, `UiState.theme`, test serde (đọc/ghi, giá trị lạ, mặc định
   không ghi ra file).
2. `kit/theme.rs`: `resolve`, test. Icon sun/moon/device-desktop.
3. `app.rs`: state, `SystemTheme`/`SetTheme`, gọi `iced::system::theme()` lúc
   khởi động, subscription `theme_changes`, `on_mode_changed()` xoá cache lưới.
4. Sidebar: nút + popover chọn, `FocusStop::Theme`, nối phím.
5. Rà màu theo mục 4, sửa chỗ hở; mở rộng test tương phản.
6. Chụp headless từng màn hình ở light và dark (Setup, tuần, ngày, popover,
   form, dialog xung đột/xoá, Plan, banner lỗi), so với mockup dark; sửa lệch.
7. Cập nhật `docs/FEATURES.md` (P1-DARK: PRP `dark-mode`), `CLAUDE.md` (Status),
   `docs/DESIGN.md` (ghi quyết định theme pref nếu có thay đổi so với D4/D6).
8. `engineering:code-review`, rồi mở PR; CI sinh `dayflow.exe`/installer cho
   owner thử.

## Kiểm thử

**Unit**
- `ThemePref` serde: đọc `theme = "dark"`, thiếu khoá, giá trị lạ; mặc định
  không ghi ra file; round-trip config.
- `resolve(pref, system)`: đủ 3x2 tổ hợp; `Mode::None` từ hệ thống giữ giá trị
  cũ.
- `update`: `SystemTheme` đổi `theme()` khi pref = System, **không** đổi khi pref
  Light/Dark; `SetTheme` ghi config; cả hai xoá cache lưới.
- Token: giữ `export_test` (so với tokens.json) cho cả LIGHT và DARK.
- Tương phản: chữ chip và thanh màu trên nền dark cho lưới màu lịch (đã có,
  mở rộng ca màu cực tối/cực sáng); chữ muted/placeholder trên `bg_default` và
  `bg_muted` dark >= 4.5:1; viền input >= 3:1.

**Thủ công trên Windows** (owner, dùng artifact CI)
- Mở app khi Windows tối: không loé sáng đáng kể; khi Windows sáng: sáng.
- Đổi Windows Settings > Personalization > Colors khi app đang chạy ở "Theo
  hệ thống": app đổi theo trong vài giây, lưới vẽ lại đúng (không còn mảng
  sáng).
- Chọn Sáng/Tối trong popover: đổi ngay, mở lại app vẫn giữ; chọn lại "Theo
  hệ thống" thì theo Windows.
- Màu lịch thật của owner (cả màu đậm lẫn nhạt) đọc rõ ở dark; travel strip
  hatch, đường "bây giờ", event đang chọn thấy rõ.
- Popover, dialog xoá/xung đột, form, Plan mode, banner offline ở dark.
- Tab tới nút Giao diện, mở/chọn/đóng bằng bàn phím; 125-150% scale.
- Title bar khi ép theme lệch Windows (xem Q4).

## Rủi ro

- **Cache canvas quên xoá** -> lưới còn màu cũ sau khi đổi (xem §3, test riêng).
- **Chế độ hệ thống trên Windows**: spike S1 xác nhận iced 0.14 + winit 0.30
  trả đúng `Mode` lúc khởi động và khi đổi; nếu không, đọc registry
  `AppsUseLightTheme` (một dependency nhỏ như `winreg`, hoặc `windows-sys`,
  chỉ trên Windows) và poll/nhận WM_SETTINGCHANGE.
- **Màu lịch thực tế trên nền tối**: một số màu (xanh navy, đen) làm thanh
  màu chìm vào nền; chỉ phát hiện đủ khi thử màu thật của owner (Q3).
- **Title bar lệch màu** khi pref khác hệ thống (Q4).
- Không có mockup cho nút/menu chọn (Q6).

## Spike

- **S1 (Windows, owner hoặc CI artifact)**: một build tối thiểu in `Mode` từ
  `system::theme()` và log mỗi lần `theme_changes` bắn; đổi theme trong
  Windows khi chạy. Kết quả ghi vào PRP trước khi merge.
- **S2**: title bar khi `Mode` app khác hệ thống (xem Q4).

## Về sau (không làm trong PRP này)

- Phím tắt đổi theme toàn cục (Q5), hẹn giờ tự chuyển.
- Title bar theo theme app: gộp vào UI-9 (title bar riêng).
- Settings đầy đủ (tài khoản + giao diện + Plan reminder) khi có đủ mục.

## Owner chốt

Owner chốt 2026-12-09: tất cả theo cột "Đề xuất".

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Mặc định theo gì? | **Theo hệ thống** (`System`), đổi tay được Sáng/Tối; người dùng đã có config cũ (chưa có khoá `theme`) cũng chuyển sang "Theo hệ thống", tức app tự tối nếu Windows đang tối |
| Q2 | Chuyển nóng hay phải khởi động lại? | **Chuyển nóng**, cả khi đổi tay lẫn khi Windows đổi lúc app đang mở |
| Q3 | Màu lịch từ server quá tối trên nền tối thì sao? | **Giữ nguyên màu**, không ghi ngược lên server; chỉ ở dark nâng sáng *thanh màu đặc* tới khi đạt 3:1 với nền (chữ chip vẫn `fg_default`). Nền chip pha alpha như hiện tại |
| Q4 | Title bar khi ép theme khác Windows? | **Chấp nhận lệch** tới khi làm UI-9 (title bar riêng); "Theo hệ thống" luôn khớp. Phương án khác: gọi DWM `DWMWA_USE_IMMERSIVE_DARK_MODE` (thêm `windows-sys`, một khối `unsafe` nhỏ) để title bar theo theme app ngay |
| Q5 | Phím tắt đổi theme? | **Không** ở PRP này (không có sự kiện cần ngay; dùng nút ở sidebar). Thêm sau nếu owner muốn |
| Q6 | Nút chọn theme: cần mockup trước không? | **Không**, dựng từ kit (`ActionList` + `Popover`) rồi chụp ảnh gửi owner xem trong PR; sửa nếu không hợp |
| Q7 | Vị trí nút? | **Cuối sidebar, cạnh nút Cài đặt**, popover 3 lựa chọn. Phương án khác: một mục mới trong màn hình Settings (hiện chỉ có tài khoản) |

## Kết quả triển khai (2026-12-09)

- Làm đúng PRP: `ThemePref` (`[ui] theme`, giá trị lạ -> `system` nhờ
  `#[serde(other)]` nên không làm hỏng cả file config), `kit::theme::resolve` /
  `from_system`, `Dayflow::mode()`, `SystemTheme` (task lúc mở +
  `system::theme_changes`), `SetTheme`, `ThemeMenu`.
- Chuyển nóng: `mode_changed()` xoá `canvas::Cache` của lưới (đã chụp headless
  chuyển Tối -> Sáng, lưới vẽ lại đúng).
- Nút "Giao diện" (Sun/Moon theo mode đang hiện) bên trái nút Cài đặt; menu 3
  dòng; bàn phím: Tab tới nút (`FocusStop::Theme`, đứng đầu chuỗi Tab), Enter mở,
  ↑/↓ chọn dòng, Enter áp dụng, Esc đóng. Menu chỉ có ở màn Main thường (Plan mode
  không có sidebar; đổi theme ở đó thì thoát Plan mode trước).
- Q3: thanh màu và chấm màu lịch được nâng sáng ở dark tới 3:1 với nền
  (`calendar::mark_color`); nền chip và chữ không đổi; light không đổi. Test quét
  lưới màu ở cả hai theme.
- Q4: title bar chưa xử lý (spike S2 còn mở: owner xem khi ép theme khác Windows).
- Spike S1 (iced trả đúng `Mode` trên Windows) chưa kiểm được trên cloud (Linux
  headless trả `Mode::None` -> mặc định Light): owner kiểm trên Windows. Nếu sai,
  dự phòng đọc registry như mục Rủi ro.
- Không đổi: tokens, `export_test`.
