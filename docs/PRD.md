# PRD: Dayflow

> Trạng thái: bản nháp v2 (sau brainstorm 2026-12-05), chờ owner duyệt.
> Người dùng duy nhất: owner. "Tôi" trong user story = owner.

## 1. Vấn đề

Owner đồng bộ lịch giữa Windows và iPhone qua CalDAV server riêng (Radicale).
Trên Windows hiện chỉ có Thunderbird: nặng, thừa tính năng, và thiếu những thứ
có trên Apple Calendar như **Travel time**. Mỗi tối owner ngồi xếp lịch cho
những ngày tới. Đây là thói quen có chủ đích: owner từng dùng chuỗi sự kiện lặp
nhưng bỏ, vì tự tay sắp xếp giúp owner *ý thức* về công việc hơn. Không giải
quyết thì owner tiếp tục lên kế hoạch trên một công cụ nặng nề và phải mở
iPhone để đặt travel time.

**Định vị:** Dayflow là công cụ cho nghi thức lên kế hoạch buổi tối trên
Windows, UI sạch và đẹp. Không phải app quản lý lịch đầy đủ.

**Nguyên tắc:** nhanh nhưng không thay owner suy nghĩ. Tính năng giúp ít thao
tác hơn thì tốt; tính năng tự lặp, tự điền, tự xếp thì đi ngược mục tiêu.

## 2. Mục tiêu

1. Owner lên kế hoạch cho ngày mai trên Dayflow trong **dưới 5 phút**, không
   cần mở Thunderbird hay iPhone.
2. Travel time đặt trên PC hiện đúng trên iPhone và ngược lại.
3. **Không mất dữ liệu:** event sửa bằng Dayflow giữ nguyên mọi thông tin khi
   mở trên iPhone (vị trí bản đồ, nhắc nhở, travel time).
4. Sau 1 tháng dùng, owner ngừng mở Thunderbird cho việc lịch.

## 3. Ngoài phạm vi

| Không làm | Lý do |
|---|---|
| Tạo chuỗi sự kiện lặp mới, sửa "tất cả các lần" | Đi ngược nguyên tắc lên kế hoạch có chủ đích; owner đã bỏ thói quen này |
| View tháng (lưới tháng có event) | Không phục vụ việc xếp lịch theo giờ; iPhone đã có. Lịch tháng **nhỏ** ở sidebar chỉ để chọn ngày (R9), không hiện event |
| Mời họp/attendees | Owner không dùng; thêm độ phức tạp. (Todo/VTODO từng nằm ở đây, owner đưa vào P1 ngày 2026-12-17: R10) |
| Tự tính travel time theo bản đồ | Cần API bản đồ; owner chỉ cần nhập tay |
| Nhiều tài khoản, CardDAV, macOS/Linux | Một người dùng, một server, một máy Windows |

## 4. User stories

Theo thứ tự ưu tiên:

1. Tôi muốn kéo thả để dời hoặc đổi thời lượng event, để chỉnh kế hoạch nhanh
   như xếp giấy note.
2. Tôi muốn nhân bản một event sang ngày khác bằng một thao tác, để tạo lại
   việc quen thuộc mà không cần chuỗi lặp.
3. Tôi muốn đặt travel time bằng vài lựa chọn có sẵn, để biết lúc nào cần đi và
   iPhone nhắc đúng giờ.
4. Tôi muốn thấy cảnh báo khi travel time chồng lên event trước, để không lên
   một kế hoạch không thực hiện được.
5. Tôi muốn sửa một lần trong chuỗi lặp cũ mà các lần khác không đổi, để dọn
   dần các chuỗi cũ mà không phá dữ liệu.
6. Tôi muốn nhập thông tin server một lần, để mở app là thấy lịch ngay.

7. (P1) Tôi muốn một màn hình chỉ có hôm nay và ngày mai, để buổi tối nhìn lại
   ngày đã qua rồi xếp việc cho mai mà không bị phân tâm.

8. (P1) Tôi muốn một lịch tháng nhỏ ở sidebar, để nhảy tới một ngày bất kỳ
   (tuần sau, tháng sau) chỉ bằng một cú click và biết tuần đang xem nằm ở đâu
   trong tháng, mà không phải bấm mũi tên nhiều lần.

9. (P1) Tôi muốn thêm reminder/todo ngay trong Dayflow và thấy việc có hạn nằm
   trên lịch cạnh các event, như Apple Calendar, để lúc lên kế hoạch thấy cả
   việc phải làm lẫn lịch hẹn ở một chỗ.

Trường hợp biên: server không truy cập được (vẫn xem dữ liệu đã tải, báo rõ
trạng thái); event bị sửa trên iPhone cùng lúc (xung đột ETag); lịch trống.

## 5. Yêu cầu

### P0: bắt buộc cho bản đầu

