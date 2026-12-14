# Feedback PM: PRP `notifications` (PR #48)

Brainstorm (product-management) về `PRPs/notifications.md`, 2026-12-13.
Kết quả đã đưa vào PRP (mục "Cập nhật sau review PM").

## Việc cần hoàn thành (JTBD)

"Khi tôi đang làm việc trên PC và sắp tới giờ một event, hãy báo ngay trước
mặt tôi, để tôi khỏi phải liếc điện thoại hay mở lịch." Lý do bỏ 2026-12-08
(iPhone đã nhắc) vẫn đúng với lúc owner **rời PC**; feature này chỉ có giá trị
lúc owner **ngồi ở PC**, đúng cảnh dùng chính của Dayflow.

## Nhận xét (có lập trường)

1. **Rủi ro lớn nhất là thất bại im lặng.** Nhắc nhở chỉ đáng tin nếu luôn
   chạy. Nút Đóng hiện là thoát app; owner đóng cửa sổ, tưởng vẫn được nhắc,
   lỡ cuộc hẹn → mất niềm tin hơn là không có feature. Vì vậy chạy nền/tray
   **không phải tuỳ chọn**: PR A (toast) và PR B (tray) phải ra **cùng một bản
   phát hành**. PR A có thể merge trước nhưng không tag release khi chưa có B.
   → Q1 đổi mặc định thành "Có, cùng bản phát hành".
2. **Phản ứng của người dùng khi Đóng đổi nghĩa.** Lần đầu bấm Đóng khi đang
   bật nhắc: hỏi một lần "Dayflow vẫn chạy nền để nhắc bạn" với lựa chọn
   *Chạy nền / Thoát hẳn* (nhớ lựa chọn). Không để owner bất ngờ.
3. **Trùng với iPhone** là chi phí thật (hai máy cùng rung). Không phát hiện
   được từ phía server. Giữ công tắc, nhưng trong lần chạy đầu cần nói rõ một
   dòng. Không cố làm "thông minh" (đoán thiết bị đang dùng).
4. **Giá trị khác biệt nằm ở travel time**, không phải toast thuần: Apple báo
   "đến giờ đi" theo travel, owner đã chọn Dayflow vì travel time. Đề xuất mới
   Q10: tuỳ chọn toast "Đến giờ đi" tại `start − travel` cho event có travel
   time, kể cả khi event không có VALARM. Mặc định **tắt** ở bản đầu (tránh
   thêm một nguồn trùng), ghi vào backlog.
5. **Máy ngủ/khoá**: tick 15s không đủ; sau khi máy dậy phải bù alarm lỡ ngay
   (Q11), nếu không thì cuộc hẹn 9:00 lỡ khi mở nắp 9:05. Bù trong
   `catch_up_minutes`, chỉ event chưa kết thúc.
6. **Đo thành công**: 0 alarm bị lỡ khi app chạy; 0 toast trùng cho cùng một
   (event, lần xuất hiện, alarm); lệch giờ ≤ 30s; owner không phải mở lịch
   chỉ để xem giờ. Tự kiểm bằng log (`notify: fired uid=… late=…s`).
7. **Cắt phạm vi**: giữ không Snooze, không âm riêng, không tuỳ biến nội dung.

## Ý đưa vào backlog (không làm bây giờ)

- Snooze 5/10 phút trên toast (cần nút hành động + activator COM).
- "Tắt nhắc 1 giờ" từ menu tray (đã có trong PR B) / chế độ "đang họp".
- Toast "Đến giờ đi" (Q10); nhắc Plan mode buổi tối bằng toast (PLAN-4 đã chờ
  P1-NOTIF).

## Việc cần chứng minh trước khi tin

Giả định "app luôn chạy nền khi owner dùng PC": kiểm bằng spike S4 và theo dõi
sau khi owner dùng 1 tuần (log `notify`).
