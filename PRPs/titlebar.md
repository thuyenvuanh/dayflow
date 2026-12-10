# PRP: Thanh tiêu đề riêng (UI-9)

Status: implemented 2026-12-10 (chờ owner thử trên Windows, xem Spike). Approved 2026-12-10 (owner "okay" cho tóm tắt: Q1–Q5 theo cột "Đề xuất")
PRD ref: UI (cảm giác app desktop gọn như GitHub Desktop)
Features: UI-9 (phụ thuộc UI-1, KIT-*; dark-mode xong)
Design: `docs/design/v2/` mục "Thanh tiêu đề" (`TitlebarSpec`, `WindowButtons`, `Narrow`, `NarrowDark`, `WeekMaxDark`); brief `docs/design-brief-titlebar.md`
Milestone: sau M5. Cỡ: M, 1 PR (có spike trước). Cũng làm luôn `min_size` 960×640 (mục `docs/to-do.md`).

## Mục tiêu

Bỏ title bar Windows. Header của app kiêm thanh tiêu đề: nút Thu nhỏ / Phóng to
(Khôi phục) / Đóng ở góc trên phải, kéo cửa sổ bằng khoảng trống của header
và đỉnh sidebar, double-click để phóng to, kéo mép để đổi cỡ. Hết lệch màu
title bar khi ép theme khác Windows (Q4 của PRP dark-mode).

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| `decorations: false`, `min_size` 960×640, viền 1px | Snap Layouts flyout, menu cửa sổ (Alt+Space) |
| Nhóm 3 nút 46×56, hover/nhấn/mất focus, Đóng đỏ | Tab tuỳ biến, search, menu bar trong header |
| Vùng kéo + double-click; vùng đổi cỡ 6px | Lưu vị trí/kích thước cửa sổ giữa các lần chạy (thêm sau nếu muốn) |
| Header co theo bề rộng (4 bậc, 960–1440) | Đổi màn Plan mode ngoài việc thêm nút cửa sổ |
| Đỉnh sidebar 56px (icon + "Dayflow" + tài khoản) | |
| Màn Thiết lập: dải 32px; Plan mode: nút cùng vị trí | |

## Rà design v2 (design-critique, 2026-12-10)

Design đủ để làm, không cần vẽ lại. Các điểm cần chốt hoặc điều chỉnh:

1. **Bóng và góc bo không phải mất.** iced 0.14 có
   `window::settings::PlatformSpecific { undecorated_shadow, corner_preference }`
   (Windows). Design vẽ "góc vuông, viền 1px, không bóng". Đề xuất **thử bật cả
   hai** trong spike; nếu Windows 11 cho bóng + góc bo thì bỏ viền 1px (DWM đã
   viền). Ảnh hưởng nhỏ tới design: chỉ bỏ viền ở một số trường hợp. (Q2)
2. **Lớp phủ dialog che cả nút cửa sổ** (design: "nút không nổi trên dialog").
   Hệ quả: mở form/dialog thì không thu nhỏ/đóng/kéo được cửa sổ bằng chuột tới
   khi đóng dialog. Với title bar gốc thì được. Đề xuất: **nút cửa sổ và vùng
   kéo vẫn hoạt động khi có dialog** (vẽ lớp phủ chừa dải trên, hoặc xếp nút lên
   trên lớp phủ). (Q1)
3. **Ẩn refresh ở 960–1099px.** Refresh cũng là chỗ hiện spinner "đang tải".
   Sidebar đã có trạng thái sync (có spinner) nên không mất thông tin; giữ
   đúng design, ghi rõ F5 làm mới (kiểm F5 đã gắn chưa, xem Rủi ro).
4. **Nút cửa sổ không nằm trong vòng Tab** (design chốt). Không có menu cửa
   sổ nên người chỉ dùng bàn phím vẫn có `Win+↑/↓`, `Alt+F4`: đủ. Không làm gì thêm.
5. **Mất focus:** chỉ đổi màu icon/chữ. Cần event focus từ winit; xem spike.
6. **Đầu sidebar đổi:** hiện là tên tài khoản + host (`ui/shell.rs::sidebar`).
   Design thay bằng icon app + "Dayflow" + tài khoản 12px; giữ host? Design chỉ ghi
   "tài khoản". Mặc định: username, bỏ host khỏi đầu sidebar (host vẫn ở
   Cài đặt tài khoản). (Q3)
7. **Font:** design dùng stack Segoe UI Variable trước Mona Sans: khớp app.

## Thiết kế

### 1. Cửa sổ (`main.rs`)

`window::Settings { decorations: false, min_size: Some(960×640), platform_specific: { undecorated_shadow, corner_preference }, ..}`. Kích thước ban đầu 1200×800 giữ nguyên.

### 2. Kit: `ui/kit/window_controls.rs`

