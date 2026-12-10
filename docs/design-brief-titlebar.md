# Design brief: thanh tiêu đề riêng (UI-9)

> Trạng thái: draft (2026-12-09). Bổ sung cho `docs/design-brief.md` (v2), chỉ
> nói về thanh tiêu đề. Chưa có PRP, chưa code. Khi owner chốt thiết kế: export
> ảnh vào `docs/images/designs/` (tên `UI-9 · ...`), ghi lệch khỏi design
> system vào `docs/DESIGN.md`, rồi mới viết PRP `titlebar`.

## Cách dùng

1. Mở project Claude Design đã làm cho Dayflow (hoặc tạo mới và **chọn design
   system "GitHub Primer"** của tài khoản owner).
2. Đính kèm ảnh `UI-2 Week view · light/dark.png`, `PLAN-1 · light/dark.png`,
   `CFG-1 · trống.png` trong `docs/images/designs/` làm nền để vẽ tiếp.
3. Dán toàn bộ mục **"Brief cho Claude Design"** bên dưới.
4. Đầu ra: xem mục 7.

Brief không chép token: design system "GitHub Primer" là nguồn duy nhất cho
màu, chữ, spacing. Mục 3 chỉ ghi token nào dùng cho phần nào.

---

## Brief cho Claude Design

### 1. Việc cần làm

App Dayflow (lịch desktop Windows, xem `design-brief.md`) hiện dùng title bar
gốc của Windows: một dải trắng/đen ~32px chứa icon, chữ "Dayflow" và 3 nút, nằm
**trên** header của app. Việc: **bỏ title bar gốc**, để header của app kiêm
luôn thanh tiêu đề, giống GitHub Desktop: gọn hơn, liền mạch hơn, và khi dark
mode không còn dải Windows lệch tông.

Vẽ lại **header hiện có** (cao 56px, trên vùng chính, bên phải sidebar) thêm 3
nút cửa sổ ở góc phải trên. Không thêm hàng mới.

### 2. Ràng buộc kỹ thuật (quan trọng)

App viết bằng Rust + iced 0.14, vẽ bằng GPU. Phương án đã chọn: tắt khung
Windows (`decorations: false`), tự vẽ nút và tự xử lý kéo/đổi cỡ. Hệ quả mà
thiết kế phải tính:

- **Vùng kéo cửa sổ** là mọi khoảng trống của header không phải control (gọi
  `window::drag`). Phải **chừa đủ vùng trống để kéo**: giữa nhóm nút điều hướng
  và nhóm nút phải; không nhồi control kín header. Chỉ rõ trên bản vẽ vùng nào
  kéo được (overlay mờ trên artboard "chú thích").
- **Double-click vùng kéo = phóng to / khôi phục** (tự làm). Không cần vẽ gì,
  chỉ ghi vào spec.
- **Mất Snap Layouts** khi rê chuột vào nút phóng to (Windows 11). Chấp nhận;
  kéo cửa sổ vào mép màn hình để snap (Aero Snap) vẫn dùng được. Không vẽ
  flyout snap.
- **Mất bóng đổ và viền cửa sổ** của Windows. Đề xuất: viền 1px
  `borderColor-default` quanh cửa sổ khi không phóng to (để tách khỏi nền
  desktop, đặc biệt dark). Khi phóng to: không viền.
- **Đổi cỡ bằng kéo mép** phải tự làm: vùng bắt chuột ~6px quanh cửa sổ (không
  thấy được). Không cần vẽ, chỉ ghi vào spec.
- Không có blur/acrylic/Mica, không gradient, không shadow chồng (xem 2 của
  brief chính). Nút cửa sổ vẽ bằng màu đặc + alpha.
- Icon nút cửa sổ vẽ dạng nét 1px, 10×10px (kiểu Windows 11: `─`, `☐`,
  hai ô chồng cho "khôi phục", `✕`). Octicons không có bộ này nên vẽ tay, đơn
  giản, nét đều.
- Cỡ tối thiểu cửa sổ **960×640** (sẽ chặn bằng `min_size`).

### 3. Token

| Phần | Token |
|---|---|
| Nền header | `bgColor-default` (như hiện tại); không có đường kẻ phân cách với title bar vì không còn title bar |
| Nút cửa sổ, thường | nền trong suốt, icon `fgColor-default` |
| Nút cửa sổ, hover | nền `bgColor-neutral-muted` |
| Nút cửa sổ, nhấn | nền `bgColor-neutral-muted` đậm hơn một bậc (alpha cao hơn) |
| Nút Đóng, hover | nền **đỏ** `bgColor-danger-emphasis`, icon `fgColor-onEmphasis` |
| Nút Đóng, nhấn | đỏ đậm hơn một bậc |
| Cửa sổ mất focus | icon và chữ `fgColor-muted`/`fgColor-disabled`, **không** đổi nền header |
| Focus bàn phím | focus ring 2px `bgColor-accent-emphasis` (xem 4.4) |
| Viền cửa sổ | `borderColor-default`, 1px |

### 4. Bố cục và trạng thái cần vẽ

#### 4.1 Header mới (1440×900, light và dark)

Từ trái sang phải trong vùng chính (sidebar 240px giữ nguyên, **cao toàn bộ
cửa sổ**, sát mép trên):

`Tháng 12, 2026` · [Trước | Hôm nay | Sau] · [Ngày | Tuần] · *(khoảng kéo)* ·
`Lên kế hoạch` · `Tạo` (primary) · refresh · **| ─  ☐  ✕ |**

