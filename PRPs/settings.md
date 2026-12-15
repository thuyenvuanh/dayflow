# PRP: Màn hình Cài đặt (UI-11)

Status: implemented 2026-12-13 (owner giao làm đến hết, Q1–Q10 theo mặc định; chờ owner thử E2E trên Windows). Design v3: nhánh `feature/icon-design`, `docs/design/v3/Settings*.dc.html`
PRD ref: UI (app desktop gọn, tuỳ chỉnh được); CFG-3
Features: UI-11 (phụ thuộc UI-1, KIT-*, CFG-1, P1-DARK, UI-10)
Milestone: sau M5. Cỡ: M. Làm trong **một PR** (A + B) theo yêu cầu owner.
Phân tích PM: `docs/notes/2026-12-13-settings-pm-feedback.md`.
Brief thiết kế: `docs/design-brief-settings.md` (design v3, owner làm trong
Claude Design).

## Mục tiêu

Một hộp Cài đặt duy nhất cho các tuỳ chọn đang rải rác (menu Giao diện ở
sidebar, bánh răng mở màn Thiết lập tài khoản, `[ui] timezone` và
`[plan] reminder` chỉ sửa tay trong `config.toml`). Mở bằng bánh răng sidebar
và `Ctrl+,`; đổi xong **áp dụng ngay**, không khởi động lại, không nút Lưu.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Dialog lớn, thanh mục trái, 4 mục (bảng dưới) | Công tắc thông báo `[notify] enabled` (thêm khi PRP `notifications` merge; chừa chỗ, Q6) |
| Giao diện: màu (system/sáng/tối), múi giờ, đặt lại độ rộng sidebar | Tìm kiếm trong Cài đặt, import/export, "khôi phục mặc định" toàn cục |
| Lên kế hoạch: giờ nhắc `[plan] reminder` | Lịch ẩn/hiện, Plan 1/3 ngày (giữ ở sidebar/phím tắt) |
| Khởi động: tự chạy cùng Windows (Registry) | Nhiều tài khoản, chọn đầu tuần, 12/24h |
| Tài khoản: xem server/user, "Sửa kết nối…", "Quên mật khẩu đã lưu" | Đổi thao tác của màn Thiết lập (CFG-1) |
| Kit: `toggle`, `nav_list`; `Ctrl+,`; tooltip bánh răng | |

## Thiết kế

### Hình thức (Q1)

`kit::dialog` hiện có (nền phủ, card, chân cố định theo DE006), **không phải
`Screen` mới**: giữ nguyên `MainState` (lưới, cuộn, popover) phía sau, bỏ hẳn
chiêu `suspended` mà bánh răng đang dùng cho Thiết lập. Bánh răng mở dialog
Cài đặt; "Sửa kết nối…" mới chuyển sang `Screen::Setup` (đường cũ, giữ
`suspended`/Huỷ khôi phục).

### Mục và nguồn dữ liệu

| Mục | Hàng | Nguồn / đích | Áp dụng |
|---|---|---|---|
| Giao diện | Màu | `ui.theme` (có sẵn, `Message::SetTheme`) | tức thì |
| | Độ rộng sidebar + Đặt lại | `ui.sidebar_width` (`Message::SidebarReset`) | tức thì |
| | Múi giờ | `ui.timezone` (`None` = theo máy) | tức thì, xem dưới |
| Lên kế hoạch | Nhắc mỗi tối (công tắc + giờ) | `plan.reminder` | ghi khi giờ hợp lệ |
| Khởi động | Tự chạy cùng Windows | Registry `HKCU\...\Run` giá trị `Dayflow` | tức thì |
| Tài khoản | URL, user, trạng thái mật khẩu | `config.server`, `secrets` | – |
| | Sửa kết nối… / Quên mật khẩu | `Screen::Setup` / `secrets::forget` | sau xác nhận |

### Mã (đường dẫn dự kiến)

