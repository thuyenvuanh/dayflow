# Design brief: làm lại toàn bộ UI Dayflow (design v6)

> Trạng thái: v2 (2026-12-17). Owner thiết kế trong Claude Design, với
> **design system do owner chọn lúc prompt** (không cố định vào Primer).
> Nguồn: design v5 (`docs/design/v5/`, bản có nhiều component nhất), `docs/PRD.md`, `docs/DESIGN.md`, `docs/FEATURES.md`,
> code `crates/dayflow-app/src/ui/kit/`. Brief cũ `docs/design-brief.md` (v1)
> và các brief riêng (title bar, settings, mini month, splash, icon) được gộp
> và thay bằng file này cho lần làm lại.

## Cách dùng

1. Trong Claude Design, tạo project mới và **gắn design system bạn chọn**
   cho lần này. Brief không giả định design system nào: mọi màu, chữ,
   khoảng cách, bo góc, shadow lấy từ design system đó. Nếu được, đính kèm
   export v5 (`docs/design/v5/`) để Claude Design xem component hiện có
   (v5 vẽ theo Primer, chỉ dùng để biết *có gì*, không phải để giữ *vẻ
   ngoài*).
2. Dán toàn bộ mục **"Brief cho Claude Design"** (từ heading đó tới hết file).
3. Làm theo 3 vòng ở mục 10: chọn hướng → bộ component → màn hình. Chốt
   từng vòng rồi mới sang vòng sau.
4. Khi xong: export project vào `docs/design/v6/` (giữ tên artboard của v5
   nếu cùng màn hình, để PRP dò được chỗ đổi). Sau đó viết PRP `redesign`
   (sửa `ui/kit/` theo token và component mới) để owner duyệt trước khi code.

---

## Brief cho Claude Design

### 1. Sản phẩm

**Dayflow** là app lịch desktop cho **Windows**, đọc và sửa lịch trên một
CalDAV server cá nhân (đồng bộ với iPhone). Một người dùng.

Định vị: công cụ cho **nghi thức lên kế hoạch buổi tối**. Mỗi tối người dùng
mở app, nhìn lại hôm nay, kéo thả để xếp việc cho ngày mai trong dưới 5 phút.
Ngoài ra mở app 5–6 lần/ngày để xem nhanh. UI phải **sạch, yên tĩnh, đọc
nhanh**. Thế mạnh riêng: travel time kiểu Apple Calendar, Plan mode.

Không có: month view, todo, mời họp, tạo chuỗi lặp mới, nhiều tài khoản.

### 2. Mục tiêu lần làm lại

App đã chạy đủ chức năng. UI hiện tại được vẽ dần qua 5 vòng (v1 lưới và
form, v2 title bar, v3 cài đặt, v4 lịch nhỏ, v5 splash và icon), mỗi vòng thêm
component riêng. Lần này:

- **Một ngôn ngữ hình ảnh thống nhất** cho mọi màn hình và component, theo
  design system owner chọn, có cá tính riêng của Dayflow.
- **Giữ nguyên chức năng, luồng, phím tắt, thứ tự Tab** và mọi trạng thái đã
  có (danh sách ở mục 7 và 8). Đây là làm lại phần nhìn, không thêm tính năng.
- **Bộ token có hệ thống** để sau này thêm theme (màu nhấn khác, tương phản
  cao…) chỉ bằng cách đổi bộ giá trị, không sửa component.
- Giữ logo hiện có (mặt trời mọc sau sóng, xanh `#0969da`/`#0550ae`, vàng
  `#fae17d`); hướng mới nên hợp với logo.

### 3. Ràng buộc nền tảng (bắt buộc)

Đây **không phải web app**. App viết bằng Rust + iced 0.14, vẽ bằng GPU. Mọi
component sẽ được dựng lại bằng widget iced, nên:

- **Không có CSS**: không blur/backdrop-filter, không gradient phức tạp, không
  nhiều lớp shadow. Được dùng: màu đặc, alpha, viền 1–2px, bo góc, **một**
  shadow đơn giản cho lớp nổi (popover, dialog, menu, toast).
