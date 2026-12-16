# PRP: hiệu năng (đánh giá + tối ưu)

Status: approved 2026-12-16 (Q1–Q5 theo đề xuất), implemented
PRD ref: mục tiêu "nhẹ hơn Thunderbird", mở lịch 5-6 lần/ngày
Features: OPS-6 (mới), PERF-1..PERF-8

## Mục tiêu

Đo hiệu năng hiện tại của Dayflow (v0.1.0 + mini month + tray), tìm chỗ tốn
CPU/RAM/mạng/độ trễ và lập kế hoạch tối ưu theo thứ tự lợi/rủi ro. App đã
nhanh ở luồng thường; các việc dưới đây chặn những chỗ **sẽ chậm khi lịch lớn
dần** và bớt việc nền khi app nằm trong tray cả ngày.

## 1. Đo được gì (2026-12-16)

Máy đo: container Linux 4 core, không GPU (wgpu chạy trên lavapipe = render
bằng CPU, nên số CPU/RAM khi vẽ **cao hơn** Windows có GPU thật; dùng để so
sánh tương đối). Radicale local, 6 lịch, 830 event (800 lẻ + 30 chuỗi lặp từ 2018).

### App (release build)

| Chỉ số | Kết quả | Nhận xét |
|---|---|---|
| Khởi động tới khi có cửa sổ | ~70 ms | Tốt |
| RSS, màn Setup | 172 MB | Phần lớn là renderer (lavapipe); trên Windows đo lại bằng Task Manager |
| RSS, tuần có 830 event | 186 MB | Dữ liệu lịch chỉ ~14 MB |
| CPU khi để yên 60 s | 0,53 s (~0,9% 1 core) | ~5 lần vẽ lại/phút: `NotifyTick` 15 s ×4 + `Minute` ×1 |
| Log khi mở 1 cửa sổ | **16.500 dòng, 330 KB** | `iced_winit` log INFO cả dữ liệu pixel icon cửa sổ. Mỗi lần mở từ tray lại ghi thêm |
| Kích thước bản cài | 8,4 MB setup, 8,8 MB zip | Tốt |

### Lõi dữ liệu (`cargo run --release -p dayflow-ical --example perf`)

| Kịch bản | parse tất cả | rebuild 1 tuần (expand + layout) | `due_alarms` mỗi tick |
|---|---|---|---|
| 2000 event lẻ | 9-15 ms | 0,2 ms | 0,6 ms |
| 40 chuỗi lặp bắt đầu từ 2016 | 0,4 ms | **16-26 ms** | **16 ms** |
| 40 chuỗi lặp bắt đầu từ 2026 | 0,3 ms | 1,1 ms | 0,9 ms |
| 2000 lẻ + 40 chuỗi từ 2016 | 9 ms | 13 ms | 16 ms |

**Điểm nóng chính:** mở rộng lặp (`core::recur::wall_starts`) cho thư viện
`rrule` đi từ `DTSTART` tới tuần đang xem. Chuỗi hằng ngày từ 2016 phải đi
~3.800 bước mỗi lần, ~0,45 ms/chuỗi. Layout không đáng kể (<0,15 ms).
`rebuild()` chạy trên luồng UI mỗi lần đổi tuần, mỗi lần **từng lịch** trả
dữ liệu về, và sau mỗi lần ghi. 40 chuỗi cũ đã chiếm ~1 khung hình (16 ms);
6 lịch cùng về thì giật ~100 ms. Notify cũng gọi lại cùng việc đó mỗi 15 s,
kể cả khi cửa sổ đóng.

### Đọc code (không đo được ở đây)

- **GPU rời trên laptop:** `iced_wgpu` mặc định `PowerPreference::HighPerformance`
  (`iced_wgpu-0.14.0/src/window/compositor.rs:85`). Laptop có 2 GPU sẽ đánh thức
  GPU rời mỗi lần mở cửa sổ: tốn pin, tốn RAM GPU. Chỉ đổi được qua biến môi
  trường `WGPU_POWER_PREF=low` trước khi iced khởi động.
- **Mỗi message = vẽ lại toàn bộ:** iced 0.14 gọi `request_redraw()` cho mọi
  cửa sổ sau mỗi lô message (`iced_winit-0.14.0/src/lib.rs:1253`). Tick không
  đổi gì trên màn hình vẫn tốn một lần `view()` + một khung GPU.
- **Notify tải trùng:** mỗi 5 phút notify gửi 1 REPORT/lịch cho 10 ngày tới,
  **không xem ctag**, trong khi sync chính đã biết lịch nào không đổi.
- **Đổi tuần luôn chờ mạng:** `RANGE_MARGIN_DAYS = 1` nên tuần kế bên chưa có
  trong cache; mỗi lần bấm ‹ › là 1 REPORT/lịch và hiện "Đang tải".
