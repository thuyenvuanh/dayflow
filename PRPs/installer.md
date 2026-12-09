# PRP: Bộ cài Windows + tự chạy cùng Windows

Status: implemented 2026-12-09 (chờ owner kiểm trên Windows, xem "Kết quả triển khai"). Approved 2026-12-09 (owner chốt Q1–Q11 theo cột "Đề xuất")
PRD ref: P1 "Bộ cài đặt (installer) và tự chạy cùng Windows" (làm trước dark mode, owner chốt 2026-12-08)
Features: OPS-4 (phụ thuộc OPS-3 icon/version trong exe, OPS-5 release workflow; cả hai đã xong)
Milestone: M5. Cỡ: ~1–2 ngày, 1 PR. Không phụ thuộc PRP nào khác.

## Mục tiêu

Owner tải **một file `Setup.exe`** từ trang Releases, bấm cài, không cần quyền
admin, và có:

- Dayflow trong Start menu (tìm bằng phím Windows), có icon.
- Tuỳ chọn **tự chạy khi đăng nhập Windows**, tắt/bật lại được trong
  Windows Settings mà không cần cài lại.
- Gỡ cài đặt sạch từ Settings > Apps, không mất cấu hình/mật khẩu nếu không
  muốn.
- Bản mới: tải Setup.exe mới, cài đè; cấu hình, mật khẩu, lựa chọn tự chạy giữ
  nguyên.

Zip portable (OPS-5) vẫn giữ song song.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Script Inno Setup `installer/dayflow.iss`, build trong `release.yml` và `ci.yml` | Tự cập nhật trong app (auto-update, kiểm tra bản mới) |
| Cài per-user vào `%LOCALAPPDATA%\Programs\Dayflow`, không UAC | Cài cho mọi user (Program Files), xem Q2 |
| Shortcut Start menu; shortcut desktop tuỳ chọn | Biểu tượng khay hệ thống (tray), đóng cửa sổ = chạy nền |
| Tự chạy khi đăng nhập (`HKCU\...\Run`) + cờ `--minimized` | Màn hình Settings trong app để bật/tắt tự chạy (Q3) |
| Nâng cấp cài đè, gỡ cài đặt, hỏi xoá dữ liệu khi gỡ | Ký code Authenticode (Q8) |
| Cờ `--forget-credentials` để bộ gỡ xoá mật khẩu đã lưu | MSIX, Microsoft Store, winget (để sau, xem "Về sau") |
| Kiểm thử cài/gỡ im lặng trên runner Windows | ARM64 |
| `docs/RELEASING.md`, README (mục cài đặt), ADR D8 | |

## Bối cảnh (đã kiểm trong code 2026-12-08)

- `ProjectDirs::from("", "", "Dayflow")` (crate `directories`) cho đường dẫn
  trên Windows:
  - cấu hình: `%APPDATA%\Dayflow\config\config.toml` (**Roaming**, không phải
    Local; gồm URL server, username, `UiState`, `[plan]`, `[ui]`);
  - log: `%LOCALAPPDATA%\Dayflow\data\logs\dayflow.YYYY-MM-DD.log`;
  - không có cache sự kiện trên đĩa (offline là P2).
- Mật khẩu: Windows Credential Manager, service `Dayflow`, account
  `<username>@<host>` (`secrets.rs`, `account_key`). Bộ cài không biết account
  nên không tự xoá được bằng `cmdkey` một cách chắc chắn → cần app giúp (xem
  "Gỡ cài đặt").
- `dayflow.exe` đã có icon + version (OPS-3, `build.rs`), CRT tĩnh, không
  console (`windows_subsystem = "windows"`). Không cần DLL nào kèm theo: bộ cài
  chỉ chép **một file exe** + `THIRD_PARTY_LICENSES.html`.
- `main.rs` đọc args trực tiếp (`--gallery`), chưa có parser.
- `release.yml`: job `build` (windows, token read-only) tạo `dist/`, job
  `publish` (ubuntu, `contents: write`) chạy `gh release create dist/*`. Thêm
  file vào `dist/` là đủ để lên Release.

## Thiết kế

### Chọn công cụ (ADR D8, đề xuất)

