# Project Launcher

用 Rust 和 [Native Shell 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0) 编写的桌面项目启动器。应用常驻菜单栏或系统托盘，支持 macOS、Windows 和 Linux。

## 快速开始

1. 首次运行时，点击搜索框右侧的「设置」。
2. 在「通用」中添加代码目录。应用会扫描 Git、SVN 和 Mercurial 项目，默认最多向下查找 4 层。没有版本控制的文件夹可从「项目」手动添加。
3. 在「启动器」中添加编辑器、终端或文件管理器。可直接选择应用，也可以填写命令，例如 `code "{project}"`。只使用可信的命令和配置备份。
4. 为启动器设置全局快捷键，例如 `Mod+Shift+P`。Mod 在 macOS 上是 Command，在 Windows 和 Linux 上是 Ctrl。

已有项目或工作区时，启动后从托盘或全局快捷键唤起搜索。搜索可匹配名称、别名和路径。置顶项目优先，支持按打开次数、最近打开时间或名称排序。

搜索使用上次扫描的缓存。在工作区中新建或克隆仓库后，点击搜索框右侧的刷新按钮或按 `Mod+R`。刷新会保留当前搜索词，扫描完成后可继续输入。

| 操作 | 快捷键 |
| --- | --- |
| 选择项目 | ↑ / ↓ |
| 打开项目 | Enter 或点击 |
| 指定启动器、复制路径或编辑项目 | → 或右键 |
| 刷新工作区 | Mod+R |
| 打开设置 | Mod+, |
| 关闭搜索框 | Esc |

启动器列表首项为默认值。项目绑定的启动器优先于普通唤醒快捷键，文件管理器快捷键和右键菜单中的显式选择可覆盖绑定。移除或排除项目仅影响项目列表，磁盘上的文件保持原样。开机启动需在打包安装后的应用中设置。

## 在线更新

从托盘选择「检查更新…」，或在「设置 → 关于」中点击「检查更新」。打包版默认在启动时静默检查，每 6 小时最多一次。关闭「启动时检查更新」后，仍可手动检查。开发模式下可以直接打开发布页。

更新来自打包仓库的 GitHub Releases。NSH 读取最新正式版的 `latest.json`，核对应用 ID 和版本，按系统和架构选择更新包，下载后校验大小和 SHA-256。发现新版本时，可在 NSH 的更新窗口中查看说明、选择安装、稍后提醒或跳过。启动检查本身不会自动同意安装。

请将应用安装在可写目录。macOS 先把应用从 DMG 拖到「应用程序」，Linux 需要应用内替换时请解压使用 tar.gz。只读目录或 AppImage 可从「查看发布页」手动下载。旧版 Tauri 安装包和没有随附更新配置的开发包需要先手动安装一次新版。

## 本地开发

使用稳定版 Rust。macOS 需要 Xcode Command Line Tools，Windows 需要 MSVC 构建工具，Ubuntu 24.04 需要 `libgtk-4-dev` 和 `clang`。在仓库根目录运行即可，无需 Node.js。

```sh
cargo run --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

使用 [NSH CLI](https://nsh.dev/docs/installation/) 时需选择 v0.12.0。项目的 `nsh.json` 和 Cargo 依赖均锁定了这一版本。

```sh
nsh check
nsh test
nsh build
nsh run
```

在对应的操作系统上打包，默认产物目录为 `.nsh/out/`。macOS 的 `--sign -` 用于本地临时签名。

```sh
nsh package --target macos --sign -
nsh package --target windows
nsh package --target linux
```

三个桌面平台的应用图标共用 [icon.svg](src/assets/icon.svg)。NSH 打包时将它转换为 macOS 的 ICNS、Windows 的 ICO 和 Linux 的 PNG。Windows 和 Linux 托盘也使用这份图标。macOS 菜单栏使用配套的 [单色模板](src/assets/tray.svg)，颜色跟随系统外观。

## 发布

[Desktop](.github/workflows/test.yml) 在 PR 和主分支运行检查。[Release](.github/workflows/release.yml) 负责构建和发布。

- 推送 `vMAJOR.MINOR.PATCH` 标签会构建所有平台，先将文件上传到草稿，再发布。带预发布后缀的标签（如 `v0.2.0-rc.1`）标记为预发布，不进入稳定更新源。
- 在 Actions 中手动运行 Release 时，留空 `tag` 只生成构建产物。可选单个平台，或选 `all` 试跑完整清单生成和校验。填写已有的标签时必须选 `all`，默认保留草稿供检查。
- 工作流只在构建目录同步标签版本到 `nsh.json`、`Cargo.toml` 和 `Cargo.lock`，并将更新源设置为实际发布仓库。源码默认使用 `RongleCat/ProjectLauncher`。

| 平台 | 安装包 | NSH 更新包 |
| --- | --- | --- |
| macOS | 通用 DMG | Apple Silicon、Intel 各一份通用 tar.gz |
| Windows | x86_64、ARM64 安装程序 | 对应架构的便携 ZIP |
| Linux | x86_64、ARM64 AppImage | 对应架构的 tar.gz |

发布前会核对包内更新配置和 6 个平台条目，并生成 `SHA256SUMS.txt`。首次发布含 `latest.json` 的正式版后，客户端才能在线检查。更新清单采用 NSH 的 GitHub 源模式，未启用独立清单签名。macOS 使用临时签名，未经 Apple 公证，首次打开时可能受 Gatekeeper 限制。

安装 NSH CLI 0.12.0 和 Python 3.11+ 后，可用 `cargo test --locked --test update_feed -- --ignored` 在临时目录离线验证更新清单。Python 只用于发布流程和这项测试。

## 数据和代码

应用沿用 `com.projectlauncher.app` 下的 `config.json` 和 `cache.json`，支持分项导入导出 1.0 版备份。切换版本前先退出旧应用，避免两个进程同时写入。旧版开机启动由系统单独管理，迁移后请在系统登录项中检查是否有重复条目。

- macOS 使用 `~/Library/Application Support/com.projectlauncher.app/`
- Windows 使用 `%APPDATA%\com.projectlauncher.app\`
- Linux 使用 `$XDG_DATA_HOME/com.projectlauncher.app/`，默认位于 `~/.local/share/`

`src/lib.rs` 注册 NSH 根组件，`src/main.rs` 提供 Cargo 原生入口。`src/ui/` 实现窗口和系统交互。`src/library.rs` 管理持久化、备份和启动器选择。扫描、类型识别、搜索和启动进程分别在 `scanner.rs`、`type_detector.rs`、`search.rs` 和 `launcher_service.rs` 中。测试使用临时数据目录。

## 许可证

MIT
