# PRP: Kéo đổi độ rộng sidebar (UI-10)

Status: implemented 2026-12-11 (chờ owner thử trên Windows). Approved 2026-12-11 (owner "okay": Q1–Q7 theo đề xuất)
PRD ref: UI (app desktop gọn, tuỳ chỉnh được)
Features: UI-10 (phụ thuộc UI-1, UI-9)
Milestone: sau M5. Cỡ: S, 1 PR.

## Mục tiêu

Sidebar trái (danh sách lịch, trạng thái sync, nút giao diện/cài đặt) hiện cố
định 240px (`metrics::grid::SIDEBAR_WIDTH`). Cho owner kéo mép phải sidebar để
đổi độ rộng **trong khoảng cố định min–max**, nhớ lại ở lần mở sau. Lý do: tên
lịch dài bị cắt, hoặc ngược lại muốn nhường chỗ cho lưới tuần.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Tay nắm kéo ở mép phải sidebar, con trỏ `ResizingHorizontally` | Thu gọn/ẩn hẳn sidebar (có thể làm sau, feature riêng) |
| Giới hạn min/max, kẹp theo cỡ cửa sổ | Phím tắt đổi độ rộng |
| Double-click tay nắm = về mặc định 240 | Đổi độ rộng cột "Hôm nay" của Plan mode |
| Lưu vào `[ui] sidebar_width` | Màn Thiết lập (không có sidebar) |
| Header/popover tính lại theo độ rộng mới | |

## Thiết kế

### Hằng số (`ui/kit/metrics.rs`, mod `grid`)

`SIDEBAR_WIDTH` (240) giữ làm mặc định, thêm `SIDEBAR_MIN = 200`,
`SIDEBAR_MAX = 360`, `SIDEBAR_HANDLE = 6` (vùng bắt chuột; vạch nhìn thấy vẫn là
viền 1px sẵn có của panel, đậm lên màu `border_emphasis` khi hover/kéo).

### Config (`dayflow-core`)

`UiState.sidebar_width: Option<f32>`, `serde(skip_serializing_if = None)`: không
ghi khi là mặc định. Đọc ra thì kẹp vào [MIN, MAX], giá trị rác (NaN, âm) coi
như mặc định. Hàm thuần `sidebar_width_for(stored, window_width) -> f32` (kẹp
thêm `max <= window_width - GRID_MIN`, xem Q2) để test đơn vị.

### Trạng thái và tương tác (`app.rs`, `app/sidebar.rs`)

- `MainState.sidebar_drag: Option<SidebarDrag { start_x, start_width }>`.
- `Message::SidebarDragStart`, `SidebarDragMove(x)`, `SidebarDragEnd`,
  `SidebarReset` (double-click).
- Tay nắm là `mouse_area` hẹp đặt cạnh sidebar trong `shell`; khi đang kéo,
  `subscription()` thêm `iced::event::listen_with` bắt `CursorMoved` /
  `ButtonReleased` toàn cửa sổ (kéo ra ngoài tay nắm vẫn chạy; thả chuột ở
  ngoài cửa sổ vẫn kết thúc). Lưu config **khi thả**, không lưu từng frame.
- Đang kéo: width = clamp(start_width + dx), vẽ lại mỗi frame (grid canvas
  `Cache` xoá vì bề rộng lưới đổi; kiểm không giật). Chặn các gesture khác của
  lưới trong lúc kéo.
- Vùng đổi cỡ cửa sổ 6px ở mép ngoài (UI-9) không đụng tay nắm vì tay nắm nằm
  bên trong cửa sổ.

### Các chỗ phụ thuộc độ rộng sidebar

1. `shell::sidebar`: `.width(...)` lấy từ app thay vì hằng số.
2. `app.rs::theme_menu_layer`: neo popover theo độ rộng hiện tại.
3. `header_layout(width)` (các mốc 1244/1137/...) tính theo bề rộng cả cửa sổ
   với sidebar 240. Truyền **bề rộng hiệu dụng** = `window_width -
   (sidebar - 240)`, để mốc co header vẫn đúng khi sidebar rộng ra. Chỗ này
   chạm vùng DE009 (nút "Tạo" co lại khi tiêu đề dài); thread DE009 đang sửa
   `header_layout`, nên PR này **rebase sau DE009** và chỉ đổi đầu vào của hàm.
4. Plan mode: cột "Hôm nay" cố định 300px; kiểm ở cửa sổ 960 + sidebar 360 vẫn
   còn chỗ cho ít nhất 1 ngày (xem Q2).

## Các bước triển khai

1. Hằng số + `UiState.sidebar_width` + hàm `sidebar_width_for` + test.
2. State/message/subscription kéo, double-click reset, lưu khi thả.
3. Nối vào sidebar view, popover theme, `header_layout`.
4. Cập nhật CLAUDE.md (Status), FEATURES.md, PRP này -> done.

## Kiểm thử

- Unit: kẹp min/max, giá trị rác, kẹp theo cỡ cửa sổ, serde không ghi khi mặc
  định, round trip config; máy trạng thái kéo (start -> move -> end, move khi
  không kéo bị bỏ qua, reset).
- Thủ công trên Windows (CI artifact): kéo mượt không giật ở lưới tuần và Plan
  mode; con trỏ đổi đúng; thả chuột ngoài cửa sổ; double-click reset; đóng mở
  app còn nhớ; cửa sổ 960 + sidebar 360 không vỡ header/lưới; dark mode; scale
  125-150%.

## Rủi ro / câu hỏi mở

Rủi ro: vẽ lại lưới canvas mỗi frame khi kéo (nếu giật, chỉ đổi bề rộng khi
thả hoặc throttle); subscription chuột toàn cục có thể xung đột với gesture
lưới (chặn bằng `sidebar_drag.is_some()`).

**Owner chốt** (mỗi câu có đề xuất mặc định):

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Khoảng min–max | 200–360px, mặc định 240 |
| Q2 | Kẹp theo cửa sổ nhỏ | Tối đa = min(360, bề rộng cửa sổ − 600) để lưới luôn ≥ 600px; ở 960px max thực tế 360 |
| Q3 | Reset | Double-click tay nắm về 240 |
| Q4 | Lưu ở đâu | `[ui] sidebar_width` trong config, chỉ ghi khi khác mặc định, lưu khi thả chuột |
| Q5 | Dấu hiệu tay nắm | Vùng bắt 6px, không thêm biểu tượng; vạch 1px đậm lên khi hover/kéo; con trỏ resize ngang |
| Q6 | Phím tắt / thu gọn sidebar | Không làm trong feature này |
| Q7 | Thứ tự với DE009 | PR này đợi DE009 merge rồi rebase (cùng chạm `header_layout`) |
