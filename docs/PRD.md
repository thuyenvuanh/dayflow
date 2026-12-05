# PRD: Dayflow

> Trạng thái: bản nháp v2 (sau buổi brainstorm 2026-12-05), chờ owner duyệt.

## Vấn đề

Owner dùng CalDAV server riêng (Radicale) để đồng bộ lịch giữa Windows và
iPhone. Trên Windows hiện dùng Thunderbird: nặng, thừa tính năng, và thiếu
những thứ owner thấy hữu ích trên Apple Calendar (ví dụ **Travel time**).

Quan sát quan trọng: owner mở lịch 5-6 lần/ngày, và **mỗi tối ngồi sắp xếp lịch
cho những ngày tới**. Owner từng tạo chuỗi sự kiện lặp nhưng bỏ vì thấy không
hiệu quả: tự tay sắp xếp mỗi tối giúp owner *ý thức* về công việc hơn là tạo
hàng loạt rồi để đó.

## Định vị

Dayflow không phải "app quản lý lịch đầy đủ" mà là **công cụ cho nghi thức lên
kế hoạch có chủ đích** trên Windows, với UI sạch và đẹp.

> Khi cuối ngày lên kế hoạch, tôi muốn xếp các việc của ngày mai vào thời gian
> thật, tính cả thời gian di chuyển, để hôm sau không trễ, không chồng lịch, và
> tôi ý thức rõ mình sẽ làm gì.

**Nguyên tắc sản phẩm:** nhanh nhưng không tự động thay owner. Tính năng giúp
thao tác ít bước hơn thì tốt; tính năng làm owner *bớt phải nghĩ* (tự lặp, tự
điền, tự xếp) thì đi ngược mục tiêu.

## Phạm vi

### Cốt lõi (MVP)

1. **Kết nối CalDAV**: nhập URL + username + password một lần (mật khẩu trong
   Windows Credential Manager); danh sách lịch với màu, bật/tắt hiển thị.
2. **View ngày và tuần**: lưới theo giờ, điều hướng trước/sau/hôm nay.
3. **Tạo / sửa / xoá sự kiện**: tiêu đề, thời gian, cả ngày, lịch, địa điểm,
   ghi chú, nhắc nhở.
4. **Kéo thả** để dời sự kiện (đổi giờ, đổi ngày) và kéo mép để đổi thời lượng.
5. **Copy nhanh**: `Ctrl+D` nhân bản sự kiện; `Alt` + kéo để copy sang ngày/giờ
   khác (thay cho việc tạo chuỗi lặp).
6. **Travel time**: chọn sẵn (không, 5p, 15p, 30p, 1h, 1h30, 2h) hoặc tự nhập.
   Hiển thị thành dải trước sự kiện; cảnh báo khi travel time chồng lên sự kiện
   trước đó. Đồng bộ hai chiều với iPhone (xem Yêu cầu kỹ thuật).
7. **Chế độ lên kế hoạch** (Plan mode), xem mục riêng bên dưới.

### Bắt buộc dù không phải trọng tâm

- **Sự kiện lặp có sẵn** (owner đã tạo trước đây, vẫn còn trên server):
  hiển thị đúng `RRULE`, `EXDATE`, các lần bị ghi đè (`RECURRENCE-ID`); sửa hoặc
  xoá **một lần** trong chuỗi mà không làm hỏng chuỗi.

### Ngoài phạm vi (hiện tại)

- Tạo chuỗi sự kiện lặp mới; sửa "tất cả các lần" của chuỗi.
- View tháng (skeleton hiện có month view: giữ làm tham khảo hoặc bỏ).
- Todo/VTODO, mời họp/attendees, nhiều tài khoản, CardDAV.
- Tự tính travel time theo bản đồ.
- macOS/Linux (code vẫn cross-platform, không test/đóng gói).

## Plan mode (chế độ lên kế hoạch)