| Tiêu chí | **Inno Setup 7** | WiX/MSI (cargo-wix, `dist`) | MSIX | NSIS (cargo-packager) |
|---|---|---|---|---|
| Cài không cần admin (per-user) | Có sẵn: `PrivilegesRequired=lowest` | MSI per-user làm được nhưng vướng (ICE, `ALLUSERS=2`); `dist` mặc định Program Files, WiX v3 | Có | Có |
| Chạy được khi **không ký** | Có (SmartScreen cảnh báo 1 lần) | Có (cảnh báo) | **Không**: MSIX bắt buộc chữ ký tin cậy; chứng chỉ tự ký phải cài vào máy bằng quyền admin | Có (cảnh báo) |
| Tự chạy, shortcut, hỏi khi gỡ | Có sẵn (`[Tasks]`, `[Registry]`, `[Icons]`, Pascal script) | Được, XML dài, custom action phức tạp | Startup task qua manifest | Được, script riêng |
| Đóng app đang chạy khi nâng cấp | Restart Manager (`CloseApplications`) | Có (`util:CloseApplication`) | Có | Tự viết |
| Công cụ build trên `windows-latest` | `ISCC.exe`, một file `.iss` ~100 dòng | WiX v3 đã hết hỗ trợ; WiX v6+ có phí OSMF cho tổ chức có doanh thu | `makeappx` + `signtool` | `makensis` |
| Gỡ cài đặt trong Settings > Apps | Có | Có | Có | Có |

**Đề xuất: Inno Setup 7**, cài per-user. Lý do: không ký vẫn cài được, không
cần admin, mọi yêu cầu (shortcut, tự chạy, hỏi xoá dữ liệu khi gỡ, đóng app khi
nâng cấp) có sẵn trong một script ngắn, đọc được sau 3 tháng. MSIX bị loại vì
cần ký (Q8). MSI không mang lại gì thêm cho một người dùng duy nhất mà phức tạp
hơn (MSI chỉ đáng khi cần triển khai qua Group Policy/Intune).

Giấy phép Inno Setup: miễn phí, cho phép phân phối installer tạo ra; người dùng
thương mại được *đề nghị* mua license. Dayflow là app cá nhân, không bán →
không cần. Nếu sau này thương mại hoá thì xem lại (ghi trong RELEASING.md).

(Đã đổi khi implement, xem "Kết quả triển khai" S1.) Ghim phiên bản Inno Setup (7.1.x tại thời điểm viết, bản 7.1.1 ngày
2026-10-28) để build lặp lại được; nâng version là một PR riêng.

### Bố cục cài đặt

| Mục | Giá trị |
|---|---|
| `AppId` | Một GUID cố định, sinh một lần, **không bao giờ đổi** (đổi = Windows coi là app khác, nâng cấp hỏng) |
| `AppName` / `AppVersion` | `Dayflow` / truyền từ workflow: `ISCC /DAppVersion=<ver>` (lấy từ `Cargo.toml`, giống bước verify) |
| `AppPublisher` | `thuyenvuanh` (giống dòng bản quyền README) |
| Thư mục cài | `{autopf}\Dayflow` với `PrivilegesRequired=lowest` → `%LOCALAPPDATA%\Programs\Dayflow` (giống VS Code, GitHub Desktop) |
| File cài | `dayflow.exe`, `THIRD_PARTY_LICENSES.html` |
| Shortcut | Start menu `Dayflow` (không tạo thư mục con, không shortcut "Uninstall" vì Settings > Apps đã có); desktop: task tuỳ chọn, mặc định **tắt** (Q6) |
| Tự chạy | Task `autostart`, mặc định **bật** (Q3): `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Dayflow` = `"{app}\dayflow.exe" --minimized`, flag `uninsdeletevalue` |
| Kiến trúc | `ArchitecturesAllowed=x64compatible`, `ArchitecturesInstallIn64BitMode=x64compatible` (không dùng `SetupArchitecture`: chỉ có ở Inno 7, xem S1) |
| Windows tối thiểu | Windows 10 (`MinVersion=10.0`) |
| Ngôn ngữ bộ cài | Tiếng Anh (Q11) |
| Trang wizard | Bỏ trang chọn thư mục và chọn nhóm Start menu (`DisableDirPage=auto`, `DisableProgramGroupPage=yes`); còn: chọn task → cài → "Chạy Dayflow" |
| Nén | `Compression=lzma2/max`, `SolidCompression=yes` |
| Tên file | `dayflow-<ver>-windows-x64-setup.exe` (cùng quy ước với zip) |

