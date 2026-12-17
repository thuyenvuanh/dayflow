# Design brief: lời nhắc (todo) trên lịch (R10, nhóm TODO)

> Trạng thái: draft (2026-12-17). Bổ sung cho `docs/design-brief.md` (v2) và các
> brief sau đó; chỉ nói về lời nhắc. Yêu cầu sản phẩm: `docs/PRD.md` R10, nhóm
> `TODO` trong `docs/FEATURES.md`, plan `PRPs/todos.md`. Khi owner chốt thiết
> kế: export ảnh vào `docs/images/designs/` (tên `TODO · ...`), nguồn vào
> `docs/design/<version>/`, ghi lệch khỏi design system vào `docs/DESIGN.md`.

## Cách dùng

1. Mở project Claude Design của Dayflow, design system **"GitHub Primer"**.
   Nếu bản thiết kế lại v6 (`design-brief-redesign.md`) đã chốt token thì vẽ
   theo v6; nếu chưa thì vẽ trên v5 (xem PRP `todos` Q9).
2. Đính kèm bản week view mới nhất (light + dark), form tạo/sửa event, popover
   event, sidebar. Tham khảo ý tưởng: lời nhắc trong Apple Calendar (iOS 18 /
   macOS 15): vòng tròn tick nhỏ + tiêu đề, nằm ngay trên lưới. **Chỉ lấy ý
   tưởng**, không chép màu, font hay icon của Apple.
3. Dán mục **"Brief cho Claude Design"**. Xuất thành design mới (giữ các
   artboard cũ).

Brief không chép token: "GitHub Primer" (hoặc token v6) là nguồn duy nhất cho
màu, chữ, spacing. Mục 3 chỉ ghi token nào dùng ở đâu.

---

## Brief cho Claude Design

### 1. Việc cần làm

Dayflow hiện chỉ hiện **sự kiện**. Owner tạo lời nhắc (Reminders) trên iPhone,
và chúng được lưu chung server với lịch. Thêm **lời nhắc** vào Dayflow, giống
Apple Calendar:

- Lời nhắc có hạn hiện trên lưới ngày/tuần, cạnh sự kiện, nhưng nhìn là biết
  khác: **không có thời lượng**, có **ô tick tròn** bấm được để đánh dấu xong.
- Tạo, sửa, xoá lời nhắc ngay trong app.
- Giữ tinh thần Dayflow: gọn, yên tĩnh, tiếng Việt, dùng tốt bằng bàn phím.

Tên trong UI: **"Lời nhắc"** (giống iPhone tiếng Việt).

### 2. Ràng buộc kỹ thuật

App Rust + iced 0.14, lưới giờ tự vẽ bằng canvas, UI kit Primer có sẵn:

- Màu phẳng, không gradient/blur/bóng trên lưới; không animation (tick đổi
  trạng thái tức thì).
- Lưới: 1 giờ cao tối thiểu 48px (giãn theo cửa sổ), snap 15 phút. Cột ngày
  hẹp nhất khoảng **80px** (tuần 7 ngày ở cửa sổ 960px) và rộng nhất khoảng
  **900px** (chế độ Ngày ở 1440px).
- Lời nhắc **có giờ** là một hàng cao cố định (không kéo dài theo thời lượng),
  đặt ở mốc giờ hạn. Lời nhắc **chỉ có ngày** nằm ở dải "cả ngày" phía trên lưới.
- Có thể chồng lên sự kiện cùng giờ: cần cách xếp rõ ràng (chia cột như sự kiện
  chồng nhau, hoặc nằm đè có viền tách). Vẽ cả hai phương án nếu chưa chắc.
- Màu theo **lịch chứa lời nhắc** (giống chip sự kiện).
- Điều khiển bằng phím: Tab đi qua sự kiện **và** lời nhắc theo thời gian;
  `Space` tick/bỏ tick lời nhắc đang chọn; `Enter` mở chi tiết. Focus ring 2px
  `bgColor-accent-emphasis`.
- Chữ tiếng Việt, Segoe UI, không emoji, giờ 24h.

### 3. Token

| Phần | Token |
|---|---|
| Hàng lời nhắc (chưa xong) | nền như chip sự kiện của lịch đó (tint), hoặc trong suốt chỉ có ô tick màu lịch: chọn một, ghi lý do |
| Ô tick chưa xong | vòng tròn viền 1.5–2px màu lịch, Ø 14–16px |
| Ô tick đã xong | vòng tròn đặc màu lịch + dấu tick `fgColor-onEmphasis` |
| Tiêu đề chưa xong | `fgColor-default`, body-small |
| Tiêu đề đã xong | `fgColor-muted`, gạch ngang |
| Hover hàng | `bgColor-neutral-muted` (hoặc tint đậm hơn) |
| Hover ô tick | vòng tròn đổi nền nhạt màu lịch |
| Quá hạn, chưa xong (hạn đã qua) | giờ hạn `fgColor-danger` (chỉ chữ giờ, không tô cả hàng) |
| Đang lưu | như chip sự kiện đang lưu (đã có trong kit) |

### 4. Bố cục và nội dung

#### 4.1 Lời nhắc trên lưới

- **Có giờ**: một hàng cao ~20–24px ở mốc giờ hạn: `[○] Tiêu đề` (giờ hạn hiện
  khi đủ chỗ, vd. `[○] Đọc sách · 22:30`). Cột hẹp: chỉ ô tick + tiêu đề cắt `…`.