Màn hình riêng cho nghi thức buổi tối. Đề xuất ban đầu, sẽ chốt trong DESIGN:

- **Nhìn lại hôm nay** (bên trái, thu gọn được): các sự kiện của hôm nay, chỉ
  để xem, giúp nhớ việc dở dang trước khi lên kế hoạch.
- **Ngày mai** (trung tâm, lớn): lưới giờ của ngày mai, kéo thả/tạo/copy như
  view ngày. Có thể chuyển sang "3 ngày tới".
- **Kéo từ hôm nay sang ngày mai** = copy sự kiện (việc chưa xong làm tiếp).
- Hiển thị tổng thời gian đã xếp, thời gian di chuyển, và cảnh báo chồng lịch.
- Vào nhanh bằng phím tắt; gợi ý mở Plan mode sau một giờ cố định buổi tối
  (tuỳ chọn, mặc định tắt).

## Yêu cầu kỹ thuật quan trọng

Đã kiểm tra trên file `.ics` export từ server của owner (lịch "Work"):

- iPhone lưu travel time ngay trong `VEVENT`:
  `X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT1H` và
  `X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED` (nhập tay). Hai thuộc tính này
  qua Radicale và Thunderbird vẫn còn nguyên. Dayflow đọc/ghi đúng hai thuộc
  tính này. Travel time có thể gắn với **một lần** của chuỗi lặp.
- Event chứa nhiều dữ liệu của app khác: `X-APPLE-STRUCTURED-LOCATION` (vị trí
  bản đồ), `X-MOZ-*` (Thunderbird), `VALARM` giả của Apple (`ACTION:NONE`,
  trigger năm 1976). **Khi sửa, Dayflow phải giữ nguyên mọi thuộc tính và
  component nó không hiểu**, chỉ thay các trường nó sửa (patch, không sinh lại
  event từ model). Tăng `SEQUENCE`, cập nhật `DTSTAMP`/`LAST-MODIFIED`.
- Ghi bằng `PUT` với `If-Match` ETag; xung đột thì tải lại và báo owner.
- Timezone: event dùng `TZID=Asia/Ho_Chi_Minh` với `VTIMEZONE` kèm theo.

## User stories (MVP)

- Tối nay, tôi mở Plan mode, thấy hôm nay đã có gì, rồi xếp 4-5 việc vào ngày
  mai bằng kéo thả và `Ctrl+D`, mất dưới 5 phút.
- Tôi đặt travel time 30 phút cho "Work" trên PC; sáng mai iPhone báo đúng giờ
  cần đi.
- Tôi dời một lần của chuỗi "Work" sang buổi chiều; các ngày khác không đổi,
  và vị trí bản đồ trên iPhone vẫn còn.
- Tôi kéo một việc chưa xong từ hôm nay sang ngày mai.

## Đo thành công

- Owner gỡ (hoặc ngừng mở) Thunderbird cho việc lịch.
- Lên kế hoạch buổi tối không cần dùng iPhone hay app khác.
- Không mất dữ liệu: event sửa bằng Dayflow vẫn hiển thị đầy đủ trên iPhone.

## Milestones

1. **Setup codebase** (xong, PR #1).
2. **PoC đọc**: kết nối, liệt kê lịch, view tuần, hiển thị cả sự kiện lặp.
3. **Sửa an toàn**: tạo/sửa/xoá, sửa một lần trong chuỗi, giữ nguyên thuộc
   tính lạ (có test round-trip với file `.ics` thật).
4. **Lên kế hoạch**: kéo thả, copy, travel time, Plan mode.
5. Hoàn thiện: nhắc nhở, dark mode, installer.

## Câu hỏi mở

- Server Radicale có HTTPS không, URL dạng nào?
- Ngôn ngữ UI: tiếng Việt hay tiếng Anh?
- Plan mode: "ngày mai" hay "3 ngày tới" làm mặc định?
