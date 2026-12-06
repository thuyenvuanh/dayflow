# PRP: CalDAV read (kết nối, đọc, làm mới)

Status: draft
PRD ref: R1 (kết nối, mật khẩu), R2 (đọc dữ liệu cho view), trường hợp biên mục 4 (mất mạng, sai mật khẩu)
Features: DAV-1, DAV-2, DAV-3, CFG-2, OPS-1, OPS-2 (xem `docs/FEATURES.md`)
Milestone: M2 (Đọc). Cỡ: ~1 tuần, 1 PR.

## Mục tiêu

Sau PRP này có đủ tầng dữ liệu để `week-view` chỉ việc vẽ: tự tìm các lịch
trên server của owner, tải event của một khoảng thời gian thành
`EventResource` (dùng `dayflow_ical::parse_resource` đã có), logic làm mới bỏ
qua lịch không đổi và giữ dữ liệu khi mất mạng, đọc mật khẩu từ Windows
Credential Manager, log ra file an toàn.

**PRP này không có UI** (owner chốt 2026-12-06): không sửa sidebar, không nối
vào `app.rs`. Lý do: UI tạm sẽ phải làm lại sau `ui-kit`. Kiểm tra bằng test
và lệnh debug `probe` (mục 9) in danh sách lịch, số event và kết quả làm mới.
Việc nối `SyncState` vào iced (Task, subscription, sidebar lịch, trạng thái
sync) chuyển sang `week-view` (UI-1, UI-5).

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi (PRP khác) |
|---|---|
| DAV-1: discovery, danh sách lịch (tên, màu, ctag), map lỗi | Màn hình thiết lập lần đầu, nút "Kiểm tra kết nối" (CFG-1, `week-view`) |
| DAV-2: `REPORT calendar-query` theo khoảng thời gian | Mở rộng `RRULE` thành các lần hiển thị (REC-1, `week-view`) |
| DAV-3: logic làm mới (đổi khoảng, làm mới tay, định kỳ), bỏ qua lịch có ctag không đổi, giữ dữ liệu khi mất mạng | Mọi UI: sidebar lịch, trạng thái sync, nút làm mới, nối vào `app.rs` (UI-1, UI-5, `week-view`) |
| CFG-2: module đọc/ghi/xoá mật khẩu trong Credential Manager (chưa nối vào app) | Bật/tắt lịch, nhớ view (CFG-3) |
| OPS-1: Radicale local + test tích hợp + job CI | Ghi: `PUT`/`DELETE`, xung đột (DAV-4/5, `safe-write`) |
| OPS-2: log ra file, không lộ bí mật | Sync incremental bằng `sync-token` (RFC 6578), cache đĩa (P2) |
| Lệnh debug `probe` để thử với server thật | |

## Bối cảnh

- Server owner: Radicale chạy ở **gốc một domain riêng, HTTPS**. URL thật chỉ
  nằm trong `config.toml` của owner, không vào repo (repo public). Trong
  docs/test dùng `https://cal.example.com/`.
- Radicale 3: `/.well-known/caldav` chuyển hướng về `/`; principal là
  `/<user>/`; calendar-home-set cũng là `/<user>/`; mỗi lịch là
  `/<user>/<id>/`. Có `CS:getctag`, `DAV:sync-token`, màu Apple
  `ICAL:calendar-color`. Hỗ trợ `time-range` cho event lặp (trả resource nếu có
  lần nào rơi vào khoảng). Server khác có thể khác, nên discovery phải theo
  chuẩn (RFC 4791 §6, RFC 5397, RFC 6764), không hard-code cấu trúc Radicale.
- Server của owner có cả lịch chỉ chứa `VTODO` (công việc). Lịch không hỗ trợ
  `VEVENT` phải bị lọc.
- Code hiện có: `dayflow-caldav` chỉ có `CalDavClient::new`, `Credentials`
  (Debug đã che mật khẩu) và `request()`. `dayflow-core::Calendar` có `url`,
  `display_name`, `color`, `ctag`. `dayflow_ical::parse_resource(raw, calendar,
  href, etag) -> Result<Option<EventResource>, IcalError>`.

## Thiết kế

### 1. Crate và dependency

```
dayflow-app ──► dayflow-caldav ──► dayflow-ical ──► dayflow-core
```

