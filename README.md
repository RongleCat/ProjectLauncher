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

## 数据和代码

应用沿用 `com.projectlauncher.app` 下的 `config.json` 和 `cache.json`，支持分项导入导出 1.0 版备份。切换版本前先退出旧应用，避免两个进程同时写入。旧版开机启动由系统单独管理，迁移后请在系统登录项中检查是否有重复条目。

- macOS 使用 `~/Library/Application Support/com.projectlauncher.app/`
- Windows 使用 `%APPDATA%\com.projectlauncher.app\`
- Linux 使用 `$XDG_DATA_HOME/com.projectlauncher.app/`，默认位于 `~/.local/share/`

`src/lib.rs` 注册 NSH 根组件，`src/main.rs` 提供 Cargo 原生入口。`src/ui/` 实现窗口和系统交互。`src/library.rs` 管理持久化、备份和启动器选择。扫描、类型识别、搜索和启动进程分别在 `scanner.rs`、`type_detector.rs`、`search.rs` 和 `launcher_service.rs` 中。测试使用临时数据目录。

## 许可证

MIT
