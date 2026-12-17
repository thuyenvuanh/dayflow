# PRP: splash khi khởi động

Status: approved (Q1-Q4 chốt 2026-12-17, design v5), implemented 2026-12-17; chờ owner thử trên Windows
PRD ref: mục tiêu "nhẹ, mở nhanh hơn Thunderbird"
Features: OPS-8 (mới), SPL-1..SPL-3. Nối tiếp PRP `performance` (OPS-6) và `memory` (OPS-7)

## Mục tiêu

Owner: lần mở đầu tiên mất gần 1 giây, trong lúc đó không thấy gì. Muốn có
màn hình chờ cho tới khi app lên hẳn.

## 1. Một giây đó đi đâu (đọc code iced 0.14.1)

`iced_winit` tạo cửa sổ với `visible = false`, rồi mới khởi tạo renderer
(wgpu: chọn adapter, tạo device DX12, biên dịch shader, nạp font), dựng UI
lần đầu, **xong mới `set_visible(true)`** (`iced_winit/src/lib.rs` dòng 327
và 698). Nên từ lúc bấm icon tới lúc có cửa sổ, màn hình trống hoàn toàn.
Trên Linux (container) đoạn này ~70 ms; trên Windows lần đầu sau khi bật máy
thì chậm hơn nhiều vì nạp DLL đồ hoạ, driver, biên dịch shader DX12 (FXC) và
quét font hệ thống. Chưa đo trên Windows nên chưa biết phần nào lớn nhất
(spike S1).

Sau khi cửa sổ hiện thì app đã có trạng thái "Đang tải lịch…" trong lưới
(chờ mạng). Phần đó không thuộc PRP này; cache trên đĩa (đã để dành trong PRP
`performance`) mới là cách bỏ hẳn nó.

**Hệ quả quan trọng:** splash không thể vẽ bằng iced, vì chính iced/wgpu là
thứ đang chậm. Splash phải là cửa sổ Win32 vẽ bằng GDI (không cần GPU), hiện
ngay đầu `main`, trên luồng riêng để vẫn vẽ được trong lúc luồng chính bận
khởi tạo wgpu.

## 2. Phạm vi

| ID | Việc | Được gì | Cái giá | Cỡ |
|---|---|---|---|---|
| SPL-1 | **Đo khởi động** trong log: thời điểm `main` chạy, splash hiện, cửa sổ hiện (`Opened`), lịch hiện lần đầu (ms từ khi tiến trình chạy) | Biết 1 s đi đâu, sửa đúng chỗ sau này | Không | XS |
| SPL-2 | **Splash Win32** (`splash_win.rs`, chỉ Windows): ô không viền ~360x220 giữa màn hình nơi cửa sổ sẽ mở, có bóng + bo góc Windows 11, nền theo theme (sáng/tối như `[ui] theme`), logo + chữ "Dayflow", không vạch chạy (Q1-Q3), theo design của owner. Hiện trong ~20-50 ms sau khi bấm | Bấm là thấy ngay | Thêm chỗ `unsafe` thứ ba (Win32 API), ADR D14 | S |
| SPL-3 | **Thay gọn**: cửa sổ iced hiện, splash đóng sau khung hình đầu (`Opened` + một nhịp ngắn ~100 ms để tránh nháy trắng như DE007) | Không thấy hai cửa sổ chồng/nháy | Phải thử trên Windows | XS |

Không làm splash khi:
- `--minimized` (tự chạy cùng Windows, nằm tray): không ai nhìn.
- Mở lần hai khi app đang chạy (đã đánh thức app cũ, thoát ngay).
- Mở lại từ tray: cửa sổ chỉ bị ẩn (OPS-7), hiện tức thì.
- Linux (chỉ để dev).

Ngoài phạm vi: cache lịch trên đĩa, làm nhanh bản thân khởi tạo wgpu (chỉ đo ở
SPL-1, sửa nếu số liệu chỉ ra chỗ rõ ràng, PRP riêng).

