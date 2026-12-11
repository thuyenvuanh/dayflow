# Design brief: app icon Dayflow (OPS-3 bản chính thức)

> Trạng thái: draft (2026-12-11). Bổ sung cho `docs/design-brief.md` (v2). Hiện
> app dùng icon tạm (Octicon `calendar` trắng trên nền `#0969da`, bo góc,
> `scripts/gen-app-icon.sh`). Brief này để thay bằng icon thật. Khi owner chốt:
> export vào `docs/images/designs/` (tên `ICON · ...`), cập nhật
> `scripts/gen-app-icon.sh` (hoặc thay bằng ico dựng sẵn), ghi quyết định vào
> `docs/DESIGN.md`.

## Cách dùng

1. Mở project Claude Design của Dayflow (hoặc tạo mới, **chọn design system
   "GitHub Primer"**).
2. Dán toàn bộ mục **"Brief cho Claude Design"** bên dưới.
3. Đầu ra: xem mục 7.

---

## Brief cho Claude Design

### 1. Việc cần làm

Thiết kế **icon ứng dụng Dayflow**: lịch desktop Windows, đọc/sửa lịch CalDAV,
điểm mạnh là **lên kế hoạch cuối ngày** cho các ngày tới và **thời gian di
chuyển** (travel time). Người dùng mở app 5-6 lần/ngày, nên icon nằm thường
trực trên taskbar: phải **nhận ra ngay ở 16-32px**, không lẫn với icon lịch
của Outlook, Google Calendar, Apple Calendar, Thunderbird.

Tên ứng dụng: **Dayflow** ("ngày" + "dòng chảy"). Gợi ý hướng ý tưởng (chọn
hoặc đề xuất khác, trình bày 3 hướng):

- A. Ô lịch/trang lịch tối giản kèm một nét "chảy" (đường cong, mũi tên nhẹ)
  nối các khối thời gian.
- B. Chữ **D** cách điệu có ô lịch hoặc khối giờ bên trong.
- C. Các khối sự kiện xếp so le như cột ngày trong week view, có một khối
  ngắn kiểu "travel" nối trước khối chính.

### 2. Phong cách

- Phẳng, hình học, sạch, hợp tinh thần GitHub Primer; nhưng **là icon app
  riêng**, không dùng tên, logo, Octocat hay hình dạng đặc trưng của GitHub.
- Không gradient phức tạp, không bóng đổ nhiều lớp, không chữ nhỏ, không
  emoji, không số ngày thật (tránh "17"/"31" kiểu icon lịch).
- Tối đa 3 màu + trắng/trung tính. Màu chính phải đọc tốt trên taskbar sáng
  lẫn tối. Màu gợi ý: xanh accent `#0969da` hiện tại là điểm xuất phát; được
  đề xuất màu khác nếu giúp icon riêng biệt hơn (ghi rõ lý do và mã hex).
- Hình khối nền: **bo góc kiểu Windows 11** (squircle/rounded square, bán kính
  ≈ 22% cạnh) hoặc hình tự do không cần nền; chọn và nêu lý do.
- Phần quan trọng phải nằm trong **vùng an toàn 80%** ở giữa canvas.

### 3. Ràng buộc kỹ thuật (Windows)

Icon được dùng ở nhiều chỗ, cần các cỡ sau (vẽ **tay cho cỡ nhỏ**, không chỉ
thu nhỏ từ bản lớn):

| Nơi dùng | Cỡ |
|---|---|
| Taskbar, title/Alt+Tab, Start menu list | 16, 24, 32 |
| Taskbar ở scale 125-150% / Start menu tile | 20, 30, 40, 48 |
| Desktop shortcut, File Explorer, `dayflow.exe` | 48, 64, 256 |
| Cửa sổ app (icon runtime) | 64 RGBA |
| Installer (Inno Setup `SetupIconFile`, uninstall) | cùng file `.ico` |

- File `.ico` chứa **16, 24, 32, 48, 256** (256 nén PNG). Các cỡ nhỏ (16-32)
  phải **đơn giản hơn** bản lớn: bỏ chi tiết, làm dày nét, canh pixel nguyên.
- Phải đọc tốt trên **taskbar sáng, taskbar tối, và nền desktop tuỳ ý**; kiểm
  với nền `#1f2328`, `#ffffff`, `#0969da`, ảnh sặc sỡ. Nếu nền icon trùng màu
  taskbar, thêm viền/độ tương phản.
- Nền trong suốt ngoài hình icon (alpha sạch, không viền trắng).
- Icon **một biến thể** dùng cho cả light/dark (không đổi theo theme). Nếu thấy
  cần biến thể thứ hai (ví dụ glyph đơn sắc cho tray sau này), đề xuất riêng.

### 4. Mockup cần vẽ để kiểm

1. Taskbar Windows 11 **sáng và tối**: icon ở trạng thái ghim, đang chạy
   (gạch dưới), có thông báo; kề icon Edge/Explorer để so độ nhận diện.
2. Alt+Tab và Start menu (list + tile).
3. Installer Inno Setup (wizard hiện đại 600×450): icon ở góc cửa sổ và nơi
   chọn thêm; trang "Finish".
4. File Explorer: `dayflow.exe`, shortcut Desktop (icon lớn 256 và nhỏ 16).
5. Thanh bên của chính app (đầu sidebar, 24px) cạnh chữ "Dayflow" (xem
   `PRPs/titlebar.md`: sidebar head).

### 5. Không làm

- Không logo/biểu tượng GitHub, Octicons nguyên bản, hay biểu tượng calendar
  mặc định của hệ điều hành (Windows/Apple/Google).
- Không chữ "Dayflow" bên trong icon.
- Không hiệu ứng kính/Mica, không 3D, không gradient nhiều điểm dừng.

### 6. Liên hệ với design system

Màu nền chính nên lấy từ palette Primer (blue/green/purple 5-6) để đồng bộ
với sidebar và accent trong app; nếu lệch, ghi rõ. Glyph trắng dùng
`fgColor-onEmphasis`. Không cần thêm token mới vào kit.

### 7. Đầu ra mong muốn

1. 3 hướng ý tưởng ở 256px, trên nền sáng và tối, kèm 1-2 câu lý do.
2. Hướng được đề xuất: bản **16 / 24 / 32 / 48 / 256** (bản nhỏ vẽ tay),
   phóng 800% để xem pixel ở 16 và 32.
3. Các mockup ở mục 4.
4. **SVG master** (viewBox 256×256, nền trong suốt, đường path rõ ràng) và
   SVG đơn giản hoá cho 16-32.
5. Bảng màu (hex) và vùng an toàn.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- File dùng: `crates/dayflow-app/assets/dayflow.{ico,png,-64.rgba}`, sinh bởi
  `scripts/gen-app-icon.sh` (ImageMagick `convert` + rasteriser SVG). Với icon
  có bản nhỏ vẽ tay, thay script bằng: render từng cỡ từ SVG tương ứng rồi
  `convert 16.png 24.png 32.png 48.png 256.png dayflow.ico`.
- Dùng icon: `build.rs` (exe icon, OPS-3), `installer/dayflow.iss`
  (`SetupIconFile`, `UninstallDisplayIcon`), icon cửa sổ runtime (64 RGBA).
  Không đổi AppId.
- Icon trong sidebar head (24px) dùng SVG đơn giản: thêm vào
  `ui/kit/icons/` hoặc asset riêng, không để màu/px ngoài kit.
- Kiểm trên Windows: taskbar sáng/tối, scale 100/125/150%, cache icon
  Explorer (có thể cần xoá `iconcache` khi thử).
