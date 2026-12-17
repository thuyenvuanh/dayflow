# FEATURES: Dayflow

> Trạng thái: v2 (2026-12-06): thêm nhóm KIT và PRP `ui-kit` sau khi có design v1.
> Nguồn: `docs/PRD.md` v2, `docs/DESIGN.md` (D4 Primer), `docs/design-brief.md`,
> design v1 trong `docs/design/v1/`. Mỗi feature (hoặc nhóm nhỏ) sẽ
> thành một `PRPs/<feature>.md` trước khi code.

## Cách đọc

- **ID**: `<nhóm>-<số>`, dùng trong PRP, branch, commit (vd. `ICS-3`).
- **PRD**: yêu cầu PRD mà feature phục vụ (R1..R8, P1, "biên" = trường hợp
  biên ở mục 4).
- **Cỡ** (ước lượng thô, đã gồm test): **S** ≤ 1 ngày, **M** 2–3 ngày,
  **L** ~1 tuần.
- **MS** (milestone theo PRD §8): **M2** Đọc, **M3** Sửa an toàn, **M4** Lên kế
  hoạch, **M5** P1.
- **Phụ thuộc**: feature phải xong trước.

## Tổng quan theo aspect

| Nhóm | Aspect | Crate chính |
|---|---|---|
| CFG | Cấu hình, mật khẩu | core, app |
| DAV | CalDAV: kết nối, đọc, ghi, xung đột | caldav |
| ICS | iCalendar: parse, ghi, giữ nguyên dữ liệu lạ | ical (mới, xem ICS-0) |
| REC | Sự kiện lặp | ical, core |
| CORE | Model, store, layout | core |
| KIT | UI kit: theme, font, icon, component Primer dựng bằng iced | app |
| UI | View và form | app |
| INT | Tương tác: chọn, kéo thả, nhân bản | app |
| TRV | Travel time | ical, core, app |
| OPS | CI, test infra, đóng gói | repo |
| PLAN | Plan mode và các P1 khác | app |
| TODO | Reminder/todo (VTODO) trên lịch | caldav, ical, core, app |

## CFG: cấu hình và mật khẩu

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| CFG-1 | Màn hình thiết lập lần đầu: URL, username, password; nút "Kiểm tra kết nối"; lưu URL/username vào `config.toml` | R1 | DAV-1, KIT-4, KIT-7 | S | M2 |
| CFG-2 | Mật khẩu trong Windows Credential Manager (crate `keyring`); đọc khi mở app; xoá khi đổi tài khoản. Không bao giờ log | R1 | – | S | M2 |
| CFG-3 | Lưu trạng thái UI: lịch bật/tắt, view cuối (ngày/tuần) | R1 | CFG-1 | S | M2 |

## DAV: CalDAV

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| DAV-1 | Discovery (server dùng HTTPS): `PROPFIND` principal → calendar-home-set → danh sách lịch (tên, màu Apple `calendar-color`, ctag). Map lỗi rõ: 401, TLS, mạng, URL sai | R1, biên | – | M | M2 |
| DAV-2 | Đọc event theo khoảng: `REPORT calendar-query` có `time-range`, trả về href + ETag + nội dung `.ics` | R2 | DAV-1 | M | M2 |
| DAV-3 | Làm mới: khi đổi khoảng xem, nút refresh, định kỳ; bỏ qua lịch có ctag không đổi. Mất mạng: giữ dữ liệu đã tải, báo trạng thái | R2, biên | DAV-2 | M | M2 |
| DAV-4 | Ghi: `PUT` tạo mới (`If-None-Match: *`), `PUT` sửa (`If-Match`), `DELETE` (`If-Match`); `412` → lỗi `Conflict` riêng | R3, R8 | DAV-2 | M | M3 |
| DAV-5 | Xử lý xung đột: tải lại resource, giữ bản sửa của owner trong form, báo "event vừa đổi trên thiết bị khác" | R8, biên | DAV-4 | S | M3 |

## ICS: iCalendar và giữ nguyên dữ liệu