- `metrics::window`: `BUTTON_W=46`, `ICON=10`, `RESIZE_BORDER=6`, `SETUP_STRIP_H=32`, các bậc bề rộng 1244/1137/1100/960 (kit giữ mọi số px).
- `window_controls(state: WindowState) -> Element<WindowMsg>`: 3 nút vẽ bằng `canvas` hoặc `svg` nét 1px (Octicons không có bộ này). State: `maximized`, `focused`. Màu: hover `bgColor-neutral-muted`, nhấn `button-invisible-bgColor-active`, Đóng hover `bgColor-danger-emphasis` + `fgColor-onEmphasis`, Đóng nhấn `button-danger-bgColor-active` (dark: `…-hover`). Tooltip 500ms từ kit có sẵn.
- `drag_area(content)`: bọc `mouse_area` với `on_press → window::drag`, `on_double_click → toggle_maximize`. Control con bắt chuột trước nên không kéo.
- `resize_frame(content)`: lớp trên cùng gồm 8 `mouse_area` 6px (4 cạnh, 4 góc), con trỏ resize, `on_press → window::drag_resize(dir)`. Ẩn khi phóng to. Là lớp cố định của `stack!` (không đổi hình cây, xem V16).
- Token sinh bởi `scripts/gen-kit-tokens.py`: thêm token nút cửa sổ nếu chưa có; test token đối chiếu `docs/design/v2/ds/primer/tokens.json` như kit hiện tại.

### 3. App

- `Message::Window(WindowMsg)`: `Minimize`, `ToggleMaximize`, `Close`, `Drag`, `Resize(Direction)`, `State { maximized, focused }`.
- `Close` gọi `iced::exit()` (hiện đóng cửa sổ = thoát app; không có tray).
- Theo dõi `maximized`/`focused`: subscription `window::events()` (Resized→hỏi `is_maximized`; Focused/Unfocused). Lưu trong `Dayflow`.
- `Dayflow.window` (kích thước) giữ.

### 4. Header (`ui/shell.rs`, `ui/plan.rs`)

- Thêm vào cuối hàng, sau refresh: kẻ dọc 1×24 `borderColor-muted`, 8px, nhóm nút. Header **không padding phải**, nút cao 56 (bằng header). Khoảng trống giữa `[Ngày | Tuần]` và "Lên kế hoạch" là `drag_area` (`flex:1`, min 80px).
- Tiêu đề tháng cũng là vùng kéo (design: giữ chuột trên chữ thì kéo).
- Co theo bề rộng `app.window.width` (4 bậc trong `TitlebarSpec` mục "steps"): ≥1244 đầy đủ; <1244 "Lên kế hoạch" → icon + tooltip; <1137 `[Ngày|Tuần]` → nút menu "Tuần ▾" (dùng `kit::select`/popover có sẵn); <1100 ẩn refresh, tiêu đề "T12, 2026" 16px, khe 8px.
- Plan mode: `ui/plan.rs::header` nhận cùng nhóm nút.
- Sidebar: đầu 56px = icon app 20px + "Dayflow" 14/600 + tài khoản; kéo được.
- Setup (`ui/setup.rs`): dải 32px nền `bgColor-muted`, kéo được + nút 46×32.
- Viền: khi không phóng to và không có bóng DWM (Q2): 1px `borderColor-default` quanh cả cửa sổ (container ngoài cùng của `view`).

### 5. Dialog

Theo Q1: lớp phủ không che dải trên cùng 56px (hoặc nút cửa sổ nằm trên lớp phủ). Mặc định đề xuất của Claude; nếu owner chọn theo design (che), bỏ bước này.

## Các bước triển khai

0. **Spike trên Windows 11** (owner chạy bản CI): `decorations:false` + `undecorated_shadow` + `corner_preference`; Aero Snap khi kéo vào mép; `Win+↑/↓`; click taskbar thu nhỏ/khôi phục; `--minimized` lúc autostart; nhận event focus; `window::drag` + double-click không xung đột. Kết quả ghi vào PRP (Kết quả spike), quyết định Q2.
1. `metrics::window` + token + `window_controls`, `drag_area`, `resize_frame` trong kit, thêm vào `--gallery`.
2. `WindowMsg`, subscription trạng thái, `Close`/`Minimize`/`ToggleMaximize`.
3. Nối vào header, sidebar, plan header, setup; co theo bề rộng; `min_size`.
4. Dialog theo Q1; viền theo Q2.
5. Ảnh chụp headless (Xvfb + lavapipe, light + dark, 1440 và 960) đưa vào PR để owner so với design.
6. Cập nhật `docs/DESIGN.md` (D9), `FEATURES.md`, `CLAUDE.md`, xoá mục `min_size` khỏi `docs/to-do.md`.

## Kiểm thử