- **Chữ**: Segoe UI Variable (font hệ thống, app không nhúng font). Nếu
  design system dùng font khác thì thay bằng Segoe UI Variable, giữ thang cỡ. Chỉ dùng
  **weight 400 và 600** (500 bị lỗi glyph trên Windows 11, bug DE001). Chữ
  nhỏ nhất **12px**. Số giờ dùng chữ số tabular.
- **Icon**: bộ icon của design system nếu là SVG và giấy phép mở (MIT,
  ISC, Apache), không thì giữ Octicons; 16px. Icon xe hơi của travel time
  hiện lấy từ Lucide. Không emoji.
- **Cửa sổ tự vẽ khung** (không có title bar Windows): header của app là vùng
  kéo cửa sổ, nút thu nhỏ / phóng to / đóng do app vẽ. Góc cửa sổ vuông, viền
  1px.
- Cửa sổ thiết kế ở **1440×900**, phải chạy ở tối thiểu **960×640**; màn hình
  thường scale 125–150%, có cả 4K 150%.
- Lưới giờ, event chip, dải travel, lịch nhỏ là **canvas tự vẽ**: chỉ hình chữ
  nhật, đường, chữ, hoạ tiết đơn giản (sọc chéo được).
- Animation tối thiểu; không thiết kế dựa vào motion.
- **Bàn phím quan trọng**: focus do app tự quản, mọi control cần trạng thái
  focus rõ (hiện là viền 2px). Chuột là chính, không thiết kế cho cảm ứng.
- **Light và dark** cho mọi thứ (theme theo Windows hoặc chọn tay).

### 4. Hướng thẩm mỹ (vòng 1: khám phá)

Trước khi vẽ hết, đề xuất **3 hướng** khác nhau rõ rệt, **cùng dùng design
system đang gắn**, mỗi hướng vẽ cùng một màn hình: **Week view 1440×900,
light và dark**, đủ dữ liệu mẫu ở mục 9 (có travel, chồng giờ, cả ngày, lịch
nhỏ, popover đang mở). Kèm một dòng mô tả tinh thần và các token chính đã
dùng. Ba hướng khác nhau ở cách dùng design system (mật độ, phân cấp, chỗ đặt
màu nhấn, độ nổi của chrome), không phải ở việc tự đặt màu ngoài nó. Gợi ý:

- A. **Sát design system**: dùng component gốc gần như nguyên bản, chỉ chỉnh
  cho desktop.
- B. **Bản địa Windows 11**: cảm giác như app hệ thống (bề mặt nhẹ, bo mềm,
  khoảng thở rộng), không dùng hiệu ứng Mica.
- C. **Sổ tay kế hoạch**: lưới là nhân vật chính, chrome gần như biến mất,
  chữ ngày có cá tính, hợp nghi thức buổi tối.

Nguyên tắc chung cho mọi hướng:

- Lưới là nhân vật chính; header và sidebar mỏng, không tranh chú ý.
- Màu chủ yếu đến từ event (màu lịch) và trạng thái; nền yên tĩnh.
- Không minh hoạ lớn, không template dashboard, không gradient trang trí.
- Chữ đạt WCAG AA (4.5:1), kể cả chữ trên chip màu lịch ở cả hai theme.

Owner chọn một hướng (hoặc trộn), rồi mới sang vòng 2.

### 5. Token (vòng 2)

Lấy token từ **design system đang gắn với project**. Bảng dưới là các
**vai trò** app cần (tên là tên vai trò trong code hiện tại, không phải tên
token phải dùng). Với mỗi vai trò, ghi token nào của design system đáp ứng nó,
light + dark. Vai trò nào design system không có thì đề xuất token mới và
đánh dấu "bổ sung". Vai trò tối thiểu:

