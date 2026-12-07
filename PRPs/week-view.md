# PRP: Week view (khung app, thiết lập, đọc lịch)

Status: implemented 2026-12-07 (chờ owner kiểm tra trên Windows, xem "Kết quả triển khai"); trước đó approved (chốt Q1–Q5 theo đề xuất)
PRD ref: R1 (kết nối, bật/tắt lịch), R2 (view ngày/tuần), R6 (đọc travel time), R7 (hiển thị chuỗi lặp); trường hợp biên mục 4
Features: CORE-3, UI-1, UI-2, UI-3, UI-4, UI-5, CFG-1, CFG-3, REC-1, TRV-1; nối `SyncState` (DAV-3) và mật khẩu (CFG-2) vào app
Milestone: M2 (Đọc). Cỡ: ~3,5 tuần (cộng từ FEATURES: 16–18 ngày; không cắt phạm vi), tách 2 PR (A ~1,5 tuần, B ~2 tuần, xem "Các bước").

## Mục tiêu

Sau PRP này, owner mở Dayflow trên Windows, nhập server một lần, và thấy lịch
thật của mình ở dạng tuần hoặc ngày: đúng giờ, đúng màu, event chồng nhau xếp
cạnh nhau, chuỗi lặp cũ hiện đủ, travel time từ iPhone hiện thành dải mờ.
Mở lại app không phải nhập lại. Mất mạng vẫn xem được dữ liệu đã tải.

**Chỉ đọc.** Không tạo, sửa, xoá, kéo thả (đó là `safe-write`, `event-form`,
`planning-interactions`). Đây là cột mốc M2: Dayflow thay Thunderbird cho việc
*xem* lịch.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| CFG-1: màn hình thiết lập, "Kiểm tra kết nối", lưu `config.toml` + mật khẩu thật vào Credential Manager; mở lại từ nút `gear` | Nhiều tài khoản; đổi ngôn ngữ |
| CFG-3: nhớ lịch ẩn và view cuối (ngày/tuần) | Nhớ vị trí cuộn, kích thước cửa sổ |
| UI-1: sidebar, header, chuyển Ngày ↔ Tuần, trạng thái sync, refresh tay; **bỏ lưới tháng** của skeleton | Nút "Tạo" hoạt động (hiện nhưng tắt, xem Q2) |
| UI-2, UI-3: lưới giờ tự vẽ, dải cả ngày, chip, đường "bây giờ", event qua nửa đêm | Chip ở trạng thái đang kéo (INT-2) |
| UI-4: popover chi tiết, **chỉ đọc** | Nút Sửa / Nhân bản / Xoá trong popover (thêm ở `event-form`, `planning-interactions`) |
| UI-5: chưa cấu hình, đang tải, tuần trống, mất kết nối, lỗi đăng nhập, lỗi server | Lưu thất bại, xung đột (M3) |
| REC-1: mở rộng `RRULE`/`RDATE`/`EXDATE`/override trong khoảng xem | Sửa/xoá một lần (REC-2/3, `safe-write`) |
| TRV-1: dải travel time phía trên chip, cả trên override | Cảnh báo travel chồng (TRV-3, `planning-interactions`); chọn travel trong form (TRV-2) |
| CORE-3: layout engine thuần | Cache đĩa, offline khi mở app lần đầu (P2) |

## Bối cảnh