- **Khởi động lạnh luôn qua mạng:** không có cache trên đĩa, mỗi lần mở app
  phải discovery (2-3 PROPFIND) + REPORT mới thấy event.
- **Không nén HTTP:** `reqwest` thiếu feature `gzip`; REPORT trả iCalendar
  nguyên văn (nén được 5-10 lần) nếu proxy trước Radicale hỗ trợ.
- Đã tốt: render lưới dùng `canvas::Cache` (hover/drag không vẽ lại chip),
  kéo thả không `rebuild()`, sync theo ctag và các lịch tải song song,
  ẩn xuống tray thì **đóng** cửa sổ (giải phóng renderer), timer 50 ms chỉ
  chạy khi đang quay spinner, release có LTO + `codegen-units = 1`.

## 2. Phạm vi

Trong phạm vi (đề xuất, theo thứ tự làm):

| ID | Việc | Lợi | Rủi ro | Cỡ |
|---|---|---|---|---|
| PERF-1 | **Tua nhanh chuỗi lặp**: với `FREQ=DAILY/WEEKLY` không có `COUNT`/`BYSETPOS`, dời `DTSTART` đưa cho `rrule` tới chu kỳ gần nhất trước `lower` (bội số `INTERVAL` ngày / `7×INTERVAL` ngày); `DTSTART` gốc vẫn là slot đầu như hiện nay | rebuild 26 ms → ~1 ms với 40 chuỗi cũ (đo: chuỗi từ 2026 = 1,1 ms) | Thấp: tập slot giống hệt, có test so sánh | S |
| PERF-2 | **Lọc log thư viện**: thêm `iced_winit=warn,iced_wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn,cosmic_text=warn` vào `DEFAULT_FILTER` | Bớt 330 KB/lần mở cửa sổ | Không | XS |
| PERF-3 | **Notify không quét lại mỗi 15 s**: tính sẵn lịch alarm (`Vec<DueAlarm>` 10 ngày tới) một lần sau mỗi lần fetch; tick chỉ so `fire_at` với giờ hiện tại. Đổi tick 15 s thành hẹn giờ tới alarm kế tiếp (Task ngủ tới `fire_at`, tối đa 60 s một lần để bắt kịp sau sleep) | Bớt 4 lần vẽ lại/phút và 16 ms CPU/tick khi rảnh | Thấp: giữ test catch-up sau sleep | S |
| PERF-4 | **Notify dùng ctag**: chỉ REPORT lại khi ctag của lịch đổi so với lần notify fetch trước (hoặc quá 30 phút, phòng server không có ctag) | Bớt 1 REPORT/lịch mỗi 5 phút | Thấp | S |
| PERF-5 | **Tải sẵn tuần kề**: mỗi lần tải lấy thêm 8 ngày mỗi bên (`PREFETCH_DAYS` = 7 + biên 1 ngày); điều kiện "đã có" vẫn chỉ cần view ±1 ngày | Bấm ‹ › hiện ngay, không "Đang tải" | Thấp: mỗi REPORT gấp ~3 lần dữ liệu | S |
| PERF-6 | **Gộp rebuild khi tải**: khi một vòng sync còn lịch đang chờ, chỉ rebuild lần đầu có dữ liệu và lần cuối của vòng (hoặc tối đa mỗi 100 ms) | Bớt rebuild trùng khi nhiều lịch | Thấp | S |
| PERF-7 | **Đo trong app**: `tracing::debug!` thời gian `rebuild()` (số event, ms), mỗi REPORT (số resource, byte, ms), thời gian tới khung hình có dữ liệu đầu tiên. Giữ `examples/perf.rs` làm công cụ đo lại | Owner có số thật của lịch mình trong log | Không | XS |
| PERF-8 | **GPU tiết kiệm điện** (theo Q1): đặt `WGPU_POWER_PREF=low` trước khi iced khởi động | Laptop 2 GPU không đánh thức GPU rời | Cần một chỗ `unsafe` (`std::env::set_var`), workspace đang `forbid(unsafe_code)` | XS |

Ngoài phạm vi (ghi lại, làm khi số đo cho thấy cần):

- **Cache trên đĩa** cho khởi động lạnh tức thì (lưu raw `.ics` + etag + ctag
  vào `%LOCALAPPDATA%\Dayflow\data`). Lợi lớn nhất cho cảm giác "mở là thấy",
  nhưng là thay đổi kiến trúc + quyết định riêng tư (dữ liệu lịch nằm trên đĩa).
  Xem Q3; nếu owner muốn thì viết PRP riêng `disk-cache`.
- **sync-collection (RFC 6578)**: chỉ tải event đã đổi thay vì cả khoảng khi
  ctag đổi. Đáng làm khi một lịch có hàng nghìn event trong khoảng xem.
