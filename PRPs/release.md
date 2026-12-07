# PRP: Release tự động (tag → GitHub Release)

Status: draft (chờ owner duyệt)
PRD ref: P1 "Bộ cài đặt (installer)" (mục P1); không có R nào trong P0
Features: OPS-5 (mới); chuẩn bị chỗ cho OPS-4 (bộ cài) gắn vào sau
Milestone: M3 (khi owner bắt đầu dùng thật, cùng lúc OPS-3). Làm được ngay, không phụ thuộc PRP nào. Cỡ: ~1–2 ngày, 1 PR.

## Mục tiêu

Owner ra bản mới bằng một lệnh:

```sh
git tag v0.2.0 && git push origin v0.2.0
```

GitHub Actions tự build trên Windows, kiểm tra, đóng gói `dayflow.exe` thành
zip, tạo **GitHub Release** đúng tên tag, đính zip + checksum, và tự sinh
release notes từ các PR đã merge. Owner (hoặc ai khác) tải bản chạy được từ
trang Releases, không cần Rust.

Hiện tại CI đã build `dayflow.exe` nhưng chỉ là *workflow artifact*: hết hạn
sau 90 ngày, phải đăng nhập GitHub mới tải được, không gắn với phiên bản nào.

## Phạm vi / ngoài phạm vi

| Trong phạm vi | Ngoài phạm vi |
|---|---|
| Workflow `.github/workflows/release.yml`, chạy khi push tag `v*` | Bộ cài MSI/MSIX, tự chạy cùng Windows (OPS-4, P1; xem Q1) |
| Kiểm tra tag khớp `version` trong `Cargo.toml`, commit nằm trên `master` | Tự bump version / tự tạo tag (release-plz, cargo-release) |
| clippy + test + build release, đóng gói zip + `SHA256SUMS.txt` | Ký code (Authenticode), xem Q2 |
| Tạo Release, release notes tự sinh, phân nhóm theo label (`.github/release.yml`) | Tự cập nhật trong app (auto-update) |
| Tag có `-` (vd. `v0.2.0-rc.1`) → prerelease (Q3) | Build cho Linux/macOS |
| Runbook `docs/RELEASING.md`, cập nhật `CLAUDE.md` | Changelog viết tay (`CHANGELOG.md`) |
| Link CRT tĩnh để exe chạy trên máy Windows mới (Q4) | |

## Bối cảnh

- `ci.yml` đã có job `windows` (clippy, test, `cargo build --release -p
  dayflow-app`, upload artifact `dayflow-windows`). Release dùng lại các bước
  này, không gọi chéo workflow.
- Version nằm ở `[workspace.package] version = "0.1.0"`, mọi crate dùng
  `version.workspace = true`, nên chỉ có **một** chỗ để bump.
- `main.rs` đã ẩn console ở bản release (`windows_subsystem = "windows"`).
  Icon + metadata phiên bản trong exe là OPS-3 (`event-form`); release chạy
  được trước OPS-3, chỉ là exe chưa có icon.
- `rust-toolchain.toml` dùng `stable` (không ghim), nên mỗi bản release build
  bằng stable mới nhất lúc đó. Chấp nhận được cho app cá nhân (xem Rủi ro).
- Repo **public**, chưa có file `LICENSE` (Q5).

## Thiết kế

### Quy trình ra bản (owner làm)

1. PR `chore: release v0.2.0`: sửa `version` trong `Cargo.toml` gốc, chạy
   `cargo check` để cập nhật `Cargo.lock`. Merge vào `master`.
2. Trên commit đã merge: `git tag v0.2.0 && git push origin v0.2.0`.
3. Đợi workflow xanh (~10 phút), mở Releases kiểm tra, sửa notes nếu muốn.

Bản thử: `v0.2.0-rc.1` → prerelease, không thành "Latest".

### Workflow `release.yml`

Một job trên `windows-latest` (shell mặc định `bash` cho các bước script, Git
Bash có sẵn trên runner):

