# Design brief: lịch tháng nhỏ ở sidebar (UI-12), design v4

> Trạng thái: draft (2026-12-15). Bổ sung cho `docs/design-brief.md` (v2),
> `docs/design-brief-titlebar.md` và `docs/design-brief-settings.md`; chỉ nói về
> lịch tháng nhỏ. Yêu cầu sản phẩm: `docs/PRD.md` R9, feature `UI-12` trong
> `docs/FEATURES.md`. Khi owner chốt thiết kế: export ảnh vào
> `docs/images/designs/` (tên `UI-12 · ...`), nguồn vào `docs/design/v4/`, ghi
> lệch khỏi design system vào `docs/DESIGN.md`, rồi viết PRP `mini-month`.

## Cách dùng

1. Mở project Claude Design của Dayflow (design **v3**) hoặc tạo mới và chọn
   design system **"GitHub Primer"**.
2. Đính kèm `docs/design/v3/` (Week view light/dark, Cài đặt) làm nền. Ảnh
   tham khảo bố cục do owner cung cấp: lịch tháng nhỏ của Outlook (tiêu đề tháng
   + hai nút ↑ ↓, hàng thứ, tuần đang xem tô cả hàng, hôm nay là chấm tròn, nút
   thu gọn ở đáy lưới). **Chỉ lấy ý tưởng bố cục**, không chép màu hay font.
3. Dán mục **"Brief cho Claude Design"**. Xuất thành **design v4** (v3 + các
   artboard mới; không đổi artboard cũ).
4. Đầu ra: mục 7.

Brief không chép token: "GitHub Primer" là nguồn duy nhất cho màu, chữ,
spacing. Mục 3 chỉ ghi token nào dùng ở đâu.

---

## Brief cho Claude Design

### 1. Việc cần làm

Sidebar của Dayflow hiện chỉ có tên app, danh sách **Lịch** (checkbox + chấm
màu) và nút ở đáy. Thêm **lịch tháng nhỏ** nằm giữa phần tên app và danh sách
Lịch, để người dùng nhảy tới một ngày bất kỳ bằng một cú click và thấy tuần
đang xem nằm ở đâu trong tháng. Đây là công cụ **điều hướng**, không phải view
tháng: **không hiện event**, không chấm báo bận. Giữ đúng tinh thần Dayflow:
gọn, yên tĩnh, chữ tiếng Việt.

### 2. Ràng buộc kỹ thuật

App Rust + iced 0.14, vẽ GPU, dùng UI kit Primer có sẵn. Vì vậy:

- Chỉ dùng màu phẳng, không gradient/blur/bóng. Ô ngày là hình chữ nhật hoặc
  hình tròn đơn giản; không animation (đổi tháng đổi tức thì).
- Sidebar rộng **200–360px** (mặc định 240px, người dùng kéo được). Lưới phải co
  giãn theo bề rộng: 7 cột chia đều, ô cao cố định. Vẽ ở 240px và ở 200px.
- Cửa sổ tối thiểu **960×640**. Lưới luôn **6 hàng** (kể cả tháng chỉ cần 5) để
  sidebar không nhảy chiều cao khi đổi tháng. Danh sách Lịch bên dưới phải còn
  chỗ ở cửa sổ thấp nhất (vẽ cả trường hợp này, danh sách cuộn được).
- Điều khiển **hoàn toàn bằng phím**: Tab vào lưới; mũi tên di chuyển ô ngày,
  `Enter` chọn, `PageUp`/`PageDown` đổi tháng. Vẽ **focus ring 2px**
  `bgColor-accent-emphasis` trên nút ‹ ›, nút thu gọn và ô ngày đang focus.
- Chữ tiếng Việt, tuần bắt đầu **thứ Hai** (T2 T3 T4 T5 T6 T7 CN), Segoe UI,
  không emoji. Tiêu đề: "Tháng 12, 2026".
- Số trong ô dùng chữ số tabular nếu có (cho thẳng cột).

### 3. Token

| Phần | Token |
|---|---|
| Nền khối lịch nhỏ | trong suốt trên nền sidebar (`bgColor-muted`); không viền, không card |
| Tiêu đề tháng | `fgColor-default`, title-small semibold |
| Nút ‹ › và nút thu gọn | IconButton invisible của kit; hover `bgColor-neutral-muted` |
| Hàng thứ (T2..CN) | `fgColor-muted`, caption 12px |
| Số ngày trong tháng | `fgColor-default`, body-small |
| Số ngày ngoài tháng | `fgColor-muted` (nhạt hơn nhưng vẫn đọc được, đạt AA) |
| Ô hover | `bgColor-neutral-muted`, bo 6px |
| Hôm nay | chấm tròn đặc `bgColor-accent-emphasis`, số `fgColor-onEmphasis` semibold |
| Ngày/tuần đang xem | nền `bgColor-accent-muted`; tuần = cả hàng tô liền (bo 6px hai đầu hàng), ngày = một ô |
| Ngày đang xem **và** là hôm nay | chấm đặc đè lên nền tô |
| Ngày đang chọn bằng phím | focus ring 2px `bgColor-accent-emphasis` |