Đây là phần rủi ro nhất (PRD mục tiêu 3). Làm trước mọi tính năng ghi.

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| ICS-0 | Spike + ADR: crate `icalendar` có giữ nguyên thuộc tính lạ, thứ tự dòng, line folding không; nếu không thì tự viết parser "lossless". Chốt luôn ICS nằm trong crate mới `dayflow-ical` (core ← ical ← caldav) | R8 (câu hỏi mở) | – | S | M2 |
| ICS-1 | Parser lossless: cây component/property/param giữ nguyên dòng gốc (kể cả folding, `X-*`, `VALARM`, `VTIMEZONE`) | R8 | ICS-0 | M | M2 |
| ICS-2 | Ánh xạ sang domain: summary, DTSTART/DTEND/DURATION, cả ngày, TZID (qua `VTIMEZONE` hoặc `chrono-tz`), location, description, VALARM, travel time | R2, R3, R6 | ICS-1, CORE-1 | M | M2 |
| ICS-3 | Patch writer: chỉ thay dòng của trường đã sửa; tăng `SEQUENCE`, cập nhật `DTSTAMP`/`LAST-MODIFIED`; dòng khác giữ y nguyên byte | R8 | ICS-1 | M | M3 |
| ICS-4 | Test round-trip với `.ics` thật của owner (ẩn danh hoá, để trong `tests/fixtures/`): đọc → sửa tiêu đề → ghi → diff chỉ khác đúng các dòng mong đợi | R8 | ICS-3 | S | M3 |
| ICS-5 | Tạo VEVENT mới: UID mới, `PRODID` Dayflow, múi giờ mặc định = múi giờ của Windows, kèm `VTIMEZONE` | R3, R5 | ICS-1 | S | M3 |

## REC: sự kiện lặp (chỉ hiển thị + sửa một lần)

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| REC-1 | Mở rộng `RRULE` + `RDATE` + `EXDATE` + override `RECURRENCE-ID` trong khoảng xem (crate `rrule` hoặc tự viết, chốt trong PRP); đúng múi giờ và DST | R7 | ICS-2 | M | M2 |
| REC-2 | Sửa một lần: tạo hoặc cập nhật VEVENT override có `RECURRENCE-ID`, trong cùng resource | R7 | REC-1, ICS-3 | M | M3 |
| REC-3 | Xoá một lần: thêm `EXDATE` vào master, bỏ override nếu có | R7 | REC-1, ICS-3 | S | M3 |

## CORE: model, store, layout

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| CORE-1 | Mở rộng model: tách `Event` (resource, ETag) và `Occurrence` (lần hiển thị, có `recurrence_id`); giữ TZID gốc thay vì chỉ UTC; thêm travel time, alarms, calendar id | R2, R6, R7 | – | S | M2 |
| CORE-2 | Store trong bộ nhớ: ~~index theo ngày~~ (bỏ, dựng lại < 1 ms với vài trăm event; thêm khi đo thấy chậm), cập nhật lạc quan + hoàn tác khi ghi lỗi. Thiết kế để sau thêm cache đĩa (P2) | R3, biên | CORE-1 | M | M3 |
| CORE-3 | Layout engine (thuần, test được): xếp cột cho event chồng nhau, tách dải cả ngày, event qua nửa đêm, tính cả dải travel time | R2, R6 | CORE-1 | M | M2 |

## KIT: UI kit (Primer trên iced)

Design v1 dùng Primer (DESIGN D4), nhưng iced không có sẵn các component này.
Dựng một lần thành module `ui/kit/` dùng chung, trước mọi màn hình. Tham chiếu
hình và token: `docs/design/v1/` (`ds/primer/tokens.json`, `dayflow.css`,
`Spec.dc.html`).

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| KIT-1 | Theme + token: hằng trong `ui/kit/tokens.rs` theo functional token Primer, đủ **light và dark**; hàm pha màu lịch (alpha ~16% light, ~24% dark); test tương phản AA cho chữ chip ở cả hai theme. Bỏ theme "Dayflow Light" cũ | R2 | – | M | M2 |
| KIT-2 | Font và kiểu chữ: Segoe UI Variable, **fallback Segoe UI** trên Windows 10 (không nhúng font); các style title-medium, title-small, body-medium, body-small/caption; số giờ dạng tabular nếu được | R2 | – | S | M2 |
| KIT-3 | Octicons: nhúng bộ SVG cần dùng (MIT), 16px, tô màu theo token | R2 | KIT-1 | S | M2 |
| KIT-4 | Control cơ bản: `Button` (primary, default, danger, invisible), `IconButton`, `TextInput`, `Checkbox`, `Label`, `Banner` (warning, critical); đủ trạng thái hover, focus 2px, disabled | R1, R3 | KIT-1, KIT-2, KIT-3 | M | M2 |
| KIT-5 | Control chọn: `SegmentedControl`, `ActionList` (checkbox + chấm màu), `ActionMenu`/`Select` | R1, R2, R3 | KIT-4 | M | M2 |
| KIT-6 | Overlay: `Dialog` (modal, `Esc` đóng, giữ focus), popover neo vào chip, `Tooltip`; một shadow đơn giản | R2, R3 | KIT-4 | M | M2 |
| KIT-7 | Phản hồi: `Spinner`, `Blankslate`, `KeybindingHint`, banner nổi góc dưới phải tự ẩn (thay Toast) | biên | KIT-4 | S | M2 |
| KIT-8 | Trang gallery chỉ cho dev: mọi component ở cả hai theme, chụp screenshot (Xvfb) để so với design | – | KIT-1..7 | S | M2 |