- `dayflow-caldav` thêm: `dayflow-ical`, `chrono`, `quick-xml` (đọc XML có
  namespace bằng `NsReader`; ghi body bằng chuỗi hằng, không cần writer).
  Dev: `wiremock`, `tokio`.
- `dayflow-app` thêm: `keyring-core` + `windows-native-keyring-store` (chỉ
  `cfg(windows)`), `tracing-appender`.
- Kiểm tra bản mới nhất trên crates.io khi code. Lưu ý `keyring` 4.x đã tách
  thành `keyring-core` (API) + crate store riêng cho từng OS; dùng trực tiếp hai
  crate đó, không dùng `keyring` với feature `cli`.

Module mới trong `dayflow-caldav`:

```
src/
  lib.rs        // CalDavClient, re-exports
  error.rs      // Error, ErrorKind, phân loại lỗi reqwest
  http.rs       // send(): auth, redirect thủ công, kiểm tra 207
  xml.rs        // request bodies + parse multistatus
  discover.rs   // DAV-1
  query.rs      // DAV-2, TimeRange
  sync.rs       // DAV-3, pure refresh logic (no iced)
examples/
  probe.rs      // tool dev, xem mục 7
tests/
  radicale.rs   // OPS-1, #[ignore]
  fixtures/     // multistatus XML mẫu
```

### 2. HTTP: quy tắc chung (`http.rs`)

- **Chỉ HTTPS.** `CalDavClient::new` trả `Error::InsecureUrl` nếu scheme là
  `http`, trừ host `localhost`, `127.0.0.1`, `::1` (để test với Radicale local).
  Basic auth qua HTTP lộ mật khẩu.
- Basic auth gửi ngay ở request đầu (Radicale không cần challenge).
- **Redirect xử lý thủ công**: `reqwest` client dùng
  `redirect::Policy::none()`; `http.rs` tự theo `301/302/307/308`, tối đa 5
  lần, giữ nguyên method và body, và **chỉ cùng scheme + host + port** (khác →
  `Error::Redirect`). Lý do: redirect mặc định có thể đổi method và bỏ header
  auth, PROPFIND sau redirect sẽ hỏng âm thầm.
- Timeout: connect 10 s, toàn request 30 s.
- Method lạ: `Method::from_bytes(b"PROPFIND")`, `b"REPORT"`. Header
  `Depth: 0|1`, `Content-Type: application/xml; charset=utf-8`.
- URL đích cuối cùng (sau redirect) được trả kèm response, vì mọi `href` trong
  multistatus phải resolve tương đối với nó.

### 3. Lỗi (`error.rs`)

```rust
pub enum Error {
    InsecureUrl,                       // http:// to a non-local host
    Unauthorized,                      // 401, 403
    NotFound { url: Url },             // 404 during discovery: wrong URL
    NotCalDav(String),                 // no principal / home / not a 207, explains which step
    Tls(String),                       // certificate or handshake problem
    Network(String),                   // DNS, connection refused, reset
    Timeout,
    Redirect(String),                  // loop, >5 hops, or to another origin
    Server { status: u16 },            // other 4xx/5xx
    Xml(String),                       // malformed multistatus
    Url(url::ParseError),
}

pub enum ErrorKind { Auth, Offline, Config, Server }
impl Error { pub fn kind(&self) -> ErrorKind; }
```

- `kind()` để app quyết định hành vi (mục 6) và UI-5 chọn thông báo:
  `Unauthorized` → `Auth`; `Network`/`Timeout`/`Tls` → `Offline`;
  `InsecureUrl`/`NotFound`/`NotCalDav`/`Redirect`/`Url` → `Config`; còn lại
  → `Server`. (`Tls` xếp vào `Offline` vì hay gặp ở Wi-Fi có captive portal;
  thông báo vẫn nói rõ là lỗi chứng chỉ.)
- Phân loại `reqwest::Error`: `is_timeout()` → `Timeout`; duyệt chuỗi
  `source()`, gặp lỗi rustls/chứng chỉ → `Tls`; `is_connect()`/`is_request()`
  → `Network`.
- **Không có chuỗi nào trong `Error` chứa mật khẩu hay header
  `Authorization`.** URL trong lỗi bỏ phần `user:pass@` nếu có. Có unit test.
- Bỏ `Error::Http(#[from] reqwest::Error)` hiện tại (quá chung).

### 4. DAV-1: discovery (`discover.rs`)