Tại sao `HKCU\...\Run` mà không phải shortcut trong thư mục Startup: Windows
11 Settings > Apps > Startup (và Task Manager > Startup apps) liệt kê value này
và cho bật/tắt; Windows lưu lựa chọn ở khoá `StartupApproved` riêng, nên cài
đè bản mới **không** bật lại thứ owner đã tắt. Gỡ cài đặt xoá value.

### Thay đổi trong app (nhỏ)

1. **Parser args** `crates/dayflow-app/src/cli.rs`: hàm thuần
   `parse(args) -> Launch { Normal, Minimized, Gallery, ForgetCredentials }`
   (đơn giản, không thêm crate `clap`). Arg lạ bị bỏ qua + log warning (không
   có console để in lỗi).
2. **`--minimized`**: mở cửa sổ ở trạng thái thu nhỏ trên taskbar. Spike S2:
   iced 0.14 có `window::Settings` đủ để mở thẳng thu nhỏ không, hay phải
   `window::minimize` ngay sau khi mở (tránh nháy cửa sổ). Sync vẫn chạy bình
   thường, nên khi owner bấm vào taskbar dữ liệu đã sẵn.
3. **`--forget-credentials`**: không mở cửa sổ; đọc `config.toml`, nếu có
   server thì `OsStore::delete(account_key(server))`, ghi log, thoát mã 0 (kể
   cả khi không có config hay không có entry). Không bao giờ in/ghi mật khẩu.
   Dùng trait `SecretStore` nên test được bằng store giả.

Không thêm single-instance: mở hai lần vẫn ra hai cửa sổ như hiện tại (zip
cũng vậy). Ghi vào `docs/to-do.md` nếu owner thấy phiền.

### Nâng cấp

- Cùng `AppId` → Inno nhận ra bản cũ, cài đè vào cùng thư mục, nhớ task đã
  chọn lần trước (`UsePreviousTasks=yes`, mặc định), không hỏi lại thư mục.
- App đang chạy: `CloseApplications=yes` (Restart Manager) liệt kê
  `dayflow.exe` và đề nghị đóng; Restart Manager gửi yêu cầu đóng cửa sổ như
  bấm X. `RestartApplications=no`; trang cuối có ô "Launch Dayflow" (mặc định
  bật). Spike S3: kiểm iced đóng gọn khi nhận yêu cầu này. Rủi ro: một lần
  ghi đang bay có thể bị cắt (ghi là If-Match nên không hỏng dữ liệu server, tệ
  nhất là thay đổi đó không lưu); runbook khuyên đóng app trước khi cài.
- Hạ phiên bản (cài bản cũ hơn đè bản mới): cho phép, không hỏi (Q9), để có
  đường lùi khi bản mới lỗi. Config không có schema version, `serde` bỏ qua
  trường lạ, nên bản cũ đọc được config của bản mới.
- Cài bằng Setup.exe song song với zip: độc lập, cùng dùng một config và một
  mật khẩu (cùng `ProjectDirs`, cùng service Credential Manager). Đây là điều
  mong muốn: chuyển từ zip sang bộ cài không phải nhập lại gì.

### Gỡ cài đặt

Luôn xoá: `dayflow.exe`, `THIRD_PARTY_LICENSES.html`, thư mục cài, shortcut,
value `Run`, mục trong Settings > Apps. App đang chạy → Restart Manager đóng
như khi nâng cấp.

Dữ liệu người dùng (Q5): khi gỡ **có giao diện**, cửa sổ gỡ có thêm một bước
"Uninstall options" (trước khi xoá file) với ô tick, mặc định **không tick**:

> [ ] Also remove my Dayflow settings, logs and saved password
> [Uninstall] [Cancel]

(Ban đầu là hộp thoại Yes/No hiện giữa lúc gỡ; owner đổi 2026-12-09 thành một
bước trong bộ gỡ có ô tick. Inno không có trang wizard cho bộ gỡ, nên bước này
là một trang thêm vào `UninstallProgressForm` trong
`InitializeUninstallProgressForm`. Hộp xác nhận chuẩn "Are you sure…" của Inno
vẫn hiện trước, không tắt được.)

- **Không tick** (và mọi lần gỡ im lặng `/SILENT`, `/VERYSILENT`): giữ nguyên config,
  log, mật khẩu. Cài lại là dùng tiếp ngay.
