# PRP: Safe write (ghi an toàn, không mất dữ liệu)

Status: draft (chờ owner duyệt)
PRD ref: R3 (tạo/sửa/xoá: phần dữ liệu), R7 (sửa/xoá một lần), R8 (giữ nguyên dữ liệu lạ, ETag); mục tiêu 3 "không mất dữ liệu"
Features: ICS-3, ICS-4, ICS-5, DAV-4, DAV-5, CORE-2, REC-2, REC-3
Milestone: M3 (Sửa an toàn). Cỡ: ~1–1,5 tuần, 1 PR.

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

## Thiết kế

### 1. Module

```
dayflow-ical/src/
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
```

`EventChange::diff(before: &EventData, after: &EditableFields)` dựng change
từ form: trường nào bằng bản gốc thì `None`, nên **không đụng dòng đó**. Đây là
lý do sửa tiêu đề không làm đổi dòng `DTSTART`.

### 3. ICS-3: patch writer (`edit.rs`)

`apply_change(doc: &mut Document, target: &Target, change: &EventChange, ctx: &WriteCtx) -> Result<(), EditError>`
với `WriteCtx { now: DateTime<Utc>, local_tz: Tz }`.

**Quy tắc cho từng trường** (chỉ khi trường có trong change):

| Trường | Ghi |
|---|---|
| `summary`, `location`, `description` | `set_value(escape_text(..))` nếu có dòng; thêm dòng mới nếu chưa có; `Some(None)` → `remove_properties`. Param cũ (vd. `LANGUAGE`) giữ nguyên. Sửa `LOCATION` **không** xoá `X-APPLE-STRUCTURED-LOCATION` (xem R2) |
| `timing` có giờ → có giờ | Giữ **dạng** của dòng cũ: `TZID=` → ghi giờ địa phương trong zone đó (`TzRef::Iana`/`Fixed`; `Unknown` → theo zone PC, đúng như lúc đọc); `Z` → UTC; floating → giờ PC. `DTEND` hay `DURATION` theo `end_source`; `Implicit` → thêm `DTEND` cùng dạng `DTSTART` |
| `timing` cả ngày ↔ có giờ | Thay cả param: sang cả ngày → `VALUE=DATE`, bỏ `TZID`; sang có giờ → `TZID=<zone PC>` + thêm `VTIMEZONE` của zone đó nếu file chưa có. `DURATION` cũ được thay bằng `DTEND` |
| `travel` | Có → `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT30M` (định dạng `PT#H#M`, bỏ phần 0) và `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED` (thêm hoặc sửa). `None` → xoá hai dòng đó. Các `X-APPLE-TRAVEL-*` khác giữ nguyên |
| `reminder` | Chỉ đụng `VALARM` người dùng thấy (`ACTION` ≠ `NONE`). Đang có đúng 1 alarm tương đối từ start → sửa `TRIGGER`; chưa có → thêm `VALARM` (`ACTION:DISPLAY`, `DESCRIPTION:Reminder`, `TRIGGER:-PT15M`, `UID` mới); `None` → xoá các alarm người dùng thấy. Có > 1 alarm người dùng thấy → `EditError::MultipleAlarms` (form khoá trường này). Alarm `ACTION:NONE` của Apple luôn giữ |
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

- Lỗi mới: `Error::Conflict` (`412`), `Error::NoEtag` (resource không có ETag:
  **từ chối ghi** thay vì ghi không điều kiện), `Error::Rejected { status }`
  (`400`/`403`/`409`/`415`, vd. Radicale từ chối file hỏng hoặc trùng UID).
  `ErrorKind::Conflict` mới cho app phân biệt.
- Dùng chung `send_dav` (HTTPS only, redirect thủ công) đã có. Không log body,
  chỉ method + `redact_url` + status.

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
  dựng, nên view hiện đúng thứ sẽ lên server.
- `commit(op, fresh)` / `rollback(op)`: bỏ lớp chờ; `op` cũ bị bỏ qua.
- `overlay(base) -> impl Iterator<Item = &EventResource>`: view = cache của
  `SyncState` đè bởi lớp chờ. Layout (CORE-3) đọc qua `overlay`.
- **Một lần ghi đang bay cho mỗi href.** Thao tác thứ hai trên cùng event (vd.
  kéo tiếp khi lần trước chưa xong) xếp hàng và chạy sau khi lần đầu xong, dùng
  ETag mới. Hàng đợi tối đa 1 (thao tác mới thay thao tác đang đợi).
