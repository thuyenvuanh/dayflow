# PRP: ICS lossless (parser giữ nguyên dữ liệu + model mới)

Status: draft
PRD ref: R2, R6, R7 (đọc), R8; mục tiêu 3 "Không mất dữ liệu"; câu hỏi mở về crate `icalendar`
Features: ICS-0, ICS-1, ICS-2, CORE-1 (xem `docs/FEATURES.md`)
Milestone: M2 (Đọc). Cỡ: ~1 tuần, 1 PR.

## Mục tiêu

Đọc một resource `.ics` từ CalDAV thành:

1. **Cây lossless** (`dayflow-ical::Document`): ghi lại ra **giống hệt từng
   byte** nếu không sửa gì, kể cả line folding, thứ tự dòng, `X-*`, `VALARM`,
   `VTIMEZONE`, CRLF.
2. **Domain model** (`dayflow-core`): `EventResource` gồm master + các override
   (`RECURRENCE-ID`), giữ TZID gốc, travel time, alarms, rule lặp ở dạng thô.

Đây là nền cho mọi tính năng ghi (PRP `safe-write`, ICS-3). PRP này **chỉ đọc**,
cộng một API sửa tối thiểu trên cây để test việc ghi lại dòng đã sửa.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi (PRP khác) |
|---|---|
| ICS-0: spike crate `icalendar`, ADR D4 trong `docs/DESIGN.md` | Patch writer đầy đủ: `SEQUENCE`, `DTSTAMP`, `LAST-MODIFIED` (ICS-3, `safe-write`) |
| Tạo crate `dayflow-ical` | Tạo VEVENT mới, UID, `PRODID` (ICS-5) |
| ICS-1: parser/serializer lossless + API sửa tối thiểu | Mở rộng `RRULE`/`RDATE`/`EXDATE` thành các lần hiển thị (REC-1, `week-view`) |
| ICS-2: ánh xạ cây → domain | Gọi HTTP, nối vào `dayflow-caldav` (`caldav-read`) |
| CORE-1: model mới trong `dayflow-core` | Mọi thay đổi UI. App không dùng `Event` cũ nên không phải sửa UI |
| Fixture ẩn danh hoá + test round-trip đọc | Test round-trip "sửa tiêu đề rồi ghi" trên file thật (ICS-4) |

## Bối cảnh: dữ liệu thật đã quan sát

File export `Work.ics` của owner (iPhone tạo, Thunderbird và Radicale đã chạm
vào) có đủ các trường hợp khó. Parser phải xử lý được tất cả:

- Line ending `CRLF`, dòng dài fold ở 75 octet (`X-APPLE-STRUCTURED-LOCATION`
  fold 9 dòng; param chứa `=` và giá trị base64 dài).
- `VTIMEZONE` `TZID:Asia/Ho_Chi_Minh` chỉ có một `STANDARD`, `RDATE`.
- `DTSTART;TZID=Asia/Ho_Chi_Minh:20260907T090000`.
- Nhiều dòng `EXDATE;TZID=...` (mỗi dòng một giá trị; RFC cho phép nhiều giá
  trị cách bằng dấu phẩy trên một dòng, phải hỗ trợ cả hai).
- `RRULE:FREQ=WEEKLY;UNTIL=20261127T165959Z;BYDAY=MO,TU,WE,TH,FR`.
- Override cùng `UID` có `RECURRENCE-ID;TZID=...`. **Travel time
  `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT1H` chỉ nằm trên override**, master
  không có.
- `VALARM` thường (`TRIGGER:-PT15M`, `TRIGGER:PT0S`, `TRIGGER:-P1D`), có
  `ACKNOWLEDGED`, `X-WR-ALARMUID`; và `VALARM` giả của Apple:
  `ACTION:NONE` + `TRIGGER;VALUE=DATE-TIME:19760401T005545Z`.
- `LOCATION` có escape `\n`.
- `X-MOZ-SNOOZE-TIME-1790820000000000`, `X-MOZ-GENERATION`, `X-MOZ-LASTACK`.
- `X-WR-CALNAME;VALUE=TEXT:Work` ở cấp `VCALENDAR`.