## UI: view và form

iced chưa có date/time picker, lưới giờ cần widget tự vẽ (DESIGN D1). Mọi
control lấy từ KIT. Quyết định từ design v1:

- Chip đang chọn: giữ nền alpha + viền focus 2px (nền đặc chữ trắng không đạt
  AA với vàng, xanh lá, cam, xám). Hover: chỉ thêm viền 1px màu lịch.
- Form tạo/sửa: `Dialog` 480px, không dùng panel phải (cửa sổ 960px quá chật).
- Design còn thiếu 2 màn hình: menu chọn lịch đang mở (UI-7) và dialog xoá
  event thường (UI-8). Cần vẽ nốt trước PRP `event-form`.

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| UI-1 | Khung app mới: sidebar lịch (màu, bật/tắt), header trước/sau/hôm nay, chuyển ngày ↔ tuần, chỉ báo trạng thái sync. Bỏ lưới tháng của skeleton | R1, R2 | CFG-3, KIT-4, KIT-5 | S | M2 |
| UI-2 | Week view: lưới giờ tự vẽ, dải cả ngày, event chip, đường "bây giờ", cuộn tới giờ làm việc; chip đủ 5 trạng thái theo spec | R2 | CORE-3, UI-1, KIT-1, KIT-2 | L | M2 |
| UI-3 | Day view (dùng lại lưới của UI-2 với 1 cột) | R2 | UI-2 | S | M2 |
| UI-4 | Xem chi tiết event (popover cạnh chip, chỉ đọc) | R2 | UI-2, KIT-6 | S | M2 |
| UI-5 | Trạng thái: chưa cấu hình, đang tải, lịch trống, mất kết nối, lỗi đăng nhập | biên | UI-1, KIT-7 | S | M2 |
| UI-6 | Widget chọn ngày và giờ (bước 15 phút, gõ tay được) | R3 | KIT-4, KIT-6 | M | M3 |
| UI-7 | Form tạo/sửa: tiêu đề, thời gian, cả ngày, lịch, địa điểm, ghi chú, nhắc nhở | R3 | UI-6, KIT-5, KIT-6, ICS-3, ICS-5, DAV-4 | M | M3 |
| UI-8 | Xoá có xác nhận; với event lặp chỉ có "chỉ lần này" | R3, R7 | KIT-6, DAV-4, REC-3 | S | M3 |
| UI-9 | Bỏ thanh tiêu đề Windows, dùng thanh tiêu đề riêng như GitHub Desktop. Đề xuất mặc định: `decorations: false`, tự vẽ nút thu nhỏ/phóng to/đóng ngay trên hàng tiêu đề (cạnh "Tạo"/đồng bộ), kéo cửa sổ bằng `window::drag`. Đánh đổi: mất Snap Layouts, bóng cửa sổ, kéo mép để đổi cỡ (phải tự làm). **Đã implement 2026-12-10 (PRP `titlebar`, ADR D9), chờ owner thử trên Windows.** Brief thiết kế: `docs/design-brief-titlebar.md`; design v2 trong `docs/design/v2/`; PRP `PRPs/titlebar.md` | – | UI-1, KIT-* | M | sau M5 |
| UI-10 | Kéo mép phải sidebar để đổi độ rộng trong khoảng cố định (đề xuất 200–360px, mặc định 240), double-click về mặc định, nhớ trong config. **Đã implement 2026-12-11** (PRP `PRPs/sidebar-resize.md`, Q1–Q7 theo đề xuất), chờ owner thử trên Windows | – | UI-1, UI-9 | S | sau M5 |
| UI-11 | **Màn hình Cài đặt**: dialog thanh mục trái (Giao diện, Lên kế hoạch, Thông báo và khởi động, Tài khoản) gom các tuỳ chọn rải rác: màu, múi giờ, giờ nhắc Plan mode, tự chạy cùng Windows, tài khoản; áp dụng ngay, `Ctrl+,`. Công tắc `[notify]` thêm khi P1-NOTIF xong. **Đã implement 2026-12-13** (PRP `PRPs/settings.md`, design v3 của owner), chờ owner thử E2E trên Windows. Brief: `docs/design-brief-settings.md` | – | UI-1, KIT-*, CFG-1, P1-DARK, UI-10 | M | sau M5 |
| UI-12 | **Lịch tháng nhỏ ở sidebar** (R9): lưới 7×6 trên danh sách lịch, ‹ › đổi tháng, chấm tròn hôm nay, tô tuần/ngày đang xem, click ngày để nhảy tới, thu gọn được (nhớ trong config), điều khiển bằng phím; không hiện event. Phần thuần (lưới 42 ô theo tháng, tuần bắt đầu thứ Hai) ở `dayflow-core`, test được. **Đã implement 2026-12-15** (PRP `PRPs/mini-month.md`, Q1–Q8 theo đề xuất, design v4), chờ owner thử trên Windows. Brief: `docs/design-brief-minimonth.md` | R9 | UI-1, UI-10, KIT-* | S–M | sau M5 |