- **Nén HTTP** (`reqwest` feature `gzip`): chỉ có lợi nếu proxy của owner nén;
  xem Q4.
- Đổi framework UI (GPUI...): đã kết luận không đáng (2026-12-14).

## 3. Thiết kế

- PERF-1 trong `dayflow-core/src/recur.rs`, hàm `rule_set`: phân tích
  `FREQ`, `INTERVAL`, có/không `COUNT`/`BYSETPOS` từ chuỗi rule (đã có
  `normalise_until` làm việc tương tự). Nếu đủ điều kiện và `lower > dtstart`:
  `k = (lower - dtstart).days / period`, `start' = dtstart + k×period` (giữ giờ
  wall-clock). `BYDAY` của WEEKLY vẫn đúng vì dời đúng bội số tuần, `UNTIL` là
  mốc tuyệt đối nên không đổi. MONTHLY/YEARLY giữ nguyên (≤ 12 bước/năm).
- PERF-3 trong `app/notify.rs` + `notify.rs`: `NotifyEngine` giữ
  `schedule: Vec<DueAlarm>` sắp theo `fire_at`, tạo lại khi `NotifyFetched`,
  khi đổi múi giờ, hoặc khi người dùng ghi event. Subscription `NotifyTick` đổi
  thành `Task` ngủ tới `min(fire_at kế tiếp, now + 60 s)`; logic dedupe
  `notify-state.tsv` và catch-up sau sleep giữ nguyên.
- PERF-4: `NotifyEngine` nhớ `HashMap<Url, Option<String>>` ctag lúc fetch;
  `wants_fetch` nhận thêm ctag hiện tại từ `m.sync.calendars`.
- PERF-5: hằng số trong `dayflow-caldav/src/sync.rs`; test `SyncState` cập nhật.
- PERF-6 trong `app.rs` (nhánh `Message::Sync`): cờ `dirty` + rebuild khi
  vòng sync kết thúc hoặc lần đầu có dữ liệu.
- PERF-8 trong `main.rs`, dòng đầu `main()` trước `logging::init()` (luồng ghi
  log là luồng thứ hai): đổi lint workspace `unsafe_code` từ `forbid` sang
  `deny`, cho phép đúng một chỗ có comment `// SAFETY: single-threaded, before
  any other thread starts`. Chỉ đặt khi người dùng chưa tự đặt biến này. Ghi ADR.

## 4. Các bước triển khai

1. PERF-7 + PERF-2 (đo trước, dọn log).
2. PERF-1 + test tương đương (property test: với rule ngẫu nhiên DAILY/WEEKLY,
   có/không INTERVAL, BYDAY, UNTIL, EXDATE, kết quả `expand` trước = sau).
3. PERF-6, PERF-5.
4. PERF-3, PERF-4.
5. PERF-8 nếu Q1 = có.
6. Đo lại bằng `examples/perf.rs` + Radicale 830 event, ghi bảng "Sau" vào PRP.

## 5. Kiểm thử

- Unit: `recur` (tương đương trước/sau tua nhanh, ranh giới DST với
  `Europe/Berlin`, chuỗi có `UNTIL` trước tuần xem → rỗng), `NotifyEngine`
  (schedule, hẹn giờ kế tiếp, catch-up), `SyncState` margin mới.
- Radicale local: test hiện có phải xanh; thêm 1 test chuỗi từ 2016 hiện đúng
  tuần 2026.
- Thủ công trên Windows (owner): Task Manager khi mở cửa sổ / khi trong tray
  (RAM, GPU), bấm ‹ › không còn "Đang tải", toast vẫn đúng giờ, log
  `%LOCALAPPDATA%\Dayflow\data\logs` nhỏ và có dòng `rebuild … ms`.

## 6. Câu hỏi cho owner

- **Q1. GPU tiết kiệm điện (PERF-8)?** PC của bạn là laptop có GPU rời không?
  Đề xuất: **có**, đặt `low` mặc định (lịch không cần GPU mạnh), chấp nhận một
  chỗ `unsafe` có ADR. Nếu là desktop một GPU thì bỏ PERF-8.
- **Q2. Tải sẵn tuần kề (PERF-5): ±7 ngày hay prefetch sau?** Đề xuất: **±7
  ngày** (đơn giản, một REPORT/lịch như cũ).
- **Q3. Cache lịch trên đĩa để mở app là thấy ngay?** Đề xuất: **để PRP riêng
  sau**, làm khi bạn thấy khởi động chờ mạng là phiền.
- **Q4. Proxy trước Radicale có bật gzip không?** Nếu có, thêm feature `gzip`
  cho `reqwest` (một dòng). Đề xuất: **chưa làm** cho tới khi biết.
- **Q5. Độ chính xác toast (PERF-3):** hẹn giờ tới đúng alarm kế tiếp (đúng
  giây), kiểm tra lại tối đa mỗi 60 s. Đề xuất: **đồng ý**.

