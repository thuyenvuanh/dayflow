# DESIGN: Dayflow

> Trạng thái: khung ban đầu. Cập nhật khi có quyết định mới.

## Kiến trúc

```
dayflow-app  (iced UI, binary `dayflow`)
   │  Task (async)
   ▼
dayflow-caldav  (HTTP + WebDAV/CalDAV XML, iCalendar)
   │
   ▼
dayflow-core  (Calendar, Event, AppConfig)
```

- UI theo Elm architecture của iced: `Dayflow` (state) → `Message` → `update`
  → `view`. Mọi network call chạy trong `iced::Task`, kết quả trả về dưới dạng
  `Message`, UI không bao giờ block.
- `dayflow-core` không phụ thuộc UI/network để test nhanh.

## Quyết định (ADR ngắn)

### D1. GUI framework: iced 0.14

Ứng viên: iced, Slint, egui.

- **iced** (chọn): pure Rust, render bằng wgpu, style tuỳ biến hoàn toàn nên làm
  được lịch "đẹp" theo thiết kế riêng; mô hình Elm hợp với luồng async (sync
  CalDAV); được System76 dùng cho desktop COSMIC nên phát triển tích cực.
- Slint: có Fluent style nhìn rất native Windows, nhưng UI viết bằng DSL `.slint`
  riêng và license GPLv3 hoặc royalty-free có điều kiện ghi công.
- egui: nhanh để làm tool, nhưng immediate-mode, style khó làm bóng bẩy như app
  lịch thương mại.

Đánh đổi: iced chưa có widget date picker/rich text sẵn, phải tự làm vài widget.

### D2. Lưu cấu hình và bí mật

- `%APPDATA%\Dayflow\config\config.toml`: URL server, username.
- Mật khẩu: Windows Credential Manager, service `Dayflow`, account
  `username@host`. `keyring` 4.x đã tách: dùng trực tiếp `keyring-core` (API) +
  `windows-native-keyring-store` (chỉ `cfg(windows)`), bọc sau trait
  `SecretStore` trong `dayflow-app/src/secrets.rs` (một file duy nhất phụ thuộc
  hai crate này). Bản debug có thể đọc `DAYFLOW_PASSWORD` nhưng chỉ dùng trong bộ
  nhớ, không bao giờ ghi vào store; bản release không đọc env.
  Không bao giờ ghi mật khẩu vào file hay log.
- Log: `tracing-appender` rolling hằng ngày, giữ 7 file, ở
  `%LOCALAPPDATA%\Dayflow\data\logs`. Không log mật khẩu, header
  `Authorization`, body, nội dung event (trên `trace`); URL qua
  `dayflow_core::redact_url`.

### D3. CalDAV client tự viết, tối giản

Dùng `reqwest` + XML (PROPFIND, REPORT calendar-query, PUT/DELETE với
`If-Match` ETag) thay vì crate CalDAV có sẵn (ít được bảo trì). Parse/ghi
iCalendar: xem D5.

Quyết định khi triển khai `caldav-read` (2026-12-06):

- **Chỉ HTTPS** (HTTP chỉ cho loopback, để test với Radicale local). Basic auth
  qua HTTP lộ mật khẩu.
- **Redirect xử lý thủ công** (`Policy::none()`, tối đa 5 lần, chỉ cùng origin
  với URL cấu hình): redirect mặc định của `reqwest` có thể đổi method và bỏ
  header auth, làm PROPFIND/REPORT hỏng âm thầm.
- **Không dùng `<c:expand>`**: lấy `calendar-data` nguyên văn để giữ lossless
  (R8) và để REC-1 tự mở rộng `RRULE`.
- Parse multistatus bằng `quick-xml` `NsReader`, so namespace URI chứ không so
  prefix. Text của `calendar-data` lấy thô (không chuẩn hoá xuống dòng) để
  giữ nguyên byte server gửi.