Lưu ý: file export gộp nhiều UID. Trên CalDAV, **mỗi resource chỉ có một UID**
(RFC 4791 §4.1), có thể gồm master + nhiều override.

## Thiết kế

### 1. ICS-0: spike và ADR D4

Mục đích: trả lời câu hỏi mở trong PRD §7 bằng một test, không bằng cảm tính.

Spike (branch tạm, không merge code spike): viết một test nhỏ dùng
`icalendar` (bản mới nhất, feature `parser`) đọc fixture
`apple-recurring.ics` (xem mục Kiểm thử) rồi `to_string()` lại. Ghi kết quả cho
4 tiêu chí:

| # | Tiêu chí | Đạt khi |
|---|---|---|
| C1 | Byte-identical khi không sửa | Output == input |
| C2 | Giữ thứ tự property và property trùng tên (`EXDATE` nhiều dòng, `X-MOZ-SNOOZE-*`) | Thứ tự và số dòng giữ nguyên |
| C3 | Giữ param lạ và giá trị dài (`X-APPLE-STRUCTURED-LOCATION`) | Giữ nguyên sau unfold |
| C4 | Giữ component lạ/lồng (`VALARM` x2, `VTIMEZONE`) | Giữ nguyên |

Quy tắc quyết định:

- Đạt **C1–C4** → dùng `icalendar` cho cây, chỉ viết lớp mapping.
- Không đạt C1 (dự đoán: crate fold lại dòng và lưu property theo map) →
  **tự viết parser lossless** trong `dayflow-ical` (mục 3). Grammar content line
  của RFC 5545 nhỏ, ~300–400 dòng Rust, không cần dependency parser.