## 7. Kết quả triển khai (2026-12-16)

Owner duyệt "theo đề xuất": Q1 có (GPU `low`), Q2 tải sẵn tuần kề, Q3 cache đĩa để PRP sau, Q4 chưa bật gzip, Q5 hẹn giờ tới alarm kế tiếp.

| ID | Làm gì | Ở đâu |
|---|---|---|
| PERF-1 | `fast_forward()`: DAILY/WEEKLY không `COUNT`/`BYSETPOS`/`BYYEARDAY`/`BYWEEKNO` bắt đầu đi từ chu kỳ cách `lower` (hoặc `UNTIL`, nếu sớm hơn) ≥ 1 chu kỳ. Test: 12 rule × 4 `DTSTART` × 2 cửa sổ cho kết quả giống hệt đi từ `DTSTART` | `core/src/recur.rs` |
| PERF-2 | `iced_winit`, `iced_wgpu`, `wgpu_core`, `wgpu_hal`, `naga`, `cosmic_text` chỉ log từ WARN | `app/src/logging.rs` |
| PERF-3 | `core::notify::alarm_schedule` (không lọc event đã kết thúc); `NotifyEngine` giữ lịch 8 ngày, rebuild khi fetch mới / đổi múi giờ / cửa sổ ra ngoài; bỏ subscription 15 s: kiểm tra mỗi `Message::Minute` + `Task` ngủ tới alarm kế tiếp (nếu trong 60 s, +250 ms) với id, timer cũ bị bỏ qua. `SLEEP_GAP` 45 s → 150 s cho nhịp 1 phút. Lần kiểm tra đầu chạy ngay khi sync có danh sách lịch | `core/src/notify.rs`, `app/src/notify.rs`, `app/src/app/notify.rs`, `app.rs` |
| PERF-4 | `wants_fetch(now, generation, ctags)`: ghi có (20 s), ctag đổi hoặc thiếu ctag (5 phút), tối đa 30 phút; lỗi tải thử lại sau ~1 phút | `app/src/notify.rs` |
| PERF-5 | `PREFETCH_DAYS = 8` cho phạm vi tải, `RANGE_MARGIN_DAYS = 1` cho điều kiện cần tải | `caldav/src/sync.rs` |
| PERF-6 | Kết quả `Events` khi vòng sync còn chờ lịch khác và lưới đã có event: không rebuild; kết quả cuối vòng rebuild | `app.rs::update_sync` |
| PERF-7 | `debug` log: `rebuild` (events, ms), `fetched events` (resources, bytes, network_ms, parse_ms) | `app.rs`, `caldav/src/query.rs` |
| PERF-8 | `prefer_low_power_gpu()` đầu `main`; lint `unsafe_code` = `deny`; ADR D12 | `main.rs`, `Cargo.toml`, `docs/DESIGN.md` |

### Số đo sau (`examples/perf.rs`, release, cùng máy)

| Kịch bản | rebuild trước → sau | `due_alarms` mỗi lần trước → sau |
|---|---|---|
| 40 chuỗi lặp từ 2016 | 16-26 ms → **0,33 ms** | 16 ms → **0,15 ms** |
| 2000 lẻ + 40 chuỗi từ 2016 | 13 ms → **0,8 ms** | 16 ms → **0,8 ms** |

App release, cùng Radicale 830 event (Linux/lavapipe):

| Chỉ số | Trước | Sau |
|---|---|---|
| CPU khi để yên 60 s | 0,53 s | **0,12 s** (1 lần vẽ lại/phút thay vì ~5) |
| Log sau khi mở + đồng bộ | 16.521 dòng, 330 KB | **28 dòng, 3,5 KB** |
| `rebuild` tuần có 185 event (30 chuỗi từ 2018) | không đo được | **1,1 ms** (từ log) |
| Số lần `rebuild` khi 6 lịch về | 6 | lịch rỗng vẫn rebuild khi lưới trống; từ lúc có event chỉ rebuild ở cuối vòng |

Notify không còn gọi `due_alarms` mỗi lần kiểm tra (đọc lịch tính sẵn), và chỉ kiểm tra mỗi phút + đúng giờ alarm thay vì mỗi 15 s.

### Thủ công trên Windows (owner)

- Task Manager tab GPU: Dayflow dùng GPU tích hợp trên laptop 2 GPU.
- Bấm ‹ › một tuần: không hiện "Đang tải"; tuần thứ hai mới tải.
- Toast vẫn đúng giờ (alarm 1-2 phút tới), sau khi máy ngủ dậy vẫn bắt kịp.
- Log `%LOCALAPPDATA%\Dayflow\data\logs`: không còn khối `Window attributes` dài; có dòng `rebuild` và `fetched events` với số thật.
