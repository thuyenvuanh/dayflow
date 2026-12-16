# Design brief: splash khi khởi động (OPS-8)

> Trạng thái: draft (2026-12-17). Đi kèm `PRPs/splash.md`. Owner đã chốt:
> ô nhỏ giữa màn hình (Q1), có logo + tên app (Q2), **không** vạch chạy hay
> vòng xoay (Q3). Khi owner chốt design: export vào `docs/design/v5/` và
> `docs/images/designs/` (tên `SPL · ...`), cập nhật PRP rồi mới code.

## Cách dùng

1. Mở project Claude Design của Dayflow, **chọn design system "GitHub Primer"**.
2. Dán toàn bộ mục **"Brief cho Claude Design"** bên dưới, kèm file logo
   `crates/dayflow-app/assets/icon/dayflow-256.svg` (và `dayflow-48.svg`).
3. Đầu ra: xem mục 6.

---

## Brief cho Claude Design

### 1. Việc cần làm

Thiết kế **splash screen** của Dayflow, app lịch desktop Windows 11. Khi bấm
mở app, phải mất tới khoảng 1 giây (khởi tạo GPU) mới có cửa sổ chính. Trong
lúc đó hiện một **ô nhỏ không viền giữa màn hình**, kiểu splash của Office
hay Figma desktop, rồi ô biến mất khi cửa sổ chính hiện ra.

Splash chỉ hiện dưới 1-2 giây, vài lần mỗi ngày, nên phải **bình tĩnh, gọn,
nhận ra ngay là Dayflow**, không "khoe" và không gây cảm giác chờ lâu.

### 2. Nội dung

- **Logo app** (file SVG đính kèm: mặt trời mọc sau con sóng). Dùng nguyên
  logo, không vẽ lại, không đổi màu.
- **Tên app "Dayflow"** (wordmark). Font Segoe UI Variable (font hệ thống, có
  sẵn trên Windows 11), đậm 600; đề xuất cỡ chữ và khoảng cách với logo.
- **Không** có vạch tiến trình, vòng xoay, chữ "Đang tải…", số phiên bản,
  copyright.
- Bố cục: đề xuất 2 phương án (logo trên chữ dưới, xếp giữa; hoặc logo bên
  trái chữ, một hàng), chọn 1 và nêu lý do.

### 3. Kích thước và khung

- Ô **360 × 220 px** (logical, ở scale 100%). Được đề xuất cỡ khác trong
  khoảng 320-420 × 200-260 nếu cân hơn.
- Góc bo và bóng đổ do **Windows 11 vẽ** (DWM: bo 8 px, bóng mặc định) như
  cửa sổ chính. Không tự vẽ bóng hay viền dày; được có viền 1 px
  `borderColor-default` nếu cần tách khỏi nền sáng.
- Không có nút đóng, không title bar.

### 4. Màu (light + dark)

- Hai biến thể theo theme của app: **sáng** và **tối**. Nền lấy token Primer
  (`bgColor-default` hoặc `bgColor-inset`), chữ `fgColor-default`. Không dùng
  màu ngoài Primer; nếu cần màu nhấn thì lấy từ logo.
- Không gradient nhiều điểm dừng, không kính/Mica/blur (vẽ bằng GDI, không có
  GPU lúc đó).
- Phải đọc tốt khi nằm trên **hình nền desktop bất kỳ** (sáng, tối, sặc sỡ)
  và trên cửa sổ khác.

### 5. Mockup cần vẽ để kiểm

1. Splash sáng và tối, cỡ thật, giữa màn hình desktop Windows 11 1920×1080
   (một hình nền sáng, một hình nền tối).
2. Khoảnh khắc chuyển: splash cùng cửa sổ Dayflow chính (week view, design
   v1) đang hiện ra phía sau, để kiểm splash không "lạc tông" với app.
3. Splash ở scale 150% (4K) để kiểm logo và chữ nét.

### 6. Đầu ra mong muốn

1. 2 phương án bố cục (mục 2), sáng và tối, kèm lý do chọn.
2. Phương án chốt: spec đo đạc (vị trí logo, cỡ logo, cỡ chữ, khoảng cách,
   mã màu hex + tên token Primer) cho cả sáng và tối.
3. **PNG xuất sẵn** của toàn bộ ô splash (không gồm bóng/bo góc của Windows),
   mỗi theme ở **1x, 1.25x, 1.5x, 2x** (360×220, 450×275, 540×330, 720×440).
4. SVG master của ô splash mỗi theme.
5. Các mockup ở mục 5.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- Splash vẽ bằng Win32/GDI trong `splash_win.rs` (PRP `splash`, SPL-2): đơn
  giản nhất là nhúng PNG xuất sẵn (mục 6.3), chọn bản gần DPI nhất rồi
  `StretchDIBits`; không cần dựng chữ bằng `DrawTextW`. Kiểm dung lượng exe
  tăng (8 PNG nhỏ, vài chục KB).
- Màu nền phải trùng token trong `ui/kit/` (D6): thêm test so màu nền của PNG
  với token để design và kit không lệch.
- Theme `system` đọc `AppsUseLightTheme` trong registry, như app.