```yaml
on:
  push:
    tags: ['v[0-9]+.[0-9]+.[0-9]+*']
permissions:
  contents: read
concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false
jobs:
  release:
    runs-on: windows-latest
    permissions:
      contents: write        # chỉ job này được tạo Release
    steps:
      - checkout (fetch-depth: 0 để kiểm tra nhánh master)
      - toolchain stable + clippy, rust-cache
      - verify: tag (bỏ "v" và phần sau "-") == version Cargo.toml; commit là tổ tiên của origin/master
      - cargo clippy --workspace --all-targets -- -D warnings
      - cargo test --workspace
      - cargo build --release -p dayflow-app --locked
      - package: dist/dayflow-<ver>-windows-x64.zip (dayflow.exe + README.md [+ LICENSE])
                 dist/SHA256SUMS.txt
      - gh release create "$TAG" dist/* --verify-tag --generate-notes
            --title "Dayflow $VER" [--prerelease nếu tag có '-']
        env: GH_TOKEN: ${{ github.token }}
```

Đây là phác thảo cho người implement, không phải file cuối.

Quyết định:

- **`gh release create`, không dùng action bên thứ ba** (`softprops/action-gh-release`).
  `gh` có sẵn trên runner, dùng `GITHUB_TOKEN`, nên bớt một dependency có quyền
  `contents: write`. Nếu sau này cần upload thêm file (installer OPS-4) chỉ là
  thêm file vào `dist/`.
- **Kiểm tra version trước khi build**: lệch thì fail ngay với thông báo rõ
  ("tag v0.2.0 nhưng Cargo.toml là 0.1.0"). Đọc version bằng
  `cargo metadata --no-deps --format-version 1` + `jq` (có sẵn trên runner),
  lấy package `dayflow-app`, không grep TOML.
- **Chỉ release từ `master`**: `git merge-base --is-ancestor "$GITHUB_SHA"
  origin/master`, tránh tag nhầm commit trên nhánh PR.
- **`--locked`**: build đúng `Cargo.lock` đã commit; quên cập nhật lock khi
  bump version thì fail sớm.
- **Chạy lại clippy + test** dù commit đã xanh trên `master`: rẻ (~3 phút với
  cache) và tránh release từ commit mà CI chưa chạy xong.
- **Không có job Radicale** trong release: đã chạy trong `ci.yml` cho mọi PR;
  release không cần Linux.
- Release tạo là **published** ngay (không draft). Owner sửa notes sau nếu cần
  (Q6).
- Tên zip có version và kiến trúc: `dayflow-0.2.0-windows-x64.zip`, để bản
  ARM64 (nếu có) thêm sau không đổi quy ước.

### Release notes: `.github/release.yml`

`--generate-notes` liệt kê PR merge từ tag trước. File cấu hình nhóm theo label:

| Nhóm | Label |
|---|---|
| Tính năng | `feature` |
| Sửa lỗi | `bug` |
| Khác | `*` (còn lại) |

Loại trừ label `docs`, `chore` và PR của bot. Các PR hiện chưa gắn label nên
bản đầu sẽ vào "Khác"; owner gắn label khi merge là đủ. Tạo các label này
(một lần, tay hoặc `gh label create`) là một bước trong "Các bước".

### Link CRT tĩnh (Q4)

Rust target `x86_64-pc-windows-msvc` mặc định cần `vcruntime140.dll`. Máy chưa
cài Visual C++ Redistributable sẽ báo thiếu DLL khi mở exe. Thêm
`.cargo/config.toml`:

