# Design brief: màn hình Cài đặt (UI-11), design v3

> Trạng thái: draft (2026-12-13). Bổ sung cho `docs/design-brief.md` (v2) và
> `docs/design-brief-titlebar.md`; chỉ nói về Cài đặt. Khi owner chốt thiết
> kế: export ảnh vào `docs/images/designs/` (tên `UI-11 · ...`) và nguồn vào
> `docs/design/v3/`, ghi lệch khỏi design system vào `docs/DESIGN.md`, rồi
> PRP `settings` mới được implement. Phân tích nằm ở
> `docs/notes/2026-12-13-settings-pm-feedback.md`.

## Cách dùng

1. Mở project Claude Design của Dayflow (design **v2**, đã có title bar riêng)
   hoặc tạo mới và chọn design system **"GitHub Primer"**.
2. Đính kèm `docs/design/v2/` (Week view light/dark, Narrow, WindowButtons) và
   `docs/images/designs/Form · tạo mới.png` (mẫu dialog) làm nền.
3. Dán mục **"Brief cho Claude Design"**. Xuất thành **design v3** (v2 + các
   artboard Cài đặt; không đổi artboard cũ).
4. Đầu ra: mục 7.

Brief không chép token: "GitHub Primer" là nguồn duy nhất cho màu, chữ,
spacing. Mục 3 chỉ ghi token nào dùng ở đâu.

---

## Brief cho Claude Design

### 1. Việc cần làm

Dayflow (lịch CalDAV cho Windows) cần **một chỗ duy nhất** để đổi tuỳ chọn.
Hiện chúng rải rác: nút Giao diện ở sidebar, bánh răng mở màn thiết lập tài
khoản, còn giờ nhắc/múi giờ phải sửa file. Thiết kế **hộp Cài đặt**: dialog
lớn nằm giữa cửa sổ, **thanh mục bên trái + nội dung bên phải**, giống
Preferences của GitHub Desktop. Người dùng chỉ một người, vào hiếm (đặt một
lần rồi quên) → ưu tiên rõ ràng, gọn, không rườm rà.

### 2. Ràng buộc kỹ thuật

App Rust + iced 0.14, vẽ GPU, dùng UI kit Primer có sẵn (Dialog, Segmented,
Select, Checkbox, Button, Input, Notice, Tooltip). Vì vậy:

- Dùng lại **Dialog** hiện có (nền phủ mờ, thanh tiêu đề dialog, chân dialog
  cố định). Không panel trượt, không animation phức tạp.
- **Công tắc bật/tắt dạng Primer ToggleSwitch** (hiện kit chưa có, sẽ thêm):
  vẽ bằng màu đặc, không gradient/blur/bóng chồng.
- **Áp dụng ngay, không có nút Lưu/Huỷ**: chân dialog chỉ có **Đóng**. Ô nhập
  tự do (giờ nhắc, múi giờ) báo lỗi ngay dưới ô khi không hợp lệ.
- Phải điều khiển **hoàn toàn bằng phím** (Tab theo thứ tự, mũi tên đổi mục,
  `Esc` đóng); vẽ focus ring 2px `bgColor-accent-emphasis` trên thanh mục và
  mọi control.
- Cửa sổ tối thiểu **960×640**; dialog **tối đa 760×560**, thu theo cửa sổ
  (chân dialog luôn thấy, nội dung cuộn khi thấp).
- Nút cửa sổ + vùng kéo của title bar v2 vẫn dùng được khi dialog mở (nằm
  dưới lớp phủ như các dialog khác).
- Chữ tiếng Việt, giờ 24h, Segoe UI. Không emoji.

### 3. Token

| Phần | Token |
|---|---|
| Dialog, nền | `bgColor-default`; lớp phủ như dialog hiện có |
| Thanh mục trái (180px) | `bgColor-muted`, viền phải `borderColor-muted` |
| Mục thường / hover | trong suốt / `bgColor-neutral-muted` |
| Mục đang chọn | `bgColor-neutral-muted` + vạch trái 2px `bgColor-accent-emphasis`, chữ semibold |
| Tiêu đề nhóm trong nội dung | `fgColor-default`, cỡ heading nhỏ, kẻ `borderColor-muted` dưới |
| Nhãn hàng / mô tả | `fgColor-default` / `fgColor-muted` (12px) |
| Công tắc bật / tắt | nền `bgColor-accent-emphasis` / `bgColor-neutral-emphasis`, núm `fgColor-onEmphasis` |
| Ô lỗi | viền `borderColor-danger-emphasis`, chữ lỗi `fgColor-danger` |
| Nút nguy hiểm ("Quên mật khẩu") | Button danger (outline) của Primer |

### 4. Bố cục và nội dung

#### 4.1 Khung

Dialog 760×560 (light, rồi dark). Đầu dialog: "Cài đặt" + nút đóng `✕`. Thân:
thanh mục trái 180px + vùng nội dung (padding 24px, mỗi **hàng cài đặt** =
nhãn + mô tả ngắn bên trái, control bên phải, cao tối thiểu 56px, kẻ mảnh
giữa các hàng). Chân: nút **Đóng** (bên phải).