- Logic làm mới là state machine thuần (`sync.rs`, không gọi mạng, không phụ
  thuộc iced): nhận kết quả, trả `SyncAction`. Dữ liệu cũ của một lịch chỉ bị
  thay khi lần tải lại thành công, nên mất mạng không làm mất dữ liệu.
- **Kết quả Radicale 3.9.3 (đầu vào cho `safe-write`)**: `PUT` rồi `GET` lại
  **không** trả đúng byte đã gửi: Radicale ghi lại iCalendar và đổi thứ tự
  property (vd. `DTSTART` đổi chỗ). Vì vậy `safe-write` phải sửa trên bản `GET`
  mới nhất và dùng ETag server trả về, không giả định bản đã gửi còn nguyên.
  Test `radicale.rs` in kết quả này, không fail.
- Radicale từ chối hai resource trùng `UID` trong cùng một lịch (409); script
  seed ghi lại dòng `UID` cho các fixture dùng chung UID.

### D4. Design system: GitHub Primer (2026-12-06)

Owner chọn [GitHub Primer](https://primer.style) làm design system và tự vẽ
mockup trong Claude Design theo `docs/design-brief.md`, dùng design system
"GitHub Primer" đã tạo trong tài khoản Claude Design của owner (nguồn token
cho mockup; brief chỉ ghi cách dùng và các điều chỉnh riêng).

- **Token**: dùng functional tokens của `@primer/primitives` (bản tham chiếu
  11.10.0), theme `light` và `dark`. Tên hằng trong `ui/style.rs` bám tên token
  Primer (vd. `fgColor-muted` → `FG_MUTED`) để đối chiếu dễ. Thay theme
  "Dayflow Light" / accent `#4F6BED` của skeleton.
- **Có cả light và dark ngay từ đầu** ở mức token, nên P1 dark mode chỉ còn là
  nút chuyển.
- **Chuyển sang desktop**: title bar gốc Windows; font Segoe UI Variable (có
  trong font stack của Primer) thay vì nhúng Mona Sans; icon Octicons (MIT)
  dạng SVG; component Primer (`ActionList`, `SegmentedControl`, `Dialog`,
  `Banner`, `Blankslate`…) là tham chiếu hình ảnh, sẽ dựng lại bằng widget
  iced.
- **Màu lịch** lấy từ server (`calendar-color`), không ép về palette Primer.
  Chip dùng thanh màu đặc + nền màu pha alpha + chữ `fgColor-default` để chạy
  với mọi màu. Primer display colors chỉ dùng làm màu mặc định khi lịch không
  có màu.

Hệ quả: một số component Primer (date picker, overlay) phải tự viết trong iced
(đã biết từ D1). License: `@primer/primitives` và Octicons đều MIT.

### D5. iCalendar: parser lossless tự viết (2026-12-06)

**Bối cảnh.** Mục tiêu "không mất dữ liệu" (PRD R8): thiết bị khác (iPhone,
Thunderbird) ghi `X-*`, `VALARM`, `VTIMEZONE`, và Dayflow chỉ được đổi đúng
những dòng người dùng sửa. Cần cây iCalendar mà ghi lại không sửa gì thì ra
**giống hệt từng byte**.

**Phương án.**

1. Crate `icalendar` 0.17.17 (feature `parser`): `read_calendar` + `to_string()`.
2. Parser lossless tự viết trong crate `dayflow-ical`: mỗi node giữ byte gốc,
   chỉ node bị sửa mới serialize lại.

**Spike (ICS-0).** Đọc 4 fixture (`apple-recurring`, `apple-simple`, `lf-only`,
`utf8-fold`) bằng `unfold` + `read_calendar`, rồi `to_string()` và so với input:

| # | Tiêu chí | Kết quả `icalendar` 0.17.17 |
|---|---|---|
| C1 | Byte-identical khi không sửa | **Trượt** 2/4: `apple-recurring` bị unescape TEXT (`\n` thành xuống dòng thật, `\,` mất `\`, làm đổi dữ liệu); `lf-only` bị ép sang CRLF |
| C2 | Giữ thứ tự và property trùng tên | Đạt (5 `EXDATE`, 2 `X-MOZ-SNOOZE-*` giữ đủ) |
| C3 | Giữ param lạ, giá trị dài | Đạt (`X-APPLE-MAPKIT-HANDLE` còn) |
| C4 | Giữ component lạ/lồng | Đạt (3 `VALARM`, `VTIMEZONE` còn) |

**Quyết định.** Tự viết parser lossless. Grammar content line của RFC 5545 nhỏ
(~vài trăm dòng Rust, không cần dependency parser). Crate thất bại đúng ở C1,
tiêu chí quan trọng nhất, và không có cách tắt việc unescape/ép CRLF.

**Đánh đổi.** Tự bảo trì parser (bù lại có proptest bất biến round-trip). Phải
tự viết lớp unescape TEXT, DURATION, DATE-TIME (`value.rs`). Nếu sau này gặp
file mà parser tự viết xử lý sai, sửa tại chỗ thay vì phụ thuộc bản phát hành
của crate ngoài.

### D6. Token và theme: `Theme::custom` + bảng token viết tay (2026-12-06)

**Vấn đề.** Style closure của iced nhận `&Theme`; cần chọn token Primer light/dark
từ đó, không dùng biến global.

**Quyết định.** `Theme::custom("Dayflow Light" | "Dayflow Dark", palette)` với
palette dựng từ token (widget iced mặc định cũng đúng màu), và
`kit::theme::tokens(&Theme)` trả `&LIGHT`/`&DARK` theo
`extended_palette().is_dark`. Không tự viết kiểu `Theme` (phải cài `Catalog`
cho mọi widget). `ui/kit/tokens.rs` chỉ giữ ~45 token app dùng, sinh bằng
`scripts/gen-kit-tokens.py` từ `docs/design/v1/ds/primer/tokens.json`; test
`export_test` so từng giá trị với file export nên không lệch design âm thầm.

**Quy ước.** Màu, kiểu chữ, kích thước control, viền, shadow chỉ nằm trong
`crates/dayflow-app/src/ui/kit/`. View khác ghép component của kit.

**Đánh đổi.** Shadow một lớp (lớp lớn nhất của `shadow-floating-small`, lớp viền
thành `border`), nhạt hơn design một chút. iced 0.14 không cho nút nhận focus
bàn phím: kit cấp `FocusChain` (thuần) + vẽ ring từ cờ `focused`, mỗi màn hình
khai báo thứ tự Tab và nối phím trong `app`.

### D7. Ghi an toàn: patch thay vì regenerate, ETag bắt buộc (2026-12-07)

**Bối cảnh.** Radicale dùng chung với iPhone; mất `X-APPLE-*`, `VALARM` hay
một thay đổi từ máy khác là lỗi nặng nhất của app (PRD mục tiêu 3). Radicale
3.9.3 còn ghi lại file khi `PUT` (đổi thứ tự dòng) và bỏ qua `If-Match` trên `MOVE`.

**Quyết định.**

1. **Patch trên cây lossless, không sinh lại `.ics`.** `EventChange` chỉ chứa
   trường đã đổi (`diff` so theo instant); `apply_change` chỉ đụng dòng của trường
   đó cộng `SEQUENCE`/`DTSTAMP`/`LAST-MODIFIED`. Thao tác nguyên tử trên bản sao.
   Việc không hỗ trợ được thì từ chối thay vì đoán (`RANGE=THISANDFUTURE`, alarm
   dương/`RELATED=END`/nhiều alarm).
2. **Không có ghi không điều kiện.** `PUT` sửa, `DELETE`, `MOVE` đều cần ETag
   (`Error::NoEtag` nếu thiếu); tạo mới dùng `If-None-Match: *`. `412` thành
   `Conflict` kèm bản server, **không bao giờ tự ghi lại**. Sau `PUT` luôn `GET`
   lại để lấy bản chuẩn hoá và ETag mới.
3. **Đường ghi có map status riêng** (`send_write`): `403` là "lịch chỉ đọc"
   (`Rejected`), không phải sai mật khẩu (`Auth` dừng tự làm mới); `401` mới là
   `Auth`.
4. **Lớp ghi đang chờ** đè lên cache (`PendingWrites`), và `SyncState` có
   `upsert`/`remove` kèm guard theo generation: fetch cùng generation bắt đầu
   trước lần ghi không ghi đè hay hồi sinh (tombstone).

**Đánh đổi.** Mỗi lần lưu tốn thêm một `GET`. `move_to` tự kiểm ETag bằng `GET`
vì Radicale bỏ qua `If-Match` (khe hở nhỏ, chỉ chuyển bản mới hơn, không ghi đè).
Nhắc nhở của event có nhiều alarm hoặc alarm lạ bị khoá thay vì sửa nửa vời.

### D8. Bộ cài: Inno Setup, cài per-user (2026-12-09)

**Bối cảnh.** OPS-4 cần bộ cài + tự chạy cùng Windows cho một người dùng, exe
**không ký** (PRP `release` Q2). Lựa chọn: MSIX, MSI (WiX/cargo-wix/`dist`),
NSIS, Inno Setup. So sánh đầy đủ ở `PRPs/installer.md`.

**Quyết định.**

1. **Inno Setup** (`installer/dayflow.iss`), ra một `Setup.exe` cạnh zip trong
   Release. MSIX bị loại vì bắt buộc chữ ký tin cậy; MSI phức tạp hơn mà không
   thêm gì cho một người dùng.
2. **Per-user** (`PrivilegesRequired=lowest`) vào `%LOCALAPPDATA%\Programs\Dayflow`,
   không UAC. `AppId` cố định, không bao giờ đổi.
3. **Tự chạy** bằng value `HKCU\...\Run` (task trong bộ cài, mặc định bật),
   chạy `dayflow.exe --minimized`; bật/tắt ở Settings > Apps > Startup.
4. **Dữ liệu người dùng không nằm trong thư mục cài.** Bộ gỡ có một bước
   với ô tick (mặc định không tick = giữ); tick thì bộ gỡ gọi `dayflow.exe --forget-credentials`
   (app biết entry Credential Manager của nó) rồi xoá `%APPDATA%\Dayflow` và
   `%LOCALAPPDATA%\Dayflow`.
5. Dùng Inno Setup có sẵn trên `windows-latest` (6.7.x), script chạy được với 6.7+
   và 7.x; `scripts/build-installer.ps1` từ chối bản cũ hơn 6.7.

**Đánh đổi.** SmartScreen cảnh báo mỗi Setup.exe mới (không ký); Smart App
Control nếu bật sẽ chặn hẳn. Version Inno đi theo image runner thay vì ghim
chính xác (proxy của môi trường dev không tải được từ jrsoftware.org để kiểm hash).

### D9. Thanh tiêu đề riêng (2026-12-09)

**Bối cảnh.** UI-9: bỏ title bar Windows (lệch tông khi ép theme khác Windows, tốn một dải cao). PRP `titlebar`, design v2 trong `docs/design/v2/`.

**Quyết định.**

1. `decorations: false`; header của app kiêm thanh tiêu đề, nút Thu nhỏ/Phóng to/Đóng 46×56 ở góc trên phải. Đóng = thoát app.
2. Kéo cửa sổ: cả hàng header và đỉnh sidebar (`window::drag`); double-click phóng to/khôi phục; kéo mép bằng 8 tay nắm 6px (`window::drag_resize`). Cỡ tối thiểu 960×640.
3. Trên Windows bật `undecorated_shadow` + `corner_preference: Round` để giữ bóng và góc bo của Windows 11. Mất Snap Layouts (hover nút Phóng to): chấp nhận.
4. Nút cửa sổ và vùng kéo vẫn dùng được khi form/dialog mở.
5. Header co theo bề rộng cửa sổ (1244/1137/1100): chữ "Lên kế hoạch" → icon; `[Ngày|Tuần]` → một nút đổi chế độ; ẩn refresh (F5).

**Đánh đổi.** Phải tự làm những gì Windows cho sẵn (kéo, đổi cỡ, phóng to); phương án giữ khung gốc và mở rộng client area (Win32) bị loại vì khó hơn.

### D10. Thông báo nhắc nhở chạy trong app (2026-12-13)

**Bối cảnh.** P1-NOTIF mở lại: toast Windows khi `VALARM` tới giờ. CalDAV không có push, và Dayflow đã giữ toàn bộ event trong `SyncState`. PRP `notifications`.

**Quyết định.**

1. Tính alarm trong `dayflow-core::notify` (hàm thuần, thời gian truyền vào), tái dùng `recur::expand`; app chỉ tick 15s và phát toast qua trait `Notifier`. Không có dịch vụ/daemon riêng.
2. Toast bằng crate WinRT (`tauri-winrt-notification`) với AppUserModelID `VN.Dayflow` gắn vào shortcut Start menu của installer. Bản zip portable chấp nhận toast kém đẹp hơn.
3. Chống trùng bằng `AlarmKey(uid, occurrence_start, alarm_index)` lưu `notify-state.json`; bù alarm lỡ trong `catch_up_minutes`.
4. Dữ liệu nhắc nhở tự fetch (hôm qua … +9 ngày), không dùng `SyncState` của lưới (chỉ giữ khoảng đang xem). AUMID `VN.Dayflow` đăng ký bằng registry lúc chạy, không bằng shortcut.
5. Nhắc chỉ hoạt động khi process sống, nên chạy nền (tray, Đóng = ẩn) thuộc cùng feature và cùng bản phát hành.

**Đánh đổi.** Không nhắc khi app thoát hẳn hoặc máy tắt (iPhone vẫn nhắc); trùng nhắc với iPhone khi đang ngồi PC; tray cần thư viện ngoài iced. Phương án Windows Task Scheduler / service riêng bị loại: thêm một thành phần cài đặt, trùng logic sync.

## UI

- Bố cục: sidebar trái 240px (tài khoản, danh sách lịch, trạng thái sync) +
  vùng chính (header điều hướng, Ngày | Tuần, lưới giờ). Không có month view.
- Giao diện theo D4; spec màn hình và trạng thái ở `docs/design-brief.md`.
  Mockup v1 nằm ở `docs/design/v1/` (nguồn), ảnh PNG ở `docs/images/designs/`; component dựng thành UI kit (`docs/FEATURES.md`, nhóm KIT).
- Tuần bắt đầu thứ Hai, nhãn tiếng Việt (T2..CN), giờ 24h.
- Lưới giờ: 1 giờ = 48px, snap 15 phút = 12px.

![Skeleton](images/skeleton-month-view.png)

_Ảnh trên là skeleton cũ (lưới tháng, theme cũ). Mockup Primer: `images/designs/UI-2 Week view · light.png`._

## Cài đặt (UI-11, 2026-12-13)

Design v3 của owner (`docs/design/v3/Settings*.dc.html`, nhánh `feature/icon-design`); PRP `settings`, brief `docs/design-brief-settings.md`.

### D11. Cài đặt là dialog, áp dụng ngay

**Bối cảnh.** Tuỳ chọn rải rác (menu Giao diện, bánh răng → Thiết lập, `config.toml`). Owner dùng một mình, vào cài đặt hiếm.

**Quyết định.**

1. Một `kit::dialog` lớn (≤760×560) với thanh mục trái, 4 mục: Giao diện, Lên kế hoạch, Thông báo và khởi động, Tài khoản. Không thêm `Screen`; trạng thái lưới phía sau giữ nguyên.
2. Áp dụng ngay, không nút Lưu/Huỷ; ô nhập tự do chỉ ghi khi hợp lệ.
3. Trạng thái thật của "tự chạy cùng Windows" là Registry `HKCU\...\Run`, không lưu cờ trong config.
4. Múi giờ đổi có hiệu lực ngay (dựng lại lưới, không refetch).
5. Mở bằng bánh răng và `Ctrl+,`; "Sửa kết nối…" vẫn dùng màn Thiết lập CFG-1.
6. Kit thêm `toggle` (ToggleSwitch) và `nav_list`.

**Đánh đổi.** Sửa kết nối thêm một bước so với bánh răng cũ; dialog khó chứa quá ~5 hàng/mục (tách trang khi vượt). Phương án trang riêng bị loại: cần `Screen` mới và khôi phục trạng thái lưới.


## Hiệu năng (OPS-6, 2026-12-16)

PRP `performance`; số đo trước/sau trong PRP.

### D12. GPU tiết kiệm điện, một chỗ `unsafe` duy nhất

**Bối cảnh.** `iced_wgpu` 0.14 xin wgpu adapter `HighPerformance`; laptop có hai GPU sẽ đánh thức GPU rời (tốn pin, RAM GPU) chỉ để vẽ lịch. iced không có tuỳ chọn; wgpu chỉ đọc biến môi trường `WGPU_POWER_PREF`. Đặt biến môi trường trong Rust 2024 là `unsafe` (`std::env::set_var`), còn workspace đang `forbid(unsafe_code)`.

**Quyết định.** Lint workspace `unsafe_code` từ `forbid` xuống `deny`. Đúng một chỗ `#[allow(unsafe_code)]`: `prefer_low_power_gpu()` là lệnh đầu tiên của `main`, trước luồng ghi log, tokio và iced, đặt `WGPU_POWER_PREF=low` nếu người dùng chưa đặt.

**Đánh đổi.** `deny` cho phép `#[allow]` cục bộ, nên review phải chặn chỗ `unsafe` mới (grep `allow(unsafe_code)` chỉ được ra một dòng). Máy một GPU không đổi gì. Phương án loại: launcher đặt biến rồi chạy lại exe (thêm process, rối autostart); sửa iced (fork).

### D13. Chỉ DX12 trên Windows, chế độ nền khi nằm tray (`unsafe` thứ hai)

**Bối cảnh.** PRP `memory` (OPS-7): gần như toàn bộ RAM là renderer GPU. iced bật mọi backend wgpu và `iced_wgpu` xin `Backends::all()`, nên DX12, Vulkan và OpenGL đều được khởi tạo (nạp driver) mỗi lần tạo renderer. Owner đo trên Windows (4K, 150%): mặc định 126 MB, chỉ DX12 ~96 MB khi mở / ~70 MB trong tray. Renderer CPU (tiny-skia) chỉ ~26/12 MB nhưng kéo thả bị lag, owner bỏ. Trong tray renderer đã bị huỷ (iced daemon), phần còn lại là DLL driver và heap.

**Quyết định.** (1) iced bỏ feature mặc định `wgpu`, dùng `wgpu-bare`; `dayflow-app` khai `wgpu` chỉ với `dx12` trên Windows (`vulkan` + `gles` trên Linux cho dev); tiny-skia giữ làm fallback khi máy không có DX12. (2) `memory.rs`: 3 giây sau khi cửa sổ đóng xuống tray (hoặc khởi động thẳng vào tray) hạ memory priority, bật EcoQoS và `EmptyWorkingSet` một lần; mở cửa sổ thì trả priority. Ghi working set + private bytes vào log (lúc vào nền, trước/sau trim, và 3 giây sau khi mở cửa sổ). (3) Chỗ `#[allow(unsafe_code)]` thứ hai: module `imp` (Windows) trong `memory.rs`, gọi Win32 qua `windows-sys`, mỗi khối `unsafe` một lời gọi kèm `// SAFETY:`.

**Cập nhật 2026-12-16 (owner thử bản đầu).** Đóng cửa sổ (bỏ renderer) làm lần mở từ tray mất gần 1 giây, owner thấy chậm. Nay vào tray chỉ **ẩn** cửa sổ (`Mode::Hidden`), giữ renderer; autostart vào tray mở sẵn cửa sổ ẩn. Chế độ nền (priority, EcoQoS, trim) áp cho cửa sổ ẩn. Thay quyết định "đóng cửa sổ để giải phóng renderer" của PRP `notifications`.

**Đánh đổi.** Giữ renderer nên RAM trong tray trước khi trim ngang lúc mở cửa sổ; trim đẩy phần lớn ra standby. Trim làm lần mở cửa sổ kế tiếp nạp lại trang (vài chục ms); Arke cố ý không trim, nhưng Dayflow nằm tray gần cả ngày và mở 5-6 lần/ngày nên đáng. EcoQoS làm sync/notify trong tray chạy trên nhân tiết kiệm (chậm hơn chút, không ảnh hưởng toast đúng phút). Máy không có DX12 chạy tiny-skia (CPU) thay vì Vulkan/OpenGL. Review: `grep allow(unsafe_code)` chỉ được ra `main.rs` (D12), `memory.rs` (D13) và `splash_win.rs` (D14).

## Khởi động (OPS-8, 2026-12-17)

PRP `splash`, design v5 (`docs/design/v5/Splash*.dc.html`, ảnh trong `crates/dayflow-app/assets/splash/`).

### D14. Splash là cửa sổ Win32 vẽ bằng GDI (`unsafe` thứ ba)

**Bối cảnh.** `iced_winit` 0.14 tạo cửa sổ ẩn và chỉ hiện nó sau khi renderer GPU (wgpu/DX12, shader, font) sẵn sàng; lần mở đầu sau khi bật máy mất gần 1 giây không thấy gì. Splash vẽ bằng iced sẽ phải chờ đúng renderer đó.

**Quyết định.** `splash_win.rs`: cửa sổ `WS_POPUP` + `WS_EX_TOOLWINDOW` trên luồng riêng (có message loop riêng vì luồng chính đang bận khởi tạo wgpu), vẽ PNG xuất sẵn từ design, bố cục B: logo trái, chữ phải (owner chốt 2026-12-17 sau khi thử; mỗi theme 4 scale, chọn theo DPI màn hình dưới con trỏ) bằng `StretchDIBits`; DWM vẽ bo góc, bóng và viền `borderColor-default`. Hiện trong `run_app` trước `iced::daemon` (không hiện khi `--minimized` hay khi app đã chạy). Đóng khi iced báo khung hình đầu tiên (`window::frames()` chỉ đăng ký lúc splash còn mở); tự đóng sau 15 s nếu app không đóng nó. Mốc thời gian khởi động ghi log `startup:` (`startup.rs`). Chỗ `#[allow(unsafe_code)]` thứ ba: module `imp` trong `splash_win.rs`, mỗi khối `unsafe` một lời gọi kèm `// SAFETY:`.

**Đánh đổi.** Thêm ~120 KB ảnh vào exe và crate `png`. Splash không làm app nhanh hơn, chỉ cho phản hồi ngay; số liệu `startup:` sẽ cho biết có nên làm nhanh phần khởi tạo (PRP riêng). Phương án loại: splash bằng cửa sổ iced thứ hai (cùng phải chờ renderer), "khung app" đúng kích thước cửa sổ (owner chọn ô nhỏ, Q1).
