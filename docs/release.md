# 桌面端发布与更新

## 在线更新

从托盘选择「检查更新…」，或在「设置 → 关于」中点击「检查更新」。打包版默认在启动时静默检查，每 6 小时最多一次。关闭「启动时检查更新」后，仍可手动检查。开发模式下可以直接打开发布页。

更新来自打包仓库的 GitHub Releases。NSH 读取最新正式版的 `latest.json`，核对应用 ID 和版本，按系统和架构选择更新包，下载后校验大小和 SHA-256。发现新版本时，可在 NSH 的更新窗口中查看说明、选择安装、稍后提醒或跳过。启动检查本身不会自动同意安装。

请将应用安装在可写目录。macOS 先把应用从 DMG 拖到「应用程序」，Linux 需要应用内替换时请解压使用 tar.gz。只读目录或 AppImage 可从「查看发布页」手动下载。旧版 Tauri 安装包和没有随附更新配置的开发包需要先手动安装一次新版。

## 发布

[Desktop](../.github/workflows/test.yml) 在 PR 和主分支运行检查。[Release](../.github/workflows/release.yml) 负责构建和发布。

- 推送 `vMAJOR.MINOR.PATCH` 标签会构建所有平台，先将文件上传到草稿，再发布。带预发布后缀的标签（如 `v0.2.0-rc.1`）标记为预发布，不进入稳定更新源。
- 在 Actions 中手动运行 Release 时，留空 `tag` 只生成构建产物。可选单个平台，或选 `all` 试跑完整清单生成和校验。填写已有的标签时必须选 `all`，默认保留草稿供检查。
- 工作流只在构建目录同步标签版本到 `nsh.json`、`Cargo.toml` 和 `Cargo.lock`，并将更新源设置为实际发布仓库。源码默认使用 `RongleCat/ProjectLauncher`。

| 平台 | 安装包 | NSH 更新包 |
| --- | --- | --- |
| macOS | 通用 DMG | Apple Silicon、Intel 各一份通用 tar.gz |
| Windows | x86_64、ARM64 安装程序 | 对应架构的便携 ZIP |
| Linux | x86_64、ARM64 AppImage | 对应架构的 tar.gz |

发布前会核对包内更新配置和 6 个平台条目，并生成 `SHA256SUMS.txt`。首次发布含 `latest.json` 的正式版后，客户端才能在线检查。更新清单采用 NSH 的 GitHub 源模式，未启用独立清单签名。

安装 NSH CLI 0.12.0 和 Python 3.11+ 后，可用 `cargo test --locked --test update_feed -- --ignored` 在临时目录离线验证更新清单。Python 只用于发布流程和这项测试。

## macOS 签名与公证

Release 默认对 macOS 构建自动签名和公证。推送版本标签或指定标签重新构建时，公证始终开启。应用使用 Developer ID Application 签名，启用 Hardened Runtime 和安全时间戳。签名或公证失败会停止发布。仅在手动留空 `tag` 且取消勾选 `notarize` 时，才生成临时签名的测试包。

[打包脚本](../.github/scripts/package-macos.sh) 将应用副本压成 ZIP 提交 Apple，收到 `Accepted` 后用 `stapler` 把公证票据附到应用，再制作 DMG，对 DMG 单独签名和公证。两份更新包从已附票据的同一个通用应用生成。脚本会解压复验其中一份，确保在线更新也能拿到票据。请勿发布 NSH 生成的中间包。

### 在 Mac 上运行

需要 NSH 0.12.0、稳定版 Rust 和包含 `notarytool`、`stapler` 的 Apple 命令行工具。钥匙串中应有配套私钥的 Developer ID Application 证书。先运行 `xcrun notarytool store-credentials ProjectLauncher` 交互保存公证凭据，已有配置可以直接复用。

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
nsh package --target macos --arch universal --sign - --out target/macos-universal
NOTARY_PROFILE=ProjectLauncher bash .github/scripts/package-macos.sh \
  "target/macos-universal/Project Launcher.app" dist/notarized
```

如有多张有效证书，用 `security find-identity -v -p codesigning` 获取目标证书的 SHA-1 指纹，传入环境变量 `APPLE_SIGNING_IDENTITY`。也可以在独立的签名机上只运行最后一步，使用 `APPLE_CERTIFICATE_PATH` 和 `APPLE_CERTIFICATE_PASSWORD` 导入 P12，按需用 `APPLE_INTERMEDIATE_PATH` 传入 Apple 中间证书。使用团队 API 密钥时，设置 `APPLE_API_KEY_PATH`、`APPLE_API_KEY` 和 `APPLE_API_ISSUER`，无需 `NOTARY_PROFILE`。

输出目录必须尚不存在。最终应用位于 `dist/notarized/Project Launcher.app`，DMG 和两份更新包位于 `dist/notarized/assets/`。可用以下命令复查应用和磁盘映像。

```sh
xcrun stapler validate "dist/notarized/Project Launcher.app"
spctl --assess --type execute --verbose=2 "dist/notarized/Project Launcher.app"
xcrun stapler validate dist/notarized/assets/*.dmg
spctl --assess --type open --context context:primary-signature --verbose=2 dist/notarized/assets/*.dmg
```

### GitHub Actions 配置

使用托管的 macOS runner 签名时，在仓库 Actions Secrets 中配置以下五项。请限制可发布标签和修改工作流的人员。签名步骤会创建临时钥匙串，退出时销毁。不要提交证书、密码或密钥文件。

| Secret | 用途 |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | 含私钥和对应 Apple 中间证书的 Developer ID Application P12 文件，经 Base64 编码 |
| `APPLE_CERTIFICATE_PASSWORD` | P12 导出密码 |
| `APPLE_API_KEY_BASE64` | App Store Connect 团队密钥的 P8 文件，经 Base64 编码 |
| `APPLE_API_KEY` | 团队密钥的 Key ID |
| `APPLE_API_ISSUER` | 团队密钥的 Issuer ID |

签名构建需使用默认分支历史中的提交。首次配置建议在 Actions 里选择 `macos-universal`，保留默认勾选的 `notarize` 并留空标签，只验证产物。每次提交 Apple 都会打印请求 ID。超时时可用 `xcrun notarytool info <ID> --keychain-profile ProjectLauncher` 查看状态，拒绝时用 `log` 获取原因。参见 [Apple 公证流程](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)。