## INT: tương tác lên kế hoạch

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| INT-1 | Chọn event + phím tắt cơ bản: `Enter` sửa, `Delete` xoá, `Esc` bỏ chọn, `N` tạo mới | R3 | UI-7, UI-8 | S | M4 |
| INT-2 | Kéo để dời giờ/ngày, snap 15 phút, bóng xem trước; thả → ghi. Event lặp → thành sửa một lần (REC-2) | R4 | UI-2, DAV-4, ICS-3, REC-2 | L | M4 |
| INT-3 | Kéo mép dưới để đổi thời lượng | R4 | INT-2 | M | M4 |
| INT-4 | `Ctrl+D` nhân bản event đang chọn: UID mới, giữ tiêu đề, thời lượng, lịch, địa điểm, travel time. Bản copy đặt cùng giờ, cùng ngày (chồng lên bản gốc) và được chọn sẵn để kéo đi | R5 | INT-1, ICS-5 | S | M4 |
| INT-6 | Click-kéo vào ô trống để tạo nhanh: mở form với khoảng giờ đã chọn | R3 | UI-7, INT-2 | S | M4 |
| INT-5 | `Alt` + kéo để copy sang giờ/ngày khác | R5 | INT-2, INT-4 | S | M4 |

## TRV: travel time

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| TRV-1 | Đọc `X-APPLE-TRAVEL-DURATION` (cả trên override của chuỗi lặp), vẽ dải mờ trước event | R6 | ICS-2, REC-1, UI-2 | S | M2 |
| TRV-2 | Chọn travel time trong form: Không / 5 / 15 / 30 phút / 1 giờ / 1 giờ 30 / 2 giờ / tuỳ chỉnh; ghi `X-APPLE-TRAVEL-DURATION` + `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED` | R6 | UI-7, ICS-3 | S | M3 |
| TRV-3 | Cảnh báo khi travel time chồng lên event trước (cùng ngày, các lịch đang hiện) | R6 | CORE-3, TRV-1 | S | M4 |