**R1. Kết nối CalDAV.** URL + username + password; mật khẩu trong Windows
Credential Manager. Danh sách lịch với màu, bật/tắt hiển thị.
- [ ] Nhập sai mật khẩu hiện lỗi rõ, không crash, không ghi mật khẩu ra log.
- [ ] Mở lại app không phải nhập lại.

**R2. View ngày và tuần.** Lưới theo giờ, điều hướng trước/sau/hôm nay; event
cả ngày ở dải trên cùng; event chồng nhau xếp cạnh nhau.

**R3. Tạo / sửa / xoá event.** Tiêu đề, thời gian, cả ngày, lịch, địa điểm, ghi
chú, nhắc nhở. Click-kéo vào ô trống để tạo nhanh với khoảng giờ đã chọn. Event
mới dùng múi giờ của máy tính.
- [ ] Event tạo trên Dayflow hiện trên iPhone sau khi iPhone đồng bộ.

**R4. Kéo thả.** Kéo để dời giờ/ngày; kéo mép dưới để đổi thời lượng; bước 15
phút.

**R5. Nhân bản.** `Ctrl+D` nhân bản event đang chọn, bản copy đặt cùng giờ cùng
ngày và được chọn sẵn để kéo đi; `Alt` + kéo để copy.
- [ ] Bản copy có UID mới, giữ tiêu đề, thời lượng, lịch, địa điểm, travel time.

**R6. Travel time.** Không / 5 / 15 / 30 phút / 1 giờ / 1 giờ 30 / 2 giờ / tuỳ
chỉnh. Hiện thành dải mờ trước event; cảnh báo khi chồng lên event trước.
- [ ] Ghi `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT30M` và
  `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED`.
- [ ] Đọc đúng travel time của event tạo từ iPhone, kể cả khi gắn với một lần
  trong chuỗi lặp.

**R7. Sự kiện lặp có sẵn.** Hiển thị đúng `RRULE`, `EXDATE`, các lần ghi đè
(`RECURRENCE-ID`). Sửa hoặc xoá **một lần**.
- [ ] Sửa một lần tạo hoặc cập nhật `VEVENT` có `RECURRENCE-ID`; xoá một lần thêm
  `EXDATE`; các lần khác không đổi.

**R8. Giữ nguyên dữ liệu lạ khi sửa.** Chỉ thay các trường Dayflow sửa; giữ
nguyên mọi thuộc tính và component không hiểu (`X-APPLE-STRUCTURED-LOCATION`,
`X-MOZ-*`, `VALARM ACTION:NONE` của Apple, `VTIMEZONE`). Tăng `SEQUENCE`, cập
nhật `DTSTAMP` / `LAST-MODIFIED`. Ghi bằng `PUT` + `If-Match` ETag.
- [ ] Test round-trip: đọc file `.ics` thật của owner, sửa tiêu đề, ghi lại;
  mọi dòng khác giống hệt bản gốc.
- [ ] Xung đột ETag: tải lại event và báo owner, không ghi đè.

### P1: làm ngay sau bản đầu

- **Plan mode** (owner chốt 2026-12-05: làm cơ bản trước, Plan mode sau).
  Màn hình riêng: hôm nay (chỉ xem, thu gọn được) và ngày mai (lưới giờ đầy đủ,
  hỗ trợ R3 tới R6), vào bằng phím tắt. Kéo event từ hôm nay sang mai = nhân
  bản. Hiện tổng thời gian đã xếp và tổng travel time. Sau đó: chuyển "ngày mai"
  / "3 ngày tới"; gợi ý mở Plan mode vào giờ cố định buổi tối (mặc định tắt).
- **R9. Lịch tháng nhỏ ở sidebar** (owner yêu cầu 2026-12-15; feature `UI-12`).
  Một lưới tháng thu nhỏ nằm trên danh sách lịch, chỉ để **điều hướng**:
  - Hiện tháng, nút ‹ › đổi tháng; hàng thứ Hai..Chủ nhật (T2..CN), 6 hàng cố
    định để sidebar không nhảy chiều cao; ngày ngoài tháng mờ hơn.
  - Hôm nay: chấm tròn màu nhấn. Ngày/tuần đang xem trong lưới chính được tô
    nền (tuần: cả hàng; ngày: một ô).
  - Click một ngày → lưới chính chuyển tới ngày đó (giữ nguyên Ngày/Tuần).
  - Tháng hiện trong lịch nhỏ theo ngày đang xem; owner đổi tháng bằng ‹ › thì
    lịch nhỏ giữ tháng đó cho tới khi ngày đang xem đổi.
  - Thu gọn/mở được (nhớ trong config); điều khiển được bằng phím.
  - **Không** hiện event/chấm báo bận, không kéo thả event vào đây (xem câu hỏi
    mở và P2).
  - [ ] Click ngày ở tháng khác chuyển cả tháng lẫn lưới chính.
  - [ ] Không làm tăng số lần gọi CalDAV (không tải dữ liệu cho tháng đang xem).