- **Đã có** (sau PR #9–#14):
  - `dayflow-ical::parse_resource` → `EventResource { master, overrides, raw, etag, … }`;
    `EventData` có `travel_time`, `alarms`, `rrule` (chuỗi thô), `rdates`,
    `exdates`, `cancelled`; `EventTime::to_utc(local_tz)` xử lý DST.
    `EventResource::single_occurrence()` cho event không lặp.
  - `dayflow-caldav`: `CalDavClient` (rẻ khi clone), `discover`,
    `list_calendars`, `fetch_events`; `SyncState` thuần với `SyncAction`
    (`Discover`, `ListCalendars`, `Fetch`) và `SyncStatus` (`NotConfigured`,
    `Connecting`, `Loading`, `Synced`, `Offline`, `AuthFailed`, `ConfigError`,
    `ServerError`); `REFRESH_INTERVAL` = 5 phút; `RANGE_MARGIN_DAYS` = 1.
  - `dayflow-app/secrets.rs`: `SecretStore`, `default_store()`,
    `load_password()`, `account_key()`.
  - `ui/kit/`: token, font, icon, Button, ButtonGroup, SegmentedControl,
    ActionList + Checkbox, TextInput (secure), FormControl, Banner, Popover +
    `place()`, Tooltip, Spinner, Blankslate, Notice, `FocusChain`; hằng lưới
    trong `kit/metrics.rs` (1 giờ 48px, cột giờ 56px, sidebar 240px…).
  - `app.rs` vẫn là skeleton tháng.
- **Design**: `docs/images/designs/`:
  `UI-2 Week view · light.png`/`· dark.png`, `Week view · cuộn 00 00 (…)`,
  `UI-3 Day view · *.png`, `UI-4 Chi tiết event · *.png`, `Popover · thường.png`,
  `Popover · event lặp.png`, `CFG-1 · *.png` (8 trạng thái),
  `Đang tải lần đầu.png`, `Tuần trống.png`, `Mất kết nối · *.png`,
  `Lỗi đăng nhập.png`, `Spec · token cho chip, travel, đường bây giờ.png`.
  Quy tắc chip trong Spec: ≥ 45 phút: tiêu đề + giờ (+ địa điểm từ 60 phút);
  30 phút: tiêu đề + giờ bắt đầu cùng dòng; 15 phút: chỉ tiêu đề, cắt "…";
  khe 1px dưới mỗi chip, 2px giữa cột chồng nhau.
- **Quyết định đã chốt**: chỉ HTTPS (trừ localhost), tự làm mới 5 phút + tay
  (FEATURES Q6); app wiring + sidebar thuộc PRP này (Q5); không month view;
  tuần bắt đầu thứ Hai, nhãn T2..CN, giờ 24h; event hiển thị theo múi giờ
  của PC.

## Thiết kế

### 1. Module

```
crates/dayflow-core/src/
  recur.rs        REC-1: expand(resource, range, local_tz) -> Vec<Occurrence>
  layout.rs       CORE-3: layout_days(items, days, tz) -> Vec<DayLayout>
  config.rs       + UiState (CFG-3)
crates/dayflow-app/src/
  app.rs          Dayflow { screen, config, secrets, mode, … }; điều phối
  sync_driver.rs  SyncAction -> iced::Task; kết quả -> Message
  localtz.rs      múi giờ của PC (iana-time-zone -> chrono_tz::Tz)
  ui/setup.rs     CFG-1
  ui/shell.rs     sidebar + header + banner (UI-1, UI-5)
  ui/grid/        mod.rs (Program canvas), paint.rs, hit.rs, model.rs
  ui/event_popover.rs  UI-4
  ui/month.rs     xoá
```

Chiều phụ thuộc giữ nguyên: `recur` và `layout` ở core (thuần, không iced),
app chỉ gọi.

### 2. Màn hình và state

```rust
enum Screen {
    Setup(SetupState),      // chưa cấu hình, hoặc mở từ gear / "Nhập lại mật khẩu"
    Main(MainState),
}
struct MainState {
    client: CalDavClient,
    sync: SyncState,
    view: ViewKind,              // Day | Week (CFG-3)
    anchor: NaiveDate,           // ngày đang xem (tuần = tuần chứa anchor)
    occurrences: Vec<DisplayEvent>,   // dựng lại khi sync/range/lịch ẩn đổi
    layout: Vec<DayLayout>,
    selected: Option<OccKey>,    // để mở popover; INT-1 dùng lại
    popover: Option<(OccKey, Rectangle)>,
    grid_cache: canvas::Cache,
    focus: FocusChain,
}
```

Khởi động: đọc config → có `server` và `load_password` trả `Some` →
`Screen::Main` + `sync.start()`; thiếu một trong hai → `Screen::Setup`
(`SyncStatus::NotConfigured`). Lỗi đọc Credential Manager → Setup với banner
"Không đọc được mật khẩu đã lưu" (log lỗi, không log giá trị).

`OccKey = (href: Url, recurrence_id: Option<EventTime>)` là khoá ổn định của
một lần hiển thị, dùng cho chọn, popover, và sau này kéo thả.

### 3. CFG-1: thiết lập lần đầu (`ui/setup.rs`)

Theo `CFG-1 · *.png`. Card 480px giữa cửa sổ, nền `bgColor-muted`.

- Trường: URL server, Tên đăng nhập, Mật khẩu (secure + nút `eye`). Caption
  dưới mật khẩu: icon `lock` + "Mật khẩu lưu trong Windows Credential Manager."
- **Chuẩn hoá URL** (hàm thuần, có test): trim; thiếu scheme thì thêm
  `https://`; `http://` tới host không phải loopback → lỗi inline "Chỉ hỗ trợ
  https://" (không gửi request); luôn có `/` cuối.
- **"Kiểm tra kết nối"** (Button default, `loading` khi chạy): tạo
  `CalDavClient` tạm với thông tin đang nhập (chưa lưu gì), chạy `discover` rồi
  `list_calendars` trong một `Task`. Kết quả gắn với `attempt: u64` để bỏ kết
  quả cũ khi user bấm lại.
- **Kết quả** (copy lấy từ design):

  | Kết quả | Hiện |
  |---|---|
  | OK | Khung "Đã kết nối · tìm thấy N lịch" + danh sách lịch (checkbox + chấm màu), mặc định bật hết. Bỏ chọn = lịch ẩn ban đầu (ghi vào CFG-3) |
  | `Unauthorized` | Lỗi inline dưới Mật khẩu: "Server từ chối tên đăng nhập hoặc mật khẩu (401). Nhập lại rồi kiểm tra kết nối." |
  | `NotFound`, `NotCalDav`, `Redirect`, `Url`, `InsecureUrl` | Lỗi inline dưới URL: "Không tìm thấy CalDAV ở địa chỉ này (404). Kiểm tra lại URL, ví dụ https://cal.example.com/" (bỏ "(404)" nếu không phải 404) |
  | `Tls` | Banner critical trên card: "Windows không tin cậy chứng chỉ của {host}. Cài chứng chỉ vào Windows hoặc dùng địa chỉ có chứng chỉ hợp lệ." |
  | `Network`, `Timeout` | Banner critical: "Không có mạng" + mô tả ngắn, nút "Thử lại" |
  | `Server`, `Xml` | Banner critical: "Server trả lỗi (HTTP {status})." |

- **"Tiếp tục"** (primary) chỉ bật khi lần kiểm tra gần nhất thành công **và**
  ba trường chưa đổi từ lúc đó. Bấm: ghi mật khẩu bằng
  `store.set(account_key, pw)`, ghi `config.toml` (server + lịch ẩn), chuyển
  `Screen::Main`, gọi `sync.start()`. Không tái dùng kết quả discovery để giữ
  code đơn giản (thêm 2 request, chấp nhận).
- **Đổi tài khoản** (mở từ `gear` hoặc banner lỗi đăng nhập): form điền sẵn URL
  + username, mật khẩu trống, có nút "Huỷ" quay về Main. Khi "Tiếp tục" với
  `account_key` khác cũ → xoá mật khẩu cũ khỏi store (CFG-2 "xoá khi đổi tài
  khoản"), rồi `sync.credentials_changed()` (hoặc tạo `SyncState` mới nếu URL
  đổi).
- Tab order: URL → Tên đăng nhập → Mật khẩu → nút mắt → Kiểm tra → Tiếp tục
  (→ Huỷ). Enter trong ô mật khẩu = "Kiểm tra kết nối".
- Không bao giờ log mật khẩu; `SetupState` cài `Debug` thủ công, che mật khẩu.

### 4. Nối `SyncState` vào app (`sync_driver.rs`)

- Mỗi `SyncAction` thành một `Task::perform` trên bản clone của `client`, kết
  quả quay về `Message::Sync(SyncEvent)` mang lại `generation`:
  `Discovered`, `Calendars`, `Events { calendar, result }`, `Failed { calendar, error }`.
  `update` gọi `on_discovered`/`on_calendars`/`on_events`/`on_error` rồi chạy
  tiếp các action trả về. Driver là hàm `fn run(actions, &client) -> Task<Message>`,
  không có state riêng.
- **Khoảng xem**: tuần = thứ Hai 00:00 → thứ Hai kế tiếp 00:00 theo giờ PC,
  ngày = 00:00 → 00:00 hôm sau; đổi sang UTC → `TimeRange` →
  `sync.set_view(range)` mỗi khi điều hướng.
- **Làm mới**: `iced::time::every(REFRESH_INTERVAL)` → `sync.refresh(false)`,
  chỉ đăng ký khi `Screen::Main` và status không phải `AuthFailed`. Nút
  `sync` ở header và "Thử lại" ở banner → `sync.refresh(true)`.
- **Lịch ẩn vẫn được tải** (vẫn `Fetch`, giữ ctag), chỉ không đưa vào
  `occurrences`/layout. Bật lại là hiện ngay, không cần request. Danh sách lịch
  ẩn không ảnh hưởng `SyncState`.
- Sau mỗi thay đổi của sync, của khoảng xem hoặc lịch ẩn: dựng lại
  `occurrences` + `layout` (REC-1 + CORE-3) và `grid_cache.clear()`. Vài trăm
  event, dựng lại toàn bộ dưới 1 ms; không cần index riêng ở M2 (CORE-2 thêm sau).

### 5. REC-1: mở rộng chuỗi lặp (`dayflow-core::recur`)

```rust
pub fn expand(res: &EventResource, range: (DateTime<Utc>, DateTime<Utc>), local_tz: &Tz)
    -> Vec<Occurrence>;
```

- **Dùng crate `rrule`** (đề xuất, chốt trong spike S2): có đủ `FREQ`,
  `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` (kể cả `-1SU`), `BYMONTHDAY`,
  `BYSETPOS`, `WKST`. Tự viết đủ RFC tốn ~1 tuần và dễ sai.
- **Mở rộng theo giờ treo tường** (điểm khó nhất). RFC 5545: chuỗi lặp tính
  theo giờ địa phương của `DTSTART`, nên "09:00 mỗi thứ Hai" vẫn là 09:00 sau
  khi đổi DST. Cách làm: đưa `DTSTART` dạng `NaiveDateTime` vào `rrule` với
  múi giờ UTC giả (chỉ để đếm lịch), lấy ra các giờ treo tường, rồi mới quy
  từng giờ về instant bằng zone thật của event qua `EventTime` (đã có luật gap
  /ambiguous trong `to_utc`). Một đường code cho `Zoned`, `Floating`, `Fixed`,
  `Unknown`, và `Date` (cả ngày: giờ 00:00, kết quả lấy phần ngày).
  `DTSTART` dạng `Utc` thì mở rộng thẳng theo UTC. `UNTIL` dạng UTC được quy về
  giờ treo tường của zone event trước khi đưa vào `rrule`.
- **Ghép kết quả**:
  1. Tập lần = RRULE ∪ RDATE ∪ {DTSTART} (DTSTART luôn là lần đầu, kể cả khi
     không khớp rule, theo RFC).
  2. Bỏ lần trùng `EXDATE`: so instant cho giờ có giờ (EXDATE có thể khác
     zone với DTSTART), so ngày cho cả ngày.
  3. Lần có override cùng `RECURRENCE-ID` (so instant) → thay bằng override
     (giờ của override, `is_override = true`). Override `STATUS:CANCELLED` →
     bỏ lần đó. Override có `RECURRENCE-ID;RANGE=THISANDFUTURE` (iPhone sửa
     "các lần sau"): chỉ thay đúng lần đó, ghi warning; không áp cho các lần
     sau (hiếm; `safe-write` cũng không cho sửa chuỗi kiểu này).
  4. Override có `RECURRENCE-ID` ngoài khoảng xem nhưng giờ mới **trong**
     khoảng → vẫn hiện (event bị dời vào tuần này).
  5. Thời lượng mỗi lần = `end - start` của master (tính theo giờ treo tường
     cho cả ngày, theo instant cho có giờ).
- **Giới hạn**: dừng sau 5000 lần lặp hoặc khi lần vượt `range.end`; vượt giới
  hạn → warning vào `resource.warnings`, log 1 lần. `RRULE` không parse được →
  chỉ hiện DTSTART + warning (không bỏ cả event).
- Resource chỉ có override (không master): hiện từng override như event đơn.

### 6. CORE-3: layout (`dayflow-core::layout`, thuần)

Đầu vào `LayoutItem { key, start: DateTime<Tz>, end: DateTime<Tz>, all_day: bool, travel: Option<TimeDelta> }`
(đã quy về múi giờ PC), danh sách ngày đang xem. Đầu ra mỗi ngày:

```rust
pub struct DayLayout {
    pub date: NaiveDate,
    pub timed: Vec<TimedBox>,       // toạ độ theo phút trong ngày, không px
}
pub struct TimedBox {
    pub key: OccKey,
    pub top_min: u16, pub bottom_min: u16,   // 0..=1440, đã cắt theo ngày
    pub travel_top_min: Option<u16>,         // đầu dải travel (cắt ở 0)
    pub col: u8, pub cols: u8,               // cột trong cụm chồng nhau
    pub continues_before: bool, pub continues_after: bool,
}
pub struct AllDayLayout { pub bars: Vec<AllDayBar>, pub rows: u8 }   // cho cả tuần
pub struct AllDayBar { pub key: OccKey, pub first_day: u8, pub span: u8, pub row: u8,
                       pub clipped_before: bool, pub clipped_after: bool }
```

- **Có giờ, qua nửa đêm**: cắt thành phần mỗi ngày (`continues_*` để vẽ dấu
  tiếp nối, nhãn "23:00 – 01:00 (T7)" như design). Event dài nhiều ngày có
  giờ vẫn ở lưới (không đẩy lên dải cả ngày), cho đơn giản và giống Apple.
- **Chồng nhau**: sắp theo (đầu, -thời lượng); khoảng chiếm chỗ của mỗi item =
  `[start - travel, max(end, start + 15 phút))`, nên **dải travel cũng tham gia
  xếp cột** (design T5: "Gặp đối tác" có travel 1 giờ nằm cạnh "Ăn trưa…").
  Gom cụm liên thông, gán cột tham lam (cột trống đầu tiên), `cols` = số cột
  của cụm. Mỗi chip rộng `1/cols` cột ngày, khe 2px vẽ ở app.
- **Cả ngày**: bar trải nhiều ngày (cắt ở mép tuần), xếp hàng tham lam. App vẽ
  tối đa 3 hàng; ngày nào còn bar bị ẩn thì hàng thứ 3 của ngày đó thay bằng
  nút "+N" (N = số bar bị ẩn của ngày đó). **Bấm "+N" (Q4, đã chốt)**: dải cả
  ngày của **cả tuần** cao lên để hiện hết các hàng (lưới giờ bên dưới bị đẩy
  xuống, vẫn cuộn được), và ở góc trái dải hiện nút `chevron-up` "Thu gọn" để
  về lại 3 hàng. Không dùng popover, không lưu trạng thái mở rộng vào config;
  đổi tuần thì về lại 3 hàng. Dải mở rộng cao tối đa ~40% vùng lưới; vượt nữa
  thì chính dải có thanh cuộn riêng.
- Event có giờ bị cắt hết (ví dụ kết thúc đúng 00:00 ngày hôm đó) → không vẽ ở
  ngày đó (`end` là mở).

### 7. UI-1: khung app (`ui/shell.rs`)

Theo `UI-2 Week view · light.png`.

- **Sidebar 240px**, nền `bgColor-muted`: username (600) + host rút gọn (muted,
  qua `redact_url`, không bao giờ hiện path); nhãn "Lịch"; `ActionList` mỗi
  lịch: checkbox + chấm màu + tên, lịch ẩn chữ `fgColor-disabled`. Dưới cùng:
  trạng thái sync + `IconButton` `gear` (tooltip "Cài đặt tài khoản").
- **Trạng thái sync** theo `SyncStatus`: `Synced{at}` → `check` + "Đã đồng bộ
  21:04" (giờ PC); `Connecting`/`Loading` → Spinner 16 + "Đang đồng bộ…";
  `Offline` → `alert` attention + "Ngoại tuyến"; `AuthFailed` → `x-circle`
  danger + "Lỗi đăng nhập".
- **Header 56px**: "Tháng 12, 2026" (title-medium; tuần qua 2 tháng → "Th 12 –
  Th 1, 2027"); `ButtonGroup` ‹ / Hôm nay / ›; `SegmentedControl` Ngày | Tuần;
  bên phải: Button primary `plus` "Tạo" (tắt ở PRP này, tooltip "Có ở bản
  sau"; Q2) và `IconButton` `sync` "Làm mới" (Spinner khi đang tải).
- Phím: `←`/`→` trước/sau, `T` hôm nay, `D`/`W` ngày/tuần, `Ctrl+R` làm mới
  (không trùng phím INT sau này: `N`, `Enter`, `Delete`, `Ctrl+D`, `Esc`).
- Tab order: sidebar lịch → gear → ‹ → Hôm nay → › → Ngày → Tuần → Làm mới →
  lưới (lưới nhận focus để INT-1 dùng phím).
- **CFG-3**: `AppConfig` thêm

  ```toml
  [ui]
  view = "week"            # "day" | "week"
  hidden_calendars = ["https://…/cal/holidays/"]   # URL collection
  ```

  `#[serde(default)]` để file cũ vẫn đọc được. Ghi file mỗi khi bật/tắt lịch
  hoặc đổi view, bằng `Task` (`spawn_blocking`), không chặn UI; lỗi ghi → log
  `warn`, không báo user. Lịch đã biến mất trên server bị bỏ khỏi danh sách khi
  ghi lần sau. Lưu ý: URL lịch chứa username, nên file config là dữ liệu cá
  nhân (đã ở `%APPDATA%`, không vào repo).

### 8. UI-2 / UI-3: lưới giờ (`ui/grid/`)

**Cấu trúc.** Phần đầu (hàng thứ + dải cả ngày) là widget thường cố định; phần
giờ 00:00–24:00 (24 × 48 = 1152px) nằm trong `scrollable`, vẽ bằng **một
`canvas::Program`**: nền ngoài giờ làm việc, đường giờ/30 phút, dải travel,
chip, đường "bây giờ". Hover, click, (sau này) kéo thả đều xử lý trong
`Program::update` với một bảng hit-test (`hit.rs`, thuần, có test) dựng từ
`layout`.

- **Spike S1 (chữ trong canvas)**: iced 0.14 `canvas::Text` không tự cắt "…".
  Thử: (a) đo chữ bằng `Paragraph` của renderer rồi cắt + "…"; (b) chỉ
  `frame.with_clip` theo chip (cắt cứng). Chọn (a) nếu đo được trong
  `Program::draw`; không thì (b) và ghi lệch design vào PRP.
- **Lớp vẽ (tách ngay từ đầu)**: (1) `canvas::Cache` cho nền + chip + dải
  travel, chỉ xoá khi dữ liệu, khoảng xem, lịch ẩn, theme hoặc kích thước đổi;
  (2) lớp **không cache** vẽ mỗi lần `draw`: viền hover, focus ring của chip
  chọn, đường "bây giờ", và sau này bóng kéo thả (`planning-interactions`).
  Hover/chọn đổi **không** xoá cache, nên không phải refactor khi thêm kéo thả.
- **Kích thước**: 1 giờ = 48px, cột giờ 56px, nhãn giờ 12px muted căn phải;
  đường giờ `borderColor-default`, đường 30 phút `borderColor-muted` nét đứt;
  giờ ngoài 08–18 nền `bgColor-inset` (theo design). Tất cả giá trị lấy từ
  `kit` (thêm `kit::grid` nếu thiếu), không đặt px trong `ui/grid/`.
- **Header cột**: "T2 7"; hôm nay: chữ accent + số trong badge tròn
  `bgColor-accent-emphasis`. Ô trái của hàng đầu ghi múi giờ "GMT+7" (offset
  hiện tại của zone PC).
- **Chip** (theo Spec): thanh màu 3px + nền `tint`, chữ `fgColor-default`
  (tiêu đề 12/600) và `fgColor-muted` (giờ, địa điểm). Nội dung theo chiều cao
  như mục Bối cảnh; icon `sync` 12px sau tiêu đề nếu thuộc chuỗi lặp; event
  qua nửa đêm ghi "(T7)" sau giờ kết thúc. Trạng thái: thường, hover (viền
  trong 1px `hover_line`), chọn (focus ring 2px), lịch ẩn (không vẽ). Màu từ
  `kit::calendar::CalendarPaint`.
- **Day view (UI-3)**: cùng Program với 1 cột; chip có thêm 1 dòng ghi chú khi
  đủ cao. Điều hướng ‹ › theo ngày.
- **Đường "bây giờ"**: 2px `bgColor-accent-emphasis` + chấm 8px ở cột hôm
  nay; `time::every(60s)` chỉ khi hôm nay nằm trong khoảng xem. Đổi ngày
  (qua 00:00) cập nhật `today`.
- **Cuộn**: lần đầu vào Main và khi bấm "Hôm nay" cuộn tới 08:00 (hoặc tới
  1 giờ trước "bây giờ" nếu muộn hơn 17:00, để buổi tối thấy ngay phần còn lại;
  Q3). Giữ vị trí cuộn khi đổi tuần.
- **Cỡ tối thiểu 960×640**: cột ngày tối thiểu ~ (960−240−56)/7 ≈ 95px; chip
  vẫn đọc được tiêu đề. Kiểm ở screenshot.

### 9. TRV-1: dải travel time

- Nguồn: `EventData.travel_time` của master hoặc của override (REC-1 trả đúng
  `EventData` của lần đó).
- Vẽ ngay **phía trên** chip, cùng bề rộng cột, cao = travel (tối thiểu 12px):
  nền sọc chéo màu lịch alpha 0x1a (`CalendarPaint::stripe`), nhãn caption
  `clock` + "15 phút" / "1 giờ" / "1 giờ 30" muted. Không che chip.
- Travel vượt lên ngày trước (event 00:15 có travel 30 phút) → cắt ở 00:00.
- Định dạng thời lượng là hàm thuần dùng chung (`format_duration_vi`), sau này
  form và Plan mode dùng lại.

### 10. UI-4: popover chi tiết (chỉ đọc)

Theo `Popover · thường.png`, `Popover · event lặp.png`.

- Click chip → chọn + mở popover neo vào rect của chip (`kit::popover::place`,
  ưu tiên phải, lật trái). Click ra ngoài, `Esc`, đổi tuần → đóng.
- Nội dung: tiêu đề (title-small), thời gian ("Th 3, 8/12 · 14:00 – 15:30" /
  "Cả ngày"), chấm màu + tên lịch, `location` địa điểm, `clock` travel, `bell`
  nhắc nhở (chỉ alarm `is_user_visible`, dạng "15 phút trước"), `note` ghi chú
  tối đa 4 dòng. Event lặp: `Label` "lặp" + dòng "Thuộc chuỗi lặp · thay đổi
  chỉ áp dụng cho lần này".
- Hàng nút (Sửa / Nhân bản / Xoá) **chưa có** ở PRP này.

### 11. UI-5: trạng thái

| Trạng thái | Hiện | Nguồn design |
|---|---|---|
| Chưa cấu hình | `Screen::Setup` | `CFG-1 · trống.png` |
| Đang tải lần đầu | Lưới trống + Spinner ở header + "Đang tải lịch…" giữa lưới, không che lưới | `Đang tải lần đầu.png` |
| Tuần/ngày trống (sau khi tải xong) | `Blankslate` nhẹ giữa lưới: "Tuần này chưa có gì". Dòng "Kéo vào lưới để tạo event." chỉ thêm khi có INT-6 | `Tuần trống.png` |
| `Offline` | Banner warning dưới header: "Không kết nối được server" + "Đang xem dữ liệu đã tải lúc 21:04." + "Thử lại" | `Mất kết nối · *.png` |
| `AuthFailed` | Banner critical: "Server từ chối mật khẩu" + "Đồng bộ đã dừng. Nhập lại mật khẩu để tiếp tục." + "Nhập lại mật khẩu" (mở Setup) | `Lỗi đăng nhập.png` |
| `ConfigError`/`ServerError` | Banner critical với thông báo ngắn + "Thử lại" | (không có ảnh, dùng mẫu Banner) |

Câu "Tạo và sửa event tạm khoá…" của design chỉ thêm khi đã có ghi (M3).

### 12. Múi giờ PC (`localtz.rs`)

Crate `iana-time-zone` (trả tên IANA trên Windows) → `chrono_tz::Tz::from_str`.
**Spike S3**: trên Windows tên trả về theo bảng CLDR, nên "SE Asia Standard
Time" có thể ra `Asia/Bangkok` thay vì `Asia/Ho_Chi_Minh`. Hiển thị không sai
(cùng offset) nhưng event mới sẽ ghi `TZID=Asia/Bangkok` (`safe-write` ICS-5).
In tên zone trên máy owner, ghi vào PRP; nếu owner muốn `Asia/Ho_Chi_Minh`, thêm
cấu hình `[ui] timezone = "Asia/Ho_Chi_Minh"` ghi đè (không cần bảng ánh xạ chung).
Không parse được → `UTC` + log `warn` + header ghi "UTC" để owner thấy. Đọc một
lần lúc khởi động (đổi múi giờ khi app đang chạy: khởi động lại; ghi trong
README).

### 13. Dependency mới

- `dayflow-core`: `rrule` (S2).
- `dayflow-app`: `iana-time-zone`.

## Các bước triển khai

**PR A (dữ liệu + thiết lập, ~1 tuần)**

1. Spike S2 (`rrule` với giờ treo tường, 2 giờ): mở rộng 3 chuỗi trong fixture
   `apple-recurring.ics` qua DST Berlin; ghi kết quả vào PRP. Spike S3 (tên
   zone trên máy owner).
2. REC-1 `recur.rs` + test.
3. CORE-3 `layout.rs` + test.
4. `localtz.rs`, `UiState` (CFG-3) trong `AppConfig` + test đọc file cũ.
5. CFG-1 `ui/setup.rs`, chuẩn hoá URL, ghi mật khẩu, đổi tài khoản.
6. `sync_driver.rs`, `Screen`, bỏ `month.rs`; Main tạm hiện danh sách text các
   occurrence để kiểm dữ liệu với server thật.

**PR B (giao diện, ~1 tuần)**

7. Spike S1 (chữ trong canvas).
8. UI-1 sidebar, header, trạng thái, phím, Tab order.
9. UI-2 lưới tuần + TRV-1; UI-3 day view.
10. UI-4 popover; UI-5 banner, blankslate, loading.
11. Screenshot light/dark ở 1440×900 và 960×640 vào `docs/images/week-view/`;
    cập nhật `CLAUDE.md` (Status, lệnh), DESIGN (nếu lệch), PRP → done.

## Kiểm thử

### Unit (CI Windows)

- **REC-1** (fixture mới, ẩn danh, đặt trong `dayflow-ical/tests/fixtures/`
  để đọc qua parser thật):
  - Weekly `BYDAY=MO,TU,WE,TH,FR` (giống chuỗi Work) qua 1 tuần: 5 lần.
  - `TZID=Europe/Berlin` 09:00 qua ngày đổi DST (cuối tháng 3, cuối tháng 10):
    vẫn 09:00 giờ Berlin, instant UTC lệch 1 giờ.
  - Giờ rơi vào gap DST (02:30 ngày đổi giờ) và giờ lặp lại (02:30 ngày lùi giờ).
  - `EXDATE` cùng zone, `EXDATE` dạng UTC, `EXDATE` nhiều giá trị (dấu phẩy, fixture `exdate-comma.ics`).
  - Override dời giờ trong tuần, override dời từ tuần trước vào tuần này,
    override `CANCELLED`.
  - `COUNT`, `UNTIL` (UTC và date), `RDATE`, chuỗi cả ngày, chuỗi floating.
  - `RRULE` hỏng → chỉ DTSTART + warning; chuỗi daily từ 2015 → dưới giới hạn,
    chạy dưới 10 ms.
- **CORE-3**: không chồng → 1 cột; 2 event chồng → 2 cột; cụm 3 event chuỗi
  A–B–C (A chồng B, B chồng C, A không chồng C) → 2 cột; event 5 phút chiếm 15
  phút; travel khiến 2 event chồng; qua nửa đêm (2 phần, `continues_*`); event
  kết thúc 00:00; cả ngày nhiều ngày, cắt ở mép tuần, xếp hàng.
- Chuẩn hoá URL (thiếu scheme, http non-local, localhost, thiếu `/`); ánh xạ
  `caldav::Error` → thông báo Setup; `format_duration_vi` (5 phút, 1 giờ,
  1 giờ 30, 2 giờ 15); khoảng xem tuần/ngày (thứ Hai, qua năm, DST); hit-test
  (điểm trong chip, khe, dải travel không bấm được); `UiState` serde (file cũ
  không có `[ui]`).
- `SetupState` `Debug` không chứa mật khẩu (giống test `Credentials`).

### Tích hợp (Radicale local, OPS-1)

- Không thêm test mạng mới: luồng mạng đã có test ở `caldav-read`. Thêm vào
  script seed một chuỗi lặp có override + `X-APPLE-TRAVEL-DURATION` để kiểm tay
  bằng app với Radicale local (`DAYFLOW_PASSWORD`, debug).

### Thủ công (owner, Windows, server thật)

- [ ] Lần đầu: Setup, kiểm tra kết nối sai mật khẩu → lỗi 401; đúng → thấy
      danh sách lịch; Tiếp tục → thấy tuần hiện tại. Mở lại app: vào thẳng lịch.
- [ ] Credential Manager có mục `Dayflow` / `user@host`; `config.toml` không có
      mật khẩu; log không có mật khẩu.
- [ ] So với iPhone cùng tuần: đủ event, đúng giờ, chuỗi Work/Học/Sinh hoạt
      nhóm đúng các ngày, lần đã xoá không hiện, lần đã dời hiện đúng giờ mới.
- [ ] Event có travel time từ iPhone hiện dải đúng độ dài.
- [ ] Tắt một lịch, đóng app, mở lại: vẫn tắt. Chọn Ngày, mở lại: vẫn Ngày.
- [ ] Rút mạng: banner Ngoại tuyến, dữ liệu còn; cắm lại + "Thử lại": hết banner.
- [ ] Đổi mật khẩu trên server: banner lỗi đăng nhập, tự làm mới dừng; nhập lại → chạy.
- [ ] Cửa sổ 960×640, scale 125%/150%: không vỡ; light và dark khớp design.
- [ ] Bàn phím: ←/→, T, D/W, Ctrl+R, Tab qua header.

## Tiêu chí hoàn thành

- Owner xem tuần/ngày lịch thật trên Windows, dữ liệu khớp iPhone (checklist trên).
- `cargo test --workspace`, clippy `-D warnings`, fmt sạch trên CI.
- Không màu/px ngoài `ui/kit/`; không `unwrap` trên IO/mạng.
- PRP cập nhật lệch thực tế (spike S1, S2), `CLAUDE.md` Status cập nhật.

## Rủi ro / câu hỏi mở

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | Crate `rrule` không nhận DTSTART naive/UTC giả như mong muốn, hoặc lệch RFC ở ca hiếm | Spike S2 trước. Dự phòng: tự viết cho tập con owner thật sự có (`DAILY`/`WEEKLY` + `BYDAY`, `INTERVAL`, `COUNT`, `UNTIL`); rule khác hiện DTSTART + warning |
| R2 | Chữ trong canvas không cắt "…" được | Spike S1; dự phòng cắt cứng theo chip |
| R3 | Hiệu năng canvas khi nhiều chip + hover | Cache, chỉ xoá khi đổi; đo với tuần dày nhất của owner |
| R4 | `iana-time-zone` trả tên không có trong `chrono-tz`, hoặc tên khác zone owner quen (`Asia/Bangkok`) | Fallback UTC + header hiện "UTC"; spike S3; cấu hình ghi đè `[ui] timezone` |
| Q1 | **Đã chốt (2026-12-07)**: chia 2 PR (A dữ liệu + setup, B giao diện) hay 1 PR? | 2 PR, review dễ hơn |
| Q2 | **Đã chốt**: nút "Tạo" ở M2: hiện nhưng tắt (tooltip "Có ở bản sau") hay ẩn tới `event-form`? | Hiện nhưng tắt, để layout header không đổi |
| Q3 | **Đã chốt**: cuộn khi mở: luôn 08:00, hay 1 giờ trước "bây giờ" khi mở sau 17:00 (hợp nghi thức buổi tối)? | Theo giờ như đề xuất |
| Q4 | **Đã chốt**: dải cả ngày quá 3 hàng: bấm "+N" để mở rộng dải (chi tiết ở mục 6) | Bấm mở rộng dải |
| Q5 | **Đã chốt**: lịch tắt ở Setup có ghi vào `hidden_calendars` không, hay Setup chỉ để xem danh sách? | Có ghi (đỡ một bước sau đó) |

## Kết quả triển khai (2026-12-07)

**Spike**
- **S2 (`rrule`)**: đạt. `rrule` 0.14 với `DTSTART` giả UTC (giờ treo tường) cho kết quả đúng qua DST Berlin (cả gap và giờ lặp), `BYDAY=-1SU`, `BYSETPOS`, `COUNT`, `UNTIL` (UTC/date/floating). Chuỗi daily từ 2015 mở rộng trong một lần gọi, không chạm giới hạn 5000. `UNTIL` dạng UTC được quy về giờ treo tường của zone event trước khi đưa vào `rrule`.
- **S1 (chữ trong canvas)**: chọn phương án (a): `Program` cài cho `iced::Renderer` cụ thể, đo bằng `Paragraph::with_text(...).min_width()` rồi cắt nhị phân + "…" (`ui/grid/paint.rs::fit`). Nằm trong `canvas::Cache` nên chỉ đo khi dữ liệu đổi.
- **S3 (tên zone Windows)**: **chưa chạy** (cần máy owner). Đã có `[ui] timezone` ghi đè và fallback `UTC` hiện ở ô góc lưới.

**Lệch so với PRP**
- `recur::expand` trả `Expansion { occurrences, warnings }` (không đẩy warning vào `resource.warnings` vì resource bất biến). `Occurrence` thêm `override_index`; `EventResource::data_of` lấy `EventData` của lần đó.
- `RANGE=THISANDFUTURE` không được mô hình lưu nên không có cảnh báo riêng; override chỉ thay đúng lần mà nó trỏ tới (như PRP quy định).
- `RDATE;VALUE=PERIOD` vẫn bị mapper bỏ qua (quyết định cũ của `dayflow-ical`).
- `layout` làm việc trên `NaiveDateTime` giờ PC (không cần `Tz`), khoá là chỉ số vào danh sách `DisplayEvent`; `OccKey` ở `dayflow-core::model`.
- Setup chỉ gọi `discover()` (đã trả danh sách lịch), không gọi thêm `list_calendars`.
- Dải travel chỉ có nhãn chữ ("1 giờ"), chưa có icon `clock`; chip lặp chưa có icon `sync` (canvas không vẽ SVG; cần glyph/Path riêng).
- Sidebar: ô lịch chưa nằm trong Tab order (id `FocusChain` là `&'static str`); Tab đi qua gear → ‹ → Hôm nay → › → Ngày → Tuần → Làm mới.
- Dark mode chưa có công tắc trong app (`Mode::Light` cố định), nên chưa có ảnh dark. Một vài hằng số nhỏ (độ dày nét 1–2px, bán kính 3px) còn nằm trong `ui/grid/`; chuyển vào `kit::metrics::grid` khi dọn.
- Nút "Tạo" tắt, tooltip "Có ở bản sau" (Q2).

**Phát hiện khi chạy thật (iced 0.14)**: đổi hình cây widget (có/không overlay, có/không popover) làm mất vị trí cuộn của `scrollable`; vì vậy `stack` luôn có đúng hai con. `canvas` trong `scrollable` nhận `bounds` chưa tính offset cuộn nên neo popover phải trừ `scroll_y` (`on_scroll`).

**Đã kiểm**: `cargo test --workspace`, clippy `-D warnings`, fmt; chạy với Radicale local trên Linux (Xvfb): Setup, tuần, ngày, chip chồng nhau, travel, qua nửa đêm, cả ngày nhiều ngày, chuỗi lặp, popover, cuộn ban đầu. Ảnh: `docs/images/week-view/`.

**Còn lại (owner trên Windows)**: toàn bộ checklist "Thủ công", S3, 960×640 và scale 125/150%, so với iPhone.

### Sau review PR #22

- Chuỗi lặp rất cũ: `rule_set` dùng `after(lower)`, không còn cắt theo `MAX_OCCURRENCES` từ DTSTART; RDATE khác múi giờ DTSTART được quy về wall-clock của DTSTART.
- Setup mở từ nút ⚙ giữ danh sách lịch ẩn (`initial_hidden`) và giữ nguyên `MainState` (`suspended`); Huỷ khôi phục tuần đang xem rồi `refresh`.
- Popover: `opaque` chặn click xuyên xuống; cuộn lưới sẽ đóng popover.
- Phím tắt `t/d/w` chỉ khi không có Ctrl/Alt; so khớp không phân biệt hoa/thường.
- Dải cả-ngày khi mở rộng giới hạn 40% chiều cao cửa sổ (tối thiểu 3 hàng), phần dư nằm sau "+N".
- `dayflow-ical` chỉ còn là dev-dependency của app.
- Spacing/icon: thêm `SPACE_HALF`, `kit::icon::tinted`; không còn `Color::BLACK`/px literal ngoài `kit/` ở shell, setup, event_popover.

### Việc nhỏ còn mở (sau merge PR #22)

Không chặn PRP nào; làm khi đụng lại `ui/grid/` (dự kiến `event-form` hoặc
`planning-interactions`):

- **N1.** Bấm "+N" không làm gì khi dải cả-ngày đã mở rộng tới trần 40%:
  phần dư vẫn nằm sau "+N" nhưng không có cách xem. Đề xuất: khi đã ở trần thì
  "+N" mở popover liệt kê event của ngày đó (hoặc cho dải cuộn).
- **N2.** Đường kẻ lưới lộ qua chip vì tint màu lịch trong suốt. Sửa: vẽ một
  lớp `bg_default` đặc dưới tint trong `paint::chip`.
- Dọn hằng số nét 1–2px, bán kính 3px trong `ui/grid/` vào `kit::metrics::grid`.
- Icon `clock` trên dải travel, `sync` trên chip lặp (canvas cần glyph/Path).
- Ô lịch ở sidebar chưa vào Tab order (`FocusChain` id là `&'static str`).