## OPS: CI, test, đóng gói

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| OPS-1 | Test tích hợp với Radicale local: script khởi động + seed dữ liệu, job CI riêng trên Linux | R1–R8 | – | S | M2 |
| OPS-2 | Logging bằng `tracing` ra file trong `%APPDATA%`, có lọc bí mật | R1 | – | S | M2 |
| OPS-3 | Bản exe dùng được: không hiện cửa sổ console, icon, metadata phiên bản | – | – | S | M3 |
| OPS-4 | Bộ cài + tự chạy cùng Windows | P1 | OPS-3, OPS-5 | M | M5 |
| OPS-5 | Release tự động: push tag `v*` → GitHub Release kèm zip exe + checksum, notes tự sinh | P1 | – | S | M3 |
| OPS-6 | Hiệu năng: đo + tối ưu (PERF-1..8: tua nhanh chuỗi lặp, lọc log thư viện, notify không quét mỗi 15 s và dùng ctag, tải sẵn tuần kề, gộp rebuild, đo trong log, GPU tiết kiệm điện). **Đã implement 2026-12-16** (PRP `performance`, ADR D12), chờ owner thử trên Windows | – | – | M | sau M5 |
| OPS-7 | Giảm RAM (MEM-1 chỉ DX12 trên Windows, MEM-2 chế độ nền khi nằm tray: memory priority thấp + EcoQoS + trim, MEM-4 ghi RAM vào log; MEM-3 renderer CPU bị bỏ). **Đã implement 2026-12-16** (PRP `memory`, ADR D13), chờ owner thử trên Windows | OPS-6 | – | S | sau M5 |
| OPS-8 | Splash khi khởi động (SPL-1 đo khởi động trong log, SPL-2 cửa sổ Win32 vẽ bằng GDI hiện ngay đầu `main`, SPL-3 thay liền mạch khi cửa sổ iced hiện). **Đã implement 2026-12-17** (PRP `splash`, design v5, ADR D14), chờ owner thử trên Windows | OPS-7 | – | S | sau M5 |

## PLAN và P1 khác

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| PLAN-1 | Plan mode: hôm nay (chỉ xem, thu gọn được) + ngày mai (lưới đầy đủ), mở bằng phím tắt. Đã có design v1, vẫn là P1 | P1 | UI-2, INT-* | M | M5 |
| PLAN-2 | Kéo event từ hôm nay sang mai = nhân bản | P1 | PLAN-1, INT-5 | S | M5 |
| PLAN-3 | Tổng thời gian đã xếp và tổng travel time của ngày mai | P1 | PLAN-1, TRV-1 | S | M5 |
| PLAN-4 | Chế độ "3 ngày tới"; gợi ý mở Plan mode giờ cố định (mặc định tắt) | P1 | PLAN-1 | S | M5 |
| P1-NOTIF | Toast Windows khi alarm (VALARM) tới giờ: engine tính alarm tới hạn (NOTIF-1), phát toast (NOTIF-2), click mở event (NOTIF-3), AUMID trong installer + công tắc (NOTIF-4); chạy nền/tray tuỳ chọn (PR B). **Mở lại** (owner 2026-12-13; đã bỏ 2026-12-08). **Đã implement 2026-12-13** (PRP `notifications`, ADR D10), chờ owner thử trên Windows | P1 | week-view, event-form, OPS-4 | M | sau M5 |
| P1-DARK | Nút chuyển dark mode (token dark đã có từ KIT-1), nhớ lựa chọn trong config. Làm **sau** OPS-4 | P1 | KIT-1, UI-* | S | M5 |

## TODO: reminder/todo trên lịch

Owner yêu cầu 2026-12-17 (PRD R10, P1). Hôm nay app bỏ hẳn `VTODO`:
discovery chỉ giữ lịch nhận `VEVENT` (`caldav/discover.rs`), REPORT chỉ lọc
`VEVENT` (`caldav/query.rs`). PRP `PRPs/todos.md` (approved 2026-12-17), brief `docs/design-brief-todos.md`; câu hỏi mở ở PRD §7 và PRP. Đã xác nhận
2026-12-17: iPhone sync todo lên Radicale, todo nằm chung lịch với event.

