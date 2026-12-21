# Brainstorm 2026-12-18 → 21: tính năng tiếp theo

Phiên `/product-management:brainstorm` với owner, sau khi mọi PRP P0/P1 đã xong.

## Owner nói gì

- Dùng thật khoảng **3 lần/ngày** (không phải 5-6 như ước lượng ban đầu).
- Khi ngồi lên kế hoạch buổi tối, owner **không nhìn lại** hôm nay đã diễn ra
  thế nào, và thấy đó là chỗ cần chú ý.
- Việc trong kế hoạch không diễn ra: còn cần làm thì **kéo sang ngày khác**;
  thấy không làm cũng được thì **xoá**.

## Ý chính

1. **Thao tác đã là sự nhìn lại.** Dời = "chưa xong, vẫn cần"; xoá = "bỏ";
   để nguyên = coi như đã diễn ra. Không cần nút Xong/Không làm, không cần ghi
   trạng thái lên server (tránh `STATUS:CANCELLED` làm iPhone gạch/ẩn event).
2. **Gương tự động trong Plan mode:** một dải "Nhìn lại" tóm tắt hôm nay (giữ /
   dời / bỏ / thêm), việc bị dời nhiều lần liền (việc đang né), tỉ lệ giữ kế
   hoạch 7 ngày.
3. **PLAN-2 phải đổi:** kéo từ Hôm nay sang Mai đang là *nhân bản*, nên việc
   chưa làm nằm lại hôm nay và bị tính là "đã làm". Đổi thành *dời*; Alt/Ctrl
   + kéo mới nhân bản (giống lưới tuần). Owner đồng ý 2026-12-21.

## Hướng mạnh nhất

Nhìn lại không cần nhập gì, dựa trên lịch sử dời/xoá Dayflow tự ghi nhận (cả
thay đổi từ iPhone, phát hiện khi đồng bộ), lưu cục bộ. Lý do: nhìn lại là
một bước riêng thì dễ bị bỏ sau một tuần; gắn vào thao tác xếp lịch có sẵn thì
không tốn thêm công.

## Giả định rủi ro nhất

"Để nguyên = đã làm". Hôm nào owner quên dọn lịch, gương sẽ nói sai. Kiểm
chứng rẻ: một tuần dùng bản đầu, mỗi tối owner tự xem câu tóm tắt có khớp cảm
giác không.

## Bước tiếp

PRD R11 + feature PLAN-5/6 (PR này) → design (brief
`docs/design-brief-reflection.md`, có thể gộp vào thiết kế lại v6) → PRP
`reflection` → duyệt → làm.

## Để sau

- Bảng agenda bật từ tray + phím tắt toàn hệ thống (giá trị giảm vì owner chỉ
  mở ~3 lần/ngày).
- Nhập nhanh một dòng (Ctrl+K "Họp mai 9h-10h, đi 30p").
- Ngân sách thời gian theo lịch mỗi tuần.
- Một dòng ghi chú mỗi ngày (lưu lên server).
- Tác vụ (VTODO) đã có hướng riêng (PRD R10, PR #62), không bàn lại ở đây.
  Nhìn lại có thể tính cả tác vụ sau khi R10 xong.
