# PRP: Thông báo Windows cho nhắc nhở (VALARM)

Status: approved 2026-12-13 (owner: Q1–Q11 theo đề xuất; đã qua review PM)
PRD ref: P1 "Thông báo nhắc nhở trên Windows (toast)" — **mở lại** (owner 2026-12-13; trước đó bỏ 2026-12-08 vì Apple Calendar đã nhắc)
Features: P1-NOTIF (chia NOTIF-1..4 dưới đây). Phụ thuộc: week-view (sync, `recur::expand`), event-form (alarm "n phút trước"), OPS-4 (installer, autostart `--minimized`)
Milestone: sau M5. Cỡ: M, 2 PR (A: engine + toast; B: chạy nền/tray, chỉ nếu owner chốt Q1 = có)

## Mục tiêu

Khi một event có `VALARM` tới giờ, Windows hiện **toast** (Action Center có
lưu lại): tiêu đề event, giờ bắt đầu, địa điểm. Bấm vào toast thì mở app và
chọn đúng event. Hoạt động với đúng các alarm mà app đã đọc/ghi ở form
(`n phút trước`, `Lúc bắt đầu`) và cả alarm mà iPhone/Thunderbird tạo.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| NOTIF-1 `core::notify`: tính alarm tới hạn (thuần, test được) | Âm thanh riêng, `ACTION:AUDIO`/`EMAIL` thật sự (coi như `DISPLAY`) |
| NOTIF-2 phát toast (trait `Notifier`, bản Windows + bản giả cho test) | Nhắc khi app **không chạy** và không có tray (xem Q1) |
| NOTIF-3 click toast → raise cửa sổ + mở popover event | Toast trên Linux/macOS (stub no-op, chỉ để build/test) |
| NOTIF-4 installer: shortcut có AppUserModelID; tắt/bật bằng `[notify] enabled` trong config | Sửa alarm trong form cho nhiều alarm (đã bị khoá ở safe-write) |
| `[notify]` trong config, nhớ alarm đã báo, bù alarm lỡ khi vừa mở app | Nút Hoãn/Snooze (Q4, mặc định để sau) |
| ADR D10 | Đồng bộ trạng thái "đã báo" sang thiết bị khác (CalDAV không có) |

## Bối cảnh (đã kiểm trong code 2026-12-13)

