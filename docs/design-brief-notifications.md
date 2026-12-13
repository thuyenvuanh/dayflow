# Design brief v3: thông báo nhắc nhở + chạy nền (P1-NOTIF)

> Trạng thái: draft (2026-12-13). Bổ sung cho `docs/design-brief.md` và design
> v2 (`docs/design/v2/`, UI-9). Thread không truy cập được Claude Design:
> owner dán mục "Brief cho Claude Design" vào Claude Design (design system
> "GitHub Primer"), export vào `docs/design/v3/` + ảnh `docs/images/designs/`
> (tên `NOTIF-… · light/dark.png`). Sau đó cập nhật `docs/DESIGN.md` (lệch
> design system nếu có) rồi chốt PRP `notifications`.

## UX review (design:design-critique, trước khi vẽ)

- Toast là **UI của Windows**: chỉ chỉnh được nội dung chữ, icon app, ảnh
  (hero/inline) và nút; không chỉnh màu/font. Thiết kế phải là *nội dung toast*,
  không phải khung. Đừng vẽ toast tuỳ biến.
- Ba chỗ UI **của Dayflow** thật sự cần vẽ: (1) hộp thoại hỏi lần đầu khi bấm
  Đóng, (2) biểu tượng khay + menu, (3) chỗ báo trạng thái nhắc nhở trong app
  (chờ Settings UI-11, chỉ cần chừa chỗ).
- Nguyên tắc: người dùng phải **luôn biết** nhắc nhở đang chạy hay không; thất
  bại im lặng là lỗi UX nặng nhất (xem `docs/notes/2026-12-13-notifications-pm-feedback.md`).

## Brief cho Claude Design

Dùng design system **GitHub Primer** (light + dark), tiếng Việt, Segoe UI
Variable, cửa sổ 960–1440px, Windows 11. Cho mỗi mục vẽ light và dark.

### 1. Nội dung toast (mockup trong khung toast Windows 11, 360px)

Layout cố định của Windows: logo app (icon Dayflow, vuông 48px), dòng 1 đậm,
dòng 2–3 thường, dòng attribution "Dayflow". Vẽ 4 biến thể:
- Event thường: `Họp với Minh` / `14:30 – 15:30 · Phòng họp 3` / `Sau 15 phút`.
- Có travel time: dòng 3 `Cần đi lúc 14:00 · Sau 45 phút`.
- Cả ngày: `Sinh nhật Lan` / `Cả ngày` / `Hôm nay`.
- Tên dài (cắt 1 dòng, dấu …) và tên rỗng `(Không có tiêu đề)`.
Không có nút hành động ở bản đầu (Snooze để sau).

### 2. Hộp thoại lần đầu bấm Đóng (kit `Dialog`, rộng 440px)

Tiêu đề: "Dayflow tiếp tục chạy nền?" Nội dung: "Để nhắc bạn đúng giờ, Dayflow
chạy ở khay hệ thống khi đóng cửa sổ." Hai nút: **Chạy nền** (primary) và
*Thoát hẳn*; ô tick "Ghi nhớ lựa chọn". Esc = huỷ (cửa sổ không đóng). Nêu rõ
cách thoát sau này (menu khay).

### 3. Biểu tượng khay + menu

- Icon 16/20/24px, đọc rõ trên nền khay sáng và tối; 3 trạng thái: bình
  thường, đang tạm tắt nhắc (chấm/gạch), lỗi đồng bộ (chấm cam). Dựa trên icon
  app (mặt trời mọc sau sóng), đơn giản hoá cho 16px.
- Tooltip: `Dayflow · Nhắc tiếp theo 14:30 Họp với Minh` / `Dayflow · Nhắc nhở đang tắt`.
- Menu (menu Windows 11): `Mở Dayflow` / `Nhắc nhở: Bật ✓` / `Tắt nhắc 1 giờ` /
  separator / `Thoát`.

### 4. Chỗ cho công tắc trong Settings (chỉ phác, UI-11)

Một hàng "Thông báo nhắc nhở" (công tắc) + mô tả "Hiện thông báo Windows khi
event tới giờ nhắc. Điện thoại của bạn vẫn nhắc riêng." + hàng phụ "Bù nhắc
nhở bị lỡ" (chọn 0/5/15/30 phút). Chỉ để chốt ngôn ngữ; màn Settings thiết kế
riêng ở UI-11.

### 5. UX copy (design:ux-copy) đã chốt để dùng

| Chỗ | Chữ |
|---|---|
| Sau X | "Sau 15 phút" / "Bây giờ" / "Đã bắt đầu 3 phút trước" |
| Travel | "Cần đi lúc 14:00" |
| Tray bật | "Nhắc nhở: Bật" |
| Lỗi toast | "Không hiện được thông báo. Kiểm tra Windows ▸ Thông báo." |

### 6. Truy cập (design:accessibility-review)

Toast do Windows đọc cho screen reader; giữ dòng 1 là tên event (đọc trước).
Dialog: thứ tự Tab Chạy nền → Thoát hẳn → ô nhớ; Esc huỷ; tương phản AA cho
mọi trạng thái icon khay (cả hai nền khay); không chỉ dùng màu để báo trạng
thái (dùng thêm hình dạng).

### 7. Đầu ra

`docs/design/v3/` (cùng định dạng `.dc.html` như v2) + PNG light/dark vào
`docs/images/designs/` tên `NOTIF-1 toast · light.png`, `NOTIF-2 close dialog ·
dark.png`, `NOTIF-3 tray · light.png`, …