```toml
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

Áp dụng cho cả `cargo build` thường, nên CI và máy owner build giống release.
Exe to thêm ~100–200 KB.

### Quan hệ với OPS-4

OPS-4 (bộ cài + tự chạy cùng Windows) sẽ thêm một bước build installer vào
cùng job và một file nữa vào `dist/`. PRP này không chặn việc chọn MSI
(cargo-wix) hay MSIX sau; zip vẫn giữ làm bản portable.

## Các bước triển khai

1. `.cargo/config.toml` (CRT tĩnh); kiểm tra `cargo build --release` trên
   Windows, `dumpbin /dependents dayflow.exe` không còn `VCRUNTIME140.dll`.
2. `.github/release.yml` + tạo label `feature`, `bug`, `docs`, `chore`.
3. `.github/workflows/release.yml` theo thiết kế trên; chạy `actionlint` local.
4. `docs/RELEASING.md` (runbook: bump, tag, rc, xoá bản hỏng, xử lý lỗi);
   `CLAUDE.md`: thêm lệnh tag vào Commands, một dòng về release ở phần CI.
5. Thử trên repo thật bằng tag `v0.1.0-rc.1` (xem Kiểm thử), rồi `v0.1.0`.
6. `FEATURES.md`: OPS-5 → xong; PRP → done.

## Kiểm thử

Workflow không có unit test; kiểm bằng chạy thật:

| Ca | Cách | Kỳ vọng |
|---|---|---|
| Đường chuẩn (rc) | push tag `v0.1.0-rc.1` trên `master` (version vẫn 0.1.0 → xem ghi chú) | Prerelease có zip + `SHA256SUMS.txt`, notes liệt kê PR |
| Lệch version | push tag `v9.9.9-rc.1` | Fail ở bước verify, không tạo Release |
| Tag ngoài master | tag một commit trên nhánh PR | Fail ở bước verify |
| Zip dùng được | tải zip trên Windows sạch (Windows Sandbox), giải nén, chạy | App mở, không báo thiếu DLL; checksum khớp `Get-FileHash` |
| Bản chính | tag `v0.1.0` | Release "Latest", không phải prerelease |

Ghi chú: kiểm tra version so sánh **phần trước `-`** của tag với `Cargo.toml`
(Q3), nên `v0.1.0-rc.1` khớp `0.1.0`. Nếu owner muốn khắt khe hơn (version
Cargo phải là `0.1.0-rc.1`), đổi ở Q3.

Dọn sau thử: xoá Release + tag rc (`gh release delete v0.1.0-rc.1
--cleanup-tag`). Ghi trong runbook.

## Tiêu chí hoàn thành

- Push tag `vX.Y.Z` tạo Release có zip + checksum + notes, không bước tay nào khác.
- Exe trong zip chạy trên Windows chưa cài VC++ Redistributable.
- Tag sai (lệch version, ngoài master) không tạo Release.
- `docs/RELEASING.md` đủ để làm lại sau 3 tháng không nhớ gì.

## Rủi ro / câu hỏi mở

Rủi ro:

- **SmartScreen**: exe không ký sẽ hiện "Windows protected your PC" lần đầu
  (bấm More info → Run anyway). Chấp nhận cho app cá nhân; xử lý ở Q2.
- **Toolchain trôi**: stable mới có thể thêm lint clippy làm release fail dù
  `master` từng xanh. Sửa lint rồi tag lại (bản patch). Ghim toolchain chỉ khi
  việc này lặp lại.
- **Tag đẩy nhầm**: tag là công khai và Release published ngay. Runbook ghi
  cách xoá; có thể bật ruleset bảo vệ tag `v*` (chỉ owner tạo/xoá).

| # | Câu hỏi | Đề xuất (mặc định) |
|---|---|---|
| Q1 | **Owner chốt**: chỉ zip, hay làm luôn installer (MSI qua cargo-wix / MSIX)? | Chỉ zip (portable). Installer để OPS-4 (P1), gắn vào workflow này sau |
| Q2 | **Owner chốt**: ký code? Lựa chọn: không ký / Azure Trusted Signing (~10 USD/tháng, cần xác minh danh tính) / chứng chỉ OV mua ngoài | Không ký; ghi cách vượt SmartScreen trong release notes |
| Q3 | **Owner chốt**: tag có `-` (`v0.2.0-rc.1`) là prerelease, version Cargo chỉ cần khớp phần `0.2.0`? | Có, cả hai |
| Q4 | **Owner chốt**: link CRT tĩnh (exe tự chạy, to thêm ~150 KB) hay để động (cần VC++ Redistributable)? | Tĩnh |
| Q5 | **Owner chốt**: repo public nhưng chưa có `LICENSE`, nên bản phát hành mặc định "giữ mọi quyền". Thêm license (MIT / Apache-2.0 / MIT OR Apache-2.0) hay để vậy? | Để owner chọn; nếu thêm thì đính vào zip |
| Q6 | Release published ngay hay tạo draft để owner bấm Publish? | Published ngay (rc đã dùng để thử) |
| Q7 | Có gắn build provenance (`actions/attest-build-provenance`) để kiểm chứng exe build từ repo? | Không lúc này; thêm 1 bước nếu repo có người dùng ngoài |