```rust
pub struct Discovery {
    pub principal: Url,
    pub calendar_home: Url,
    pub calendars: Vec<Calendar>,   // VEVENT-capable only, sorted by display_name
}

impl CalDavClient {
    pub async fn discover(&self) -> Result<Discovery>;
    pub async fn list_calendars(&self, home: &Url) -> Result<Vec<Calendar>>;
}
```

Thuật toán, bắt đầu từ `base_url` trong config (owner có thể nhập gốc domain,
URL principal hoặc URL lịch):

1. `PROPFIND Depth: 0` lên `base_url`, hỏi `DAV:current-user-principal`.
2. Không có hoặc `404` → thử `PROPFIND` lên `<origin>/.well-known/caldav`
   (redirect theo mục 2), rồi hỏi lại `current-user-principal`.
3. Vẫn không có → `Error::NotCalDav("no current-user-principal")`. `401` ở bất
   kỳ bước nào → `Unauthorized` ngay.
4. `PROPFIND Depth: 0` lên principal, hỏi `C:calendar-home-set`. Lấy `href`
   đầu tiên. Không có → `NotCalDav("no calendar-home-set")`.
5. `list_calendars(home)`: `PROPFIND Depth: 1` lên home, hỏi các prop:
   `D:resourcetype`, `D:displayname`, `ICAL:calendar-color`, `CS:getctag`,
   `C:supported-calendar-component-set`.

Body và namespace:

```xml
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"
            xmlns:cs="http://calendarserver.org/ns/" xmlns:ical="http://apple.com/ns/ical/">
  <d:prop>
    <d:resourcetype/><d:displayname/><ical:calendar-color/>
    <cs:getctag/><c:supported-calendar-component-set/>
  </d:prop>
</d:propfind>
```

Quy tắc map `<d:response>` → `Calendar`:

| Trường | Quy tắc |
|---|---|
| Chọn | `resourcetype` có `C:calendar`; và `supported-calendar-component-set` có `VEVENT` **hoặc không có prop này** (RFC: thiếu = mọi loại). Bỏ chính home (href trùng home) |
| `url` | `href` resolve tương đối với URL response; percent-encoding giữ nguyên; luôn kết thúc bằng `/` |
| `display_name` | `displayname` trim; rỗng/thiếu → đoạn path cuối (percent-decode) |
| `color` | Chuẩn hoá về `#RRGGBB` chữ hoa: nhận `#RRGGBB` và `#RRGGBBAA` (Apple, bỏ alpha); khác → `None` |
| `ctag` | `getctag` nếu có, else `None` |
| propstat `404` | Prop đó coi như thiếu, không lỗi |

Parse multistatus (`xml.rs`): so namespace URI, **không** so prefix (server
dùng prefix tuỳ ý, kể cả default namespace). Bỏ qua element lạ. Nhận
`calendar-data` cả dạng text escape lẫn `CDATA`.

### 5. DAV-2: đọc event theo khoảng (`query.rs`)

```rust
/// Half-open [start, end) in UTC.
pub struct TimeRange { pub start: DateTime<Utc>, pub end: DateTime<Utc> }

pub struct FetchResult {
    pub resources: Vec<EventResource>,
    pub skipped: Vec<SkippedResource>,   // href + reason; logged at warn, never fatal
}

impl CalDavClient {
    pub async fn fetch_events(&self, calendar: &Url, range: TimeRange) -> Result<FetchResult>;
}
```

Request: `REPORT Depth: 1` lên URL lịch:

```xml
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><d:getetag/><c:calendar-data/></d:prop>
  <c:filter>
    <c:comp-filter name="VCALENDAR">
      <c:comp-filter name="VEVENT">
        <c:time-range start="20261207T000000Z" end="20261214T000000Z"/>
      </c:comp-filter>
    </c:comp-filter>
  </c:filter>
</c:calendar-query>
```

- Lấy `calendar-data` đầy đủ, **không** dùng `<c:expand>`: cần nguyên văn để
  giữ lossless (R8) và để REC-1 tự mở rộng.