- `ui/settings.rs`: view thuần `view(&SettingsView) -> Element`, không giữ logic.
- `app/settings.rs`: `SettingsState { section, tz_query, reminder_text, reminder_err, autostart: Option<bool>, confirm_forget }` trong `MainState.settings: Option<_>`; `Message::Settings(settings::Msg)`; `Message::OpenSettings` đổi nghĩa (mở dialog), `Message::EditAccount` thay cho hành vi cũ.
- `ui/kit/toggle.rs` (ToggleSwitch) và `ui/kit/nav_list.rs`; token Primer ghi trong `kit/` + gallery (`--gallery`).
- Focus: `FocusChain` riêng cho dialog (thanh mục, rồi các control của mục đang chọn, rồi Đóng); mũi tên lên/xuống đổi mục, `Esc` đóng, `Ctrl+,` mở/đóng. Khi dialog mở, trang phía sau không nhận phím (cùng cách form/dialog hiện tại, `app.rs` "the page behind it does not move").
- `dayflow-core::config`: thêm hàm thuần `parse_reminder(&str) -> Option<String>` (chuẩn hoá `H:MM`/`HH:MM` → `HH:MM`) dùng chung với `check_reminder`; không thêm field config mới ở PR A.

### Múi giờ áp dụng ngay (Q3)

Hiện `localtz::detect` chạy một lần khi khởi tạo. Đổi: `Message::SetTimezone(Option<Tz>)` đặt `self.config.ui.timezone`, chạy lại `localtz::detect`, gán `self.zone`, rồi `rebuild()` + reset cache lưới (như hot-switch theme). Event lưu theo thực thể UTC/zone gốc nên chỉ hiển thị đổi; **không** refetch. Danh sách: `chrono_tz::TZ_VARIANTS` (đã phụ thuộc), lọc theo ô gõ, mục đầu "Theo máy (<tên>)". Cờ fallback UTC ở header giữ nguyên.

### Tự chạy cùng Windows (PR B, Q4)

`autostart.rs` (`cfg(windows)`, stub `false` trên Linux dev): đọc/ghi `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Dayflow` = `"<exe>" --minimized` **đúng giá trị bộ cài ghi** (OPS-4), nên gỡ cài đặt (`uninsdeletevalue`) vẫn dọn sạch. Công tắc = đọc Registry mỗi lần mở mục (không lưu cờ trong config, tránh lệch). Dùng crate `winreg` (MIT, qua `cargo deny`); lỗi ghi → Notice đỏ trong hàng, công tắc về giá trị thật. Bản zip (không bộ cài): vẫn ghi `current_exe()`; nếu exe bị chuyển chỗ, bật/tắt lại sẽ sửa.

### Tài khoản

Hiện `server.url` (rút gọn giữa), `username`, dòng "Mật khẩu: đã lưu trong Windows Credential Manager" (đọc `secrets` chỉ để biết có/không, **không** lấy giá trị). "Quên mật khẩu đã lưu" → dialog xác nhận → `secrets::forget` (đã có từ OPS-4) → mở `Screen::Setup` (`SetupState` sẵn có, hỏi lại mật khẩu). Không in mật khẩu ở bất kỳ log nào.

### Văn bản (design:ux-copy)

Nhãn tiếng Việt ngắn, động từ rõ: "Chế độ màu", "Múi giờ", "Nhắc lên kế hoạch mỗi tối", "Tự chạy cùng Windows", "Sửa kết nối…", "Quên mật khẩu đã lưu". Lỗi giờ: "Nhập giờ dạng 21:00". Xác nhận: "Dayflow sẽ hỏi lại mật khẩu ở lần mở sau."

### Trợ năng (design:accessibility-review)

Mọi control vào được bằng Tab/mũi tên; focus ring 2px; công tắc có nhãn đọc được ("Tự chạy cùng Windows, đang bật"); tương phản theo token Primer (AA); lỗi không chỉ dựa vào màu (có chữ).

## Các bước triển khai

**PR A** (sau khi owner gửi design v3 và duyệt PRP)
1. Kit: `toggle`, `nav_list` + gallery + test token/metric.
2. `app/settings.rs`, `ui/settings.rs`, `Ctrl+,`, đổi bánh răng/tooltip; `EditAccount` giữ đường cũ tới Thiết lập.
3. Mục Giao diện (màu, sidebar reset, múi giờ hot-apply).
4. Mục Lên kế hoạch (giờ nhắc, validate, ghi config).
5. Mục Tài khoản (+ forget có xác nhận).
6. Cập nhật CLAUDE.md, FEATURES.md, DESIGN.md (D11), PRP Status.

