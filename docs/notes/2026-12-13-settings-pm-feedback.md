# Feedback PM: màn hình Settings (UI-11)

Brainstorm (product-management) 2026-12-13, từ draft UI-11 trong PR #48.
Kết quả đã đưa vào `docs/design-brief-settings.md` và `PRPs/settings.md`.

## Việc cần hoàn thành (JTBD)

"Khi muốn app khớp thói quen của mình (giao diện, giờ nhắc, tự chạy), cho tôi
**một chỗ duy nhất** để tìm, đổi xong thấy ngay, không phải sửa `config.toml`."

Người dùng là một (owner), mở lịch 5–6 lần/ngày, **hiếm** vào cài đặt. Vì vậy
Settings là nơi "đặt một lần rồi quên": ưu tiên rõ ràng và an toàn hơn nhanh.

## Nhận xét (có lập trường)

1. **Rủi ro lớn nhất là ngăn kéo tạp nhạc.** Draft gom 7 thứ; không phải thứ
   nào cũng đáng có chỗ. Đã tách:
   - **Vào Settings:** giao diện (system/sáng/tối), múi giờ, nhắc Plan mode,
     tự chạy cùng Windows, tài khoản (xem/sửa kết nối, quên mật khẩu), và
     (khi P1-NOTIF xong) bật/tắt thông báo.
   - **Không vào, giữ nguyên chỗ cũ:** độ rộng sidebar (đã có tay nắm kéo +
     double-click; Settings chỉ thêm nút "Đặt lại"), lịch ẩn/hiện (checkbox ở
     sidebar, thao tác hằng ngày), Plan 1/3 ngày (phím `1`/`3`).
   - Nút Giao diện ở sidebar **giữ lại** (đổi nhanh); Settings là bản đầy đủ.
2. **Áp dụng ngay, không có nút Lưu.** Mọi mục rẻ để đổi lại và xem được kết
   quả tức thì (theme đã hot-switch). Mục có nhập tự do (giờ nhắc, múi giờ)
   chỉ ghi khi hợp lệ; sai thì viền đỏ + giữ giá trị cũ. Bớt một trạng thái
   "chưa lưu" và một hộp thoại "huỷ thay đổi?".
3. **Trạng thái thật nằm ở Windows, không phải config.** Tự chạy cùng Windows
   là khoá Registry `HKCU\...\Run` (bộ cài đã ghi). Nếu Settings lưu cờ riêng
   trong config thì sẽ lệch với thực tế khi owner đổi trong Task Manager.
   → Đọc và ghi thẳng Registry; công tắc luôn phản ánh thực tế.
4. **Múi giờ là mục dễ sai nhất.** Hiện đọc một lần lúc khởi động, đổi phải
   khởi động lại. Settings phải áp dụng ngay (dựng lại lưới), nếu không công
   tắc sẽ "nói dối". Mặc định "Theo máy" (đọc tên IANA của Windows); chọn tay
   là ngoại lệ (đi công tác, xem lịch giờ nơi khác), và phải thấy rõ khi đang
   ghi đè (header đã có cờ fallback UTC).
5. **Tài khoản: ít nhưng không được mất.** Hiện bánh răng mở thẳng màn Thiết
   lập (CFG-1). Khi bánh răng mở Settings, đường tới sửa kết nối dài thêm một
   bước; chấp nhận, bù bằng mục Tài khoản rõ ràng. Không đưa mật khẩu ra chữ.
   "Quên mật khẩu đã lưu" cần xác nhận (không hoàn tác được trong app).
6. **Cách mở:** bánh răng sidebar + `Ctrl+,` (chuẩn Windows). Đóng bằng `Esc`
   hoặc nút. Không có mục trong menu nào khác.
7. **Đo thành công:** owner không còn mở `config.toml` bằng tay; đổi được mọi
   mục trong Settings chỉ bằng phím (không cần chuột); không mục nào cần khởi
   động lại. Tự kiểm khi owner dùng 1 tuần.
8. **Cắt phạm vi:** không tìm kiếm trong Settings, không import/export, không
   "khôi phục mặc định" toàn cục (chỉ từng mục), không tuỳ biến phím tắt.

## Ý đưa vào backlog

- Thu gọn/ẩn sidebar, chọn ngày bắt đầu tuần, định dạng giờ 12/24 (hiện cố định
  T2 và 24h).
- Mục "Thông báo" đầy đủ (Q10 toast "Đến giờ đi", chạy nền) khi PRP
  `notifications` xong.
- Nhiều tài khoản (hiện một server).

## Giả định rủi ro nhất

"Một dialog 4 mục là đủ." Kiểm bằng cách: sau khi P1-NOTIF và các mục backlog
vào, nếu một nhóm vượt ~5 hàng thì tách trang.