- Mỗi `<d:response>`: `href` resolve như mục 4, `etag` giữ nguyên chuỗi kể cả
  dấu nháy (dùng lại cho `If-Match` ở DAV-4), rồi
  `dayflow_ical::parse_resource(&raw, calendar.clone(), href, etag)`.
  - `Ok(Some(r))` → thêm vào `resources`; log `r.warnings` ở mức `debug`.
  - `Ok(None)` (không có VEVENT) → bỏ qua, không ghi `skipped`.
  - `Err(e)` hoặc thiếu `calendar-data` → `skipped`. Một resource hỏng không
    làm hỏng cả lịch.
- **Biên khoảng thời gian**: server so event floating và cả ngày theo múi giờ
  của server. Caller (app) nới khoảng **±1 ngày** so với khoảng đang xem; lọc
  chính xác là việc của REC-1/layout. Ghi chú trong doc comment của
  `fetch_events`.
- Event lặp bắt đầu từ trước khoảng vẫn được trả về (RFC 4791 §9.9). Test với
  Radicale (mục Kiểm thử).

### 6. DAV-3: làm mới (logic thuần trong `dayflow-caldav`)

Logic quyết định là module thuần, không phụ thuộc iced, để unit test và để
`probe` dùng lại: `crates/dayflow-caldav/src/sync.rs`. `SyncState` không tự
gọi mạng: nó nhận kết quả (`on_discovered`, `on_calendars`, `on_events`,
`on_error`) và trả về việc cần làm tiếp (`Vec<SyncAction>`: `ListCalendars`,
`Fetch { calendar, range, generation }`). Ai gọi mạng (probe bây giờ, app ở
`week-view`) thì tự thực thi action.

```rust
pub struct SyncState {
    pub status: SyncStatus,
    pub calendars: Vec<Calendar>,
    cache: HashMap<Url, CalendarCache>,   // key: calendar URL
    generation: u64,                       // bumps on every new fetch round
}

struct CalendarCache {
    ctag: Option<String>,
    covered: Vec<TimeRange>,               // ranges loaded under this ctag
    resources: BTreeMap<Url, EventResource>, // key: href
}

pub enum SyncStatus {
    NotConfigured,           // no server or no password (set by the caller)
    Connecting,
    Loading,
    Synced { at: DateTime<Utc> },
    Offline { last_sync: Option<DateTime<Utc>>, error: String },
    AuthFailed,              // stop auto refresh until credentials change
    ConfigError(String),
}
```

Quy tắc (mỗi quy tắc một unit test):

| Sự kiện | Hành vi |
|---|---|
| Bắt đầu | Có config + mật khẩu → `discover()`; xong → tải khoảng đang xem cho mọi lịch |
| Đổi khoảng xem | Lịch nào đã có `covered` chứa trọn khoảng mới (sau khi nới ±1 ngày) → không gọi mạng; còn lại → `fetch_events` |
| Làm mới tay / định kỳ (đề xuất 5 phút, hằng `REFRESH_INTERVAL`) | `list_calendars(home)` một lần (lấy mọi ctag); lịch có ctag **khác** cache, hoặc ctag `None` → xoá `covered` + `resources` của lịch đó rồi tải lại khoảng đang xem; ctag giống → bỏ qua |
| Lịch mới / lịch biến mất | Thêm / xoá khỏi `calendars` và `cache` |
| Kết quả về muộn | Mỗi lượt fetch mang `generation`; kết quả có `generation` cũ hơn lượt hiện tại → bỏ |
| Lỗi `Offline` | Giữ nguyên `calendars` và `cache`; status `Offline` kèm thời điểm sync cuối; lượt định kỳ sau thử lại |
| Lỗi `Auth` | Status `AuthFailed`, **dừng định kỳ** (tránh khoá tài khoản); chỉ chạy lại khi làm mới tay hoặc đổi mật khẩu |
| Lỗi `Config`/`Server` | Status tương ứng, giữ dữ liệu cũ, định kỳ vẫn thử |
| Một lịch lỗi, lịch khác OK | Lịch lỗi giữ dữ liệu cũ, status theo lỗi nặng nhất; log tên lịch (không log nội dung event) |

`Error` của caldav cần `Clone` (bọc chuỗi, không giữ `reqwest::Error`) để
sau này đi qua `Message` của iced.

### 7. CFG-2: mật khẩu trong Credential Manager

Module `crates/dayflow-app/src/secrets.rs`:

```rust
pub trait SecretStore {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, account: &str, password: &str) -> Result<(), SecretError>;
    fn delete(&self, account: &str) -> Result<(), SecretError>;   // missing = Ok
}
pub struct OsStore;      // keyring-core with the Windows native store
pub struct MemoryStore;  // tests, and non-Windows dev builds
pub fn account_key(server: &ServerConfig) -> String; // "<username>@<host>"
```