- **Cả ngày** (chỉ ngày hạn): trong dải "cả ngày", cùng kiểu hàng, xếp **sau**
  các sự kiện cả ngày.
- Nhiều lời nhắc cùng giờ: xếp chồng thành nhiều hàng hay gom thành
  "3 lời nhắc" bấm để mở? Đề xuất của bạn.
- Click **ô tick** = đánh dấu xong / bỏ xong. Click **phần còn lại** = chọn và
  mở popover chi tiết.
- Kéo hàng sang giờ/ngày khác = đổi hạn (không có kéo mép đổi thời lượng).

#### 4.2 Popover chi tiết

Giống popover sự kiện: tiêu đề (có ô tick), hạn ("Thứ Năm, 17/12 · 22:30" hoặc
"Thứ Năm, 17/12" nếu cả ngày), lịch (chấm màu + tên), ghi chú nếu có, ngày
hoàn thành nếu đã xong ("Đã xong lúc 23:40, 17/12"). Nút: **Sửa**, **Xoá**.

#### 4.3 Tạo và sửa

- Nút "Tạo" ở header: thêm lựa chọn **Sự kiện / Lời nhắc** (split button, menu,
  hoặc chọn loại ngay trong form; đề xuất của bạn). Phím: `N` sự kiện mới (đã
  có), `R` lời nhắc mới.
- Form lời nhắc (Dialog 480px như form sự kiện, ngắn hơn): Tiêu đề, Ngày hạn,
  Giờ (công tắc "Có giờ"; tắt = cả ngày), Lịch (chỉ lịch nhận lời nhắc), Ghi chú,
  Nhắc trước (Không / Đúng giờ / 5, 15, 30 phút / 1 giờ). Nút Huỷ / Lưu.
- Nếu form có công tắc loại ở đầu: khi đổi loại, giữ tiêu đề, ngày, giờ, lịch.

#### 4.4 Sidebar

- Danh sách **Lịch** hiện cả lịch chỉ chứa lời nhắc (danh sách Reminders tạo
  trên iPhone). Đánh dấu nhẹ loại đó (icon checklist nhỏ thay chấm màu, hoặc
  chú thích phụ), vẫn bật/tắt hiện được như lịch thường.
- Một công tắc **"Hiện lời nhắc đã xong"** (đề xuất: mặc định bật), đặt ở
  sidebar hoặc menu Hiển thị; đề xuất chỗ hợp lý.

#### 4.5 Lời nhắc không sửa được

Lời nhắc **lặp lại** (tạo trên iPhone) chỉ xem được và tick bằng iPhone: vẽ
trạng thái ô tick khoá (mờ, tooltip "Lời nhắc lặp lại: đánh dấu xong trên
iPhone") và popover không có nút Sửa.

#### 4.6 Plan mode

Lời nhắc hiện trong cả cột "Hôm nay" (chỉ xem, vẫn tick được) và ngày mai.
Kéo lời nhắc từ hôm nay sang mai = **dời hạn** (khác sự kiện: nhân bản).

### 5. Trạng thái cần vẽ

- Week view light và dark, 1440×900, có: lời nhắc có giờ (chưa xong, đã xong,
  quá hạn), lời nhắc cả ngày, lời nhắc chồng giờ với sự kiện, 3 lời nhắc cùng
  giờ.
- Hàng lời nhắc: thường, hover, hover ô tick, focus, đang chọn, đang lưu, đã
  xong, khoá (lặp lại); ở cột 80px và cột rộng.
- Chế độ Ngày (cột rộng) và tuần ở cửa sổ 960×640.
- Popover (chưa xong, đã xong, khoá).
- Tạo: lựa chọn Sự kiện / Lời nhắc; form lời nhắc có giờ và cả ngày; lỗi thiếu
  tiêu đề.
- Sidebar có lịch chỉ chứa lời nhắc; công tắc hiện việc đã xong.
- Plan mode có lời nhắc.

### 6. Không làm

- Không danh sách lời nhắc không có hạn (Apple Calendar cũng không hiện); không
  màn hình Reminders riêng.
- Không độ ưu tiên, cờ, việc con, tag, vị trí, ảnh đính kèm.
- Không tạo lời nhắc lặp lại.
- Không blur/acrylic/gradient/shadow trên lưới; không emoji.

### 7. Đầu ra mong muốn

1. Week view light + dark có lời nhắc (mục 5).
2. Sheet trạng thái hàng lời nhắc và ô tick.
3. Popover, form, lựa chọn "Tạo".
4. Sidebar và Plan mode.
5. Artboard chú thích: kích thước (px), token, thứ tự Tab và phím.
6. Ghi nơi bạn lệch khỏi brief và lý do.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- Dữ liệu: `TodoResource` riêng trong core, cache và fetch riêng (ADR D15 trong
  PRP `todos`). Lưới nhận một danh sách item chung (sự kiện + lời nhắc) để
  `layout` xếp chồng và Tab đi theo thời gian.
- Màu và px chỉ trong `ui/kit/` (ADR D6): ô tick là component kit mới
  (`kit::todo_check`), vẽ được cả trong canvas lưới.
- Hàng có giờ chiếm một khung thời lượng ảo (vd. 20 phút theo chiều cao hàng)
  khi chia cột chồng nhau trong `layout`.