- Nhóm nút cửa sổ sát mép phải và mép trên, **không có padding trên/phải**:
  mỗi nút **46×32px** theo chuẩn Windows (vùng bấm chạm tới mép màn hình, để
  đẩy chuột vào góc là đóng được). Cao 32px canh theo hàng control, hoặc
  full-height 56px; **vẽ cả hai, chọn một** và nêu lý do.
- Tách nhóm nút cửa sổ khỏi "Tạo"/refresh bằng khoảng trống hoặc đường kẻ dọc
  mảnh `borderColor-muted`, để không bấm nhầm Đóng khi định bấm Tạo.
- Sidebar: icon app + tên "Dayflow" ở đầu sidebar (thay chỗ icon/tên trên title
  bar cũ) hoặc không có; vẽ phương án đề xuất. Đỉnh sidebar cũng là vùng kéo
  được.

#### 4.2 Trạng thái nút cửa sổ

Vẽ bảng riêng cho từng nút (Thu nhỏ, Phóng to, Khôi phục, Đóng) × (thường,
hover, nhấn, cửa sổ mất focus, focus bàn phím), light + dark. Nút Phóng to đổi
thành "Khôi phục" (hai ô chồng) khi cửa sổ đang phóng to.

#### 4.3 Cửa sổ hẹp (960px)

Header hiện đã đầy ở 960px. Vẽ cách xử lý: ưu tiên giữ nút cửa sổ, "Tạo",
điều hướng. Cho `Lên kế hoạch` rút còn icon (có tooltip) và/hoặc ẩn
`Ngày | Tuần` vào menu. **Luôn còn tối thiểu ~80px vùng kéo.** Ghi ngưỡng
chuyển (px) đề xuất.

#### 4.4 Bàn phím

- Nút cửa sổ **không** nằm trong vòng Tab của app (chuột là chính). `Alt+F4`
  và `Win+↑/↓` vẫn do Windows xử lý. Vẽ sẵn focus ring cho nút cửa sổ phòng khi
  cần.
- Tooltip: "Thu nhỏ", "Phóng to" / "Khôi phục", "Đóng" (hiện sau ~500ms).

#### 4.5 Các màn hình khác dùng chung thanh này

Mọi màn hình không có header lịch vẫn cần nút cửa sổ + vùng kéo:

- **Thiết lập lần đầu**: không có header; thêm một dải mỏng 32px trên cùng
  chỉ chứa vùng kéo + 3 nút (nền `bgColor-muted` cùng card, không đường kẻ).
- **Plan mode** (ẩn sidebar): header của plan mode (xem `PLAN-1 · light.png`)
  nhận nhóm nút cửa sổ ở cùng vị trí.
- **Dialog / popover mở ra**: nút cửa sổ vẫn thấy, nằm dưới lớp phủ mờ như phần
  còn lại của app (không nổi trên dialog).
- **Banner** (mất kết nối...) giữ chỗ dưới header như cũ.

#### 4.6 Khung và viền

Vẽ góc trên phải: viền 1px, góc cửa sổ **vuông** (Windows 11 bo góc cửa sổ gốc
~8px, nhưng khi tắt khung app không bo được; chấp nhận vuông, nêu nếu muốn
khác). Phóng to: không viền, nút Đóng sát mép.

### 5. Không làm

- Không vẽ menu bar (File/Edit...), không thêm tab, không search box trong
  header.
- Không thay đổi các control hiện có của header ngoài việc co lại khi hẹp.
- Không dùng Mica/acrylic, không gradient.
- Không emoji; icon nút cửa sổ là nét kẻ như mô tả.

### 6. Lệch khỏi design system (đã chủ đích)

- Nút cửa sổ 46×32 và icon nét 10px: theo chuẩn Windows, không có trong Primer.
- Màu hover đỏ cho nút Đóng: theo chuẩn Windows, dùng token danger của Primer.
- Không có bóng, góc vuông: giới hạn của iced.

### 7. Đầu ra mong muốn

1. Week view **light** và **dark** 1440×900 với header mới (không title bar).
2. Bảng trạng thái nút cửa sổ (4.2), light + dark.
3. Header ở 960px (4.3), light + dark.
4. Thiết lập lần đầu và Plan mode có thanh mới (4.5), ít nhất light.
5. Một artboard chú thích: vùng kéo, vùng nút, kích thước (px), token dùng.
6. Quyết định đã chọn cho các chỗ "vẽ cả hai, chọn một" (4.1) kèm lý do.

---

## Ghi chú cho người triển khai (không dán vào Claude Design)

- iced 0.14: `window::Settings { decorations: false, min_size, .. }`;
  `window::drag(id)`, `window::minimize`, `window::toggle_maximize`,
  `window::close`, `window::resize_events` đã dùng. Kéo mép: iced có
  `window::drag_resize(id, Direction)`; cần vùng bắt chuột 6px.
- Trạng thái phóng to / mất focus: theo dõi bằng `window::events()` hoặc
  `window::is_maximized`; mất focus có sự kiện `Unfocused`.
- Spike cần làm trước PRP: kiểm trên Windows 11 xem `decorations: false` có giữ
  được Aero Snap bằng kéo vào mép, `Win+↑/↓`, taskbar thu nhỏ/khôi phục, và
  autostart `--minimized` (OPS-4) vẫn đúng.
- Phương án 2 (giữ khung gốc, mở rộng client area qua Win32 `DWMWA`/winit) giữ
  Snap Layouts + bóng + bo góc nhưng khó hơn; nếu spike ở trên cho thấy mất
  quá nhiều thì quay lại cân nhắc.
- Trong `ui/shell.rs::header` nhóm nút mới là một kit component
  (`ui/kit/`), không đặt px/màu trong view (quy ước kit).