- **R10. Reminder/todo trên lịch** (owner yêu cầu 2026-12-17; nhóm feature
  `TODO`). Đọc và tạo todo (CalDAV `VTODO`) trên cùng server, hiện trong lịch
  như Apple Calendar:
  - Todo có hạn (`DUE`) hiện trên lưới ngày/tuần, khác hẳn event (ô tick, không
    có thời lượng): có giờ thì ở đúng giờ, chỉ có ngày thì ở dải cả ngày.
  - Tạo todo mới từ app (tiêu đề, hạn, lịch chứa); sửa, xoá.
  - Đánh dấu xong / bỏ đánh dấu ngay trên lịch (`STATUS:COMPLETED` + `COMPLETED`).
  - Ghi an toàn như event: patch lossless, `If-Match`, giữ nguyên thuộc tính lạ
    (Apple Reminders ghi nhiều `X-APPLE-*`).
  - [ ] Todo tạo trong Dayflow hiện trên iPhone (Reminders và Calendar) và
    ngược lại.
  - [ ] Đánh dấu xong trên Dayflow không làm mất dữ liệu nào khác của todo.
  - [ ] Không làm chậm lần tải lịch hiện có đáng kể.
- Bộ cài đặt (installer) và tự chạy cùng Windows (làm trước dark mode, owner
  chốt 2026-12-08).
- Dark mode.
- Thông báo nhắc nhở trên Windows (toast) khi alarm tới giờ. Đã bỏ 2026-12-08
  (Apple Calendar đã nhắc), **mở lại 2026-12-13** theo yêu cầu owner; plan:
  `PRPs/notifications.md`.

### P2: chưa làm nhưng thiết kế không chặn

- Làm việc offline có hàng đợi ghi (cache cục bộ đủ để thêm sau).
- Tạo chuỗi lặp đơn giản nếu owner đổi ý.
- Nhiều tài khoản / nhiều server.

## 6. Đo thành công

Owner tự theo dõi, không cần telemetry.

- **Sớm (tuần đầu):** lên kế hoạch tối bằng Dayflow ít nhất 5/7 ngày; mỗi lần
  dưới 5 phút.
- **Lâu dài (sau 1 tháng):** không mở Thunderbird cho lịch; không gặp lần mất
  dữ liệu nào trên iPhone do Dayflow.

## 7. Câu hỏi mở

| Câu hỏi | Ai trả lời | Chặn? |
|---|---|---|
| ~~Radicale có HTTPS không, URL dạng nào?~~ Có HTTPS, Radicale ở gốc domain riêng (2026-12-06) | Owner | Đã trả lời |
| UI tiếng Việt hay tiếng Anh? | Owner | Không chặn |
| Crate `icalendar` có giữ nguyên thuộc tính lạ khi parse/ghi không, hay phải tự patch dòng? | Engineering | Chặn R8 |

Câu hỏi mở của R9 (mặc định đề xuất): có chấm báo ngày có event không (không,
vì cần tải cả tháng; thêm sau nếu muốn); trong Plan mode lịch nhỏ làm gì (mờ,
không bấm); cuối tuần có tô khác không (không).

Câu hỏi mở của R10 (chờ owner; chi tiết trong PRP `todos` khi viết):
- ~~Todo của owner ở đâu?~~ Đã trả lời 2026-12-17: iPhone (Reminders và
  Calendar) sync todo lên chính Radicale này; Thunderbird trên Windows đã thấy
  chúng. Server có 9 todo (đều đã xong) do iPhone tạo, nằm **chung lịch với
  event** ("Personal"), `DTSTART` = `DUE` có giờ, `PRIORITY:9`.
- Todo tạo mới trong Dayflow lưu ở lịch nào (mặc định: lịch đang chọn cho event
  mới, giống iPhone)?
- Todo không có hạn: bỏ qua, hay một danh sách ở sidebar?
- Việc xong còn hiện (gạch ngang) hay ẩn? Việc quá hạn có mang sang hôm nay?
- Plan mode: todo có vào "Hôm nay"/ngày mai không? Kéo thả để đổi hạn?
- Nhắc (`VALARM` trong `VTODO`) có đi qua toast của P1-NOTIF không?
- Ngoài phạm vi trừ khi owner muốn: todo lặp (`RRULE`), subtask
  (`RELATED-TO`), độ ưu tiên, `VJOURNAL`.

## 8. Lộ trình

1. **Setup codebase** (xong, PR #1).
2. **Đọc:** R1, R2, hiển thị R7 và travel time (đọc).
3. **Sửa an toàn:** R3, R7 (sửa một lần), R8 kèm test round-trip.
4. **Lên kế hoạch:** R4, R5, R6 (ghi).
5. **P1:** Plan mode trước, rồi các mục còn lại.

Milestone 3 đứng trước 4 vì mọi tính năng lên kế hoạch đều ghi dữ liệu; ghi
sai thì mất dữ liệu trên iPhone.
