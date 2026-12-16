# PRP: giảm RAM (học từ Arke)

Status: approved 2026-12-16 (Q2, Q3 theo đề xuất; MEM-3 bỏ), implemented
PRD ref: mục tiêu "nhẹ hơn Thunderbird", app nằm trong tray cả ngày
Features: OPS-7 (mới), MEM-1..MEM-4. Nối tiếp PRP `performance` (OPS-6, PR #55)

## Mục tiêu

Owner thấy trong Task Manager: Arke (file explorer Rust, 3 tiến trình)
27,6 MB, Dayflow 126 MB. Tìm hiểu vì sao Arke nhẹ, cái gì áp dụng được cho
Dayflow (iced 0.14 + wgpu), và đo trước khi đổi code.

## 1. Vì sao Arke nhẹ (đọc mã nguồn `Koimsurai/Arke` v0.13.2)

Arke dùng **GPUI** (UI framework của Zed), không dùng iced/wgpu. Ba lý do chính:

1. **Vẽ bằng Direct3D 11 trực tiếp.** GPUI trên Windows có renderer riêng
   (D3D11 + DirectComposition + DirectWrite). Không có wgpu, không nạp
   Vulkan hay OpenGL. Arke còn vá GPUI (`third_party/README.md`): depth
   buffer chỉ tạo khi cần (tiết kiệm 4 byte/pixel, ~21 MB cho cửa sổ
   maximize 2880x1800), luồng vsync ngủ khi cửa sổ không đổi, sửa rò
   renderer khi đóng cửa sổ (~30 MB RAM + 90 MB GPU mỗi cửa sổ).
2. **Chế độ nền khi không có cửa sổ** (`crates/app/src/resident.rs`): đóng
   cửa sổ cuối thì xoá cache ảnh, hạ *memory priority* xuống thấp (Windows
   lấy lại trang của app này trước khi thiếu RAM) và bật **EcoQoS** (chạy trên
   nhân tiết kiệm điện). Arke cố ý **không** gọi `EmptyWorkingSet` cho tiến
   trình chính (chỉ đẩy trang ra rồi mở cửa sổ lại phải nạp vào).
3. Kỷ luật chung: release `lto = "fat"`, ít crate, không runtime async lớn.

**So sánh chưa công bằng.** Cột "Memory" của Task Manager là *private working
set*. Con số 27,6 MB rất có thể là lúc Arke **không mở cửa sổ** (chạy nền
trong tray). Chính README của Arke ghi 128 MB khi mở thư mục 100.000 file. Cần
so hai app trong cùng trạng thái (spike S1).

Không chép được code: Arke là AGPL-3.0 (cargo-deny của Dayflow chặn
copyleft), chỉ học ý tưởng.

## 2. Dayflow đang tốn RAM ở đâu (đo 2026-12-16)

Máy đo: container Linux, Xeon 2,3 GHz, không GPU (wgpu chạy lavapipe = vẽ
bằng CPU, nên số wgpu ở đây **cao hơn** Windows có GPU thật; chỉ dùng để so
tương đối). Release build từ master, cửa sổ 1200x800. Có 8 driver Vulkan cài
sẵn (giống PC có nhiều driver).

| Kịch bản | RSS | Private dirty |
|---|---|---|
| Setup, mặc định (wgpu, mọi backend) | 208 MB | 122 MB |
| Setup, `WGPU_BACKEND=vulkan` (một backend) | 186 MB | 91 MB |
| Setup, `WGPU_BACKEND=gl` | 204 MB | 112 MB |
| Setup, `ICED_BACKEND=tiny-skia` (vẽ bằng CPU) | **30 MB** | **8 MB** |
| Tuần có 600 event + 30 chuỗi lặp, wgpu | 205 MB | 111 MB |
| Như trên, tiny-skia | **35 MB** | **10 MB** |
| tiny-skia, cửa sổ 1920x1080 sau khi kéo thả | 41 MB | 12 MB |

Phát hiện:

- **Gần như toàn bộ RAM là renderer GPU**, dữ liệu app chỉ vài MB.
- **wgpu khởi tạo mọi backend.** `iced_wgpu` dùng `Backends::all()`, và
  iced bật feature mặc định của wgpu, nên trên Windows mỗi lần tạo renderer
  (lúc mở app và **mỗi lần mở cửa sổ từ tray**) wgpu khởi tạo cả DX12, Vulkan
  lẫn OpenGL, nạp mọi driver Vulkan/OpenGL có trên máy dù chỉ dùng một.
  Ở đây chỉ một backend bớt 22 MB RSS / 31 MB private.
- **Log làm iced liệt kê adapter.** `iced_wgpu` gọi `enumerate_adapters` trên
  mọi backend khi mức log `log` toàn cục ≥ INFO. Filter của Dayflow có
  `dayflow=debug` nên luôn đúng điều kiện. Sửa backend (MEM-1) thì việc này
  chỉ còn chạm DX12, không cần sửa riêng.
- Khi ẩn xuống tray, iced đã bỏ renderer (`iced_winit` đặt `compositor =
  None` khi hết cửa sổ). Nhưng DLL driver và heap đã cấp vẫn nằm lại.
- **tiny-skia rẻ RAM nhưng tốn CPU khi tương tác:** hover/kéo 100 bước trên
  cửa sổ 1920x1080 dùng ~2,4 s CPU trong 2,5 s (một nhân gần 100%, ~24 ms
  mỗi khung). Màn hình 150% có gấp 2,25 lần pixel. Khi đứng yên thì CPU gần 0.
  Đã biết lỗi: bóng dialog cao bị vẽ đè lên nội dung (CLAUDE.md).

## 3. Đề xuất

| ID | Việc | Lợi (ước) | Rủi ro | Cỡ |
|---|---|---|---|---|
| MEM-1 | **Chỉ dùng DX12 trên Windows.** Cách nhanh: đặt `WGPU_BACKEND=dx12` cùng chỗ `set_var` của PERF-8 (nếu người dùng chưa đặt). Cách gọn hơn: tắt feature mặc định của iced, dùng `wgpu-bare` + `wgpu` chỉ feature `dx12` trên Windows (Linux giữ vulkan/gl cho dev), exe cũng nhỏ đi | Bớt nạp driver Vulkan/OpenGL; dự đoán 15-40 MB, mở cửa sổ từ tray nhanh hơn | Thấp: máy không có DX12 vẫn rơi về tiny-skia (iced tự fallback) | XS-S |
| MEM-2 | **Chế độ nền kiểu Arke:** khi đóng cửa sổ xuống tray đặt memory priority thấp + EcoQoS; mở cửa sổ thì trả lại. Tuỳ Q2: gọi `EmptyWorkingSet` một lần sau khi đóng | Trong tray: Windows lấy lại RAM khi cần; nếu trim thì Task Manager hiện còn vài chục MB | Thấp; trim làm lần mở kế tiếp chậm thêm vài chục ms | S |
| MEM-3 | **Renderer CPU (tiny-skia) là tuỳ chọn** trong Settings ("Tiết kiệm RAM", cần khởi động lại), mặc định tắt. Phải sửa lỗi bóng dialog trước | RAM ~35-45 MB khi mở cửa sổ | Kéo thả/cuộn tốn CPU, có thể giật trên màn hình HiDPI | S-M |
| MEM-4 | **Đo trong app:** ghi vào log private working set + commit khi mở/đóng cửa sổ và khi vào tray (`GetProcessMemoryInfo`) | Có số thật của owner, so trước/sau | Không | XS |

Không làm: đổi sang GPUI hay tự viết renderer D3D11 (đã kết luận 2026-12-14:
không đáng); bộ cấp phát khác (mimalloc...) vì RAM không nằm ở heap của app.

Thứ tự đề xuất: S1 (owner, không cần code) → MEM-4 + MEM-1 → MEM-2 → MEM-3
chỉ khi S1 cho thấy tiny-skia mượt trên máy owner.

## 4. Spike S1 cho owner (không cần build mới)

Biến môi trường đã có sẵn trong iced/wgpu, chạy được ngay với `dayflow.exe`
hiện tại. Thoát hẳn Dayflow (chuột phải tray > Thoát) trước mỗi lần, rồi mở
PowerShell:

```powershell
$env:WGPU_BACKEND="dx12"; & "$env:LOCALAPPDATA\Programs\Dayflow\dayflow.exe"
$env:ICED_BACKEND="tiny-skia"; & "$env:LOCALAPPDATA\Programs\Dayflow\dayflow.exe"
```

(sửa đường dẫn nếu cài chỗ khác; mở cửa sổ PowerShell mới cho mỗi lần chạy để
biến cũ không còn). Với mỗi lần (mặc định, dx12, tiny-skia), ghi cột
Memory của Task Manager: (a) cửa sổ mở ở tuần hiện tại, (b) sau khi đóng xuống
tray 1 phút. Với tiny-skia thử thêm kéo một event và cuộn lưới xem có giật
không. Ghi luôn Arke ở hai trạng thái (a) và (b).

### Kết quả S1 (owner, Windows, 2026-12-16)

Cột Memory của Task Manager:

| Renderer | Cửa sổ mở | Trong tray |
|---|---|---|
| Mặc định (wgpu, mọi backend) | 126 MB | (chưa đo) |
| `WGPU_BACKEND=dx12` | ~96 MB | ~70 MB |
| `ICED_BACKEND=tiny-skia` | **~26 MB** | **~12 MB** |

Kết luận: MEM-1 (chỉ DX12) bớt ~30 MB. tiny-skia nhẹ hơn cả Arke (27,6 MB);
nếu kéo thả/cuộn mượt trên máy owner thì nên cân nhắc tiny-skia làm mặc định
(GPU thành tuỳ chọn) thay vì chỉ là tuỳ chọn như MEM-3 ban đầu. Trong tray
DX12 vẫn giữ ~70 MB (DLL driver + heap sau khi bỏ renderer), nên MEM-2 vẫn có ích
cho chế độ GPU.

**Owner chốt 2026-12-16: không dùng renderer CPU** (kéo thả hơi lag trên màn
hình 4K scale 150%). MEM-3 bỏ, giữ GPU. Phần chênh trong tray (DX12 ~70 MB so
với tiny-skia ~12 MB) là DLL driver và heap còn lại sau khi bỏ renderer:
MEM-2 (trim khi vào tray) nhắm đúng phần này.

## 5. Kiểm thử

- MEM-1: unit test hàm chọn biến môi trường (không đè giá trị người dùng đặt);
  CI Windows vẫn chạy; owner kiểm Task Manager + log `Selected: Dx12`.
- MEM-2: Windows-only, typecheck `x86_64-pc-windows-msvc`; owner kiểm tray
  một giờ, mở lại cửa sổ vẫn nhanh, toast vẫn đúng giờ.
- MEM-3: ảnh chụp headless tiny-skia mọi màn hình (dialog, popover, Plan);
  owner kéo thả trên màn hình 150%.

## 6. Câu hỏi cho owner

- **Q1.** Đã rõ qua S1 (số đo ở bảng trên).
- **Q2. Trim RAM khi vào tray (MEM-2)?** Đề xuất: **có**. Lịch nằm tray gần
  cả ngày, mở 5-6 lần/ngày; mở lại tốn thêm vài chục ms là chấp nhận được.
- **Q3. Làm MEM-1 bằng biến môi trường hay bằng feature Cargo?** Đề xuất:
  **feature Cargo** (không thêm `unsafe`, exe nhỏ hơn, bỏ hẳn code Vulkan/GL).
- **Q4. Tuỳ chọn tiny-skia (MEM-3)?** Đã chốt: **không** (lag ở 4K 150%).

## 7. Kết quả triển khai (2026-12-16)

- MEM-1 bằng feature Cargo (Q3): `iced` dùng `wgpu-bare`, `dayflow-app`
  khai `wgpu` chỉ `dx12` trên Windows (`vulkan`, `gles` trên Linux). Đã kiểm
  `cargo tree --target x86_64-pc-windows-msvc`: wgpu chỉ còn `dx12`.
- MEM-2 + MEM-4 trong `crates/dayflow-app/src/memory.rs` (ADR D13), gọi từ
  `app/notify.rs` (`schedule_background`, `background_idle`,
  `window_opened`). Trim 3 giây sau khi đóng cửa sổ (Q2); mở lại trong 3 giây
  thì không trim. Typecheck + clippy phần Windows bằng crate tạm trên
  `x86_64-pc-windows-gnu`.

### Sửa sau lần thử đầu (owner, 2026-12-16)

Mở cửa sổ từ tray mất gần 1 giây (tạo lại renderer DX12). Owner: bỏ việc huỷ
UI khi vào tray. Nay `hide_to_tray` chỉ ẩn cửa sổ (`Mode::Hidden`), tray click
hiện lại (`Mode::Windowed`); autostart vào tray mở sẵn cửa sổ ẩn. Chế độ nền
(MEM-2) chạy 3 giây sau khi ẩn.

### Thủ công (owner, Windows)

1. Mở app: Task Manager cột Memory, so với ~96 MB của spike `WGPU_BACKEND=dx12`.
2. Đóng xuống tray, chờ 5 giây: xem Memory sau khi trim.
3. Mở lại từ tray: cửa sổ hiện ngay (không còn ~1 giây), giữ kích thước/maximize, kéo thả bình thường.
4. Autostart thu nhỏ (`--minimized`): click tray lần đầu cũng hiện ngay.
5. Log `%LOCALAPPDATA%\Dayflow\data\logs`: có dòng `memory, window open`
   và `memory, background mode (trimmed: true): before … after …`.
6. Để trong tray tới giờ có nhắc nhở: toast vẫn đúng phút.