- **Tick**: theo thứ tự, (1) chạy `"{app}\dayflow.exe" --forget-credentials`
  và đợi (trước khi exe bị xoá), (2) xoá `{userappdata}\Dayflow` (config) và
  `{localappdata}\Dayflow` (log). Lưu ý `{localappdata}\Programs\Dayflow` là
  thư mục cài, khác `{localappdata}\Dayflow`; script chỉ xoá đúng hai đường dẫn
  này, không dùng wildcard.

Việc xoá chạy trong `CurUninstallStepChanged(usUninstall)`. Không
dùng `[UninstallDelete]` cho dữ liệu vì nó chạy vô điều kiện.

### Workflow

**`release.yml`, job `build`** (sau bước Package, trước upload):

```yaml
- name: Install Inno Setup
  # Ghim version + kiểm SHA256 của file cài tải từ jrsoftware.org (spike S1:
  # runner có sẵn Inno không, choco có bản 7.1.x không; chọn cách nào ghim được).
- name: Build installer
  run: |
    iscc //DAppVersion="$VER" //DSourceDir="$PWD/target/release" \
         //DLicenses="$PWD/dist/THIRD_PARTY_LICENSES.html" \
         //O"$PWD/dist" installer/dayflow.iss
    (cd dist && sha256sum *.zip *-setup.exe > SHA256SUMS.txt)
- name: Smoke test installer
  # cài im lặng → kiểm file + Run value → gỡ im lặng → kiểm đã sạch
```

(Bước Package hiện sinh `THIRD_PARTY_LICENSES.html` thẳng vào thư mục zip rồi
xoá; đổi để sinh một lần ra chỗ dùng chung cho cả zip và installer. `//` là do
Git Bash đổi `/D` thành đường dẫn; hoặc chạy bước này bằng `pwsh`.)

`SHA256SUMS.txt` liệt kê cả hai file. Job `publish` không đổi (`dist/*`).
Release notes header thêm: Setup.exe là cách cài khuyên dùng; zip cho ai muốn
portable; SmartScreen như cũ.

**`ci.yml`, job `windows`**: build installer giống trên (version
`0.0.0-ci` hoặc version Cargo) + smoke test, upload artifact
`dayflow-windows-setup` cạnh `dayflow-windows`, để owner thử bộ cài từ một PR
mà không cần tag (Q10). Thêm ~1 phút.

**Smoke test** (bash/pwsh, chạy trên runner, user thường):

1. `setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /TASKS="autostart" /LOG=install.log`
2. Có `%LOCALAPPDATA%\Programs\Dayflow\dayflow.exe`; `reg query HKCU\...\Run /v Dayflow` có `--minimized`; có khoá Uninstall dưới HKCU.
3. Tạo một `%APPDATA%\Dayflow\config\config.toml` giả.
4. `unins000.exe /VERYSILENT /SUPPRESSMSGBOXES` → thư mục cài, Run value, khoá Uninstall đã mất; **config giả vẫn còn** (gỡ im lặng không xoá dữ liệu).

Không chạy app trong smoke test (cần GPU/cửa sổ).

## Các bước triển khai

1. Spike S1–S3 (xem dưới), ghi kết quả vào PRP.
2. `cli.rs` + `--minimized` + `--forget-credentials` trong `main.rs`, unit test.
3. `installer/dayflow.iss` (AppId mới, các mục ở "Bố cục"), Pascal script gỡ.
4. `release.yml`: cài Inno ghim version, build installer, smoke test, checksum
   cả hai file, sửa notes header. `ci.yml`: build + smoke + artifact.
5. Docs: ADR D8 trong `docs/DESIGN.md`; `docs/RELEASING.md` (installer,
   AppId không được đổi, nâng Inno, giấy phép Inno); README mục "Cài đặt"
   (Setup.exe vs zip, SmartScreen, tự chạy tắt ở Settings > Apps > Startup,
   dữ liệu nằm đâu); `CLAUDE.md` Layout + Status; `FEATURES.md` OPS-4.
6. Owner thử trên Windows với artifact CI (checklist "Thủ công"), rồi tag
   rc (`v0.x.0-rc.1`) để thử đường Release thật.

## Kiểm thử

**Unit** (`dayflow-app`):

- `cli::parse`: không arg → Normal; `--minimized`; `--gallery`;
  `--forget-credentials`; arg lạ bị bỏ qua; hai cờ cùng lúc → cờ ưu tiên rõ
  ràng (`--forget-credentials` thắng, vì nó không mở cửa sổ).