- Service name `Dayflow`, account `username@host` (để sau thêm nhiều tài
  khoản, P2). Trên Windows hiện trong Credential Manager → Windows
  Credentials dưới tên `Dayflow`.
- Hàm `default_store() -> Box<dyn SecretStore>`: `OsStore` trên Windows
  (khởi tạo `keyring_core::set_default_store` một lần), `MemoryStore` trên
  non-Windows. PRP này **chưa gọi** từ `app.rs`; `week-view` (CFG-1) nối vào.
  Vì binary chưa dùng module này, đặt `#![allow(dead_code)]` đầu file kèm
  comment `// Wired into the app by CFG-1 (week-view).` để clippy `-D warnings`
  vẫn xanh; `week-view` xoá dòng allow đó.
- **Fallback dev**: chỉ khi `cfg(debug_assertions)`, nếu store không có mật
  khẩu thì đọc biến môi trường `DAYFLOW_PASSWORD` và **chỉ dùng trong bộ nhớ,
  không bao giờ ghi vào store** (hàm `load_password`, có unit test). Bản
  release không đọc env.
- **Không có đường nào ghi mật khẩu thật** trong PRP này (owner chốt
  2026-12-06). `set`/`delete` chưa có UI gọi; lưu mật khẩu thật là việc của
  màn hình thiết lập (CFG-1, `week-view`).
- Test `OsStore` thật bằng **mật khẩu giả**: test `#[cfg(windows)]` dùng
  service riêng `Dayflow-test-<pid>` (không đụng mục `Dayflow` thật), chạy
  set → get → delete → get (`None`), luôn dọn mục dù test lỗi (guard `Drop`).
  Chạy trên CI `windows-latest`.
- `SecretError` không chứa mật khẩu. Khi nối vào app: `SecretError` → status
  `NotConfigured` + log `warn`.

### 8. OPS-2: log ra file

- `tracing-appender` rolling **daily**, giữ 7 file, thư mục
  `ProjectDirs::data_local_dir()/logs` (`%LOCALAPPDATA%\Dayflow\data\logs`).
  Ghi file luôn; bản debug ghi thêm ra stderr. Bản release không có console
  (đã có `windows_subsystem`), nên file là nguồn chẩn đoán duy nhất.
- Filter mặc định `info,dayflow=debug,reqwest=warn,hyper=warn,rustls=warn`;
  `RUST_LOG` ghi đè.
- Quy tắc bí mật và riêng tư (áp cho mọi `tracing::*` trong repo):
  - Không log mật khẩu, header `Authorization`, body request/response.
  - Không log nội dung event (tiêu đề, địa điểm, ghi chú) ở mức trên `trace`.
    Log `href`, số lượng, thời gian, mã lỗi.
  - URL log qua helper `redact_url` (bỏ `user:pass@`, giữ host + path).
- Nếu không tạo được thư mục log → chỉ log stderr, app vẫn chạy.

### 9. Lệnh debug `probe` (`dayflow-caldav/examples/probe.rs`)

Thay cho UI trong PRP này. Không vào binary `dayflow`.

```
DAYFLOW_PASSWORD=... cargo run -p dayflow-caldav --example probe -- <url> <username> [--watch <giây>]
```

- Mặc định: chạy `SyncState` một lượt cho tuần hiện tại và in principal, home,
  từng lịch (tên, màu, ctag), số event, số resource bị bỏ qua kèm lý do, và
  `SyncStatus` cuối.
- `--watch <giây>`: lặp làm mới theo chu kỳ, mỗi lượt in lịch nào được tải lại,
  lịch nào bỏ qua vì ctag không đổi, và status (vd. `Offline` khi rút mạng).
  Dùng để kiểm tra DAV-3 bằng tay.
- Không in nội dung event. Mật khẩu chỉ đọc từ env, không nhận qua tham số
  (tránh lưu vào lịch sử shell), không ghi vào Credential Manager. URL thật chỉ
  gõ trên máy owner, không vào repo.


## Các bước triển khai

Mỗi bước một commit; chạy `cargo fmt`, `cargo clippy --workspace --all-targets
-- -D warnings`, `cargo test --workspace` trước khi commit.