#### 4.2 Bốn mục (thứ tự trên thanh mục)

1. **Giao diện** (icon sun/moon)
   - Chế độ màu: Segmented 3 nút **Theo Windows | Sáng | Tối**.
   - Độ rộng sidebar: chữ "240 px" + nút nhỏ **Đặt lại** (chỉ bật khi khác
     mặc định). Mô tả: "Kéo mép sidebar để đổi."
   - Múi giờ: Select với dòng đầu **"Theo máy (Asia/Ho_Chi_Minh)"** rồi danh
     sách múi giờ (có ô gõ để lọc). Khi chọn tay: dòng mô tả hiện
     "Đang ghi đè múi giờ của máy" + liên kết "Dùng múi giờ của máy".
2. **Lên kế hoạch** (icon calendar)
   - Nhắc lên kế hoạch mỗi tối: công tắc + ô giờ `21:00` (chỉ bật khi công
     tắc bật). Mô tả: "Hiện thanh nhắc khi mở Dayflow sau giờ này."
3. **Thông báo và khởi động** (icon bell)
   - Tự chạy cùng Windows: công tắc. Mô tả: "Mở Dayflow thu nhỏ khi bạn đăng
     nhập."
   - Thông báo nhắc nhở (toast): **vẽ ở trạng thái "sắp có"**: hàng xám, công
     tắc tắt/khoá, nhãn "Sắp có". (Tính năng đang lên kế hoạch; chỗ này để
     chừa sẵn.)
4. **Tài khoản** (icon person)
   - Khối thông tin: URL máy chủ (ẩn đường dẫn nếu dài, ellipsis giữa), tên
     đăng nhập, dòng "Mật khẩu: đã lưu trong Windows Credential Manager"
     (không bao giờ hiện mật khẩu).
   - Nút **Sửa kết nối…** (mở màn Thiết lập sẵn có).
   - Nút nguy hiểm **Quên mật khẩu đã lưu** + dialog xác nhận nhỏ ("Dayflow sẽ
     hỏi lại mật khẩu ở lần mở sau." [Huỷ] [Quên mật khẩu]).

#### 4.3 Trạng thái cần vẽ

- Light và dark của 4 mục (tối thiểu: Giao diện, Tài khoản ở cả hai).
- Mục Giao diện khi múi giờ **ghi đè** và khi **theo máy**.
- Ô giờ nhắc **lỗi** ("Nhập giờ dạng 21:00") và ô **bị khoá** (công tắc tắt).
- Công tắc: tắt, bật, hover, focus, khoá, trong light + dark.
- Hàng thanh mục: thường, hover, chọn, focus.
- Dialog xác nhận "Quên mật khẩu".
- Cửa sổ thấp (960×640): nội dung cuộn, chân dialog cố định.

#### 4.4 Lối vào

- Bánh răng sidebar (hiện "Cài đặt tài khoản") đổi tooltip thành **"Cài đặt
  (Ctrl+,)"** và mở hộp này. Vẽ sidebar dưới cùng với tooltip.
- Nút Giao diện (mặt trời/mặt trăng) cạnh bánh răng **giữ nguyên**.

### 5. Không làm

- Không ô tìm kiếm, không nút Lưu/Huỷ/Áp dụng, không "khôi phục mặc định" toàn
  cục, không import/export, không tuỳ biến phím tắt.
- Không đưa lịch ẩn/hiện, Plan 1/3 ngày vào đây (đã có ở sidebar/phím tắt).
- Không blur/acrylic/gradient/shadow chồng; không emoji.

### 6. Lệch khỏi design system (đã chủ đích)

- Thanh mục trái trong dialog: Primer có NavList, ở đây vẽ đơn giản hơn
  (không nhóm lồng).
- Không có animation chuyển mục; công tắc đổi trạng thái tức thì.

### 7. Đầu ra mong muốn

1. Dialog Cài đặt, 4 mục, **light** và **dark**, 1440×900 (week view mờ phía sau).
2. Trạng thái ở 4.3 (lưới nhỏ hoặc artboard riêng).
3. Dialog 960×640 (cửa sổ thấp).
4. Sidebar có tooltip bánh răng mới.
5. Artboard chú thích: kích thước (px), token, thứ tự Tab.
6. Ghi nơi bạn lệch khỏi brief và lý do.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- Kit cần thêm: `toggle` (ToggleSwitch) và `nav_list` (thanh mục dọc); còn lại
  tái dùng. Màu/px chỉ trong `ui/kit/` (quy ước), view chỉ ghép component.
- Dialog hiện cap `max_height 760`, cửa sổ tối thiểu 640 → chân phải cố định
  (DE006).
- "Sắp có" của thông báo: thay bằng hàng thật khi PRP `notifications` ra.