- **`SyncState` thêm `upsert(resource)` / `remove(href)`**, và một refresh
  khởi động **trước** lần ghi mà về **sau** không được ghi đè bản mới: `SyncState`
  nhớ `generation` lúc `upsert` cho từng href, kết quả `Fetch` cũ hơn giữ bản
  đã upsert. Có test.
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

1. `change.rs` (core): `EventChange`, `Timing`, `diff`, `conflict_rows` + test.
2. `edit.rs` ICS-3 cho master (từng trường) + test byte.
3. REC-2, REC-3 + test.
4. `vtimezone.rs`, `create.rs` (ICS-5, `duplicate`) + test.
5. `write.rs` DAV-4 + lỗi mới + test với mock server.
6. `sync.rs` `upsert`/`remove` + chống ghi đè bởi fetch cũ; `pending.rs` CORE-2.
7. `save.rs` + test Radicale (ICS-4, DAV-5).
8. Ví dụ `edit`; owner chạy trên lịch thử, đối chiếu iPhone.
9. Cập nhật DESIGN (ADR D7 nếu cần: "patch thay vì regenerate, ETag bắt
   buộc"), `CLAUDE.md` Status, PRP → done.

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
| Nhắc nhở | `TRIGGER` của alarm thật; alarm `ACTION:NONE` không đổi byte |
| Ghi chú có xuống dòng, dấu phẩy, tiếng Việt dài | escape đúng, fold không cắt giữa ký tự UTF-8 |
| REC-2 tạo override | master giữ nguyên byte; override mới có `RECURRENCE-ID` cùng dạng `DTSTART`, không `RRULE`/`EXDATE`, còn `VALARM` và `X-*` |
| REC-2 sửa override có sẵn | chỉ dòng của override đó đổi |
| REC-3 | thêm 1 dòng `EXDATE`, xoá override nếu có, `EXDATE` cũ nhiều giá trị không đổi |
| Change rỗng | output = input từng byte (không tăng `SEQUENCE`) |

Thêm: parse lại output → `map_resource` → các trường khớp change; proptest
"áp change ngẫu nhiên rồi parse lại không lỗi, dòng không liên quan không
đổi"; `new_event`/`duplicate` parse lại đúng, UID mới, không còn `RRULE`,
`VTIMEZONE` hợp lệ cho Asia/Ho_Chi_Minh và Europe/Berlin (offset đúng hai bên
lần đổi DST); `PendingWrites` (begin/commit/rollback, op cũ bị bỏ, hàng đợi 1);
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
- `MOVE` sang lịch khác (nếu Q2 chọn có).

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

| # | Rủi ro / câu hỏi | Đề xuất |
|---|---|---|
| R1 | iPhone hiểu sai override do Dayflow tạo (vd. thiếu dòng nào đó) | Override là bản sao master nên đủ dòng; kiểm thủ công trên iPhone là tiêu chí hoàn thành |
| R2 | Sửa `LOCATION` mà giữ `X-APPLE-STRUCTURED-LOCATION` cũ: iPhone có thể vẫn hiện bản đồ chỗ cũ | **Owner chốt (Q1)** |
| R3 | `VTIMEZONE` tự sinh bị Radicale/iPhone từ chối | Test Radicale; zone owner (không DST) chỉ 1 `STANDARD`, rủi ro thấp |
| R4 | Radicale không trả ETag sau `PUT` | Luôn `GET` lại sau `PUT` (thêm 1 request, chấp nhận) |
| Q1 | **Owner chốt**: khi sửa địa điểm, xoá `X-APPLE-STRUCTURED-LOCATION` (mất bản đồ, iPhone chỉ hiện chữ) hay giữ (có thể lệch chữ/bản đồ)? | Xoá khi địa điểm đổi; giữ khi không đổi |
| Q2 | **Owner chốt**: đổi lịch cho event đã có (chọn lịch khác trong form) dùng `MOVE`, hay khoá ô Lịch khi sửa? Với một lần trong chuỗi luôn khoá | Dùng `MOVE` (Radicale hỗ trợ) cho event thường |
| Q3 | **Owner chốt**: bỏ "index theo ngày" khỏi CORE-2 cho tới khi đo thấy chậm? | Bỏ, ghi lại trong FEATURES |
| Q4 | **Owner chốt**: `SEQUENCE` tăng với **mọi** thay đổi (đơn giản, theo FEATURES) hay chỉ khi đổi giờ (đúng RFC hơn)? | Mọi thay đổi; không hại vì owner không dùng mời họp |