| Nhóm | Vai trò |
|---|---|
| Nền | `bgColor-default` (lưới, form, dialog), `bgColor-muted` (sidebar, header cột, dải cả ngày, thanh mục Cài đặt), `bgColor-inset` (giờ ngoài 08–18), `bgColor-neutral-muted` (hover, lớp phủ sau dialog, ô đang chọn), `bgColor-neutral-emphasis` (công tắc tắt), `bgColor-emphasis` (tooltip, nhãn giờ nổi khi kéo) |
| Chữ | `fgColor-default`, `fgColor-muted`, `fgColor-disabled`, `fgColor-onEmphasis`, `fgColor-accent` (link) |
| Viền | `borderColor-default` (đường giờ, viền control), `borderColor-muted` (đường 30 phút, phân cách) |
| Nhấn | `bgColor-accent-emphasis` (hôm nay, đường bây giờ, nút chính, công tắc bật), `bgColor-accent-muted` (tuần/ngày đang xem, vùng kéo tạo), `focus-outlineColor` |
| Trạng thái | success, attention (travel chồng, ngoại tuyến), danger (lỗi, xoá): mỗi loại có `fg`, `bg-muted`, `bg-emphasis`, `border-emphasis` |
| Control | `control-bgColor-rest/hover`, `control-borderColor-rest/emphasis`, button primary / default / invisible / danger (rest, hover, active, disabled) |
| Lớp nổi | nền overlay (dark nâng lên `bgColor-muted`), `shadow-floating-small` |
| Kích thước | bo góc small / medium / large (hiện 3 / 6 / 12), control small / medium (28 / 32), thang khoảng cách 2·4·8·12·16·24 |
| Chữ | thang cỡ dùng được: caption 12, body 14, title-small 16, title-medium 20 (có thể đổi giá trị, giữ số bậc) |

**Màu lịch** (không thuộc token): mỗi lịch có màu hex bất kỳ do
server/iPhone gửi. Thiết kế phải chạy với màu bất kỳ, kể cả vàng nhạt và xám.
Quy tắc hiện tại (giữ hoặc đề xuất quy tắc khác, kèm bảng tương phản):

- Thanh trái 3px màu lịch đặc; dark: nâng sáng để đạt 3:1 với nền.
- Nền chip = màu lịch pha alpha (~16% light, ~24% dark) trên nền lưới.
- Chữ chip luôn `fgColor-default`/`fgColor-muted`, không lấy màu lịch.
- Hover: viền trong 1px màu lịch. Chọn: viền focus 2px. Nền đặc + chữ trắng
  bị loại vì vàng/xanh lá/cam/xám chỉ đạt ~3.2:1.

**Theme sau này**: chỉ ra token nào đổi khi đổi màu nhấn, và vẽ thử một biến
thể màu nhấn khác (ví dụ tím hoặc xanh lá) trên Week view để chứng minh bộ
token chịu được.

### 6. Bộ component (vòng 2, lấy từ v5)

Vẽ một trang **gallery component**: mỗi component đủ trạng thái (rest, hover,
active/pressed, focus, disabled, và trạng thái riêng ghi trong bảng), light và
dark. Kích thước ghi là hiện tại, được đổi nếu hướng mới cần, miễn giữ được
bố cục ở 960×640.

**6.1 Control cơ bản**

| Component | Dùng ở | Trạng thái / ghi chú |
|---|---|---|
| Button: primary, default, invisible, danger | "Tạo", "Lưu", "Huỷ", "Xoá", "Thử lại" | cỡ medium 32 và small 28; có icon trái; đang tải (spinner trong nút) |
| IconButton | ‹ › điều hướng, refresh, gear, ✕ đóng dialog, thu gọn | invisible và default; luôn có tooltip |
| ButtonGroup | Trước / Hôm nay / Sau ở header | nút dính nhau, chung viền |
| SegmentedControl | Ngày \| Tuần; Theo Windows \| Sáng \| Tối | 32px; là một điểm dừng Tab, ←/→ đổi |
| Checkbox | danh sách lịch (kèm chấm màu), "Cả ngày" | bật/tắt/focus |
| ToggleSwitch | Cài đặt | 40×22, núm 16; có chữ "Bật/Tắt" bên cạnh; khoá |
| TextInput | form, thiết lập, ô giờ, ô số phút | lỗi (viền đỏ + dòng lỗi có icon), có nút hiện mật khẩu |
| Textarea | ghi chú | tối thiểu 72px |
| Select (nút mở menu) | lịch, travel, nhắc nhở | đang mở |
| Combo có ô lọc | chọn múi giờ (danh sách dài) | gõ để lọc, ↑/↓, danh sách cao ~220 |
| ActionMenu | menu travel, nhắc nhở, lịch, chế độ thu hẹp của header | mục có dấu chọn, phân cách, mục có chấm màu |
| Date picker | ô ngày trong form | lưới tháng nhỏ trong popover, ô 32 |
| Time field | giờ bắt đầu/kết thúc | gõ tay, bước 15 phút |
| Link | "Thử lại", "Nhập lại mật khẩu" trong câu | focus |
| KeybindingHint | `Ctrl D`, `N`, `Enter`, `Esc` | |
| Tooltip | mọi icon button, travel chồng | nền đậm, chữ 12 |
| Spinner | sync, nút đang lưu, setup đang kiểm tra | small 16 |
| Label / badge | "lặp", số "+2 sự kiện" | |