- Model đã có: `EventData.alarms: Vec<Alarm>`, `Alarm { trigger: Relative{offset, from_end} | Absolute(UTC), action }`, `is_user_visible()` (bỏ `ACTION:NONE` — alarm giả 1976 của Apple), `broken_alarms`. Hết cần đổi parser.
- `core::recur::expand` + `occurrence_data(key, tz)` cho ra từng lần xuất hiện (đã xử lý RRULE/EXDATE/override); override có thể có alarm riêng.
- App đã có tick 60s (`Message::Minute`) và `SyncState` làm mới mỗi 5 phút; ghi đang chờ lưu có overlay lạc quan (dùng chính dữ liệu hiển thị để không báo theo bản cũ).
- Nút Đóng (UI-9) = thoát app; autostart `--minimized` đã mở app thu nhỏ khi đăng nhập. Không có tray.
- Toast cho app không đóng gói (unpackaged exe) cần **AppUserModelID** khớp với shortcut Start menu; installer hiện chưa đặt.
- Config: `%APPDATA%\Dayflow\config\config.toml`; dữ liệu/log: `%LOCALAPPDATA%\Dayflow\data\`.

## Thiết kế

### NOTIF-1: engine thuần (`dayflow-core/src/notify.rs`)

```rust
pub struct DueAlarm { key: AlarmKey, fire_at: DateTime<Utc>, event: DisplayEventRef, ... }
pub struct AlarmKey { uid, occurrence_start: EventTime, alarm_index: u8 } // khoá chống báo trùng
pub fn due_alarms(events: &[...], after: DateTime<Utc>, upto: DateTime<Utc>, tz: &Tz) -> Vec<DueAlarm>
```

- Với mỗi event (mở rộng chuỗi lặp trong cửa sổ `[after - lookback, upto + max_offset]`), mỗi alarm `is_user_visible()`:
  - `Relative{from_end:false}`: `fire_at = start + offset`; `from_end:true`: `end + offset`; `Absolute`: nguyên giá trị.
  - Event cả ngày: `start` = 00:00 giờ local của ngày đó (iPhone mã hoá "9:00 sáng cùng ngày" thành offset dương).
  - Bỏ `cancelled`, bỏ occurrence trong `EXDATE`; alarm hỏng (`broken_alarms`) bỏ qua, ghi log.
- Trả các alarm có `after < fire_at <= upto`. Không đọc đồng hồ; thời gian truyền vào để test.
- Toast không báo cho event **đã kết thúc** (kể cả khi bù alarm lỡ).

### NOTIF-2: phát toast (`dayflow-app/src/notify.rs`)

- `trait Notifier { fn show(&self, n: &Toast) }`; `WindowsNotifier` (cfg(windows)), `NullNotifier` (khác Windows, và test dùng `RecordingNotifier`).
- Crate đề xuất: `tauri-winrt-notification` (nhánh còn bảo trì của `winrt-notification`; hỗ trợ title/body/icon/`on_activated`). Kiểm giấy phép bằng `cargo deny` và phiên bản mới nhất ở spike S1 (môi trường dev này không chạy được Windows).
- Một **subscription** `iced::time::every(15s)` → `Message::NotifyTick(now)`: gọi `due_alarms(after = last_tick, upto = now)`, loại alarm đã nằm trong `fired` set, gọi `Notifier::show`, ghi `fired`.
- Nội dung toast (dùng lại chữ của popover, `format_reminder_vi`, kể cả travel như DE002):
  - Dòng 1: tên event (rỗng → "(Không có tiêu đề)").
  - Dòng 2: `14:30 – 15:30 · <địa điểm>` (hoặc "Cả ngày"), nối `· Lúc bắt đầu` / `· 15 phút nữa`.
  - Event có travel time: thêm `Cần đi lúc 14:00` (start − travel).
- **Chống báo trùng/lỡ**: `fired` = tập `AlarmKey` giữ trong RAM + ghi `%LOCALAPPDATA%\Dayflow\data\notify-state.json` (cắt bớt mục cũ hơn 2 ngày). Khi mở app (hoặc sau khi sync lần đầu), bù alarm lỡ trong `catch_up_minutes` (mặc định 15) gần nhất nếu event chưa kết thúc; không bù gì xa hơn (tránh dội 50 toast sau kỳ nghỉ).
- Sửa event (đổi giờ) → `fire_at` đổi nên `AlarmKey` gồm `occurrence_start`: dời giờ thì báo lại theo giờ mới; chỉ đổi tiêu đề thì không báo lại.
- Sync trả event mới/sửa từ iPhone cũng đi qua cùng đường (tính trên `SyncState` hiện có), nên không cần luồng riêng.

### NOTIF-3: click toast

- `on_activated(args)` (callback chạy ở thread khác) → gửi qua channel thành `Message::NotificationClicked { uid, occurrence_start }`. Handler: `window::minimize(false)` + `window::gain_focus`, chuyển tuần/ngày chứa event, mở popover event (cùng đường với click vào event trên lưới).
- Nếu app đã thoát (không tray) thì toast cũ trong Action Center chỉ mở app (không chọn event) — chấp nhận, ghi rõ ở spike S2.

### NOTIF-4: installer + cấu hình

- `installer/dayflow.iss`: `[Icons]` thêm `AppUserModelID: "VN.Dayflow"` (hằng số dùng chung với code, chốt ở Q6) cho shortcut Start menu; app gọi `SetCurrentProcessExplicitAppUserModelID` lúc khởi động (gom taskbar + toast cùng một app, icon đúng).
- Bản zip portable (không shortcut): toast có thể hiện tên khác/không icon; ghi vào README/RELEASING, không chặn.
- Config:

```toml
[notify]
enabled = true          # tắt hẳn toast trên máy này
catch_up_minutes = 15   # 0 = không bù alarm lỡ
```

- UI: **chưa có công tắc trong app** (owner 2026-12-13: công tắc phải nằm trong màn Settings, mà app chưa có; làm ở một feature riêng). Trong lúc chờ, tắt bằng `[notify] enabled = false` trong `config.toml` (ghi vào README). Khi màn Settings làm xong sẽ thêm công tắc ở đó.

### Chạy nền (PR B)

Hiện Đóng = thoát nên hết nhắc. Nếu chọn chạy nền: thêm biểu tượng khay (crate `tray-icon` + vòng lặp Win32 của winit/iced; iced 0.14 không có sẵn tray), Đóng = ẩn cửa sổ (`window::set_mode(Hidden)`), menu khay: Mở Dayflow / Tắt nhắc 1 giờ / Thoát. Cần spike riêng (S4) vì liên quan `--minimized`, thoát sạch (DE007) và `exit_on_close_request`.

## Các bước triển khai

1. `core::notify` + `AlarmKey` + test (PR A).
2. `[notify]` trong `AppConfig`, `NotifyState` + file `notify-state.json`, `Notifier` + `Null/Recording`, subscription 15s, test với notifier giả.
3. `WindowsNotifier` (cfg(windows)), AUMID trong exe + installer, click → mở event.
4. Cập nhật PRD/FEATURES/CLAUDE.md/ADR D10/RELEASING (README: nhắc zip portable).
5. (PR B) tray + chạy nền + hộp thoại lần đầu bấm Đóng.

## Kiểm thử

- Unit (`core::notify`): offset âm/dương/0, `from_end`, `Absolute`, cả ngày, lặp (RRULE + EXDATE + override có alarm riêng), `ACTION:NONE` bỏ qua, alarm hỏng, cancelled, event đã kết thúc, cửa sổ `(after, upto]` không báo hai lần ở biên, đổi giờ → báo lại, chuyển múi giờ (DST).
- Unit app: tick → `RecordingNotifier` nhận đúng nội dung; `enabled=false` (đọc từ config) không báo; `fired` round trip file + cắt mục cũ; bù alarm lỡ theo `catch_up_minutes`; chỉ ghi `fired` sau khi `show` trả Ok.
- Radicale: fixture có event với `VALARM` (đã có trong tests ical); thêm một test đọc từ server rồi chạy `due_alarms` (không cần toast).
- Thủ công trên Windows (CI artifact + installer): checklist ở PRP khi làm xong — tạo event "+2 phút" với alarm "Lúc bắt đầu" từ iPhone, chờ toast; tên/icon app trên toast; click mở đúng event; sửa giờ; tắt công tắc; Focus Assist; bản zip portable; dark mode Windows; scale 125–150%.

## Rủi ro / spike

| # | Spike (owner/thread chạy trên Windows) |
|---|---|
| S1 | Toast từ exe cài bằng Setup.exe hiện đúng tên "Dayflow" + icon (AUMID + shortcut); phiên bản crate và `cargo deny` |
| S2 | `on_activated` còn hoạt động khi app thu nhỏ; hành vi khi bấm toast cũ sau khi app thoát |
| S3 | Zip portable (không shortcut): toast hiện thế nào |
| S4 | tray + ẩn cửa sổ cùng `decorations:false`, autostart `--minimized`, thoát sạch |

Rủi ro khác: trùng với iPhone/Apple Watch (một nhắc hai nơi) — không phát hiện được từ phía server, nên có công tắc (Q2); đồng hồ máy lệch → alarm lệch (dùng giờ hệ thống, không xử lý riêng); Smart App Control/SmartScreen không ảnh hưởng toast.

## Câu hỏi **Owner chốt** (mỗi câu có đề xuất mặc định)

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | App phải chạy mới nhắc được. Có làm chạy nền (tray, Đóng = ẩn) không? | **Có, cùng bản phát hành** (đổi sau review PM: thất bại im lặng khi lỡ đóng app là rủi ro lớn nhất). PR A (toast) merge trước, PR B (tray) sau S4; không tag release khi chưa có B |
| Q2 | Trùng với iPhone/Apple: mặc định bật hay tắt? | Bật (bạn đã yêu cầu feature); tắt bằng `[notify] enabled`; công tắc UI chờ màn Settings |
| Q3 | Alarm lỡ (app đóng/máy ngủ): bù thế nào? | Bù trong 15 phút gần nhất nếu event chưa kết thúc; xa hơn thì bỏ |
| Q4 | Nút Hoãn (Snooze) trên toast? | Chưa làm; chỉ click mở event. Thêm sau nếu thấy cần |
| Q5 | Loại alarm nào báo? | Mọi alarm hiển thị được (`DISPLAY`, `AUDIO`, `EMAIL`, lạ), bỏ `NONE`; mỗi alarm một toast |
| Q6 | AppUserModelID | `VN.Dayflow` (hằng số dùng chung code + installer; không đổi sau khi phát hành) |
| Q7 | Nội dung toast | Tên, giờ, địa điểm, "n phút nữa", và "Cần đi lúc …" khi có travel time; không hiện ghi chú/URL (riêng tư khi màn hình bị nhìn thấy) |
| Q8 | Công tắc nằm đâu? | **Đã chốt (owner 2026-12-13)**: trong màn Settings (feature riêng, làm sau, ngoài PR này). Trước mắt chỉ có `[notify]` trong config, không thêm vào menu sidebar |
| Q9 | Âm thanh | Dùng âm mặc định của Windows cho toast, không tuỳ biến |

## Cập nhật sau review PM (2026-12-13)

Chi tiết: `docs/notes/2026-12-13-notifications-pm-feedback.md`. Owner bỏ bước
design v3 (2026-12-13, vì toast là UI của Windows); chỉ chốt chữ (bên dưới) và
dùng kit có sẵn cho phần còn lại.

- Q1 đổi: tray là một phần của feature, ra cùng bản phát hành.
- PR B thêm: lần đầu bấm Đóng khi bật nhắc, hiện `kit::Dialog` "Dayflow tiếp
  tục chạy nền?" (nút **Chạy nền** / *Thoát hẳn*, ô "Ghi nhớ"; Esc = huỷ), lưu
  `[notify] close_behavior = ask|background|quit`. Icon khay dùng icon app
  (16/20/24px), tooltip `Dayflow · Nhắc tiếp theo 14:30 Họp với Minh` hoặc
  `Dayflow · Nhắc nhở đang tắt`; menu: Mở Dayflow / Nhắc nhở: Bật ✓ / Tắt nhắc 1
  giờ / Thoát. Không cần design mới: dùng kit và icon hiện có.
- NOTIF-2 thêm: khi máy dậy sau ngủ/khoá, chạy ngay một lượt `due_alarms` (bù
  trong `catch_up_minutes`, chỉ event chưa kết thúc). Log `notify: fired
  uid=… late=…s` để đo độ trễ.
- Q10 (mới): toast "Đến giờ đi" tại `start − travel` cho event có travel, kể cả
  không có VALARM. Đề xuất: **không làm bản đầu**, ghi backlog.
- Q11 (mới): hộp thoại lần đầu khi Đóng như trên. Đề xuất: có.

**Chữ toast (ux-copy, đã chốt cho owner duyệt):**

| Chỗ | Chữ |
|---|---|
| Dòng 1 | Tên event; rỗng → `(Không có tiêu đề)` |
| Dòng 2 | `14:30 – 15:30 · Phòng họp 3` (không địa điểm: bỏ phần sau `·`); cả ngày → `Cả ngày` |
| Dòng 3 | `Sau 15 phút` / `Bây giờ` / `Đã bắt đầu 3 phút trước`; có travel: `Cần đi lúc 14:00 · Sau 45 phút` |
| Lỗi hiện toast (log + banner nhỏ) | `Không hiện được thông báo. Kiểm tra Windows ▸ Thông báo.` |

## Kết quả triển khai

_(điền khi làm xong)_
