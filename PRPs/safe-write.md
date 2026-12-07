# PRP: Safe write (ghi an toàn, không mất dữ liệu)

Status: implemented 2026-12-07, chờ owner chạy checklist thủ công trên lịch thử (owner chốt Q1–Q5 theo đề xuất). Đã rà lại theo code `week-view` (PR #22) ngày 2026-12-07, xem "Cập nhật sau week-view"
PRD ref: R3 (tạo/sửa/xoá: phần dữ liệu), R7 (sửa/xoá một lần), R8 (giữ nguyên dữ liệu lạ, ETag); mục tiêu 3 "không mất dữ liệu"
Features: ICS-3, ICS-4, ICS-5, DAV-4, DAV-5, CORE-2, REC-2, REC-3
Milestone: M3 (Sửa an toàn). Cỡ: ~3 tuần (cộng từ FEATURES: 13–17 ngày), 2 PR:
**A** (không mạng: `core::change`, `ical` edit/create/vtimezone, ICS-3/4 offline,
ICS-5, REC-2/3) rồi **B** (`caldav` write/save, `sync` upsert/remove, CORE-2,
DAV-4/5, ví dụ `edit`, test Radicale). A review độc lập được.

## Mục tiêu

Một tầng ghi mà mọi tính năng sau (form, kéo thả, nhân bản, Plan mode) đi qua,
với ba bảo đảm:

1. **Chỉ đổi đúng dòng cần đổi.** Mọi dòng khác của `.ics` (kể cả `X-APPLE-*`,
   `X-MOZ-*`, `VALARM ACTION:NONE`, `VTIMEZONE`, thứ tự, folding) giữ nguyên
   từng byte.
2. **Không ghi đè thay đổi từ thiết bị khác.** Mọi `PUT`/`DELETE` có
   `If-Match`; `412` thành lỗi xung đột riêng, không bao giờ tự ghi lại.
3. **Sửa một lần trong chuỗi lặp không đụng các lần khác.**

PRP này **không có UI**. Kiểm bằng unit test, test với Radicale local, và lệnh
debug `edit` (giống `probe`). Form, dialog xung đột, banner "Lưu thất bại" ở
`event-form`; kéo thả ở `planning-interactions`.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| ICS-3: patch writer trên `Document` (sửa master hoặc một lần) | Sửa "tất cả các lần", tạo chuỗi lặp (PRD: ngoài phạm vi) |
| ICS-4: test round-trip, gồm cả qua Radicale | Đưa `.ics` thật của owner vào repo (chỉ fixture ẩn danh) |
| ICS-5: tạo VEVENT mới + `VTIMEZONE` của PC; nhân bản một event (dùng cho INT-4/5/PLAN-2) | UI chọn múi giờ |
| DAV-4: `PUT` tạo/sửa, `DELETE`, `GET`, `MOVE` (đổi lịch), lỗi `Conflict` | Hàng đợi ghi offline (P2) |
| DAV-5: phát hiện xung đột, tải bản mới, so khác biệt (dữ liệu cho dialog) | Dialog xung đột (UI, `event-form`) |
| CORE-2: lớp "ghi đang chờ" đè lên cache, hoàn tác khi lỗi | Index theo ngày (xem Q3), cache đĩa |
| REC-2, REC-3: override `RECURRENCE-ID`, `EXDATE` | |
| Lệnh debug `edit` | |

## Bối cảnh

- `dayflow-ical`: `Document::parse`, `to_bytes` (node không sửa ra đúng byte
  gốc; node sửa được serialize lại + fold 75 octet); `Property::new`,
  `set_value` (đánh dấu dirty), `set_param`; `Component::property_mut`,
  `insert_property`, `remove_properties`, `components_named_mut`;
  `value::escape_text`, `parse_duration`; `resolve_tzid`.
- `dayflow-core`: `EventResource { href, etag, raw, master, overrides }`,
  `EventData.end_source` (`DtEnd`/`Duration`/`Implicit`) cho biết phải sửa
  dòng nào khi đổi giờ kết thúc.
- **Radicale 3.9.3 ghi lại file khi lưu** (DESIGN D3): `GET` sau `PUT` không
  trả đúng byte đã gửi (đổi thứ tự property). Vì vậy: luôn patch trên bản
  `GET`/`REPORT` mới nhất và dùng ETag server trả, không giả định bản đã gửi
  còn nguyên. Radicale từ chối 2 resource trùng `UID` trong một lịch (409).
- Dữ liệu thật đã thấy (memory dự án, file Work.ics của owner):
  `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT1H`,
  `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED`, `X-APPLE-STRUCTURED-LOCATION`,
  `X-MOZ-*`, `VALARM ACTION:NONE` (trigger 1976), `EXDATE` + override
  `RECURRENCE-ID`.
- Quyết định đã chốt: event mới dùng múi giờ PC (Q3 FEATURES); travel time là
  preset + tuỳ chỉnh, ghi `X-APPLE-TRAVEL-DURATION`, không tính bản đồ; ghi
  bằng patch, không regenerate.

### Cập nhật sau week-view (2026-12-07)

`week-view` (PR #22) đã merge. Những điểm của code thật ảnh hưởng PRP này (đã
sửa vào các mục bên dưới):

| # | Code hiện có | Ảnh hưởng tới `safe-write` |
|---|---|---|
| U1 | `dayflow-ical` chỉ còn là **dev-dependency** của app; app chỉ dùng `dayflow-core` + `dayflow-caldav` | App không tự parse/patch `.ics`. `dayflow-caldav::save` có thêm `prepare()` trả cả body lẫn `EventResource` đã parse lại (bản `after` cho CORE-2), mục 6–7. `CLAUDE.md` sửa câu "`app` may use `ical` directly" |
| U2 | Model **không lưu** `RANGE` của `RECURRENCE-ID`; `recur::expand` không cảnh báo (PRP week-view, "Lệch so với PRP") | `edit.rs` tự đọc param `RANGE` trên `Document`. PR A thêm `EventData.range_this_and_future: bool` (map.rs) để `expand` ghi warning và form biết trước mà khoá (mục 3, REC-2 bước 4) |
| U3 | Một lần cụ thể được định danh bằng `OccKey { href, recurrence_id: Option<EventTime> }` (`core::model`); popover và lưới dùng khoá này | `Target` dựng thẳng từ `OccKey`: `recurrence_id = None` → `Master`, `Some(rid)` → `Occurrence(rid)` (mục 2) |
| U4 | `SyncState.generation` là **một số chung**, tăng mỗi vòng refresh; `on_events` bỏ mọi kết quả khác generation hiện tại; cache `stale` bị `clear()` ở lần fetch kế | Fetch cũ hơn một vòng đã tự bị bỏ. Ca còn lại: fetch **cùng generation** bắt đầu trước khi ghi xong. `upsert`/`remove` nhớ generation lúc ghi; fetch cùng generation đó không ghi đè/hồi sinh (mục 7) |
| U5 | `ErrorKind` có 4 biến thể, `sync.rs` match **đầy đủ** ở `severity()` và `on_error` | Thêm `Conflict`, `Rejected` phải sửa hai match đó (coi như `Server`; thực tế không bao giờ tới vì `SyncState` không nhận lỗi ghi) |
| U6 | Zone PC: `app::localtz::LocalZone { tz, fallback }`, ghi đè bằng `[ui] timezone`; `fallback = true` → `UTC` | `WriteCtx.local_tz` lấy từ `LocalZone.tz`. Khi `fallback` thì không được tạo event / đổi giờ (sẽ ghi `TZID=UTC` sai), xem Q5. Spike S3 (tên zone trên Windows) **chưa chạy**: phải chạy trước checklist thủ công `edit --create` |
| U7 | Danh sách hiển thị dựng ở `app::display::build(m.sync.resources(), …)` (`app.rs`) | Chỗ nối `PendingWrites::overlay` là đây. Việc nối thuộc `event-form` (PRP này không có UI) |
| U8 | Fixture hiện có: `all-day`, `apple-recurring` (có `X-APPLE-STRUCTURED-LOCATION`, travel), `apple-simple`, `duration`, `exdate-comma`, `floating`, `lf-only`, `mozilla-tzid`, `multi-uid`, `quoted-param`, `utf8-fold`, `vtodo-only` | Thiếu fixture cho: alarm `PT9H` cả ngày kiểu Apple, `RELATED=END`, > 1 alarm thấy được, override `RANGE=THISANDFUTURE`. PR A thêm (tự viết, ẩn danh) |
| U9 | `scripts/radicale-test.sh` chỉ tạo lịch đọc-ghi, chưa có `rights` | Test "`PUT` vào lịch chỉ đọc → `Forbidden`" cần thêm file `rights` + một lịch chỉ đọc vào script (PR B) |

Không đổi: `send_dav` vẫn như PRP mô tả (chỉ `207`, `403 → Unauthorized`), nên
S1 (`send_write` riêng) vẫn đúng.

## Thiết kế

### 1. Module

```
dayflow-ical/src/
  map.rs         + EventData.range_this_and_future (U2)
  edit.rs        ICS-3, REC-2, REC-3: EventChange, Target, apply_change, delete_occurrence
  create.rs      ICS-5: new_event, duplicate
  vtimezone.rs   VTIMEZONE từ chrono-tz
dayflow-core/src/
  pending.rs     CORE-2: PendingWrites
  change.rs      EventChange + diff dùng chung (thuần, không phụ thuộc ical)
dayflow-caldav/src/
  write.rs       DAV-4: create, update, delete, get, move_to
  save.rs        luồng lưu: patch -> PUT -> GET; xung đột -> GET (DAV-5)
  sync.rs        + upsert / remove cho cache
dayflow-caldav/examples/edit.rs
```

`EventChange` đặt ở core (form và kéo thả dựng nó mà không cần biết ical);
`edit.rs` ở ical áp nó lên cây.

### 2. `EventChange`: chỉ chứa trường đã đổi

```rust
pub struct EventChange {
    pub summary: Option<String>,
    pub location: Option<Option<String>>,      // Some(None) = xoá
    pub description: Option<Option<String>>,
    pub timing: Option<Timing>,
    pub travel: Option<Option<TimeDelta>>,
    pub reminder: Option<Option<TimeDelta>>,   // trước giờ bắt đầu; None = không nhắc
}
pub enum Timing {
    Timed { start: DateTime<Utc>, end: DateTime<Utc> },
    AllDay { first: NaiveDate, last: NaiveDate },   // cả hai tính, DTEND = last + 1
}
pub enum Target { Master, Occurrence(EventTime) }   // EventTime = RECURRENCE-ID
impl From<&OccKey> for Target   // recurrence_id None → Master (U3)
```

`EventChange::diff(before: &EventData, after: &EditableFields, local_tz)` dựng
change từ form: trường nào bằng bản gốc thì `None`, nên **không đụng dòng
đó**. Đây là lý do sửa tiêu đề không làm đổi dòng `DTSTART`.

```rust
/// Giá trị form, đã parse và validate. Giờ theo múi PC, như owner thấy.
pub struct EditableFields {
    pub summary: String,
    pub location: String,          // "" = không có
    pub description: String,
    pub when: FormWhen,
    pub travel: Option<TimeDelta>,
    pub reminder: Option<TimeDelta>,   // chỉ dùng khi form không khoá ô nhắc nhở
}
pub enum FormWhen {
    Timed { start: NaiveDateTime, end: NaiveDateTime },   // giờ PC
    AllDay { first: NaiveDate, last: NaiveDate },         // cả hai tính
}
```

Quy tắc `diff`:

- **Thời gian so theo instant**, không so chuỗi hay `EventTime`: quy
  `FormWhen::Timed` về UTC bằng `local_tz` (luật gap/ambiguous như
  `EventTime::to_utc`), so với `before.start/end.to_utc(local_tz)`. Bằng nhau →
  `timing = None`, kể cả khi event gốc ghi theo zone khác (vd. `Europe/Berlin`)
  hoặc dạng `DURATION`. Cả ngày: so `first` với ngày `DTSTART`, `last` với
  `DTEND − 1 ngày` (DTEND của cả ngày là mở). Đổi kiểu (có giờ ↔ cả ngày) luôn
  là thay đổi.
- Chuỗi: so sau khi bỏ khoảng trắng đầu/cuối; `""` và "không có" là một.
- `reminder`: chỉ so khi event có ≤ 1 alarm **được hỗ trợ** (mục 3) và không
  có alarm không hỗ trợ; ngược lại `reminder = None` (form đã khoá ô).

### 3. ICS-3: patch writer (`edit.rs`)

`apply_change(doc: &mut Document, target: &Target, change: &EventChange, ctx: &WriteCtx) -> Result<(), EditError>`
với `WriteCtx { now: DateTime<Utc>, local_tz: Tz }`.

**Quy tắc cho từng trường** (chỉ khi trường có trong change):

| Trường | Ghi |
|---|---|
| `summary`, `location`, `description` | `set_value(escape_text(..))` nếu có dòng; thêm dòng mới nếu chưa có; `Some(None)` → `remove_properties`. Param cũ (vd. `LANGUAGE`) giữ nguyên. **Khi `location` có trong change** (địa điểm thật sự đổi hoặc bị xoá) → xoá cả `X-APPLE-STRUCTURED-LOCATION`, để iPhone không hiện bản đồ chỗ cũ. Địa điểm không đổi → dòng đó giữ nguyên byte. Đây là mặc định theo Q1; owner chọn khác thì sửa cả dòng này và bảng test |
| `timing` có giờ → có giờ | Giữ **dạng** của dòng cũ: `TZID=` → ghi giờ địa phương trong zone đó (`TzRef::Iana`/`Fixed`; `Unknown` → theo zone PC, đúng như lúc đọc); `Z` → UTC; floating → giờ PC. `DTEND` hay `DURATION` theo `end_source`; `Implicit` → thêm `DTEND` cùng dạng `DTSTART` |
| `timing` cả ngày ↔ có giờ | Thay cả param: sang cả ngày → `VALUE=DATE`, bỏ `TZID`; sang có giờ → `TZID=<zone PC>` + thêm `VTIMEZONE` của zone đó nếu file chưa có. `DURATION` cũ được thay bằng `DTEND` |
| `travel` | Có → `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT30M` (định dạng `PT#H#M`, bỏ phần 0) và `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED` (thêm hoặc sửa). `None` → xoá hai dòng đó. Các `X-APPLE-TRAVEL-*` khác giữ nguyên |
| `reminder` | Chỉ đụng `VALARM` người dùng thấy (`ACTION` ≠ `NONE`). Alarm **được hỗ trợ** = `AlarmTrigger::Relative { from_end: false, offset ≤ 0 }` (n phút trước hoặc đúng lúc bắt đầu). Đang có đúng 1 alarm được hỗ trợ → sửa `TRIGGER`; chưa có alarm nào → thêm `VALARM` (`ACTION:DISPLAY`, `DESCRIPTION:Reminder`, `TRIGGER:-PT15M`, `UID` mới); `None` → xoá alarm được hỗ trợ đó. Có > 1 alarm người dùng thấy → `EditError::MultipleAlarms`; có alarm không được hỗ trợ (trigger dương như `PT9H` của event cả ngày Apple, `RELATED=END`, `Absolute`) → `EditError::UnsupportedAlarm`. Hai lỗi này không bao giờ xảy ra từ form, vì form khoá ô nhắc nhở (`ReminderChoice::Locked`) khi gặp các ca đó. Alarm `ACTION:NONE` của Apple luôn giữ. **Event cả ngày**: offset tính từ 00:00 ngày bắt đầu, nên "1 ngày trước" = 00:00 hôm trước; form chỉ cho Không / Lúc bắt đầu / 1 ngày trước (`event-form` mục 3) |
| Luôn khi có thay đổi | `SEQUENCE` +1 (thêm `SEQUENCE:1` nếu thiếu); `DTSTAMP` và `LAST-MODIFIED` = `now` UTC (thêm nếu thiếu) |

Dòng được sửa/thêm dùng `LineEnding` của file (CRLF/LF). Dòng thêm mới chèn
**trước** component con đầu tiên của `VEVENT` (trước `VALARM`), để giống thứ tự
Apple/Thunderbird; vị trí không ảnh hưởng ngữ nghĩa.

**REC-2: sửa một lần** (`Target::Occurrence(rid)`):

1. Tìm `VEVENT` có `RECURRENCE-ID` trùng `rid` (so instant; so ngày với cả
   ngày). Có → patch nó như trên.
2. Chưa có → **nhân bản component master** (giữ nguyên byte các dòng, kể cả
   `VALARM` và `X-*`), bỏ `RRULE`, `RDATE`, `EXDATE`, `EXRULE`; thêm
   `RECURRENCE-ID` cùng dạng với `DTSTART` của master (`TZID` hoặc
   `VALUE=DATE`); đặt `DTSTART`/`DTEND` (hoặc `DURATION`) của lần đó; rồi áp
   change. Chèn sau `VEVENT` cuối cùng. Master **không đổi** byte nào.
3. `rid` không phải một lần hợp lệ của chuỗi (lệch sau khi iPhone sửa rule) →
   `EditError::OccurrenceGone` (luồng xung đột xử lý).
4. Resource có override mang `RECURRENCE-ID;RANGE=THISANDFUTURE` (iPhone sửa
   "các lần sau"): **đọc được, không ghi**. Mọi sửa/xoá một lần trên chuỗi đó
   → `EditError::UnsupportedRange`; app hiện "Chuỗi này được sửa theo kiểu
   'các lần sau' trên iPhone, hãy sửa trên iPhone." `edit.rs` đọc param
   `RANGE` trực tiếp trên `Document`. Model hiện chưa lưu `RANGE` (U2), nên
   PR A thêm `EventData.range_this_and_future` trong `map.rs`; `recur::expand`
   ghi warning khi gặp, không cố áp cho các lần sau; form dùng cờ này để khoá
   sửa trước khi owner gõ.

**REC-3: xoá một lần** (`delete_occurrence(doc, rid, ctx) -> DeleteOutcome`):

- Có master: thêm **một dòng `EXDATE` mới** cùng dạng `DTSTART` (không sửa
  dòng `EXDATE` cũ, để không đụng dòng nhiều giá trị); xoá override cùng `rid`
  nếu có; master `SEQUENCE` +1, `DTSTAMP`/`LAST-MODIFIED`.
- Không có master: xoá override; nếu không còn `VEVENT` nào →
  `DeleteOutcome::DeleteResource` (caller gửi `DELETE`).

Xoá event thường (không lặp) = `DELETE` cả resource, không qua patch.

### 4. ICS-5: tạo mới và nhân bản (`create.rs`, `vtimezone.rs`)

`new_event(input: NewEvent, ctx) -> NewResource { uid, file_name, body }`:

```
BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Dayflow//Dayflow <version>//EN
CALSCALE:GREGORIAN
BEGIN:VTIMEZONE … (chỉ khi có giờ)
BEGIN:VEVENT
UID:<UUID v4, chữ hoa>
DTSTAMP / CREATED / LAST-MODIFIED:<now>Z
SEQUENCE:0
DTSTART;TZID=Asia/Ho_Chi_Minh:20261210T090000   (hoặc ;VALUE=DATE)
DTEND;TZID=…
SUMMARY / LOCATION / DESCRIPTION (escape_text, bỏ nếu trống)
X-APPLE-TRAVEL-DURATION / -ADVISORY-BEHAVIOR (nếu có)
BEGIN:VALARM … (nếu có nhắc nhở)
END:VEVENT
END:VCALENDAR
```

- CRLF, fold 75 octet (dùng writer có sẵn). File name `<UID>.ics`, href =
  URL lịch + file name.
- `VTIMEZONE` sinh từ `chrono-tz`: quét các lần đổi offset trong
  [năm nay − 1, năm nay + 10], mỗi lần đổi thành một `STANDARD`/`DAYLIGHT`
  (`DTSTART`, `TZOFFSETFROM`, `TZOFFSETTO`, `TZNAME`); zone không có DST (như
  Asia/Ho_Chi_Minh) → một `STANDARD` từ 1970. Không dùng `RRULE` trong
  `VTIMEZONE` cho đơn giản; hợp lệ theo RFC.
- **Tên zone**: dùng đúng tên `localtz` trả (week-view mục 12). Trên Windows
  "SE Asia Standard Time" có thể ra `Asia/Bangkok` thay vì `Asia/Ho_Chi_Minh`:
  cùng offset nên giờ không sai, chỉ khác `TZID`. Spike S3 của `week-view` in
  tên zone trên máy owner và quyết định có thêm bảng ánh xạ không. Test
  `VTIMEZONE` chạy cho cả `Asia/Bangkok`, `Asia/Ho_Chi_Minh`, `Europe/Berlin`.
- `duplicate(source: &Document, from: &Target, timing: Timing, ctx) -> NewResource`
  (cho INT-4/5, PLAN-2): nhân bản component nguồn (master hoặc override, giữ
  byte các dòng như tiêu đề, địa điểm, `X-APPLE-STRUCTURED-LOCATION`, travel,
  ghi chú, alarm) vào một VCALENDAR mới cùng các `VTIMEZONE` nó dùng; bỏ
  `RRULE`/`RDATE`/`EXDATE`/`RECURRENCE-ID`; `UID` mới; `SEQUENCE:0`;
  `DTSTAMP`/`CREATED`/`LAST-MODIFIED` mới; `UID` và `X-WR-ALARMUID` của mỗi
  `VALARM` mới; bỏ `ORGANIZER`/`ATTENDEE` (owner không dùng mời họp, tránh
  iPhone coi bản copy là lời mời). Đặt giờ theo `timing`. Bản copy là event
  thường, không lặp.

### 5. DAV-4: ghi trên CalDAV (`write.rs`)

| Hàm | Request | Kết quả |
|---|---|---|
| `create(calendar, file_name, body)` | `PUT`, `If-None-Match: *`, `Content-Type: text/calendar; charset=utf-8` | `WriteOk { href, etag: Option }`; `412` → `Conflict` |
| `update(href, etag, body)` | `PUT`, `If-Match: <etag>` | như trên |
| `delete(href, etag)` | `DELETE`, `If-Match` | `404` → coi như đã xoá (Ok); `412` → `Conflict` |
| `get(href)` | `GET` | `(body, etag)`; `404` → `NotFound` |
| `move_to(href, etag, dest_calendar)` | `MOVE`, `Destination`, `Overwrite: F`, `If-Match` | đổi lịch của event (Q2) |

**Không dùng được `send_dav` hiện có** (`http.rs`): nó chỉ nhận `207`, luôn gửi
`Depth` + `Content-Type: application/xml`, và map `403` thành
`Error::Unauthorized`. Với đường ghi, `PUT` trả `201`/`204`, `DELETE` trả `204`,
và `403` thường là "lịch chỉ đọc" chứ không phải sai mật khẩu. Nếu đi qua
`send_dav`, một `PUT` vào lịch chỉ đọc sẽ thành `ErrorKind::Auth` → `SyncState`
dừng tự làm mới và hiện "Server từ chối mật khẩu". Vì vậy:

- **Tách phần redirect** của `send_dav` thành helper dùng chung
  (`send_following_redirects(method, url, headers, body)`: HTTPS only, tối đa
  5 lần, cùng origin), rồi viết **`send_write`** riêng dùng helper đó:
  không gửi `Depth`; `Content-Type: text/calendar; charset=utf-8` cho `PUT`;
  đặt `If-Match`/`If-None-Match`; đọc header `ETag`.
- **Map status của đường ghi** (khác đường đọc):

  | Status | Kết quả | `ErrorKind` |
  |---|---|---|
  | `200`, `201`, `204` | Ok | – |
  | `401` | `Error::Unauthorized` | `Auth` (đúng là sai mật khẩu) |
  | `403` | `Error::Forbidden` ("Lịch này chỉ đọc") | `Rejected` (mới), **không** `Auth` |
  | `404` | `NotFound` (riêng `DELETE`: Ok) | `Config` như cũ |
  | `412` | `Error::Conflict` | `Conflict` (mới) |
  | `400`, `409`, `415`, `422` | `Error::Rejected { status }` (vd. file hỏng, trùng UID) | `Rejected` |
  | `5xx` | `Error::Server { status }` | `Server` |

  `SyncState::on_error` không bao giờ nhận lỗi của đường ghi (app xử lý riêng),
  trừ `401` (app gọi để chuyển `AuthFailed`).
- Lỗi mới khác: `Error::NoEtag` (resource không có ETag: **từ chối ghi** thay
  vì ghi không điều kiện).
- Test wiremock cho **từng dòng** của bảng, cho cả `PUT` và `DELETE`, và
  redirect giữ `If-Match` + body. Làm ở bước 5, trước `save.rs`.
- Không log body, chỉ method + `redact_url` + status.
- **`MOVE` chưa có bằng chứng chạy trên Radicale 3.9.3.** Test Radicale cho
  `MOVE` (cùng `If-Match`, `Overwrite: F`) là việc **đầu tiên** của PR B. Không
  chạy → bỏ `move_to`, ô Lịch bị khoá khi sửa (phương án dự phòng ở Q2).
- (Tuỳ chọn, `event-form` E1) đọc `current-user-privilege-set` ở discovery để
  biết trước lịch chỉ đọc; không bắt buộc cho M3 vì `403 → Forbidden` đã đủ an toàn.

### 6. Luồng lưu và DAV-5 (`save.rs`)

```rust
pub async fn save(client, current: &EventResource, op: SaveOp, ctx) -> Result<Saved, SaveError>;
pub enum SaveOp { Edit { target, change }, DeleteOccurrence(EventTime), Delete,
                  Create { calendar, resource: NewResource }, Move { dest } }
pub enum SaveError { Conflict { fresh: Option<EventResource> /* None = đã bị xoá */ },
                     Edit(EditError), Dav(Error) }
```

1. Parse `current.raw` → `apply_change` (hoặc `delete_occurrence`) → body mới.
2. `update(href, current.etag, body)`.
3. Thành công → `get(href)` lấy **bản server đã chuẩn hoá** + ETag mới →
   `Saved { fresh }`. `GET` lỗi → `Saved { fresh: None }`, app đánh dấu lịch
   cần tải lại; lần sửa sau vẫn an toàn nhờ `If-Match` (sai ETag → `412` →
   luồng xung đột).
   **Thao tác kế tiếp trên cùng href** (hàng đợi ở mục 7, vd. kéo tiếp) khi
   bản trong cache không còn dùng được (`fresh = None`, hoặc resource không có
   ETag): `save()` **`GET` lại trước** rồi mới patch, không gửi với ETag cũ hay
   báo `NoEtag`. `GET` lại cũng lỗi → thao tác thất bại như lỗi mạng (hoàn tác,
   báo).
4. `412` → `get(href)` → `SaveError::Conflict { fresh }`. **Không bao giờ thử
   ghi lại tự động.**

**Dữ liệu cho dialog xung đột** (`dayflow-core::change`):
`conflict_rows(mine: &EventChange, base: &EventData, fresh: &EventData) -> Vec<ConflictRow { field, server, mine, differs }>`
cho các trường owner thấy (thời gian, địa điểm, tiêu đề, ghi chú, travel, nhắc
nhở). "Áp lại chỉnh sửa của tôi" = áp `mine` lên `fresh` *trong form* để owner
xem lại rồi bấm Lưu (lần lưu đó dùng ETag mới). Đúng copy design: "“Áp lại” đặt
chỉnh sửa của bạn lên bản mới nhất để bạn xem lại trước khi lưu."

### 7. CORE-2: ghi đang chờ (`dayflow-core::pending`)

```rust
pub struct PendingWrites { by_href: HashMap<Url, Pending> }
struct Pending { op: u64, before: Option<EventResource>, after: Option<EventResource> }
```

- `begin(op, before, after)`: hiện ngay `after` (cập nhật lạc quan; `after =
  None` cho xoá, `before = None` cho tạo). `after` là bản parse lại từ body vừa
  dựng, nên view hiện đúng thứ sẽ lên server. App không phụ thuộc
  `dayflow-ical` (U1), nên bản `after` do caldav dựng:
  `save::prepare(current, &op, ctx) -> Prepared { body, after: Option<EventResource> }`;
  `save()` gửi `Prepared` đó.
- `commit(op, fresh)` / `rollback(op)`: bỏ lớp chờ; `op` cũ bị bỏ qua.
- `overlay(base) -> impl Iterator<Item = &EventResource>`: view = cache của
  `SyncState` đè bởi lớp chờ. App đưa `overlay(m.sync.resources())` vào
  `display::build` thay cho `m.sync.resources()` (nối ở `event-form`, U7).
- **Một lần ghi đang bay cho mỗi href.** Thao tác thứ hai trên cùng event (vd.
  kéo tiếp khi lần trước chưa xong) xếp hàng và chạy sau khi lần đầu xong, dùng
  ETag mới. Hàng đợi tối đa 1 (thao tác mới thay thao tác đang đợi).
- **`SyncState` thêm `upsert(resource)` / `remove(href)`**, và một refresh
  khởi động **trước** lần ghi mà về **sau** không được ghi đè bản mới:
  - `upsert`: nhớ `generation` hiện tại cho href. `on_events` đã bỏ mọi
    kết quả khác generation hiện tại (U4), nên chỉ còn ca fetch **cùng
    generation** (bắt đầu trước khi ghi xong): giữ bản đã upsert. Fetch của
    generation sau thì server thắng.
  - `remove`: hiện `on_events` chỉ `insert`, nên một `Fetch` cũ sẽ **hồi sinh**
    event vừa xoá. Thêm **tombstone** theo href (cùng cơ chế generation):
    `Fetch` cũ trả về href đã có tombstone thì bỏ qua; tombstone hết hiệu lực
    sau khi một `Fetch` bắt đầu **sau** lần xoá hoàn tất cho lịch đó (khi đó
    server là nguồn đúng). Cũng áp dụng khi cache bị xoá do `stale`
    (`on_events` gọi `resources.clear()` rồi chèn lại kết quả fetch).
  - Xoá một lần (REC-3) là `upsert` master đã sửa, nên được bảo vệ như sửa.
  - Test: fetch cũ không ghi đè upsert; fetch cũ không hồi sinh event đã
    `remove`; fetch cũ không hồi sinh lần đã xoá (REC-3); fetch mới sau khi
    xoá xong thì dữ liệu server thắng.
- **Index theo ngày** (FEATURES ghi ở CORE-2): đề xuất bỏ, vì với vài trăm
  event dựng lại toàn bộ dưới 1 ms (đo ở `week-view`). Thêm khi đo thấy chậm
  (Q3).

### 8. Khi nào được ghi

App chỉ cho ghi khi `SyncStatus` là `Synced` hoặc `Loading` có dữ liệu; khi
`Offline`/`AuthFailed` nút tạo/sửa bị khoá (design "Mất kết nối": "Tạo và sửa
event tạm khoá đến khi kết nối lại."). Hàng đợi offline là P2.

### 9. Lệnh debug `edit` (`dayflow-caldav/examples/edit.rs`)

```
DAYFLOW_PASSWORD=... cargo run -p dayflow-caldav --example edit -- <url> <user> <href> \
    [--summary TEXT] [--move 2026-12-10T09:00] [--travel 30m|none] \
    [--occurrence <RECURRENCE-ID>] [--delete-occurrence <RID>] [--delete] [--dry-run]
cargo run -p dayflow-caldav --example edit -- <url> <user> --create <calendar-url> --summary TEXT --at ...
```

`--dry-run` in diff (dòng cũ/mới) mà không gửi. Owner chỉ chạy trên một lịch
thử (vd. tạo lịch "Dayflow test" trên server), **không** trên lịch thật cho tới
khi test xong.

## Các bước triển khai

**PR A (không mạng, ~1,5 tuần)**

0. Fixture mới (U8) + `EventData.range_this_and_future` và warning trong
   `recur::expand` (U2).
1. `change.rs` (core): `EventChange`, `Timing`, `EditableFields`, `diff`,
   `conflict_rows` + test.
2. `edit.rs` ICS-3 cho master (từng trường, alarm được/không được hỗ trợ) + test byte.
3. REC-2, REC-3 (kể cả `RANGE=THISANDFUTURE` → `UnsupportedRange`) + test.
4. `vtimezone.rs`, `create.rs` (ICS-5, `duplicate`) + test.

**PR B (CalDAV, ~1,5 tuần)**

5. Test Radicale cho `MOVE` trước tiên (quyết định giữ hay bỏ `move_to`);
   thêm `rights` + lịch chỉ đọc vào `scripts/radicale-test.sh` (U9).
6. Tách helper redirect, `send_write`, `write.rs` DAV-4 + lỗi mới + test
   wiremock từng status.
7. `sync.rs` `upsert`/`remove` + tombstone, chống ghi đè/hồi sinh bởi fetch
   cũ; `pending.rs` CORE-2.
8. `save.rs` (kể cả `GET` lại khi thiếu ETag) + test Radicale (ICS-4, DAV-5).
9. Ví dụ `edit`; owner chạy trên lịch thử, đối chiếu iPhone.
10. Cập nhật DESIGN (ADR D7 nếu cần: "patch thay vì regenerate, ETag bắt
    buộc, đường ghi map status riêng"), `CLAUDE.md` Status, PRP → done.

## Kiểm thử

### Unit (ICS-4 phần offline)

Mỗi fixture hiện có (`apple-simple`, `apple-recurring`, `utf8-fold`,
`lf-only`, `mozilla-tzid`, `duration`, `all-day`, `floating`, …) × mỗi loại
thay đổi. Kiểm bằng **diff theo dòng**: tập dòng bị đổi đúng bằng tập mong đợi.

| Ca | Dòng được đổi/thêm |
|---|---|
| Sửa tiêu đề | `SUMMARY`, `SEQUENCE`, `DTSTAMP`, `LAST-MODIFIED` |
| Dời giờ event có `TZID` | `DTSTART`, `DTEND` (vẫn `TZID` cũ, giờ địa phương đúng), + 3 dòng chung |
| Dời giờ event dùng `DURATION` | chỉ `DTSTART` (+ chung); đổi thời lượng → `DURATION` |
| Event `Z`, floating | giữ dạng `Z` / floating |
| Có giờ → cả ngày và ngược lại | `DTSTART`/`DTEND` đổi param; thêm `VTIMEZONE` khi cần |
| Thêm/sửa/xoá travel | đúng 2 dòng `X-APPLE-TRAVEL-*` |
| Sửa địa điểm (fixture có `X-APPLE-STRUCTURED-LOCATION`) | `LOCATION` + xoá `X-APPLE-STRUCTURED-LOCATION` (theo Q1) + chung; sửa tiêu đề thì dòng bản đồ giữ nguyên byte |
| Nhắc nhở | `TRIGGER` của alarm được hỗ trợ; alarm `ACTION:NONE` không đổi byte; alarm `PT9H`/`RELATED=END`/`Absolute` → `UnsupportedAlarm`, file không đổi |
| Chuỗi có override `RANGE=THISANDFUTURE` | mọi sửa/xoá một lần → `UnsupportedRange`, file không đổi |
| Ghi chú có xuống dòng, dấu phẩy, tiếng Việt dài | escape đúng, fold không cắt giữa ký tự UTF-8 |
| REC-2 tạo override | master giữ nguyên byte; override mới có `RECURRENCE-ID` cùng dạng `DTSTART`, không `RRULE`/`EXDATE`, còn `VALARM` và `X-*` |
| REC-2 sửa override có sẵn | chỉ dòng của override đó đổi |
| REC-3 | thêm 1 dòng `EXDATE`, xoá override nếu có, `EXDATE` cũ nhiều giá trị không đổi |
| Change rỗng | output = input từng byte (không tăng `SEQUENCE`) |

Thêm: parse lại output → `map_resource` → các trường khớp change; proptest
"áp change ngẫu nhiên rồi parse lại không lỗi, dòng không liên quan không
đổi"; `new_event`/`duplicate` parse lại đúng, UID mới, không còn `RRULE`,
`VTIMEZONE` hợp lệ cho Asia/Ho_Chi_Minh và Europe/Berlin (offset đúng hai bên
lần đổi DST, cả `Asia/Bangkok`); `diff` (cùng instant nhưng zone khác → không đổi;
cả ngày `last` tính cả); `PendingWrites` (begin/commit/rollback, op cũ bị bỏ, hàng đợi 1);
`SyncState` fetch cũ không ghi đè upsert; `conflict_rows`.

### Tích hợp với Radicale local (OPS-1, `#[ignore]`)

- Tạo → `GET` → parse đúng; tạo trùng file name → `Conflict`.
- Sửa với ETag đúng → OK, ETag mới khác; sửa với ETag cũ → `Conflict`
  (`fresh` là bản mới); xoá với ETag cũ → `Conflict`; xoá đã bị xoá → Ok.
- **Round-trip qua Radicale** (ICS-4): patch fixture Apple, `PUT`, `GET`, so
  **tập** dòng đã unfold (Radicale đổi thứ tự): mọi dòng `X-*`, `VALARM`,
  `VTIMEZONE` còn đủ.
- REC-2/REC-3 trên chuỗi seed: `REPORT` lại, REC-1 mở rộng ra đúng (một lần
  đổi giờ / biến mất, các lần khác giữ nguyên).
- `MOVE` sang lịch khác, `If-Match` sai → `Conflict` (chạy đầu tiên ở PR B).
- `PUT` vào lịch chỉ đọc (cấu hình `rights` của Radicale) → `Forbidden`, `SyncState` không chuyển `AuthFailed`.

### Với file thật của owner (không commit)

Test `#[ignore]` đọc `DAYFLOW_REAL_ICS=<thư mục>`: với mỗi file, sửa tiêu đề
và dời giờ trong bộ nhớ, kiểm diff dòng như bảng trên. Owner chạy trên máy với
`Work.ics` đã export; không gửi gì lên server.

### Thủ công (owner, lịch thử trên server thật)

- [ ] `edit --summary` một event tạo trên iPhone có travel time, địa điểm bản
      đồ, nhắc nhở → iPhone: tiêu đề mới, travel/bản đồ/nhắc nhở còn nguyên.
- [ ] `edit --occurrence … --move` một lần trong chuỗi → iPhone: chỉ lần đó đổi.
- [ ] `edit --delete-occurrence` → iPhone: chỉ lần đó mất.
- [ ] Sửa trên iPhone rồi `edit` với dữ liệu cũ → báo xung đột, không ghi.
- [ ] `edit --create` → event hiện trên iPhone đúng giờ, đúng múi giờ.

## Tiêu chí hoàn thành

- Mọi ca trong bảng unit đạt; test Radicale đạt trên CI (job Linux có sẵn).
- Owner chạy checklist thủ công trên lịch thử, iPhone hiện đúng.
- Không đường code nào gửi `PUT`/`DELETE` không có `If-Match`/`If-None-Match`.

## Rủi ro / câu hỏi mở

**Owner đã chốt 2026-12-07: Q1–Q5 đều theo cột "Đề xuất".**

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | iPhone hiểu sai override do Dayflow tạo (vd. thiếu dòng nào đó) | Override là bản sao master nên đủ dòng; kiểm thủ công trên iPhone là tiêu chí hoàn thành |
| R2 | Xoá `X-APPLE-STRUCTURED-LOCATION` khi đổi địa điểm làm mất bản đồ trên iPhone (đổi lại: không hiện bản đồ sai chỗ) | Mặc định theo Q1, chỉ xoá khi địa điểm thật sự đổi |
| R3 | `VTIMEZONE` tự sinh bị Radicale/iPhone từ chối | Test Radicale; zone owner (không DST) chỉ 1 `STANDARD`, rủi ro thấp |
| R4 | Radicale không trả ETag sau `PUT` | Luôn `GET` lại sau `PUT` (thêm 1 request, chấp nhận) |
| Q1 | **Owner chốt**: khi sửa địa điểm, xoá `X-APPLE-STRUCTURED-LOCATION` (mất bản đồ, iPhone chỉ hiện chữ) hay giữ (có thể lệch chữ/bản đồ)? | Xoá khi địa điểm đổi; giữ khi không đổi |
| Q2 | **Owner chốt**: đổi lịch cho event đã có (chọn lịch khác trong form) dùng `MOVE`, hay khoá ô Lịch khi sửa? Với một lần trong chuỗi luôn khoá | Dùng `MOVE` cho event thường nếu test Radicale (bước 5) chạy; không thì khoá ô Lịch khi sửa |
| Q3 | **Owner chốt**: bỏ "index theo ngày" khỏi CORE-2 cho tới khi đo thấy chậm? | Bỏ, ghi lại trong FEATURES |
| Q4 | **Owner chốt**: `SEQUENCE` tăng với **mọi** thay đổi (đơn giản, theo FEATURES) hay chỉ khi đổi giờ (đúng RFC hơn)? | Mọi thay đổi; không hại vì owner không dùng mời họp |
| Q5 | **Owner chốt** (mới, U6): khi app không xác định được múi giờ PC (`LocalZone.fallback`, đang hiện `UTC`), có cho tạo event / đổi giờ không? | Không: khoá tạo và đổi giờ, vẫn cho sửa tiêu đề/địa điểm/ghi chú; banner gợi ý đặt `[ui] timezone`. Phần UI làm ở `event-form` |

## Kết quả triển khai (2026-12-07)

Đã làm đủ PR A (bước 0–4) và PR B (bước 5–10) trên một branch. Test: workspace
xanh, clippy `-D warnings`, fmt; 12 test Radicale (`--ignored`) xanh trên
Radicale 3.9.3 local; ví dụ `edit` chạy thật (tạo → sửa + dời + travel → xoá) với Radicale.

**Phát hiện khi chạy thật**

- **Radicale 3.9.3 bỏ qua `If-Match` trên `MOVE`**: `MOVE` với ETag sai vẫn trả
  `201`. `MOVE` chạy được nên Q2 giữ nguyên (không khoá ô Lịch), nhưng
  `move_to` tự `GET` kiểm ETag trước khi gửi `MOVE`. Hậu quả của khe hở giữa
  `GET` và `MOVE` chỉ là chuyển bản mới hơn sang lịch khác, không ghi đè gì.
  Test `radicale_ignores_if_match_on_move` ghi lại hành vi này và sẽ đỏ nếu
  Radicale sửa, lúc đó bỏ được `GET` thừa.
- Radicale ghi lại file khi `PUT`: `GET` không trả đúng byte đã gửi; test ICS-4
  so theo **tập** dòng đã unfold (mọi `X-*`, `VALARM`, `VTIMEZONE` còn đủ).
- File `rights` của Radicale đọc **một lần lúc khởi động** và dùng khoá
  `permissions` (số nhiều). Lịch chỉ đọc `readonly` được nạp bằng user `seed`
  (không dùng trong test) vì user `test` bị khoá ghi ở đó.

**Lệch nhỏ so với plan (đã cập nhật ở các mục trên nếu liên quan)**

| Plan | Thực tế | Lý do |
|---|---|---|
| `conflict_rows(mine, base, fresh)` | thêm tham số `local_tz` | định dạng giờ cho dialog |
| `PendingWrites::commit(op, fresh)` | `commit(op) -> bool` | app tự `upsert`/`remove` vào `SyncState`; thêm `WriteQueue<T>` (một lần ghi mỗi href, hàng đợi 1) |
| `save(client, current, op, ctx)` | `prepare(current, &op, &ctx) -> Prepared` (thuần) + `CalDavClient::save(&Prepared)` + `save_op(current, &op, &ctx)` (gộp, `GET` lại khi thiếu ETag) | app cần `Prepared.after` cho lớp chờ trước khi gửi |
| `SaveOp::Create { calendar, resource: NewResource }` | `Create { calendar, event: NewEvent }`, thêm `Duplicate { calendar, from, timing }` | app không dùng `dayflow-ical` (U1); `duplicate` phục vụ INT-4/5, PLAN-2 |
| `WriteCtx` (ical) | caldav có `SaveCtx { now, local_tz }` | cùng lý do |
| `Error::Rejected` cho tên file lạ | `Rejected { status: 400 }` khi file name ngoài `[A-Za-z0-9._-]` | không cho tên file thoát khỏi collection |
| — | `NoEtag` kiểm ở `update`/`delete`/`move_to` (nhận `Option<&str>`) | không có đường nào gửi ghi không điều kiện |
| — | `send_write` từ chối URL khác origin của server | không gửi credentials sang host lạ |

**Giới hạn đã biết (để `event-form` / `planning-interactions` xử lý)**

- `apply_change` với `Target::Master` trên chuỗi lặp sửa cả `DTSTART` của chuỗi
  ("sửa tất cả các lần" nằm ngoài phạm vi): UI không được đưa ra lựa chọn đó,
  chỉ `Occurrence`.
- `EventChange::diff` chỉ nhận form khi ô nhắc nhở không bị khoá
  (`reminder_state` trả `Locked`); form dùng hàm này để khoá ô.
- Spike S3 (tên múi giờ Windows) **chưa chạy**: phải chạy trước checklist thủ
  công `edit --create` trên máy owner (`--tz` cho phép ép zone khi thử).
- Chưa nối `PendingWrites::overlay` vào `display::build` (việc của `event-form`, U7).

**Việc còn lại cho owner**: checklist "Thủ công" trên lịch thử; chạy
`DAYFLOW_REAL_ICS=<thư mục> cargo test -p dayflow-ical --test edit -- --ignored`
với `Work.ics` đã export.

### Review PR #24 (follow-ups)

- M1 fixed: when the read-back `GET` fails, `Saved.fresh` is the sent copy with `etag: None` (next `save_op` re-reads the ETag).
- M2 fixed: `Target::Master` on a series with `RRULE`/`RDATE` -> `EditError::WholeSeries`.
- `MOVE` `412` -> `Rejected { status: 412 }` (destination already has the file); `Prepared.source_calendar` is `pub`; `Unauthorized` message mentions 403 on reads.
- Deferred to `event-form`: unparseable `VALARM` should lock the reminder (`Locked(Unsupported)`; needs a skipped-alarm count in `EventData`); `VTIMEZONE` leading `STANDARD` observance for DST zones.
