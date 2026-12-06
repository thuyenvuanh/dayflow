# Design brief: Dayflow UI theo GitHub Primer

> Trạng thái: v1 (2026-12-06). Owner tự thiết kế trong Claude Design.
> Nguồn: `docs/PRD.md` v2, `docs/FEATURES.md`, `docs/DESIGN.md` (D4).
> Token lấy từ `@primer/primitives` 11.10.0 (theme `light` và `dark`).

## Cách dùng

1. Dán toàn bộ mục **"Brief cho Claude Design"** (từ heading đó tới hết file)
   vào Claude Design. Có thể dán từng màn hình ở mục 6 nếu muốn làm lần lượt.
2. Làm theo thứ tự ưu tiên ở mục 8 (M2 trước, Plan mode sau cùng).
3. Khi chốt: export ảnh từng màn hình (light + dark) vào `docs/images/design/`
   với tên `<màn-hình>-<light|dark>.png`, ghi lại các lệch so với token Primer
   vào `docs/DESIGN.md` mục UI. PRP `week-view` và `event-form` sẽ dẫn chiếu
   ảnh này.

---

## Brief cho Claude Design

### 1. Sản phẩm

**Dayflow** là app lịch desktop cho **Windows**, đọc và sửa lịch trên một
CalDAV server cá nhân (đồng bộ với iPhone). Một người dùng duy nhất.

Định vị: công cụ cho **nghi thức lên kế hoạch buổi tối**: mỗi tối người dùng
mở app, nhìn lại hôm nay, kéo thả để xếp việc cho ngày mai trong dưới 5 phút.
Không phải app quản lý lịch đầy đủ. UI phải **sạch, yên tĩnh, đọc nhanh**, mở
5–6 lần/ngày.

Không có: month view, todo, mời họp, tạo chuỗi lặp mới, nhiều tài khoản.

### 2. Ràng buộc nền tảng (quan trọng)