- `forget_credentials(config, store)`: có server → entry bị xoá; không config
  / không server / không entry → Ok, không lỗi; dùng store giả trong bộ nhớ.

**CI**: `ISCC` compile thành công + smoke test cài/gỡ im lặng (ở trên).

**Thủ công trên Windows** (owner, máy thật hoặc Windows Sandbox):

| Ca | Kỳ vọng |
|---|---|
| Tải Setup.exe từ Release, chạy | SmartScreen cảnh báo 1 lần (More info → Run anyway); **không** hỏi UAC |
| Cài mặc định | Start menu có "Dayflow" có icon; không có icon desktop; app mở ở trang cuối |
| Đăng xuất/đăng nhập lại | Dayflow tự mở, thu nhỏ trên taskbar, không nháy; bấm vào thấy dữ liệu đã sync |
| Settings > Apps > Startup, tắt Dayflow, cài đè bản mới | Vẫn tắt |
| Nâng cấp khi app đang mở | Bộ cài đề nghị đóng app, cài xong mở lại được, config + mật khẩu còn |
| Mở app sau khi cài (không qua bộ cài) | Không có cảnh báo SmartScreen |
| Gỡ, chọn No | Hết app/shortcut/autostart; cài lại dùng ngay không nhập mật khẩu |
| Gỡ, chọn Yes | Thêm: Credential Manager không còn mục `Dayflow`; `%APPDATA%\Dayflow`, `%LOCALAPPDATA%\Dayflow` không còn |
| Scale 150% | Wizard không vỡ chữ (Inno 7 hỗ trợ per-monitor DPI) |

## Rủi ro

- **SmartScreen**: Setup.exe tải từ web có Mark-of-the-Web → cảnh báo "Windows
  protected your PC" mỗi bản mới (exe không ký thì danh tiếng tính theo từng
  file). `dayflow.exe` do bộ cài chép ra **không** có Mark-of-the-Web nên mở
  app và tự chạy không bị hỏi. Chấp nhận cho app cá nhân.
- **Smart App Control** (Windows 11, chỉ bật trên máy cài mới): nếu đang bật,
  nó **chặn hẳn** exe không ký, không có nút "Run anyway". Owner kiểm trong
  Windows Security > App & browser control > Smart App Control; nếu bật thì cần
  ký (Q8) hoặc tắt SAC (không bật lại được nếu không cài lại Windows).
- **Antivirus báo nhầm**: installer Inno không ký đôi khi bị Defender/AV khác
  đánh dấu. Nếu gặp: gửi file cho Microsoft xét lại (miễn phí), ghi trong runbook.
- **Đổi `AppId`** làm hỏng nâng cấp (hai bản song song). Comment to trong
  `.iss` + RELEASING.md.
- **Restart Manager đóng app khi đang ghi**: xem "Nâng cấp".

## Spike

- **S1** Cách có Inno Setup 7.1.x trên `windows-latest` ghim được version: có
  sẵn trên image không; `choco install innosetup --version=...`; hay tải
  installer chính thức + kiểm SHA256 rồi cài im lặng. Chọn cách ghim được và
  không cần token.
- **S2** iced 0.14: mở cửa sổ thu nhỏ ngay từ đầu, không nháy.
- **S3** Restart Manager gửi `WM_CLOSE`/`WM_QUERYENDSESSION`; iced/winit thoát
  gọn, log ghi xong.

## Về sau (không làm trong PRP này)

- **winget**: gửi manifest vào `microsoft/winget-pkgs` trỏ tới Setup.exe trên
  Release (`winget install Dayflow`). Cần repo public + URL ổn định (đã có).
  Không giúp SmartScreen.
- **Ký code**: Azure Artifact Signing (trước là Trusted Signing, thuê bao hàng
  tháng, xác minh danh tính cá nhân chỉ mở cho một số nước) hoặc chứng chỉ
  thương mại. Khi có thì ký cả `dayflow.exe` lẫn Setup.exe trong job `build`.
- **Tray + đóng cửa sổ = chạy nền**: hợp với tự chạy, nhưng là thay đổi UX,
  cần PRP riêng.
- **Bật/tắt tự chạy trong app**: nếu sau này có màn hình Settings.

## Owner chốt