1. **OPS-2**: `logging.rs` trong app (file + stderr, filter, `redact_url`);
   test `redact_url`.
2. **CFG-2**: `secrets.rs`, `SecretStore`, `OsStore` (Windows), `MemoryStore`,
   fallback env bản debug (chỉ đọc, không lưu); unit test + test Windows
   với mật khẩu giả.
3. **caldav nền**: `error.rs`, `http.rs` (HTTPS-only, redirect thủ công,
   timeout), `xml.rs` parse multistatus; unit test với fixture XML và
   `wiremock`.
4. **DAV-1** `discover.rs` + `list_calendars`; test `wiremock` theo bảng.
5. **DAV-2** `query.rs`; test `wiremock` + fixture.
6. **OPS-1**: script Radicale, `tests/radicale.rs`, job CI.
7. **DAV-3** `sync.rs` thuần trong caldav + unit test theo bảng mục 6.
8. **`probe`**: example dùng `discover` + `SyncState`, chế độ `--watch`. Thử
   tay với server thật.
9. **Docs**: `docs/DESIGN.md` (D2: tên crate keyring mới, vị trí log; D3: chỉ
   HTTPS, redirect thủ công, không dùng `expand`; kết quả Radicale có giữ byte
   không), `CLAUDE.md` (Status, lệnh chạy test Radicale), `Status: done` cho
   PRP khi merge. Chạy `engineering:code-review` trên diff trước khi mở PR.

## Kiểm thử

Dùng skill `engineering:testing-strategy` khi viết test. Ba tầng:

### Unit (chạy mọi nơi, kể cả CI Windows)

| Khu vực | Ca test |
|---|---|
| `xml.rs` | Multistatus của Radicale; prefix lạ (`A:`, `D:`, default ns); `href` tương đối, tuyệt đối, percent-encoded; propstat `404`; `calendar-data` dạng escape và `CDATA`; XML hỏng → `Error::Xml` |
| Calendar map | Lọc `VTODO`-only; thiếu component-set = nhận; bỏ chính home; màu `#RRGGBBAA` → `#RRGGBB`, màu lỗi → `None`; tên rỗng → path cuối |
| `TimeRange` | Format `YYYYMMDDTHHMMSSZ`; nới ±1 ngày |
| `error.rs` | `kind()` từng biến thể; `Display` không chứa mật khẩu, không chứa `user:pass@` |
| `http.rs` (`wiremock`) | `http://` host thật → `InsecureUrl`, `http://127.0.0.1` OK; redirect 301/308 giữ method PROPFIND và auth; redirect sang host khác → `Redirect`; vòng lặp → `Redirect`; 401 → `Unauthorized`; 500 → `Server`; 200 thay vì 207 → `NotCalDav` |
| Discovery (`wiremock`) | Gốc domain → well-known → principal → home; nhập thẳng URL principal; thiếu `calendar-home-set` → `NotCalDav` |
| Fetch (`wiremock`) | 3 resource, 1 hỏng → 2 `resources` + 1 `skipped`; resource chỉ `VTODO` bị bỏ không vào `skipped`; ETag giữ dấu nháy |
| `sync.rs` | Mỗi dòng của bảng mục 6 |
| `secrets.rs` | `MemoryStore` set/get/delete; `account_key`; delete khi không có = Ok; fallback env không gọi `set` |
| `secrets.rs` (chỉ Windows) | `OsStore` với service test và mật khẩu giả: set → get → delete → get `None`; mục test được dọn |

### Tích hợp với Radicale local (OPS-1)

- `scripts/radicale-test.sh`: tạo thư mục tạm, `htpasswd` plain
  (`test:test`), chạy `radicale` ở `127.0.0.1:5232`, seed bằng `curl`:
  - `MKCOL`/`MKCALENDAR` lịch `work` (màu `#0969DAFF`) và `personal`, lịch
    `todos` chỉ `VTODO`.
  - `PUT` các fixture có sẵn của `dayflow-ical` (`apple-recurring.ics`,
    `apple-simple.ics`, `all-day.ics`, `floating.ics`, `duration.ics`), không
    tạo fixture mới chứa dữ liệu thật.
  - Pin phiên bản Radicale trong script (`pip install radicale==3.x.y`).
