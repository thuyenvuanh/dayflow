# Design brief: nhìn lại ngày trong Plan mode (PLAN-6)

> Trạng thái: draft (2026-12-21). Bổ sung cho thiết kế Plan mode (PLAN-1,
> `docs/images/designs/PLAN-1 · *.png`). Yêu cầu sản phẩm: `docs/PRD.md` R10,
> feature `PLAN-5`, `PLAN-6` trong `docs/FEATURES.md`; bối cảnh:
> `docs/notes/2026-12-21-brainstorm-reflection.md`. Nếu thiết kế lại v6 đang
> làm, có thể gộp các artboard này vào v6. Khi owner chốt: export ảnh vào
> `docs/images/designs/` (tên `PLAN-6 · ...`), rồi viết PRP `reflection`.

## Cách dùng

1. Mở project Claude Design của Dayflow, design system **"GitHub Primer"**.
2. Đính kèm ảnh `PLAN-1 · light.png`, `PLAN-1 · dark.png`,
   `PLAN-1 · thu gọn Hôm nay.png` làm nền.
3. Dán mục **"Brief cho Claude Design"**.

---

## Brief cho Claude Design

### 1. Việc cần làm

Plan mode là màn hình buổi tối: cột trái **Hôm nay** (chỉ xem), cột phải
**Ngày mai** (lưới đầy đủ). Thêm phần **"Nhìn lại"** để người dùng thấy hôm nay
đã giữ đúng kế hoạch tới đâu, **mà không phải nhập gì**. App tự suy ra từ thao
tác: event bị dời sang ngày khác = chưa xong; bị xoá = bỏ; để nguyên = đã diễn
ra. Giọng điệu: **phản chiếu, không phán xét**. Không điểm số, không huy hiệu,
không màu đỏ cho "dời".

### 2. Nội dung

1. **Tóm tắt hôm nay** (một dòng): "Giữ 5 · Dời 1 · Bỏ 1 · Thêm 2". Mỗi số có
   tooltip/danh sách tên event khi hover hoặc focus.
2. **Việc bị dời nhiều lần** (chỉ hiện khi có, tối đa 3 dòng): "Viết CV · dời 4
   lần". Click → chọn event đó trên lưới (nếu đang hiện) để kéo/sửa/xoá.
3. **7 ngày qua**: "Giữ kế hoạch 72%" + một dải 7 ô nhỏ (mỗi ngày một ô, độ đậm
   theo tỉ lệ giữ), không cần trục số.
4. **Trống**: ngày đầu dùng (chưa có lịch sử) → một dòng nhạt "Nhìn lại sẽ hiện
   từ ngày mai". Hôm nay không có event → ẩn mục 1.

### 3. Vị trí: vẽ 2 phương án, đánh dấu phương án đề xuất

- **A (đề xuất):** khối ở đầu cột Hôm nay, trên lưới giờ, cao tối đa ~96px; thu
  gọn cùng cột (dải dọc 44px chỉ còn icon + "5/7").
- **B:** một dòng trong header Plan mode, cạnh "Đã xếp 6 giờ 15", mở popover khi
  click để xem mục 2 và 3.

### 4. Đổi hành vi kéo (PLAN-2)

- Kéo chip từ Hôm nay sang Ngày mai = **dời** (trước: nhân bản). Gợi ý trong
  header đổi thành "Kéo từ Hôm nay sang Ngày mai để dời · Alt để nhân bản".
- Chip vừa dời: ô cũ ở cột Hôm nay hiện **bóng mờ** (viền nét đứt, chữ
  `fgColor-muted`, icon `arrow-right`) để vẫn thấy việc đó đã bị dời.
- Popover của event trong cột Hôm nay: "Dời sang mai", "Nhân bản sang mai",
  "Xoá" (trước chỉ có "Nhân bản sang mai").

### 5. Token gợi ý

| Phần | Token |
|---|---|
| Khối Nhìn lại | nền `bgColor-muted`, không viền, bo 6px |
| Số và nhãn | `fgColor-default` / `fgColor-muted`, body-small, số tabular |
| "Dời N lần" | `fgColor-attention` cho số lần, tên event `fgColor-default` |
| Dải 7 ngày | `bgColor-accent-muted` → `bgColor-accent-emphasis` theo tỉ lệ |
| Bóng mờ chip đã dời | viền nét đứt `borderColor-default`, chữ `fgColor-muted` |

### 6. Ràng buộc

Như các brief trước: iced 0.14, màu phẳng, không gradient/blur/animation, Segoe
UI, tiếng Việt, không emoji, focus ring 2px `bgColor-accent-emphasis`, điều
khiển bằng phím (Tab vào khối, mũi tên giữa các dòng, Enter chọn event). Cửa sổ
tối thiểu 960×640.

### 7. Không làm

- Không nút Xong/Không làm trên event, không ô ghi chú, không biểu đồ lớn.
- Không thông báo, không nhắc "bạn đã dời việc này 4 lần".

### 8. Đầu ra

1. Plan mode có Nhìn lại, light + dark, 1440×900, phương án A và B.
2. Trạng thái: bình thường, có/không việc dời nhiều lần, trống (ngày đầu), cột
   Hôm nay thu gọn, cửa sổ 960×640.
3. Kéo dời từ Hôm nay (bóng mờ ở ô cũ) và popover mới.
4. Ghi nơi lệch khỏi brief và lý do.