- Unit: bậc co header theo bề rộng (hàm thuần `header_layout(width) -> HeaderLayout`, bảng 960/1099/1100/1136/1137/1243/1244/1440); hướng resize theo toạ độ (góc/cạnh, 6px); chọn icon Phóng to/Khôi phục; token nút cửa sổ khớp `tokens.json` light + dark; Đóng hover có tương phản ≥ 4.5:1 (trắng trên `#cf222e`).
- Mọi test hiện có chạy lại (không đổi grid).
- Thủ công trên Windows (owner): checklist ở mục Spike + kéo mép 8 hướng, double-click, 125%/150% scale, 2 màn hình, mở dialog rồi thu nhỏ/đóng, autostart `--minimized`, theme ép khác Windows (title bar hết lệch).
- Không test tự động được trên Linux: kéo/Snap/DWM (chỉ ảnh chụp bố cục).

## Rủi ro / câu hỏi mở

- **Mất Snap Layouts** (hover nút Phóng to): chấp nhận theo design.
- **Phím tắt F5** làm mới: chưa chắc đã có; nếu chưa, thêm trong PR này (nhỏ) vì design dựa vào nó ở 960px.
- Phóng to trên nhiều màn hình / taskbar tự ẩn: cửa sổ không viền phóng to có thể che taskbar hoặc tràn viền. Kiểm ở spike; cách chữa nếu cần là chừa 1px hoặc dùng `Fullscreen::None` + work area.
- Đóng cửa sổ = thoát app; chưa có tray (không đổi so với hiện nay).
- Phương án 2 (giữ khung gốc, mở rộng client area qua Win32) chỉ xét lại nếu spike cho thấy hỏng Aero Snap hoặc phóng to.

## Owner chốt

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Mở dialog/form thì nút cửa sổ và vùng kéo còn dùng được không? | **Còn dùng được** (lớp phủ chừa dải 56px trên cùng). Khác design v2 (che) |
| Q2 | Bóng + góc bo của Windows 11? | **Thử bật** `undecorated_shadow` + `corner_preference` ở spike; nếu chạy tốt thì bỏ viền 1px, nếu không thì theo design (viền 1px, góc vuông) |
| Q3 | Đầu sidebar: bỏ host, chỉ icon + "Dayflow" + tài khoản? | **Có** (host còn ở Cài đặt tài khoản) |
| Q4 | Nút Đóng thoát hẳn app? | **Có** (như hiện nay; tray để sau) |
| Q5 | Nhớ vị trí/kích thước cửa sổ lần sau? | **Chưa** (ngoài phạm vi; thêm vào `docs/to-do.md`) |

## Kết quả triển khai (2026-12-10)

Owner chốt Q1–Q5 theo đề xuất. Đã làm trong PR #39 (cùng brief + design):

- `ui/kit/window_controls.rs`: nút cửa sổ (glyph vẽ bằng canvas), `drag_area`, `resize_frame` (8 tay nắm 6px, ẩn khi phóng to), `app_mark`; `metrics::window`.
- `app.rs`: `Message::{Caption, WindowDrag, WindowResize, WindowMaximized, WindowFocus}`, `Dayflow.win`, F5 = làm mới.
- `main.rs`: `decorations: false`, `min_size` 960×640; trên Windows `undecorated_shadow: true` + `corner_preference: Round` (Q2). **Không vẽ viền 1px**: nếu trên Windows thấy mép cửa sổ không rõ (nhất là dark), bật viền bằng `surface::window_frame` (đã viết, chưa dùng).
- Header (`shell::header`, `plan::header`) qua `shell::caption_header`: cả hàng là vùng kéo, double-click phóng to/khôi phục, nút cao 56 (B). `header_layout(width)` có test cho 4 bậc.
- Sidebar: đầu 56px = icon + "Dayflow" + tài khoản, kéo được (Q3: bỏ host). Setup: dải 32px.
- Q1: khi form/dialog mở, lớp `caption_overlay` đặt nút cửa sổ và vùng kéo lên trên lớp phủ.

Lệch khỏi design v2:
- Bậc 1100–1136px: `[Ngày | Tuần]` thành **một nút bấm đổi sang chế độ còn lại** (nhãn là chế độ hiện tại, tooltip nói rõ), không phải menu thả xuống "Tuần ▾", vì menu cần thêm trạng thái popover; phím `D`/`W` vẫn dùng được. Nếu owner muốn menu thật, làm sau.
- Nút "Lên kế hoạch" dạng icon dùng `icon_button` (32×32).
- Vòng Tab vẫn có điểm dừng Refresh khi nút bị ẩn (<1100px): Tab một lần "trống".
- Plan mode: dòng gợi ý "Kéo từ Hôm nay…" ẩn khi header hẹp.

### Spike (owner, trên bản CI)
Chưa kiểm được trên Linux. Cần thử trên Windows 11: bóng + góc bo; Aero Snap khi kéo vào mép; `Win+↑/↓`; click taskbar; autostart `--minimized`; double-click phóng to; kéo 8 hướng; phóng to có che taskbar không (nhiều màn hình, taskbar tự ẩn); mở form rồi thu nhỏ/đóng; 125%/150%.