Đây **không phải web app**. App viết bằng Rust + [iced](https://iced.rs) 0.14,
vẽ bằng GPU. Thiết kế cần làm được trong giới hạn sau:

- Dùng **title bar gốc của Windows**; không vẽ title bar riêng.
- Cửa sổ: thiết kế ở **1440×900**, kiểm tra ở cỡ tối thiểu **960×640**. Màn
  hình Windows thường scale 125–150%, nên chữ không nhỏ hơn 12px.
- Không có CSS: tránh blur/backdrop-filter, gradient phức tạp, nhiều lớp shadow
  chồng. Được dùng: màu đặc, alpha, viền, bo góc, **một** shadow đơn giản cho
  overlay.
- Lưới giờ, event chip, dải travel time là **widget tự vẽ** (canvas). Hoạ tiết
  đơn giản như sọc chéo là được.
- Animation tối thiểu (hover, chuyển trạng thái). Không thiết kế dựa vào motion.
- Bàn phím quan trọng: mọi control có trạng thái focus rõ.
- Chuột là chính (không thiết kế cho cảm ứng), hover state cần có.
- Icon: **Octicons** (bộ icon của Primer, MIT), 16px, vẽ được dạng SVG.

### 3. Design system: GitHub Primer

Theo [Primer](https://primer.style) (functional tokens của
`@primer/primitives`), chuyển sang desktop. Dùng **tên token Primer** trong
thiết kế; hex dưới đây để tham chiếu.

#### 3.1 Màu chức năng

| Token | Light | Dark | Dùng cho |
|---|---|---|---|
| `bgColor-default` | `#ffffff` | `#0d1117` | Vùng lưới lịch, form |
| `bgColor-muted` | `#f6f8fa` | `#151b23` | Sidebar, header lưới, dải cả ngày |
| `bgColor-inset` | `#f6f8fa` | `#010409` | Ô ngoài giờ làm việc (tuỳ chọn) |
| `fgColor-default` | `#1f2328` | `#f0f6fc` | Chữ chính |
| `fgColor-muted` | `#59636e` | `#9198a1` | Nhãn giờ, thông tin phụ |
| `fgColor-disabled` | `#818b98` | `#656c76` | Lịch đang ẩn |
| `borderColor-default` | `#d1d9e0` | `#3d444d` | Viền control, đường giờ chính |
| `borderColor-muted` | `#d1d9e0b3` | `#3d444db3` | Đường 30 phút, phân cách nhẹ |
| `fgColor-accent` | `#0969da` | `#4493f8` | Link, ngày hôm nay |
| `bgColor-accent-emphasis` | `#0969da` | `#1f6feb` | Nút chính, badge ngày hôm nay, đường "bây giờ" |
| `bgColor-accent-muted` | `#ddf4ff` | `#388bfd1a` | Mục đang chọn trong list |
| `fgColor-success` | `#1a7f37` | `#3fb950` | "Đã đồng bộ" |
| `bgColor-success-emphasis` | `#1f883d` | `#238636` | Nút "Lưu" (Primer primary) |
| `fgColor-attention` / `bgColor-attention-muted` | `#9a6700` / `#fff8c5` | `#d29922` / `#bb800926` | Cảnh báo travel time chồng, mất kết nối |
| `fgColor-danger` / `bgColor-danger-muted` | `#d1242f` / `#ffebe9` | `#f85149` / `#f851491a` | Lỗi đăng nhập, lỗi ghi |
| `bgColor-danger-emphasis` | `#cf222e` | `#da3633` | Nút "Xoá" trong dialog xác nhận |
| `overlay-bgColor` | `#ffffff` | `#010409` | Popover, dialog, menu |
| `fgColor-onEmphasis` | `#ffffff` | `#ffffff` | Chữ trên nền emphasis |

Shadow (chỉ cho overlay): `shadow-floating-small` (light: viền 1px
`#d1d9e040` + `0 6px 18px #25292e1f`). Dark: chỉ viền `borderColor-default`,
không cần shadow.

Focus: viền 2px `bgColor-accent-emphasis`, cách control 2px (Primer focus
ring).

#### 3.2 Màu lịch

Mỗi lịch có màu riêng do **server/iPhone quyết định** (hex bất kỳ, thuộc tính
`calendar-color`). Thiết kế event chip để chạy với **màu bất kỳ**:

- Thanh dọc 3–4px bên trái chip = màu lịch đặc.
- Nền chip = màu lịch pha alpha (~16% light, ~24% dark) trên `bgColor-default`.
- Chữ chip luôn `fgColor-default` (không lấy màu lịch cho chữ, để đảm bảo
  tương phản với mọi màu).
- Chip đang chọn: nền đặc màu lịch, chữ `fgColor-onEmphasis`, hoặc thêm viền
  2px; chọn cách nào đọc tốt với cả màu vàng nhạt.

Để vẽ mẫu, dùng 4 lịch giả với màu từ Primer **display colors**:
`display-blue` (Công việc), `display-green` (Cá nhân), `display-orange`
(Gia đình), `display-purple` (Học). Kiểm tra thêm một màu khó: vàng
`display-yellow` và một màu xám.

| Display | Light emphasis / muted | Dark emphasis / muted |
|---|---|---|
| blue | `#006edb` / `#d1f0ff` | `#005bd1` / `#001a47` |
| green | `#2c8141` / `#caf7ca` | `#2f6f37` / `#122117` |
| orange | `#b8500f` / `#ffe7d1` | `#984b10` / `#311708` |
| purple | `#894ceb` / `#f1e5ff` | `#7730e8` / `#211047` |
| yellow | `#946a00` / `#ffec9e` | `#895906` / `#2e1a00` |

#### 3.3 Chữ

- Font: **Segoe UI Variable** (font hệ thống Windows; nằm trong font stack của
  Primer). Không dùng Mona Sans để tránh nhúng font.
- Thang (Primer text styles, px):

| Style | Cỡ / line-height | Weight | Dùng cho |
|---|---|---|---|
| title-large | 32 / 1.5 | 600 | Không dùng (quá to cho desktop app) |
| title-medium | 20 / 1.625 | 600 | Tháng/năm ở header, tiêu đề dialog |
| title-small | 16 / 1.5 | 600 | Tiêu đề panel chi tiết, tên ngày trong Plan mode |
| body-medium | 14 / 1.5 | 400 | Mặc định: form, sidebar, menu |
| body-small | 12 / 1.625 | 400 | Event chip, nhãn giờ, metadata |
| caption | 12 / 1.25 | 400 | Badge, travel time label |

Event chip: tiêu đề 12px weight 600, giờ 12px 400 `fgColor-muted`.
Số trong giờ dùng tabular figures nếu được.

#### 3.4 Khoảng cách, kích thước, bo góc

- Lưới 4px: 4, 8, 12, 16, 24, 32 (Primer `base-size-*`).
- Control: small 28px, **medium 32px (mặc định)**, large 40px.
- Bo góc: `borderRadius-small` 3px (chip nhỏ, checkbox), `borderRadius-medium`
  6px (nút, input, event chip), `borderRadius-large` 12px (dialog, popover),
  `full` (badge, avatar màu lịch).
- Gap: condensed 8px, normal 16px, spacious 24px.
- Lưới giờ: 1 giờ = **48px** (15 phút = 12px, bằng bước snap khi kéo).
  Cột nhãn giờ rộng 56px.

#### 3.5 Component Primer tương ứng

| Phần của Dayflow | Component Primer |
|---|---|
| Khung app (sidebar + vùng chính) | `PageLayout` / `SplitPageLayout` (pane trái 240px) |
| Danh sách lịch | `ActionList` với `Checkbox` + chấm màu leading |
| Trước / Hôm nay / Sau | `ButtonGroup` (IconButton `chevron-left`/`chevron-right`, Button "Hôm nay") |
| Ngày ↔ Tuần | `SegmentedControl` |
| Nút tạo event | `Button` variant primary, icon `plus` |
| Trạng thái sync | `Octicon` `check`/`sync` + text muted; `Spinner` small khi đang tải |
| Mất kết nối, lỗi đăng nhập | `Banner` (warning / critical) dưới header |
| Chi tiết event | `AnchoredOverlay` / popover cạnh chip |
| Form tạo/sửa | `Dialog` (hoặc panel phải, xem 6.5) + `FormControl`, `TextInput`, `Textarea`, `Checkbox` |
| Chọn lịch, nhắc nhở, travel time | `ActionMenu` / `Select` |
| Xác nhận xoá, xung đột | `Dialog` (confirmation) |
| Lịch trống, chưa cấu hình | `Blankslate` |
| Badge "lặp", "travel" | `Label` / `Octicon` (`sync`, `clock`) |
| Gợi ý phím tắt | `KeybindingHint` (`Ctrl D`, `N`, `Enter`) |
| Tooltip trên icon button | `Tooltip` |

Primer không có Toast; thông báo tạm (ví dụ "Không lưu được, đã hoàn tác")
dùng `Banner` nhỏ nổi ở góc dưới phải, tự ẩn.

### 4. Dữ liệu mẫu

Dùng dữ liệu giả, tiếng Việt, tuần từ **Thứ Hai**. Nhãn ngày `T2 … CN`. Giờ
24h (`09:00`). Ví dụ một tuần:

- T2: 09:00–10:00 "Họp nhóm" (Công việc), 12:00–13:00 "Ăn trưa với An" (Cá
  nhân, travel 15 phút), 19:30–21:00 "Học tiếng Anh" (Học).
- T3: cả ngày "Sinh nhật mẹ" (Gia đình); 14:00–15:30 "Khám răng" (Cá nhân,
  travel 30 phút, địa điểm "Nha khoa ABC").
- T4: 10:00–11:00 và 10:30–11:30 chồng nhau ("Review PR", "Gọi khách hàng").
- T5: chuỗi lặp "Chạy bộ" 06:00–06:45 (icon lặp); 13:00–14:00 "Gặp đối tác"
  travel 1 giờ **chồng lên** event 12:15–12:45 trước đó → cảnh báo.
- T6: 23:00–01:00 event qua nửa đêm.
- T7, CN: ít event, để thấy khoảng trống.

Không dùng URL server thật; ví dụ trong form setup dùng
`https://cal.example.com/`.

### 5. Ngôn ngữ và giọng văn

UI tiếng Việt (chưa chốt, giữ chữ ngắn để dễ đổi sang tiếng Anh). Câu ngắn,
động từ trước: "Lưu", "Huỷ", "Thử lại", "Kiểm tra kết nối". Thông báo lỗi nói
điều gì xảy ra + cách sửa.

### 6. Màn hình và trạng thái

Mỗi màn hình vẽ **light và dark**.

#### 6.1 Thiết lập lần đầu (CFG-1)

Card giữa cửa sổ, nền `bgColor-muted`. Logo chữ "Dayflow", một câu mô tả.
Trường: URL server, Tên đăng nhập, Mật khẩu (ẩn, có nút hiện). Ghi chú nhỏ:
"Mật khẩu lưu trong Windows Credential Manager". Nút "Kiểm tra kết nối"
(secondary) và "Tiếp tục" (primary, bật khi kiểm tra xong).

Trạng thái: trống; đang kiểm tra (spinner trong nút); thành công (danh sách
lịch tìm thấy, có màu, tick); lỗi theo loại: sai mật khẩu (401), URL sai,
lỗi chứng chỉ TLS, không có mạng. Lỗi hiện inline dưới trường liên quan hoặc
`Banner` critical trên card.

#### 6.2 Khung app (UI-1)

- **Sidebar trái 240px** (`bgColor-muted`): tên tài khoản/server rút gọn ở
  trên; danh sách lịch (chấm màu + tên + checkbox bật/tắt; lịch tắt chữ
  `fgColor-disabled`); dưới cùng: trạng thái sync và nút Cài đặt (`gear`).
- **Header vùng chính**: "Tháng 12, 2026" (title-medium) · nhóm nút
  Trước / Hôm nay / Sau · `SegmentedControl` Ngày | Tuần · nút "Tạo" primary ·
  nút refresh nhỏ.
- **Trạng thái sync** (luôn thấy): "Đã đồng bộ 21:04" · "Đang đồng bộ…" ·
  "Ngoại tuyến" (attention).

#### 6.3 Week view (UI-2) – màn hình quan trọng nhất

- Header cột: `T2 7`, … ; hôm nay có số ngày trong badge tròn
  `bgColor-accent-emphasis`.
- **Dải cả ngày** trên cùng (`bgColor-muted`), chip cả ngày dạng thanh ngang;
  dải tự cao lên khi nhiều event, có "+2" nếu quá 3.
- **Lưới giờ** 00:00–24:00, cuộn tới ~08:00 khi mở. Đường giờ
  `borderColor-default`, đường 30 phút `borderColor-muted` (nét đứt hoặc nhạt).
  Có thể làm giờ ngoài 08–18 hơi tối hơn (`bgColor-inset`), tuỳ chọn.
- **Đường "bây giờ"**: 2px `bgColor-accent-emphasis` + chấm tròn ở cột hôm
  nay.
- **Event chip**: theo 3.2. Nội dung theo chiều cao: ≥ 45 phút: tiêu đề +
  giờ + địa điểm; 30 phút: tiêu đề + giờ cùng dòng; 15 phút: chỉ tiêu đề, cắt
  "…". Icon nhỏ: `sync` nếu thuộc chuỗi lặp.
- **Event chồng nhau**: chia cột cạnh nhau, khe 2px.
- **Travel time** (TRV-1): dải ngay **phía trên** chip, cùng chiều rộng, nền
  sọc chéo mờ màu lịch (alpha ~10%) hoặc nền nhạt + viền nét đứt; nhãn
  caption "30 phút" kèm Octicon `clock` (Octicons không có icon xe; không dùng
  emoji). Dải này **không** che nội dung chip.
- **Cảnh báo chồng travel time** (TRV-3): dải travel đổi sang
  `fgColor-attention` + icon `alert`, tooltip "Thời gian di chuyển chồng lên
  'Ăn trưa với An'".
- **Event qua nửa đêm**: phần cuối hiện ở đầu cột ngày sau, có dấu tiếp nối.

#### 6.4 Day view (UI-3)

Cùng lưới với 1 cột rộng; chip có chỗ cho địa điểm và ghi chú 1 dòng.

#### 6.5 Chi tiết event (UI-4)

Popover cạnh chip khi click: tiêu đề, thời gian, lịch (chấm màu), địa điểm,
travel time, nhắc nhở, ghi chú (rút gọn). Hàng nút: "Sửa", "Nhân bản" (gợi ý
`Ctrl D`), "Xoá" (invisible danger). Với event lặp: dòng "Thuộc chuỗi lặp ·
thay đổi chỉ áp dụng cho lần này".

#### 6.6 Form tạo / sửa event (UI-6, UI-7, TRV-2)

Đề xuất `Dialog` 480px (hoặc panel phải 360px nếu muốn vẫn thấy lưới, hãy vẽ
thử cả hai và chọn). Trường theo thứ tự:

1. Tiêu đề (input lớn, autofocus).
2. Bắt đầu / Kết thúc: ngày + giờ (bước 15 phút, gõ tay được), checkbox
   "Cả ngày" (ẩn giờ khi bật).
3. Lịch: menu có chấm màu.
4. **Travel time**: menu "Không, 5 phút, 15 phút, 30 phút, 1 giờ, 1 giờ 30,
   2 giờ, Tuỳ chỉnh…". Tuỳ chỉnh mở input số phút. Hiện trước bên dưới: "Xuất
   phát lúc 13:30".
5. Địa điểm.
6. Nhắc nhở: menu (Không, Lúc bắt đầu, 5/15/30 phút trước, 1 giờ, 1 ngày).
7. Ghi chú (textarea).

Chân dialog: "Huỷ" và "Lưu" (primary). Sửa event có thêm "Xoá" bên trái.

Trạng thái: tạo mới (trống, đã có giờ nếu tạo bằng kéo chọn); sửa; sửa **một
lần trong chuỗi lặp** (`Banner` info trên cùng); lỗi kiểm tra (kết thúc trước
bắt đầu); đang lưu (nút disabled + spinner); **xung đột** (6.8).

#### 6.7 Tương tác lên kế hoạch (INT-*), vẽ dạng frame trước/sau

- Chọn event: viền focus 2px; gợi ý phím tắt ở góc dưới (`Enter` sửa,
  `Delete` xoá, `Ctrl D` nhân bản, `Esc` bỏ chọn).
- **Kéo dời**: chip gốc mờ 40% ở chỗ cũ, bóng xem trước ở chỗ mới snap 15
  phút, nhãn giờ nổi "14:15 – 15:15". Dải travel đi theo chip.
- **Kéo mép dưới** đổi thời lượng: con trỏ resize, nhãn thời lượng "1 giờ 30".
- **Ctrl+D**: bản copy nằm chồng đúng chỗ bản gốc, lệch nhẹ để thấy có 2 chip,
  bản copy được chọn sẵn.
- **Alt + kéo**: như kéo dời nhưng chip gốc giữ nguyên, con trỏ có dấu "+".
- **Click-kéo vào ô trống**: vùng chọn `bgColor-accent-muted` + viền accent,
  nhãn "10:00 – 11:30", thả ra mở form.

#### 6.8 Trạng thái hệ thống (UI-5, DAV-5, biên)

- **Đang tải lần đầu**: lưới hiện, chip skeleton xám nhạt hoặc spinner ở
  header (không che toàn màn hình).
- **Lịch trống** (tuần không có event): `Blankslate` nhẹ ở giữa lưới, "Tuần
  này chưa có gì. Kéo vào lưới để tạo event." Không che lưới.
- **Mất kết nối**: `Banner` warning dưới header: "Không kết nối được server.
  Đang xem dữ liệu đã tải lúc 21:04." + "Thử lại". Nút tạo/sửa vẫn bật hay bị
  khoá: vẽ bản khoá (ghi offline là P2).
- **Lỗi đăng nhập**: `Banner` critical: "Server từ chối mật khẩu." + "Nhập lại
  mật khẩu".
- **Xung đột khi lưu**: `Dialog`: "Event vừa được sửa trên thiết bị khác".
  Hiện bản mới trên server, giữ chỉnh sửa của người dùng trong form. Nút:
  "Xem bản mới", "Áp lại chỉnh sửa của tôi". Không có nút ghi đè.
- **Lưu thất bại**: chip quay lại vị trí cũ + banner nổi "Không lưu được. Đã
  hoàn tác." + "Thử lại".
- **Xoá**: dialog xác nhận; event lặp chỉ có "Xoá lần này" (không có "tất
  cả").

#### 6.9 Plan mode (PLAN-1, P1, làm sau cùng)

Màn hình riêng, mở bằng phím tắt. Hai cột: **Hôm nay** (hẹp, chỉ xem, thu gọn
được thành cột mỏng) và **Ngày mai** (lưới giờ đầy đủ, rộng). Đầu cột ngày
mai: "Đã xếp 6 giờ 15 · Di chuyển 1 giờ". Kéo chip từ hôm nay sang mai =
nhân bản (con trỏ "+"). Cảm giác tập trung: ẩn sidebar, ít chrome.

### 7. Nguyên tắc thẩm mỹ

- Yên tĩnh như GitHub: nền trắng/đen, màu chỉ ở event và trạng thái.
- Lưới là nhân vật chính; chrome (header, sidebar) mỏng, không bóng.
- Không gradient, không minh hoạ lớn, không template dashboard.
- Tương phản đạt WCAG AA cho chữ (4.5:1), kể cả chữ trên chip màu lịch.

### 8. Thứ tự và đầu ra

Ưu tiên (theo milestone):

1. Week view light (6.2 + 6.3) với dữ liệu mẫu đầy đủ.
2. Week view dark.
3. Chi tiết event (6.5), form (6.6).
4. Thiết lập lần đầu (6.1), trạng thái hệ thống (6.8).
5. Tương tác (6.7), day view (6.4).
6. Plan mode (6.9).

Đầu ra mong muốn: ảnh từng màn hình ở 1440×900 (light + dark), một trang
"spec" ghi token dùng cho event chip, dải travel, đường bây giờ, các trạng
thái chip (thường, hover, chọn, đang kéo, mờ khi lịch ẩn).