**6.2 Bề mặt và thông báo**

| Component | Dùng ở | Ghi chú |
|---|---|---|
| Popover (anchored) | chi tiết event cạnh chip | tự lật khi gần mép; giới hạn trong cửa sổ |
| Dialog 480 | form tạo/sửa, xoá, bỏ thay đổi, quên mật khẩu, chạy nền | đầu (tiêu đề 20 + ✕), thân cuộn, chân nút cố định; max cao 760, thu theo cửa sổ |
| Dialog rộng 640 | xung đột (bảng so sánh) | |
| Split dialog 760×560 | Cài đặt: thanh mục 180 trái + nội dung cuộn | thanh mục là tablist (↑/↓) |
| Lớp phủ | sau mọi dialog | phủ cả header và nút cửa sổ |
| Banner (info / warning / critical) | trên form (event lặp), dưới header (ngoại tuyến, lỗi đăng nhập) | có nút hành động |
| Notice / toast nổi | góc dưới phải, 400px | "Không lưu được. Đã hoàn tác." + Thử lại; tự ẩn |
| Blankslate | tuần/ngày trống (không che lưới) | icon + tiêu đề + 1 câu |
| Table so sánh | dialog xung đột | ô khác nhau tô attention |
| Info list (dt/dd) | Cài đặt > Tài khoản | nhãn 128 + giá trị |
| Settings row | Cài đặt | nhãn + mô tả trái, control phải, cao ≥ 56; nhóm có tiêu đề 16 |
| NavList | thanh mục Cài đặt | mục chọn có vạch nhấn trái |

**6.3 Khung cửa sổ và điều hướng**

| Component | Ghi chú |
|---|---|
| Nút cửa sổ (thu nhỏ / phóng to / khôi phục / đóng) | 46×56 cao bằng header; màn Thiết lập dùng 46×32; đóng hover đỏ; trạng thái cửa sổ mất focus |
| Header vùng chính 56 | tiêu đề tuần/ngày (title-medium), ButtonGroup, Segmented, "Lên kế hoạch", refresh, "Tạo", nút cửa sổ; vùng trống = kéo cửa sổ. **Co theo bề rộng**: chữ "Lên kế hoạch" → icon; Segmented → menu; ẩn refresh, tiêu đề rút gọn. Không bao giờ ẩn: nút cửa sổ, Tạo, Trước/Hôm nay/Sau |
| Sidebar 200–360 (mặc định 240) | tên app/logo trên cùng (vùng kéo), lịch nhỏ, danh sách "Lịch" cuộn, chân: trạng thái sync + gear. Mép phải kéo được để đổi rộng (vùng 6px, đúp chuột về mặc định) |
| Lịch nhỏ (mini month) | rộng = sidebar − 32; tiêu đề 32 + ‹ ›, hàng thứ 24, lưới 6×28; hôm nay chấm Ø24; tô cả hàng tuần đang xem (chế độ Tuần) hoặc một ô (Ngày); ngày ngoài tháng nhạt; nút thu gọn 20; mờ khi ở Plan mode. Không hiện event |
| Mục lịch trong sidebar | checkbox + chấm màu + tên; lịch tắt chữ disabled |
| Trạng thái sync | "Đã đồng bộ 21:04" · spinner "Đang đồng bộ…" · "Ngoại tuyến" (attention) |