## 3. Thiết kế

- Module mới `crates/dayflow-app/src/splash_win.rs`, dùng `windows-sys` (đã có)
  thêm feature `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`,
  `Win32_Graphics_Dwm`. API: `Splash::show(rect, dark) -> Splash`,
  `Splash::close(self)`. Luồng riêng giữ message loop; `close` gửi
  `WM_CLOSE` rồi join.
- Vị trí: ô ~360x220 (logical px, nhân DPI) căn giữa vùng cửa sổ thật sẽ mở,
  lấy từ `window_state::restore` (đã xử lý màn hình bị rút), nên splash nằm
  đúng màn hình app sẽ hiện.
- Màu: hai màu nền `bg_default` sáng/tối, lấy từ token kit (không tự viết màu
  ngoài `kit/`, theo D6: thêm hằng `kit::metrics::splash` hoặc hàm trong kit
  trả `u32` COLORREF). Theme `system` đọc registry `AppsUseLightTheme`.
- Nội dung: ảnh PNG xuất sẵn từ design (mỗi theme 1x/1.25x/1.5x/2x, nhúng vào
  exe), chọn bản gần DPI nhất và vẽ bằng `StretchDIBits`. Không vẽ chữ bằng
  GDI, không timer (ảnh tĩnh). Test: màu nền PNG trùng token kit (D6).
- Bo góc + bóng: `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)` như
  cửa sổ chính (UI-9).
- `main.rs`: `run_app(false)` tạo splash trước `iced::daemon`, giữ trong
  `Dayflow` (dạng `Option<Splash>`, `Message::WindowOpened` → task trễ ngắn →
  `close`). Nếu iced lỗi khi khởi động, `Drop` của `Splash` tự đóng.
- `unsafe` gói gọn trong `splash_win.rs` với `#[allow(unsafe_code)]` từng chỗ
  và chú thích `SAFETY`, ghi ADR D14 trong `docs/DESIGN.md` (giống D12/D13).

## 4. Các bước triển khai

1. SPL-1: log mốc thời gian (dùng `std::time::Instant` lấy ở đầu `main`).
2. SPL-2: `splash_win.rs` + feature `windows-sys`, kiểm tra kiểu trên target
   `x86_64-pc-windows-msvc` (`cargo check --target`).
3. SPL-3: nối vào `main.rs`/`app.rs`, đóng sau `Opened`.
4. ADR D14, `docs/FEATURES.md` (OPS-8), `CLAUDE.md` Status.

## 5. Kiểm thử

- Unit: hàm thuần chọn rect splash (Q1) và màu theo theme.
- CI: clippy/test trên `windows-latest` (splash code chỉ biên dịch ở đó).
- Thủ công trên Windows (owner, bản exe từ CI):
  1. Khởi động lại máy, mở Dayflow: splash hiện ngay, rồi app thay vào, không
     nháy trắng, không thấy hai cửa sổ.
  2. Mở lần hai: không splash. Autostart `--minimized`: không splash.
  3. Theme tối: splash nền tối. Màn hình 125-150 %: logo nét, đúng giữa.
  4. Gửi các dòng `startup:` trong log (`%LOCALAPPDATA%\Dayflow\data\logs`).

## 6. Câu hỏi cho owner (mặc định in đậm)