- `crates/dayflow-caldav/tests/radicale.rs`, mọi test `#[ignore]`, đọc URL từ
  env `DAYFLOW_TEST_RADICALE_URL`:
  - `discover` từ `http://127.0.0.1:5232/` ra đúng 2 lịch, màu `#0969DA`, có
    ctag; không có `todos`.
  - `fetch_events` cho tuần chứa một lần của chuỗi lặp (master bắt đầu từ
    trước) → có resource đó; tuần không có event → rỗng.
  - Sai mật khẩu → `Unauthorized`.
  - `PUT` thêm một event → ctag lịch đổi, ctag lịch kia không đổi.
  - Ghi nhận (không fail): `GET` lại resource đã `PUT`, so byte với fixture,
    in kết quả. Ghi kết luận vào DESIGN D3: đầu vào cho `safe-write`.
- CI: job mới `radicale` trên `ubuntu-latest`: `setup-python`, chạy script,
  `cargo test -p dayflow-caldav --test radicale -- --ignored`. Job Windows giữ
  nguyên.
- Chạy local: `scripts/radicale-test.sh` rồi lệnh trên (ghi vào `CLAUDE.md`).

### Thủ công trên Windows (owner)

1. `set DAYFLOW_PASSWORD=...` rồi `cargo run -p dayflow-caldav --example probe
   -- <url thật> <user>`: thấy đủ lịch (trừ lịch công việc), màu khớp iPhone,
   số event tuần này hợp lý.
2. Chạy `probe ... --watch 30`; sửa một event trên iPhone: lượt sau chỉ lịch
   đó được tải lại, các lịch khác in "ctag không đổi".
3. Đang `--watch`, tắt Wi-Fi: status `Offline`, số lịch và số event vẫn giữ;
   bật lại: lượt sau về `Synced`.
4. Đặt `DAYFLOW_PASSWORD` sai: status `AuthFailed`, `--watch` dừng tự làm mới,
   không panic, output và log không chứa mật khẩu.
5. `cargo run` (app chưa có UI mới), mở file log trong `%LOCALAPPDATA%\Dayflow\data\logs`: không có tiêu đề event,
   không có mật khẩu.
6. Credential Manager không có mục `Dayflow` nào do bản debug tạo ra.
7. App `dayflow` trông y như trước PRP này (không đổi UI).

## Tiêu chí hoàn thành

- [ ] `probe` liệt kê đúng lịch trên server thật của owner (owner xác nhận).
- [ ] Event lặp có master trước khoảng xem vẫn được tải (test Radicale).
- [ ] Refresh bỏ qua lịch có ctag không đổi (unit + `probe --watch`).
- [ ] Mất mạng giữ dữ liệu, sai mật khẩu báo rõ và dừng tự làm mới.
- [ ] Đọc mật khẩu từ Credential Manager chạy được (test Windows với mật khẩu
      giả); mật khẩu không xuất hiện trong log, lỗi, `Debug` (PRD R1).
- [ ] Không có thay đổi UI hay `app.rs` ngoài logging.
- [ ] Job CI `radicale` xanh; clippy + test Windows xanh.
- [ ] Không có URL server thật hay dữ liệu thật trong repo.
- [ ] `docs/DESIGN.md` D2/D3 và `CLAUDE.md` cập nhật.

## Rủi ro / câu hỏi mở

| Rủi ro | Xử lý |
|---|---|
| Server owner có reverse proxy trước Radicale (đổi path, redirect sang host khác) | Discovery theo chuẩn + redirect cùng origin; nếu proxy redirect khác host, owner nhập thẳng URL principal. `probe` sẽ lộ vấn đề sớm |
| Radicale chuẩn hoá lại `.ics` khi lưu | Test ghi nhận ở OPS-1; ảnh hưởng `safe-write`, không ảnh hưởng đọc |
| `keyring` 4.x mới tách crate, API có thể đổi | Bọc sau trait `SecretStore`; chỉ một file phụ thuộc crate |
| Lịch lớn (nhiều năm event lặp) làm `REPORT` chậm | Chỉ hỏi khoảng đang xem; đo bằng `probe`. Nếu chậm: `sync-token` ở P2 |
| ctag không có trên server khác | Coi như luôn đổi: vẫn đúng, chỉ tốn request |
| Chu kỳ 5 phút có hợp không? | Đề xuất 5 phút (hằng `REFRESH_INTERVAL`) + làm mới tay; owner chốt khi review. Chưa đưa vào config |
