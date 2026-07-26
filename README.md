# TimeKeeper

<img src="src-tauri/icons/icon-master.png" alt="TimeKeeper 图标" width="128" />

TimeKeeper 是一款轻量的 Windows 时间提醒工具，使用 React、TypeScript、Tauri 2 和 Rust 构建。应用以单文件 exe 运行，不提供安装包，提醒数据仅保存在本机。

## 功能

- 日常提醒：按星期选择重复日期，周日为一周第一天。
- 日期提醒：按指定日期触发；时间可留空，在日期当天直接提醒。
- 历史记录：记录最近 7 天内的提醒、稍后提醒和确认收到事件，并提供统计表格。
- 完成状态：确认收到后记录完成状态；日期提醒自动归档删除，日常提醒继续按周期运行。
- 下一次提醒：在日常提醒和日期提醒中显示最近一次有效提醒。
- 时间输入补全：支持 `3:4`、`3.4`、`.04` 等写法并自动转换为标准时间。
- 提前通知：可在正式提醒前显示带动态倒计时的 Windows 通知。
- 稍后提醒：支持 5、10、20、30 分钟间隔。
- 通知倒计时：在 Windows 通知中持续更新剩余时间。
- 窗口倒计时：使用独立原生窗口显示倒计时，结束后数字变红并发送通知。
- 时钟：独立原生数字时钟，显示日期、本地时间和 UTC 偏移。
- 提醒管理：支持新增、启停、删除和拖动排序。
- 系统托盘：左键打开主界面，右键进入设置或退出应用。
- 外观：支持浅色、深色模式，并适配窗口缩放和最大化。
- 开机自启与应用数据清理。

## 系统要求

- Windows 10 1809 或更高版本，推荐 Windows 11 x64。
- WebView2 Runtime，Windows 11 通常已预装。
- Node.js 20 或更高版本。
- pnpm 9 或更高版本，也可以通过 Corepack 调用。
- Rust stable 1.85 或更高版本。
- 可用于构建 Windows 桌面程序的 Rust C/C++ 工具链。

## 开发

安装依赖：

```powershell
corepack pnpm install
```

启动开发模式：

```powershell
corepack pnpm tauri dev
```

类型检查：

```powershell
corepack pnpm run typecheck
```

Rust 检查：

```powershell
cd src-tauri
cargo fmt --check
cargo check
```

## 构建

```powershell
corepack pnpm tauri build
```

构建完成后的便携程序位于：

```text
src-tauri\target\release\timekeeper.exe
```

项目在 `src-tauri/tauri.conf.json` 中关闭了安装包构建，只生成可直接运行的单文件 exe。二进制文件不提交到源码仓库，建议通过 GitHub Releases 发布。

## 项目结构

```text
src/                         React 前端
src/components/settings/     主界面、提醒卡片和工具界面
src/lib/api/                 Tauri 命令调用
src-tauri/src/commands/      前端可调用的 Rust 命令
src-tauri/src/services/      调度、通知、设置和原生窗口
src-tauri/icons/             应用图标母版和 Windows 图标
src-tauri/tauri.conf.json    Tauri 窗口及构建配置
```

## 本地数据

配置默认保存在：

```text
%AppData%\TimeKeeper\settings.json
```

应用不需要网络连接。设置页中的数据清理功能会删除本地配置、关闭开机自启并移除通知注册信息。

## AI 辅助说明

本项目在产品设计、代码实现、问题调试和文档整理过程中使用了 AI 辅助完成。

## 开源许可

[MIT](LICENSE)