Ghi kết quả vào `docs/DESIGN.md` thành **D4. iCalendar: parser lossless tự
viết** (hoặc dùng crate), dạng ADR ngắn như D1: bối cảnh, phương án, bảng kết
quả C1–C4, quyết định, đánh đổi. Sửa dòng cuối D3 ("Parse/ghi iCalendar bằng
crate `icalendar` (dự kiến)") để trỏ sang D4. Dùng skill
`engineering:architecture` khi viết ADR.

Phần còn lại của PRP viết theo nhánh **tự viết** (khả năng cao). Nếu spike cho
kết quả ngược lại, cập nhật PRP trong cùng PR trước khi code tiếp.

### 2. Crate và chiều phụ thuộc

Crate mới `crates/dayflow-ical` (lib), `description = "Lossless iCalendar
(RFC 5545) parsing and mapping for Dayflow"`.

```
dayflow-app ──► dayflow-caldav ──► dayflow-ical ──► dayflow-core
     └───────────────────────────────►┘ (app dùng ical khi sửa, ở safe-write)
```

- `dayflow-ical` phụ thuộc: `dayflow-core`, `chrono`, `chrono-tz`, `thiserror`.
  Dev: `proptest`.
- `dayflow-core` thêm `chrono-tz` (cho `TzRef`, xem mục 4).
- Thêm vào `[workspace.dependencies]`: `dayflow-ical = { path = ... }`,
  `chrono-tz = "0.10"` (kiểm tra bản mới nhất trên crates.io khi code),
  `proptest = "1"`.
- PRP này **chưa** thêm `dayflow-ical` vào `dayflow-caldav` (việc của
  `caldav-read`), chỉ ghi chiều phụ thuộc vào `CLAUDE.md`.

Module:

```
crates/dayflow-ical/src/
  lib.rs        // re-exports, crate docs
  document.rs   // Document, Component, Node, Property, Param (ICS-1)
  parse.rs      // bytes -> Document
  write.rs      // Document -> bytes, folding
  value.rs      // TEXT escape/unescape, DATE/DATE-TIME, DURATION parsing
  map.rs        // Document -> EventResource (ICS-2)
  tz.rs         // TZID -> TzRef
crates/dayflow-ical/tests/
  round_trip.rs, mapping.rs
  fixtures/*.ics
```

### 3. ICS-1: cây lossless

Nguyên tắc: **mỗi node giữ byte gốc của nó**. Node chưa sửa ghi ra đúng byte
gốc; node đã sửa (`dirty`) mới được serialize lại.

Phác thảo kiểu (tên có thể chỉnh, hành vi thì không):

```rust
pub struct Document {
    prefix: Vec<u8>,          // BOM / anything before BEGIN:VCALENDAR (usually empty)
    pub root: Component,      // VCALENDAR
    suffix: Vec<u8>,          // anything after END:VCALENDAR, incl. its line ending
    line_ending: LineEnding,  // detected from the first line; used for dirty nodes
}

pub enum LineEnding { CrLf, Lf }

pub struct Component {
    pub name: String,         // upper-cased, e.g. "VEVENT"
    begin_raw: Vec<u8>,       // "BEGIN:VEVENT\r\n" exactly as read
    pub children: Vec<Node>,  // in original order
    end_raw: Vec<u8>,
}

pub enum Node {
    Property(Property),
    Component(Component),
    Raw(Vec<u8>),             // blank or unparseable line: kept verbatim, never interpreted
}

pub struct Property {
    pub name: String,         // upper-cased for lookup; original case lives in raw
    pub params: Vec<Param>,   // in original order, duplicates allowed
    pub value: String,        // unfolded, still escaped (TEXT unescape is in value.rs)
    raw: Option<Vec<u8>>,     // original physical lines incl. folds + line endings; None = dirty
}

pub struct Param { pub name: String, pub values: Vec<String> } // values unquoted
```

Parse (`Document::parse(bytes: &[u8]) -> Result<Document, ParseError>`):

1. Tách physical line theo `\n` (giữ `\r` nếu có, tức giữ nguyên line ending
   từng dòng). Dòng bắt đầu bằng space hoặc tab là continuation của dòng trước.
   Gom thành logical line, giữ `raw` = toàn bộ byte của các physical line đó.
2. **Unfold ở mức byte rồi mới validate UTF-8** cho logical line: producer kém có
   thể fold giữa ký tự nhiều byte, nên `raw` lưu `Vec<u8>`, không phải `String`.
   Logical line không phải UTF-8 hợp lệ → giữ thành `Node::Raw`.
3. Tách content line: `name *(";" param) ":" value`. Param value có thể nằm
   trong dấu nháy kép và chứa `:` `;` `,`. Dấu `:` đầu tiên **ngoài nháy** là chỗ
   bắt đầu value. Value của param tách bằng `,` ngoài nháy.
4. `BEGIN:X` mở component, `END:X` đóng (so sánh không phân biệt hoa thường).
   Dòng không parse được → `Node::Raw`, không lỗi.
5. Lỗi (`ParseError`, `thiserror`) chỉ khi cấu trúc hỏng: không có
   `BEGIN:VCALENDAR`, `END` không khớp `BEGIN`, thiếu `END`, có nhiều hơn một
   `VCALENDAR`. Lỗi kèm số dòng.

Write (`Document::to_bytes(&self) -> Vec<u8>`, `impl Display` không cần):

- Node có `raw` → ghi `raw`.
- Node dirty → serialize `NAME;PARAM=v1,v2:value`, quote param value khi chứa
  `:` `;` `,`; fold ở **75 octet**, không cắt giữa ký tự UTF-8, continuation bắt
  đầu bằng một space; line ending theo `Document.line_ending`.

API sửa tối thiểu (để test và để ICS-3 dùng tiếp):

```rust
impl Component {
    pub fn components(&self) -> impl Iterator<Item = &Component>;
    pub fn components_mut(&mut self) -> impl Iterator<Item = &mut Component>;
    pub fn property(&self, name: &str) -> Option<&Property>;        // first match
    pub fn properties<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Property>;
    pub fn property_mut(&mut self, name: &str) -> Option<&mut Property>;
    pub fn insert_property(&mut self, prop: Property);  // before first child component, else at end
    pub fn remove_properties(&mut self, name: &str) -> usize;
}
impl Property {
    pub fn new(name: &str, value: &str) -> Self;        // dirty
    pub fn param(&self, name: &str) -> Option<&str>;    // first value
    pub fn set_value(&mut self, value: String);         // marks dirty
    pub fn set_param(&mut self, name: &str, value: &str); // marks dirty
}
```

Bất biến bắt buộc (test bằng proptest, mục Kiểm thử):
`Document::parse(x)?.to_bytes() == x` với **mọi** input parse thành công.

### 4. CORE-1: model mới trong `dayflow-core`

Thay `Event` và `EventTime` trong `model.rs`. Giữ `Calendar` (không đổi).
Kiểu mới không cần `Serialize` (cache đĩa là P2); bỏ derive serde trên chúng
nếu vướng `chrono-tz`.

```rust
/// Where a TZID resolved to. Resolved once while mapping, so core never needs the .ics.
pub enum TzRef {
    Iana(chrono_tz::Tz),
    Fixed(chrono::FixedOffset),   // from a VTIMEZONE with a single fixed offset
    Unknown,                      // treated as floating (local time of the PC), with a warning
}

pub enum EventTime {
    Date(NaiveDate),                                       // VALUE=DATE (all-day)
    Floating(NaiveDateTime),                               // no Z, no TZID
    Utc(DateTime<Utc>),                                    // ...Z
    Zoned { local: NaiveDateTime, tzid: String, tz: TzRef }, // TZID=..., tzid kept verbatim
}
impl EventTime {
    pub fn is_all_day(&self) -> bool;
    /// Instant for timed values; `None` for `Date`. Floating/Unknown use `local_tz`.
    pub fn to_utc(&self, local_tz: &chrono_tz::Tz) -> Option<DateTime<Utc>>;
}

pub enum EndSource { DtEnd, Duration, Implicit }  // which property the writer must patch later

pub struct Alarm { pub trigger: AlarmTrigger, pub action: AlarmAction }
pub enum AlarmTrigger { Relative { offset: TimeDelta, from_end: bool }, Absolute(DateTime<Utc>) }
pub enum AlarmAction { Display, Audio, Email, None, Other(String) }
impl Alarm { pub fn is_user_visible(&self) -> bool } // false for Action::None (Apple's dummy alarm)

/// One VEVENT: the master or one override.
pub struct EventData {
    pub recurrence_id: Option<EventTime>,  // None = master
    pub summary: String,                   // "" when missing
    pub description: Option<String>,       // TEXT-unescaped
    pub location: Option<String>,          // TEXT-unescaped
    pub start: EventTime,
    pub end: EventTime,                    // always resolved, see mapping rules
    pub end_source: EndSource,
    pub travel_time: Option<TimeDelta>,    // X-APPLE-TRAVEL-DURATION
    pub alarms: Vec<Alarm>,
    pub rrule: Option<String>,             // raw value, expanded by REC-1
    pub rdates: Vec<EventTime>,
    pub exdates: Vec<EventTime>,
    pub sequence: u32,
    pub cancelled: bool,                   // STATUS:CANCELLED
}

/// One CalDAV resource (.ics file) = one UID.
pub struct EventResource {
    pub calendar: Url,          // calendar collection URL
    pub href: Url,
    pub etag: Option<String>,
    pub uid: String,
    pub master: Option<EventData>,   // None: overrides only (allowed by RFC)
    pub overrides: Vec<EventData>,
    pub raw: String,                 // original body; safe-write re-parses it to patch
    pub warnings: Vec<String>,       // non-fatal mapping issues, for logs
}

/// One displayed instance. Produced by REC-1; this PRP only defines it
/// and builds it for non-recurring events.
pub struct Occurrence {
    pub href: Url,
    pub recurrence_id: Option<EventTime>,
    pub start: EventTime,
    pub end: EventTime,
    pub is_override: bool,
}
impl EventResource {
    pub fn is_recurring(&self) -> bool;                   // master has rrule or rdates
    pub fn single_occurrence(&self) -> Option<Occurrence>; // only when !is_recurring()
}
```

Vì sao `raw: String` thay vì giữ `Document`: `core` không được phụ thuộc
`ical`. Parse lại khi ghi rất rẻ (file vài KB), và đảm bảo ghi dựa trên đúng
bản đã nhận cùng ETag.

Cập nhật `lib.rs` re-export. Xoá `Event` cũ và test `all_day_detection` cũ, thay
bằng test cho kiểu mới.

### 5. ICS-2: ánh xạ cây → domain

API:

```rust
pub fn map_resource(
    doc: &Document, raw: &str, calendar: Url, href: Url, etag: Option<String>,
) -> Result<Option<EventResource>, MapError>;   // Ok(None): no VEVENT (e.g. VTODO only)

pub fn parse_resource(raw: &str, calendar: Url, href: Url, etag: Option<String>)
    -> Result<Option<EventResource>, IcalError>; // parse + map, used by caldav-read
```

Quy tắc:

| Trường | Quy tắc |
|---|---|
| UID | Tất cả `VEVENT` phải cùng UID, khác → `MapError::MultipleUids`. Thiếu UID → `MapError::MissingUid` |
| Master/override | `VEVENT` không có `RECURRENCE-ID` = master (tối đa 1, thừa → `MapError::DuplicateMaster`); còn lại là override |
| Kế thừa | Override **không** kế thừa gì từ master (RFC 5545: override là bản thay thế đầy đủ). Travel time, alarms, location của override chỉ lấy từ chính nó |
| `SUMMARY` / `LOCATION` / `DESCRIPTION` | Unescape TEXT: `\n` `\N` → newline, `\\` `\;` `\,` |
| `DTSTART` thiếu | `MapError::MissingDtStart` (cho VEVENT đó) |
| Kiểu thời gian | `VALUE=DATE` hoặc 8 chữ số → `Date`; kết thúc `Z` → `Utc`; có `TZID` → `Zoned`; còn lại → `Floating` |
| `DTEND` | Có → dùng, `EndSource::DtEnd` |
| `DURATION` | Không có `DTEND` mà có `DURATION` → `start + duration`, `EndSource::Duration`. Với `Date`, duration tính theo ngày |
| Không có cả hai | `Date` → +1 ngày; có giờ → bằng `start`. `EndSource::Implicit` |
| `end < start` | Warning; coi như `Implicit` |
| `X-APPLE-TRAVEL-DURATION` | Parse DURATION (có hoặc không `VALUE=DURATION`). Lỗi parse → warning, `None` |
| `VALARM` | `TRIGGER` mặc định relative so với start; `RELATED=END` → `from_end`; `VALUE=DATE-TIME` → `Absolute`. `ACTION` map như enum. VALARM lỗi → bỏ qua kèm warning (vẫn nằm nguyên trong `raw`) |
| `RRULE` | Giữ nguyên chuỗi value |
| `EXDATE` / `RDATE` | Gom mọi dòng, tách value theo `,`, mỗi value dùng TZID/VALUE của dòng đó. `RDATE;VALUE=PERIOD` → warning, bỏ qua |
| `SEQUENCE` | u32, thiếu hoặc lỗi → 0 |
| `STATUS` | `CANCELLED` → `cancelled = true` |

Thời lượng `DURATION` (value.rs): hỗ trợ `[+-]P[nW]` và `[+-]P[nD][T[nH][nM][nS]]`,
trả `TimeDelta`. Ví dụ phải test: `PT1H`, `PT1H30M`, `-PT15M`, `PT0S`, `-P1D`,
`P1W`, `P1DT2H`.

Phân giải TZID (`tz.rs`), theo thứ tự:

1. Tên IANA chính xác trong `chrono-tz` (`Asia/Ho_Chi_Minh`).
2. Bỏ tiền tố kiểu `/mozilla.org/20070129_1/` hoặc `/citadel.org/.../` rồi thử
   lại phần IANA ở đuôi.
3. `VTIMEZONE` cùng TZID trong document chỉ có offset cố định (chỉ `STANDARD`,
   hoặc các sub-component cùng `TZOFFSETTO`) → `TzRef::Fixed`.
4. Còn lại → `TzRef::Unknown` + warning. Tên múi giờ kiểu Windows (`SE Asia
   Standard Time`) chưa hỗ trợ ở PRP này.

DST khi đổi `Zoned` → UTC: giờ trùng lặp (ambiguous) lấy bản sớm hơn; giờ
không tồn tại (gap) dùng offset trước gap (RFC 5545 §3.3.5).

## Các bước triển khai

Mỗi bước là một commit, chạy `cargo fmt`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test --workspace` trước khi commit.

1. **ICS-0 spike**: test tạm với `icalendar` trên fixture; ghi bảng C1–C4. Viết
   ADR D4 vào `docs/DESIGN.md`, sửa D3. Commit chỉ docs (code spike không giữ).
2. **Crate rỗng**: tạo `crates/dayflow-ical`, thêm workspace deps, `lint`
   theo workspace. Fixtures (mục Kiểm thử) vào `tests/fixtures/`.
3. **ICS-1 parse + write** với `raw`, test round-trip byte cho mọi fixture,
   proptest bất biến round-trip.
4. **ICS-1 API sửa** + folding cho node dirty, test folding.
5. **value.rs**: TEXT escape/unescape, DATE/DATE-TIME, DURATION; unit test.
6. **CORE-1**: model mới trong `dayflow-core`, xoá `Event` cũ, test `to_utc`,
   `is_user_visible`, `single_occurrence`.
7. **tz.rs + map.rs (ICS-2)**: test mapping theo bảng trên với fixtures.
8. **Docs**: cập nhật `CLAUDE.md` (Layout thêm `dayflow-ical`, chiều phụ thuộc
   `app -> caldav -> ical -> core`, mục Status), `Status: done` cho PRP này khi
   merge. Chạy skill `engineering:code-review` trên diff trước khi mở PR.

## Kiểm thử

Không có IO mạng ở PRP này, nên toàn bộ là unit test và test với fixture; chạy
trên CI Windows sẵn có.

### Fixtures (`crates/dayflow-ical/tests/fixtures/`)

Repo public: **không commit dữ liệu thật**. Tạo fixture bằng tay theo cấu
trúc của file thật, thay mọi giá trị riêng tư:

| Fixture | Nội dung |
|---|---|
| `apple-recurring.ics` | Một UID: master `RRULE` weekly + 5 `EXDATE` (mỗi dòng một giá trị) + override `RECURRENCE-ID` có `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT1H`, `VALARM ACTION:NONE` 1976, `X-APPLE-STRUCTURED-LOCATION` dài (fold ≥ 5 dòng), `X-MOZ-*`, `LOCATION` có `\n`, `VTIMEZONE Asia/Ho_Chi_Minh` một `STANDARD`. CRLF |
| `apple-simple.ics` | Event thường, 2 `VALARM` (`PT0S`, `-P1D`) |
| `all-day.ics` | `DTSTART;VALUE=DATE`, không `DTEND` |
| `duration.ics` | `DTSTART` UTC (`Z`) + `DURATION:PT1H30M` |
| `floating.ics` | Giờ không `Z`, không `TZID` |
| `exdate-comma.ics` | Một dòng `EXDATE` nhiều giá trị cách dấu phẩy |
| `mozilla-tzid.ics` | `TZID=/mozilla.org/20070129_1/Asia/Ho_Chi_Minh` |
| `lf-only.ics` | Line ending `LF`, không có newline cuối file |
| `utf8-fold.ics` | Tiêu đề tiếng Việt có dấu, fold giữa ký tự nhiều byte |
| `quoted-param.ics` | Param có nháy kép chứa `:` và `;` |
| `multi-uid.ics` | 2 UID khác nhau (export) → `MultipleUids` |
| `vtodo-only.ics` | Chỉ có `VTODO` → `Ok(None)` |

Quy tắc ẩn danh hoá: địa chỉ, tên địa điểm, toạ độ, `X-APPLE-MAPKIT-HANDLE`
(thay bằng base64 ngẫu nhiên cùng độ dài để vẫn fold đúng), tiêu đề, ghi chú
→ giá trị giả. UID có thể giữ dạng UUID nhưng sinh mới. Owner có thể tự chạy
test với file thật đặt ngoài repo qua biến môi trường
`DAYFLOW_REAL_ICS_DIR` (test `#[ignore]`, bỏ qua nếu biến không có).

### Ca test chính

| Khu vực | Loại | Ca test |
|---|---|---|
| Round-trip byte | Fixture | Mọi fixture: `parse(x).to_bytes() == x` |
| Round-trip byte | proptest | Sinh document hợp lệ ngẫu nhiên (tên `X-*`, param có/không nháy, value UTF-8, fold ngẫu nhiên, CRLF/LF, dòng trống) → bất biến round-trip |
| Unfold | Unit | Continuation bằng space và tab; fold giữa ký tự UTF-8; value giống hệt bản chưa fold |
| Content line | Unit | Param nhiều giá trị; nháy chứa `:` `;` `,`; tên property chữ thường giữ nguyên trong raw |
| Lỗi cấu trúc | Unit | Thiếu `BEGIN:VCALENDAR`, `END` không khớp, thiếu `END` → `ParseError` có số dòng; dòng rác giữa component → `Node::Raw`, không lỗi |
| Sửa tối thiểu | Unit | `set_value` trên `SUMMARY` của override trong `apple-recurring.ics`: chỉ dòng đó khác, mọi dòng khác giống hệt byte (so từng dòng); value > 75 octet fold đúng, không cắt UTF-8; `insert_property` đặt trước `VALARM` đầu tiên |
| DURATION | Unit | Danh sách ở mục 5 + input lỗi |
| TEXT | Unit | unescape/escape đối xứng |
| Mapping | Fixture | `apple-recurring.ics`: master có rrule, 5 exdates, travel `None`; override có travel 1h, 2 alarm trong đó 1 `is_user_visible() == false`; location có newline |
| Mapping | Fixture | all-day: end = start + 1 ngày, `Implicit`; duration: `EndSource::Duration`; floating: `Floating` |
| TZ | Unit | IANA, tiền tố mozilla, VTIMEZONE fixed, không biết → `Unknown` + warning; DST gap/ambiguous với `Europe/Berlin` |
| Model | Unit | `to_utc` từng biến thể; `single_occurrence` `None` cho event lặp |

Mục tiêu: mọi nhánh của `parse.rs`, `write.rs`, `map.rs` có ít nhất một test;
không cần đo coverage bằng công cụ.

### Thủ công

Không có (chưa có UI). Kiểm tra trên Windows qua CI `windows-latest`.

## Tiêu chí hoàn thành

- [ ] ADR D4 trong `docs/DESIGN.md` có bảng kết quả spike C1–C4.
- [ ] Mọi fixture round-trip byte-identical; proptest qua với ≥ 256 case.
- [ ] Sửa `SUMMARY` chỉ làm khác đúng dòng đó.
- [ ] Travel time đọc đúng trên override của chuỗi lặp (PRD R6, tiêu chí 2).
- [ ] `cargo clippy ... -D warnings` và `cargo test --workspace` xanh trên CI.
- [ ] Không `unwrap()`/`expect()` trên dữ liệu đầu vào; parser không panic với
      input bất kỳ (proptest với byte ngẫu nhiên: chỉ cần không panic).
- [ ] Không có dữ liệu thật hay URL server trong repo.
- [ ] `CLAUDE.md` cập nhật Layout và Status.

## Rủi ro / câu hỏi mở

| Rủi ro | Xử lý |
|---|---|
| Spike cho thấy `icalendar` đạt C1–C4 | Ít khả năng. Nếu có, cập nhật mục 3 của PRP sang dùng crate, giữ nguyên mapping và test |
| Radicale chuẩn hoá lại file (đổi fold, thứ tự) khi lưu | Không ảnh hưởng PRP này: ta chỉ cam kết giữ nguyên **những gì nhận được**. Ghi nhận ở `caldav-read` khi test với Radicale local |
| TZID kiểu Windows/Outlook | Ngoài phạm vi; `Unknown` + warning. Thêm bảng map nếu gặp thực tế |
| `chrono-tz` làm binary to hơn (~ vài trăm KB) | Chấp nhận; cần cho DST đúng ở REC-1 |
| `raw: String` nhân đôi bộ nhớ | Vài KB mỗi event, vài trăm event: không đáng kể |

Câu hỏi cho owner (không chặn):

1. Owner có muốn chạy test với file `.ics` thật trên máy mình (biến
   `DAYFLOW_REAL_ICS_DIR`) không, hay fixture ẩn danh là đủ?