**PR B** — `autostart.rs` + mục Khởi động + spike S1 (dưới).

## Kiểm thử

- Unit (`dayflow-core`): `parse_reminder` (hợp lệ/sai/rỗng); config round-trip không ghi field mặc định.
- Unit (`app/tests.rs`, kiểu hiện có): mở/đóng bằng `Ctrl+,`/`Esc`; chọn mục bằng mũi tên; `SetTimezone` đổi `zone` và `days` hiển thị đúng; giờ sai không ghi config; "Đặt lại" xoá `sidebar_width`; forget cần xác nhận, huỷ không xoá.
- Unit: `autostart` lớp trừu tượng (trait `RunKey`) với bản fake: bật ghi đúng chuỗi `--minimized`, tắt xoá, lỗi giữ trạng thái thật.
- Gallery/ảnh chụp headless (Xvfb + lavapipe) light/dark, so với design v3.
- Thủ công trên Windows (owner, artifact CI): đổi theme, múi giờ (sự kiện nhảy giờ đúng), giờ nhắc; bật tự chạy rồi kiểm Task Manager > Startup và khởi động lại; gỡ cài đặt dọn khoá; chỉ dùng bàn phím; 125–150% scale; cửa sổ 960×640.
- Spike **S1**: ghi `Run` bằng `winreg` từ exe đã cài khớp giá trị bộ cài (cùng tên khoá, cùng cờ).

## Rủi ro / câu hỏi mở

Mặc định = đề xuất; owner đổi bằng cách trả lời ở PR.

| # | Câu hỏi "Owner chốt" | Mặc định |
|---|---|---|
| Q1 | Hình thức: dialog 760×560 có thanh mục trái, hay trang riêng thay vùng chính? | **Dialog** (giữ trạng thái phía sau, ít hạ tầng mới; Primer/GitHub Desktop cùng kiểu) |
| Q2 | Áp dụng ngay hay có nút Lưu/Huỷ? | **Áp dụng ngay**; ô tự do chỉ ghi khi hợp lệ |
| Q3 | Múi giờ đổi có hiệu lực ngay (không khởi động lại)? | **Có**, dựng lại lưới |
| Q4 | Tự chạy cùng Windows ghi thẳng Registry (không lưu cờ trong config)? | **Có**, công tắc phản ánh Registry |
| Q5 | Độ rộng sidebar: chỉ nút "Đặt lại" (không ô số)? | **Có** |
| Q6 | Công tắc thông báo vào lúc nào? | PR của `notifications` thêm hàng vào mục "Thông báo và khởi động"; PR A vẽ hàng "Sắp có" bị khoá nếu design v3 có |
| Q7 | Bánh răng: mở Cài đặt (Sửa kết nối thành nút trong mục Tài khoản)? | **Có**; thêm `Ctrl+,` |
| Q8 | "Quên mật khẩu đã lưu" nằm trong Cài đặt, có xác nhận? | **Có** |
| Q9 | Tách 2 PR (A khung + B tự chạy) hay gộp một? | **Hai PR** (B cần spike Windows) |
| Q10 | Nút Giao diện ở sidebar giữ hay bỏ khi đã có Cài đặt? | **Giữ** (đổi nhanh, dùng hằng ngày) |

Rủi ro: (1) `Registry` chỉ kiểm được trên Windows → spike S1 + fake trong test;
(2) hot-apply múi giờ chạm `rebuild()`/popover đang mở → đóng popover khi đổi,
test riêng; (3) thêm `winreg` cần qua `cargo deny licenses` (MIT, dự kiến ổn);
(4) design v3 lệch brief → cập nhật PRP trước khi code.

## Kết quả triển khai (2026-12-13)

Theo design v3 (`Settings.dc.html`, `SettingsStates.dc.html`, `SettingsSpec.dc.html`).