**6.4 Lưới lịch (canvas)**

| Phần | Ghi chú |
|---|---|
| Header cột ngày (48) | `T2 7`…; hôm nay có badge tròn nhấn |
| Dải cả ngày | chip cao 22; tự cao lên, "+N sự kiện" khi quá 3, giới hạn 40% chiều cao |
| Lưới giờ | 1 giờ = 48px (dãn ra khi cửa sổ cao), cột nhãn giờ 56, đường giờ + đường 30 phút, giờ ngoài 08–18 tối hơn |
| Đường bây giờ | 2px nhấn + chấm ở cột hôm nay |
| Event chip | thanh màu trái + nền pha alpha; nội dung theo chiều cao: ≥45' tiêu đề + giờ + địa điểm, 30' tiêu đề + giờ một dòng, 15' chỉ tiêu đề; icon `sync` nếu lặp; trạng thái thường, hover, chọn, đang kéo (bóng), mờ 40% (bản gốc khi kéo), lịch ẩn; chồng giờ chia cột khe 2px; qua nửa đêm có mép tiếp nối |
| Dải travel time | ngay trên chip, cùng rộng, icon xe + "30 phút"; bản cảnh báo khi chồng (attention, viền đứt, tooltip) |
| Vùng kéo tạo | nền accent-muted + viền nhấn + nhãn "10:00 – 11:30" |
| Nhãn giờ nổi | khi kéo/resize: "14:15 – 15:15", "1 giờ 30" |
| Skeleton | chip xám khi tải lần đầu |
| Gợi ý phím tắt | thanh nhỏ góc dưới khi chọn event |
| Con trỏ | move, resize dọc, copy (+) |

**6.5 Plan mode**

Cột "Hôm nay" hẹp chỉ xem (thu gọn được thành cột mỏng, có cột giờ riêng) +
cột "Ngày mai" đầy đủ; đầu cột: "Đã xếp 6 giờ 15 · Di chuyển 1 giờ"; nút
"Nhân bản sang mai"; banner nhắc lên kế hoạch.

**6.6 Ngoài app**

Splash (360×220, logo + chữ "Dayflow" bên phải logo, chốt phương án B ở v5)
và icon app giữ như v5. Chỉ chỉnh màu nền splash nếu nền app đổi.

### 7. Màn hình cần vẽ (vòng 3)

Giữ đủ danh sách artboard của v5, light + dark cho màn chính (đánh dấu ◐).
Giữ tên artboard v5 khi cùng màn.

1. **Week view**: Main ◐, cuộn 00:00 (chuỗi lặp, qua nửa đêm) ◐, phóng to +
   mất focus (dark), header 960×640 ◐.
2. **Chi tiết & form**: popover chi tiết ◐, popover event lặp; form dialog
   tạo mới ◐, sửa, sửa một lần trong chuỗi, lỗi kiểm tra, đang lưu, menu
   travel, travel tuỳ chỉnh.
3. **Thiết lập lần đầu**: trống, đang kiểm tra, thành công ◐, 401, URL sai,
   lỗi TLS, không có mạng.
4. **Trạng thái hệ thống**: đang tải, tuần trống, ngoại tuyến ◐, lỗi đăng
   nhập, lưu thất bại, xung đột ◐, xác nhận xoá (event lặp).
5. **Tương tác & Day view**: chọn ◐, kéo dời, kéo mép dưới, Ctrl+D, Alt+kéo,
   kéo vào ô trống; Day view ◐.
6. **Plan mode**: Plan ◐, Hôm nay thu gọn.
7. **Cài đặt**: Giao diện ◐ (múi giờ theo máy / ghi đè, chọn múi giờ đang
   mở), Lên kế hoạch (thường, lỗi giờ nhắc, khoá), Thông báo và khởi động ◐,
   Tài khoản ◐, xác nhận quên mật khẩu, cửa sổ 960×640 nội dung cuộn, tooltip
   gear.
