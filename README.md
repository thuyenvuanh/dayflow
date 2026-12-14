# Dayflow

App lịch CalDAV native cho Windows, viết bằng Rust + [iced](https://iced.rs).

![Month view](docs/images/skeleton-month-view.png)

## Cài đặt

Tải ở trang [Releases](https://github.com/thuyenvuanh/dayflow/releases):

- `dayflow-<version>-windows-x64-setup.exe` (khuyên dùng): cài cho user hiện tại
  vào `%LOCALAPPDATA%\Programs\Dayflow`, không cần quyền admin, có Start menu và
  tuỳ chọn tự chạy khi đăng nhập. Bản mới: chạy Setup.exe mới, cài đè.
- `dayflow-<version>-windows-x64.zip`: bản portable, giải nén và chạy `dayflow.exe`.

Dayflow chưa ký code: SmartScreen hiện "Windows protected your PC", bấm
**More info** → **Run anyway**. Kiểm file tải về bằng `SHA256SUMS.txt`.

- Tắt/bật tự chạy: Settings > Apps > Startup (hoặc Task Manager > Startup apps).
- Gỡ: Settings > Apps > Installed apps > Dayflow. Bộ gỡ có ô tick (mặc định không tick) để xoá cả cấu hình,
  log và mật khẩu đã lưu; không tick thì giữ lại để cài lại dùng tiếp.
- Dữ liệu: cấu hình `%APPDATA%\Dayflow\config\config.toml`, log
  `%LOCALAPPDATA%\Dayflow\data\logs\`, mật khẩu trong Windows Credential Manager
  (mục `Dayflow`). Bộ cài và zip dùng chung các chỗ này.

## Chạy từ mã nguồn

```sh
cargo run
```

Build bản release: `cargo build --release -p dayflow-app` → `target/release/dayflow.exe`.
Cách ra bản: [docs/RELEASING.md](docs/RELEASING.md).
CI build sẵn `dayflow.exe` (artifact `dayflow-windows`) và bộ cài (artifact
`dayflow-windows-setup`) cho mỗi PR.

## Cấu hình

File `%APPDATA%\Dayflow\config\config.toml` (chưa có UI để nhập, sẽ có ở PoC):

```toml
[server]
url = "https://cal.example.com/alice/"
username = "alice"
```

Thông báo nhắc nhở (toast Windows khi alarm của event tới giờ; app phải đang chạy,
đóng cửa sổ sẽ hỏi có chạy nền ở khay hệ thống không). Các giá trị là mặc định:

```toml
[notify]
enabled = true            # false: tắt toast
catch_up_minutes = 15     # bù nhắc nhở lỡ khi mở app / máy dậy; 0 = không bù
close_behavior = "ask"    # ask | background | quit
```

Mật khẩu không nằm trong file này; sẽ lưu ở Windows Credential Manager.

## Tài liệu

- [CLAUDE.md](CLAUDE.md): stack, lệnh build/test, quy ước
- [docs/PRD.md](docs/PRD.md), [docs/DESIGN.md](docs/DESIGN.md)
- [PRPs/](PRPs/): plan cho từng feature

© thuyenvuanh. All rights reserved. Giấy phép thư viện bên thứ ba: `THIRD_PARTY_LICENSES.html` trong mỗi bản phát hành.