| ID | Feature | PRD | Phụ thuộc | Cỡ | MS |
|---|---|---|---|---|---|
| TODO-1 | Đọc todo: discovery giữ cả lịch nhận `VTODO`; REPORT thêm `comp-filter VTODO` (theo RFC 4791 §9.9, todo không có ngày nào cũng khớp mọi khoảng); `SyncState` lưu todo cạnh event, cùng ETag/ctag | R10 | DAV-2, DAV-3 | M | sau M5 |
| TODO-2 | Model + mapping: `Todo` trong core (tiêu đề, `DUE`/`DTSTART`, cả ngày hay có giờ, trạng thái, `COMPLETED`, lịch); ICS → model giữ `raw` như `EventResource`; fixture ẩn danh kiểu Apple Reminders | R10 | ICS-1, ICS-2, CORE-1 | M | sau M5 |
| TODO-3 | Hiện trên lưới: todo có giờ ở đúng giờ, chỉ ngày ở dải cả ngày; hình dạng riêng (ô tick, không thời lượng); popover chỉ đọc; xong thì gạch ngang/ẩn theo quyết định owner | R10 | UI-2, UI-4, TODO-1, TODO-2 | M | sau M5 |
| TODO-4 | Đánh dấu xong/bỏ xong: patch lossless (`STATUS`, `COMPLETED`, `PERCENT-COMPLETE`), `If-Match`, optimistic như `Origin::Quick` | R10 | TODO-3, ICS-3, DAV-4 | S | sau M5 |
| TODO-5 | Tạo/sửa/xoá todo: form gọn (tiêu đề, hạn có/không giờ, lịch, ghi chú), `new_todo` trong `ical::create`, xoá có xác nhận | R10 | TODO-4, UI-7, UI-8 | M | sau M5 |
| TODO-6 | (tuỳ owner) Plan mode, kéo thả đổi hạn, danh sách todo không hạn ở sidebar, nhắc `VALARM` qua P1-NOTIF | R10 | TODO-3..5, PLAN-1, P1-NOTIF | M | sau M5 |

## Đường găng và đề xuất chia PRP

```
ICS-0 → ICS-1 → ICS-2 → REC-1 ──────┐
CORE-1 ──────────┘     CORE-3 ──────┤
DAV-1 → DAV-2 → DAV-3 ──────────────┤
KIT-1/2/3 → KIT-4 → KIT-5/6/7 ──────┴─→ UI-1 → UI-2 → UI-3/UI-4/TRV-1   (M2)
ICS-3 → ICS-4, REC-2/3, DAV-4/5, UI-6 → UI-7/UI-8                       (M3)
INT-1..6, TRV-2/3                                                        (M4)
```

Đường găng: **ICS-0 → ICS-1 → ICS-3 → REC-2 → INT-2**. Nhóm ICS quyết định cả
M3 lẫn M4, nên ICS-0 nên làm đầu tiên, song song với DAV-1. KIT không phụ
thuộc dữ liệu nên làm song song được với ICS và DAV, nhưng phải xong trước
`week-view`.

Đề xuất PRP (mỗi PRP 1–2 PR; cỡ thực tế ghi trong từng PRP, từ ~2 đến ~3,5 tuần), theo thứ tự làm. `ui-kit` đứng
trước `week-view` (owner đồng ý 2026-12-06). Màn hình thiết lập (CFG-1) chuyển
sang `week-view` vì cần control của KIT:

| PRP | Feature | MS |
|---|---|---|
| `ics-lossless` | ICS-0, ICS-1, ICS-2, CORE-1 | M2 |
| `caldav-read` | DAV-1, DAV-2, DAV-3, CFG-2, OPS-1, OPS-2 | M2 |
| `ui-kit` | KIT-1..KIT-8 (~1–1,5 tuần) | M2 |
| `week-view` | CORE-3, UI-1..UI-5, CFG-1, CFG-3, REC-1, TRV-1; nối `SyncState` (DAV-3) và mật khẩu (CFG-2) vào app | M2 |
| `safe-write` | ICS-3, ICS-4, ICS-5, DAV-4, DAV-5, CORE-2, REC-2, REC-3 | M3 |
| `event-form` | UI-6, UI-7, UI-8, OPS-3, TRV-2 | M3 |
| `release` | OPS-5 (làm được bất cứ lúc nào, không phụ thuộc) | M3 |
| `planning-interactions` | INT-1..INT-6, TRV-3 | M4 |
| `plan-mode` | PLAN-1..PLAN-4 | M5 |
| `installer` (done 2026-12-09) | OPS-4 | M5 |
| `dark-mode` (implemented, `PRPs/dark-mode.md`) | P1-DARK | M5 |
| `titlebar` (implemented, `PRPs/titlebar.md`) | UI-9 | sau M5 |
| `sidebar-resize` (implemented, `PRPs/sidebar-resize.md`) | UI-10 | sau M5 |
| `settings` (implemented, `PRPs/settings.md`) | UI-11 | sau M5 |
| `notifications` (implemented, `PRPs/notifications.md`) | P1-NOTIF | sau M5 |
| `mini-month` (implemented, `PRPs/mini-month.md`) | UI-12 | sau M5 |
| `performance` (implemented, `PRPs/performance.md`) | OPS-6 | sau M5 |
| `memory` (implemented, `PRPs/memory.md`) | OPS-7 | sau M5 |
| `todos` (approved 2026-12-17, PR A trước, PR B chờ design v6; `PRPs/todos.md`; brief `docs/design-brief-todos.md`) | TODO-1..TODO-5 (TODO-6 tuỳ owner) | sau M5 |