8. **Lịch nhỏ**: chế độ Tuần ◐, chế độ Ngày, sang tháng sau, thu gọn ◐,
   sidebar 200 và 360, cửa sổ 960×640 với 8 lịch (danh sách cuộn) ◐.
9. **Mới (có trong app, v5 chưa vẽ)**:
   - Dialog "Dayflow tiếp tục chạy nền?" khi đóng cửa sổ lần đầu: "Chạy nền"
     (primary) / "Thoát hẳn"; app nhớ lựa chọn.
   - Dialog "Bỏ thay đổi?" khi đóng form đã sửa: "Tiếp tục sửa" / "Bỏ thay
     đổi" (danger).
   - Toast thông tin: "Event vừa đổi trên thiết bị khác. Đã tải bản mới.",
     "Event đã bị xoá trên thiết bị khác."
   - Sidebar đang kéo đổi rộng (con trỏ, đường mép).

Thêm một trang **Spec** cho lưới (như `Spec` v5): token của chip theo trạng
thái × màu lịch, nội dung theo chiều cao, travel, đường bây giờ, bảng tương
phản chữ trên chip (6 màu mẫu + vàng nhạt + xám, light/dark).

### 8. Hành vi cần giữ (không vẽ, nhưng thiết kế không được phá)

- Phím: `N` tạo, `Enter` sửa, `Delete` xoá, `Ctrl D` nhân bản, `Esc` bỏ
  chọn/đóng, `P` Plan mode, `D`/`W` Ngày/Tuần, `F5` làm mới, `Ctrl ,` Cài đặt,
  Tab đi qua event trong lưới.
- Kéo snap 15 phút (12px); Alt hoặc Ctrl + kéo = sao chép; kéo hôm nay → mai
  trong Plan = nhân bản.
- Cài đặt áp dụng ngay, không có Lưu/Huỷ; chỉ một nút "Đóng".
- Event lặp chỉ sửa/xoá **một lần**; không có "xoá tất cả".
- Xung đột: không có nút ghi đè.

### 9. Dữ liệu mẫu

Tiếng Việt, tuần bắt đầu **Thứ Hai**, nhãn `T2 … CN`, giờ 24h. Lịch giả: Công
việc, Cá nhân, Gia đình, Học (+ một lịch vàng và một lịch xám để thử màu
khó; 8 lịch cho màn 960×640). Một tuần:

- T2: 09:00–10:00 "Họp nhóm" (Công việc); 12:00–13:00 "Ăn trưa với An" (Cá
  nhân, travel 15 phút); 19:30–21:00 "Học tiếng Anh" (Học).
- T3: cả ngày "Sinh nhật mẹ" (Gia đình); 14:00–15:30 "Khám răng" (travel 30
  phút, "Nha khoa ABC").
- T4: 10:00–11:00 "Review PR" chồng 10:30–11:30 "Gọi khách hàng".
- T5: chuỗi lặp "Chạy bộ" 06:00–06:45; 13:00–14:00 "Gặp đối tác" travel 1
  giờ **chồng** event 12:15–12:45 → cảnh báo.
- T6: 23:00–01:00 qua nửa đêm.
- T7, CN: ít event.

Không dùng URL server thật; ví dụ `https://cal.example.com/`.

### 10. Ngôn ngữ, thứ tự và đầu ra

Giọng văn: câu ngắn, động từ trước ("Lưu", "Huỷ", "Thử lại", "Kiểm tra kết
nối"); lỗi nói điều gì xảy ra + cách sửa. Giữ chữ hiện có trừ khi có lý do.

Ba vòng, chốt từng vòng:

1. **Hướng**: 3 hướng × Week view light + dark (mục 4).
2. **Hệ thống**: trang token (mục 5, kèm biến thể màu nhấn) + gallery
   component đủ trạng thái (mục 6).
3. **Màn hình**: mục 7 theo thứ tự 1 → 9, rồi trang Spec.

Mỗi trang spec ghi: kích thước, token cho từng phần, thứ tự Tab, và **bảng
"lệch khỏi v5"** (cái gì đổi, vì sao) để dev biết phải sửa gì trong code.