- Kit: `toggle` (ToggleSwitch 40×22 + chữ Bật/Tắt), `nav_list`, `dialog::split_dialog_layer` (760×560 tối đa, chừa 32px hai bên và 80px trên/dưới), `select::combo` (popup tuỳ ý), `Icon::Person`, token `bg_neutral_emphasis` (đã thêm vào `gen-kit-tokens.py`). `Anchored` nay chuyển `operate` xuống popup (để focus được ô lọc nằm trong popup).
- App: `app/settings.rs` (state, Tab/↑↓/←→/Enter/Esc, áp dụng ngay), `ui/settings.rs` (view), `autostart.rs` (`RunKey` + registry qua `winreg`, bản giả cho test và Linux), `secrets::has_saved_password`. `Ctrl+,` và bánh răng mở/đóng; "Sửa kết nối…" đi đường cũ (`Screen::Setup`, Huỷ khôi phục Main).
- Múi giờ áp dụng ngay (`set_timezone` → `after_navigation`, không khởi động lại); danh sách có ô lọc theo từ, kết quả chứa nguyên cụm gõ lên trước.
- Giờ nhắc: chỉ ghi giá trị hợp lệ; lỗi báo sau 500ms ngừng gõ, khi Enter hoặc rời ô; tắt công tắc giữ lại chữ để bật lại.
- Tự chạy: đọc registry mỗi lần mở dialog, ghi lại đúng chuỗi của bộ cài, đọc ngược sau khi ghi, tôn trọng "tắt" của Task Manager (`StartupApproved`); lỗi ghi hiện trong hàng.
- Hàng "Thông báo nhắc nhở" ban đầu vẽ "Sắp có" (khoá); đã thành công tắc thật `[notify] enabled` (2026-12-15, áp dụng ngay: tick thông báo theo cờ, tray tạo/gỡ ngay; tắt thì đóng cửa sổ = thoát).

Lệch so với PRP/design, chủ ý:

- Không làm `Home`/`End` trên thanh mục (design có ghi): subscription phím hiện chưa phân phối hai phím này; ↑/↓ đủ cho 4 mục. Làm khi có thêm mục.
- Chuột bấm không dời vòng focus của dialog (chỉ phím Tab/mũi tên); nhất quán với các dialog hiện có.
- Mở Cài đặt bị chặn khi đang mở form/dialog khác và trong Plan mode (bánh răng không hiện ở đó; `Ctrl+,` bỏ qua).
- Chưa thêm toggle/nav vào gallery (`--gallery`).

## Thủ công trên Windows (owner thử, artifact CI)

1. `Ctrl+,` và bánh răng mở/đóng; `Esc`, ✕, bấm nền cũng đóng; focus về bánh răng.
2. Giao diện: đổi Theo Windows/Sáng/Tối (nút phải đổi ngay); "Đặt lại" sidebar sau khi kéo; chọn múi giờ khác (giờ trên lưới nhảy đúng, header đổi nhãn GMT), gõ lọc, ↑/↓/Enter; "Dùng múi giờ của máy".
3. Lên kế hoạch: bật/tắt, gõ giờ sai (báo lỗi) và đúng (`config.toml` đổi); đóng/mở lại app.
4. Khởi động và thông báo: bật rồi mở Task Manager > Khởi động (thấy Dayflow, lệnh có `--minimized`); tắt trong Task Manager rồi mở lại dialog (công tắc phải Tắt); bật lại; khởi động lại Windows; sau gỡ cài đặt khoá `Run` bị dọn. Công tắc "Thông báo nhắc nhở": tắt → icon tray biến mất, đóng cửa sổ thì thoát, không có toast; bật lại → tray hiện lại, toast tới hẹn.
5. Tài khoản: thông tin đúng, mật khẩu "Đã lưu"; "Sửa kết nối…" rồi Huỷ về lại lịch; "Quên mật khẩu đã lưu" → xác nhận → màn Thiết lập hỏi lại mật khẩu.
6. Chỉ bàn phím (Tab/Shift+Tab, mũi tên, Space/Enter); 125–150% scale; cửa sổ 960×640 (nội dung cuộn, chân cố định); light + dark.