Owner chốt 2026-12-09: tất cả theo cột "Đề xuất".

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Công cụ bộ cài? | **Inno Setup 7** (Setup.exe). Không MSIX (bắt buộc ký), không MSI (phức tạp, không lợi gì cho 1 người dùng) |
| Q2 | Cài cho user hiện tại hay cho mọi user? | **Chỉ user hiện tại**, `%LOCALAPPDATA%\Programs\Dayflow`, không hỏi UAC; không có lựa chọn "all users" |
| Q3 | Bật/tắt tự chạy ở đâu? | **Ô chọn trong bộ cài, mặc định bật**; tắt/bật lại ở Settings > Apps > Startup (Windows tự nhớ khi nâng cấp). Không làm setting trong app |
| Q4 | Khi tự chạy lúc đăng nhập, cửa sổ ra sao? | **Mở thu nhỏ trên taskbar** (`--minimized`), sync chạy ngầm; bấm vào là thấy lịch đã cập nhật |
| Q5 | Gỡ cài đặt làm gì với config, log, mật khẩu? | **Hỏi một lần, mặc định giữ lại**; gỡ im lặng luôn giữ. Chọn xoá thì xoá cả mật khẩu trong Credential Manager |
| Q6 | Shortcut desktop? | **Có ô chọn, mặc định tắt**; Start menu luôn có |
| Q7 | Còn phát hành zip portable? | **Có**, song song Setup.exe, cùng dùng config + mật khẩu |
| Q8 | Ký code để bỏ cảnh báo SmartScreen? | **Chưa** (cần thuê bao/chứng chỉ trả phí). Xem lại nếu Smart App Control chặn hoặc có người khác dùng |
| Q9 | Cho cài bản cũ hơn đè bản mới? | **Cho phép, không hỏi** (đường lùi khi bản mới lỗi) |
| Q10 | Build bộ cài trong CI cho mỗi PR? | **Có**, artifact `dayflow-windows-setup` để owner thử không cần tag (+~1 phút CI) |
| Q11 | Ngôn ngữ của bộ cài? | **Tiếng Anh**: Inno không có bản tiếng Việt chính thức; app vẫn tiếng Việt. Muốn tiếng Việt thì dùng bản dịch cộng đồng (phải kiểm giấy phép + chất lượng) |

## Kết quả triển khai (2026-12-09)

Code: `installer/dayflow.iss`, `scripts/build-installer.ps1`,
`scripts/test-installer.ps1`, `crates/dayflow-app/src/cli.rs`, `main.rs`
(`run_app`, `forget_credentials`), `secrets::forget`; workflow `ci.yml` (artifact
`dayflow-windows-setup`) và `release.yml` (Setup.exe trong Release, checksum cả
hai file, notes mới). ADR D8 trong `docs/DESIGN.md`.

Lệch so với plan:

- **S1**: image `windows-latest` (Windows Server 2025) có sẵn **Inno Setup 6.7.1**
  (runner-images README). Môi trường cloud không tải được từ jrsoftware.org /
  chocolatey để kiểm hash, nên **không ghim chính xác** 7.1.x: dùng bản có sẵn,
  `build-installer.ps1` tìm `ISCC.exe` (Inno 7 hoặc 6) và từ chối bản < 6.7.
  Script chỉ dùng tính năng có ở 6.7 (bỏ `SetupArchitecture`).
- **S2**: iced 0.14 không có `window::Settings.minimized`. `--minimized` mở cửa
  sổ bình thường rồi task khởi động gọi `window::latest()` → `window::minimize`
  (task boot chạy sau khi cửa sổ mở). Có thể nháy cửa sổ một khung hình; nếu
  không minimize được thì cửa sổ vẫn mở bình thường (không bao giờ bị ẩn).
  Cần owner kiểm.
- **S3**: chưa kiểm được ở cloud (cần Windows có app đang mở). Owner kiểm ca
  "Nâng cấp khi app đang mở".
- Bỏ tick "autostart" khi cài đè: `[Registry]` chỉ ghi, nên `CurStepChanged`
  xoá value `Run` cũ khi task tắt (có trong smoke test).
- Smoke test thêm: `dayflow.exe --forget-credentials` thoát mã 0 trên máy chưa
  có config; cài đè không chọn autostart thì value `Run` mất; shortcut Start menu.

Chưa kiểm ở cloud (không chạy được Windows): toàn bộ bảng "Thủ công" ở trên.
CI Windows chạy build + smoke test trên mỗi PR.
