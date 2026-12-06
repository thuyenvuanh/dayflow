# Dayflow design v1

Bản thiết kế UI v1 (Design canvas, theo GitHub Primer), export từ artifact
`24b11705-d3bb-46f9-94b3-26862dd71940`. Đây là tham chiếu cho `docs/DESIGN.md`
và `docs/design-brief.md`; không phải code chạy của app.

## Nội dung

- `canvas.json` — chỉ mục canvas: 7 trang, 48 artboard (vị trí, kích thước).
  - Trang: Week view · Chi tiết & form · Thiết lập lần đầu · Trạng thái hệ thống ·
    Tương tác & Day view · Plan mode · Spec.
- `*.dc.html` — mỗi file một artboard. `Main`, `EventForm`, `EventPopover`,
  `Plan`, `Setup` là component gốc; các file còn lại là biến thể trạng thái
  (`*Dark`, `Setup401`, `Offline`, `Conflict`, `Drag`…) import lại `Main`.
  `Spec.dc.html` là trang spec.
- `dayflow.css` — lớp style dùng chung, chỉ dùng token Primer.
- `ds/primer/` — token (`tokens.css`, `tokens.json`), component bundle và font Mona Sans.

## Xem lại

File `.dc.html` cần runtime của Design canvas (`support.js`, không nằm trong repo),
nên không mở trực tiếp bằng trình duyệt được. Xem bản gốc trên artifact, hoặc đọc
HTML/CSS để lấy màu, spacing, copy khi cài đặt UI trong `crates/dayflow-app/src/ui/`.