Trạng thái PRP (2026-12-07): `ics-lossless`, `caldav-read`, `ui-kit` xong;
`week-view`, `safe-write`, `event-form`, `planning-interactions`, `plan-mode`
đã viết (draft, chờ owner duyệt, mỗi PRP có mục câu hỏi cần chốt). Đề xuất
trong `event-form` Q1: chuyển TRV-2 sang `event-form` vì form trong design đã
có trường travel time. P1-NOTIF, P1-DARK, OPS-4 chưa thuộc PRP nào.
2026-12-07: thêm OPS-5 và PRP `release` (approved); OPS-4 (installer) sẽ gắn vào workflow release sau.
2026-12-07: PRP `event-form` approved (Q1–Q10 theo đề xuất): TRV-2 chuyển sang `event-form` (M3).
2026-12-07: OPS-5 đã implement (workflow, CRT tĩnh, cargo-deny/about, runbook); còn bước thử tag `v0.1.0-rc.1` trên GitHub.
2026-12-07: `week-view` xong (PR #22, chờ owner kiểm trên Windows). PRP kế tiếp: `safe-write` (đã rà lại theo code week-view, approved, Q1–Q5 theo đề xuất).
2026-12-08: mọi PRP trên đã implement. Owner chốt: bỏ P1-NOTIF (Apple Calendar đã nhắc); OPS-4 (bộ cài) làm trước P1-DARK; thêm UI-9 (làm sau). Việc nhỏ chưa thành feature nằm ở `docs/to-do.md`.
2026-12-09: PRP `installer` (OPS-4) approved (Q1–Q11 theo đề xuất) và implement: Inno Setup per-user, tự chạy, gỡ hỏi xoá dữ liệu; chờ owner kiểm trên Windows.
2026-12-13: owner mở lại P1-NOTIF (toast Windows cho VALARM); PRP `notifications` draft, chờ owner chốt Q1–Q9.

## Quyết định của owner

Các câu hỏi mở, owner trả lời 2026-12-06:

| # | Câu hỏi | Quyết định | Ảnh hưởng |
|---|---|---|---|
| Q1 | `Ctrl+D` đặt bản copy ở đâu? | Cùng giờ, cùng ngày; chọn sẵn bản copy để kéo tiếp | INT-4 |
| Q2 | Có click-kéo vào ô trống để tạo event nhanh không? | Có, ở M4, mở form với giờ đã chọn | INT-6 |
| Q3 | Múi giờ mặc định cho event mới? | Múi giờ của máy tính (Windows) | ICS-5 |
| Q4 | Radicale có HTTPS không, URL dạng nào? | Có HTTPS, Radicale chạy ở gốc một domain riêng. URL thật chỉ nằm trong `config.toml` của owner, không đưa vào repo | DAV-1 |
| Q5 | `caldav-read` có UI tạm (sidebar lịch, trạng thái sync) không? | Không. Chỉ tầng dữ liệu + lệnh debug `probe`; mọi UI và việc nối vào app ở `week-view`. Bản debug chỉ đọc `DAYFLOW_PASSWORD`, không lưu mật khẩu thật trước CFG-1 | DAV-3, CFG-2, UI-1, UI-5 |
| Q6 | Giao thức và chu kỳ làm mới? | Chỉ HTTPS (trừ localhost khi test); tự làm mới mỗi 5 phút + làm mới tay | DAV-1, DAV-3 |
