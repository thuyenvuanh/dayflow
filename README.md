# Dayflow

App lịch CalDAV native cho Windows, viết bằng Rust + [iced](https://iced.rs).

![Month view](docs/images/skeleton-month-view.png)

## Chạy

```sh
cargo run
```

Build bản release: `cargo build --release -p dayflow-app` → `target/release/dayflow.exe`.
Bản phát hành (zip) tải ở trang [Releases](https://github.com/thuyenvuanh/dayflow/releases); cách ra bản: [docs/RELEASING.md](docs/RELEASING.md).
CI cũng build sẵn `dayflow.exe` (artifact `dayflow-windows`) cho mỗi PR.

## Cấu hình

File `%APPDATA%\Dayflow\config\config.toml` (chưa có UI để nhập, sẽ có ở PoC):

```toml
[server]
url = "https://cal.example.com/alice/"
username = "alice"
```

Mật khẩu không nằm trong file này; sẽ lưu ở Windows Credential Manager.

## Tài liệu

- [CLAUDE.md](CLAUDE.md): stack, lệnh build/test, quy ước
- [docs/PRD.md](docs/PRD.md), [docs/DESIGN.md](docs/DESIGN.md)
- [PRPs/](PRPs/): plan cho từng feature

© Dayflow owner. All rights reserved. Giấy phép thư viện bên thứ ba: `THIRD_PARTY_LICENSES.html` trong mỗi bản phát hành.