Cuối tuần không tô khác ngày thường.

### 4. Bố cục và nội dung

#### 4.1 Vị trí

Dưới hàng tên app/avatar, trên nhãn "Lịch". Chiều ngang sát lề sidebar (padding
bằng danh sách Lịch bên dưới: 16px). Cách danh sách Lịch bằng một đường kẻ
mảnh `borderColor-muted` và khoảng trắng 12px.

#### 4.2 Cấu trúc (từ trên xuống)

1. **Hàng tiêu đề** (cao 32px): "Tháng 12, 2026" bên trái; bên phải hai nút icon
   **‹** **›** (đổi tháng). Tooltip: "Tháng trước (PageUp)", "Tháng sau
   (PageDown)".
2. **Hàng thứ**: T2 … CN, căn giữa từng cột.
3. **Lưới 6×7**: ô cao 28px, số căn giữa. Ô ngày hôm nay là chấm tròn đường kính
   24px.
4. **Nút thu gọn** ở đáy khối (icon chevron lên/xuống căn giữa, như ảnh tham
   khảo, cao 20px): thu gọn thì ẩn hàng thứ + lưới, chỉ còn hàng tiêu đề (vẫn
   có ‹ ›); trạng thái nhớ qua các lần mở.

#### 4.3 Hành vi cần thể hiện (ghi chú trên artboard)

- Click một ngày → lưới chính nhảy tới ngày đó; vẫn ở chế độ Ngày hoặc Tuần.
- Chế độ **Tuần**: cả hàng chứa ngày đang xem được tô. Chế độ **Ngày**: chỉ ô
  đó. Click ngày ngoài tháng → chuyển luôn sang tháng đó.
- Tháng hiển thị theo ngày đang xem; bấm ‹ › thì lưới đổi tháng nhưng phần tô
  tuần/ngày đang xem **vẫn ở tháng cũ** (có thể không thấy trong lưới).
- **Plan mode** (chỉ hôm nay + ngày mai): lịch nhỏ mờ 50%, không bấm được; vẽ
  trạng thái này.

#### 4.4 Trạng thái cần vẽ

- Light và dark: sidebar đầy đủ (tên app, lịch nhỏ, danh sách Lịch, đáy) ở 1440×900
  trên nền week view; chế độ **Tuần**.
- Chế độ **Ngày** (tô một ô); tuần đang xem **vắt qua hai tháng** (hàng bị tô có
  ngày ngoài tháng).
- Hôm nay nằm ngoài tuần đang xem; hôm nay nằm trong tuần đang xem.
- Ô ngày: thường, ngoài tháng, hover, focus, hôm nay, đang xem, hôm nay + đang
  xem. Nút ‹ ›: thường, hover, focus.
- Thu gọn và mở rộng (light + dark).
- Sidebar rộng 200px và 360px (ô co giãn thế nào; chữ không bị cắt).
- Cửa sổ 960×640: lịch nhỏ + danh sách Lịch dài 8 mục (cuộn).
- Plan mode (mờ).

### 5. Không làm

- Không chấm/gạch báo ngày có event, không tô theo mật độ bận (hỏi lại sau nếu
  cần, vì phải tải cả tháng).
- Không chọn khoảng nhiều ngày, không kéo thả event vào lịch nhỏ, không hiện số
  tuần, không ngày lễ, không menu chuột phải.
- Không nút "Hôm nay" riêng (header chính đã có); không chọn năm.
- Không blur/acrylic/gradient/shadow; không emoji.

### 6. Lệch khỏi design system (đã chủ đích)

- Primer không có component lịch tháng; vẽ đơn giản bằng token có sẵn, không
  theo Primer DatePicker.
- Hàng tuần đang xem tô liền thay vì từng ô riêng lẻ (theo ảnh tham khảo).

### 7. Đầu ra mong muốn

1. Sidebar có lịch nhỏ, **light** và **dark**, 1440×900 (week view phía sau).
2. Các trạng thái ở 4.4 (lưới nhỏ hoặc artboard riêng).
3. Sidebar 200px và 360px; cửa sổ 960×640.
4. Artboard chú thích: kích thước (px), token, thứ tự Tab và phím.
5. Ghi nơi bạn lệch khỏi brief và lý do.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- Phần thuần: `dayflow-core` thêm hàm dựng lưới 42 ô từ (năm, tháng), tuần bắt
  đầu thứ Hai, có test (tháng bắt đầu Chủ nhật, tháng 28 ngày, tháng 6 tuần).
  Tái dùng `view::week_start`.
- Trạng thái: `MainState.mini_month` (tháng đang hiện) đồng bộ lại khi
  `anchor` đổi; `[ui] mini_month_collapsed` trong config.
- Click ngày = đặt `anchor` rồi `after_navigation()` (đã có cho Prev/Next/Today),
  không thêm đường fetch mới. Không tải dữ liệu cho tháng đang xem.
- Màu và px chỉ trong `ui/kit/` (quy ước): thêm component `mini_month` vào kit;
  `FocusStop` mới cho lưới; sidebar phải cuộn khi thấp (kiểm DE006).