- Q1. Kiểu splash. **Đã chốt (owner, 2026-12-16): ô nhỏ ~360x220 giữa màn
  hình kiểu Office: logo + chữ "Dayflow" + vạch chạy.** (Phương án "khung
  app" đúng kích thước cửa sổ bị loại.)
- Q2. **Chốt: có logo + tên app**; owner thiết kế trong Claude Design theo
  brief `docs/design-brief-splash.md`.
- Q3. **Chốt: không** vạch chạy/vòng xoay.
- Q4. **Chốt (mặc định):** nếu SPL-1 cho thấy phần lớn thời gian nằm ở một
  chỗ sửa được (vd. quét font), làm PRP riêng sau khi có số liệu.

## 7. Spike (owner, trên Windows)

- S1: sau khi có SPL-1, mở app sau khi bật máy và gửi các dòng `startup:` để
  biết thời gian từng đoạn.

## 8. Kết quả triển khai (2026-12-17)

Design v5 (`docs/design/v5/SplashSpec.dc.html`): phương án A (logo trên, chữ
dưới), nền `bgColor-default`, viền do DWM vẽ. PNG chép vào
`crates/dayflow-app/assets/splash/`.

- `startup.rs` (SPL-1): log `startup:` với `ms` tính từ đầu `main`: `splash
  shown` (hoặc `no splash`), `window shown` (iced `Opened`), `first frame,
  splash closed`, `events shown` (lần rebuild đầu có sự kiện).
- `ui/kit/splash.rs`: kích thước, chọn ảnh theo scale (đúng scale, không có thì
  scale lớn hơn kế tiếp), màu nền/viền từ token. Test: mọi PNG đúng cỡ và màu
  góc trùng `bgColor-default` của kit (D6).
- `splash_win.rs` (SPL-2, ADR D14): luồng riêng, DPI per-monitor cho luồng đó,
  `WS_POPUP` + `WS_EX_TOOLWINDOW`, không lấy focus, con trỏ "app starting",
  `DWMWCP_ROUND` + `DWMWA_BORDER_COLOR` + `DwmExtendFrameIntoClientArea(1)`
  để có bóng, tự đóng sau 15 s.
- SPL-3: `Message::StartupFrame` từ `window::frames()` (chỉ đăng ký khi splash
  còn mở và cửa sổ đang hiện); iced báo frame sau khi đã present, nên splash
  đóng sau khung hình đầu, không bao giờ trước.

Lệch khỏi PRP ban đầu:
- Vị trí: giữa vùng làm việc của **màn hình dưới con trỏ chuột** (theo design),
  không theo vị trí cửa sổ đã lưu.
- Màu chữ/logo nằm trong ảnh, app không vẽ chữ bằng GDI.
- Đóng theo khung hình đầu thay vì `Opened` + 100 ms.
- Kiểm kiểu code Win32 bằng crate tạm với `--target x86_64-pc-windows-gnu`;
  CI kiểm thật trên `windows-latest`.

Thủ công (owner, Windows):
1. Khởi động lại máy, mở Dayflow: splash hiện ngay giữa màn hình, rồi cửa sổ
   chính hiện, splash tắt; không nháy trắng, không thấy splash trên taskbar.
2. Splash có bo góc, bóng và viền mảnh (spike: bóng của popup qua
   `DwmExtendFrameIntoClientArea`; nếu không có bóng thì báo lại).
3. Theme tối (hoặc Windows tối với "Theo Windows"): splash nền tối.
4. Màn hình 125/150 %: logo và chữ nét, đúng cỡ 450x275 / 540x330.
5. Mở lần hai khi app đang chạy, và autostart `--minimized`: không splash.
6. Gửi các dòng `startup:` trong `%LOCALAPPDATA%\Dayflow\data\logs`.

### Cập nhật 2026-12-17: thử phương án B

Owner muốn thử logo và chữ nằm ngang (phương án B trong
`SplashOptions.dc.html`: logo 56 px bên trái, chữ bên phải). Ảnh B dựng lại từ
SVG của artboard đó (render bằng Chromium ở 1x/1.25x/1.5x/2x), lưu ở
`docs/design/v5/splash/option-b/`, và thay ảnh trong
`crates/dayflow-app/assets/splash/`. Ảnh A vẫn ở `docs/design/v5/splash/`; quay
lại A chỉ cần chép lại 8 PNG đó. Code không đổi.

**Chốt (owner, 2026-12-17): phương án B (ngang)**, sau khi thử trên Windows.
