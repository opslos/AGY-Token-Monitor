# AGY Token Monitor

专为 **macOS** 与 **Windows** 打造的原生 **Google Antigravity (AGY)** Token 用量桌面监控应用。直接增量解析本机 Antigravity 会话日志，实时展示多维度 Token 消耗、缓存命中率、模型分布与趋势曲线。

- **macOS 版**：基于 **SwiftUI + AppKit + Swift Charts + 内置 SQLite3**，零第三方依赖，极致轻量化状态栏常驻。
- **Windows 版**：基于 **Rust + GPUI (D3D11) + Win32 + 内置 SQLite3**，提供「**系统托盘 + 可选桌面悬浮小胶囊 + 420×570 主面板**」增强体验。

---

## 核心特性

- **双平台原生常驻形态**：
  - **macOS 状态栏常驻**：支持极简（`3.42亿`）、净消耗（`净 0.33亿`）、双指标（`入0.30亿·出0.04亿`）三种形态，可自由切换统计周期与单位（自动 / 亿 / M / 精确值），隐藏 Dock 图标（`LSUIElement`）。
  - **Windows 托盘 + 可选桌面悬浮小胶囊**：原生系统托盘图标（动态 Tooltip + 右键菜单）配合可随时开关的置顶圆角悬浮胶囊（同样支持极简 / 净消耗 / 双指标），不进任务栏与 `Alt+Tab`、不抢占输入焦点、支持自由拖动并跨屏记忆坐标；点击托盘或胶囊均可就近展开主统计面板。
- **双口径精确统计（双端 100% 一致）**：区分**全口径总计（含缓存读取）**与**净消耗（新增输入 + 输出）**，自动计算输入缓存命中率、活跃会话数与模型调用次数。
- **原生趋势曲线**：
  - 支持 `今日` / `7天` / `30天` / `全部` 四档周期切换，及「总计渐变面积图」与「新增输入 / 缓存读取 / 输出三线分项对比」两种模式。
  - **「今日」横坐标动态截止当前小时**（`00:00` 至当前小时，不渲染未来时段），支持鼠标悬停垂直标尺与实时明细浮窗。
- **模型分布与实用工具**：按模型维度统计消耗占比与渐变进度条；内置开机自启（macOS `SMAppService` / Windows 注册表 `Run`）、一键重建索引与 UTF-8 BOM CSV 导出。
- **原生深浅色适配**：自动跟随 macOS / Windows 系统 Light & Dark Mode。

---

## 界面预览

### Windows 版（Rust + GPUI）

#### 1. 深色模式 — 近 7 天总览（420×570 主面板）
![Windows 深色模式主面板](docs/images/win-dashboard.png)

#### 2. 桌面悬浮小胶囊（置顶、可拖动、不抢焦点）
![Windows 桌面悬浮小胶囊](docs/images/win-capsule.png)

#### 3. 偏好设置（悬浮胶囊开关、数据源状态与开机自启）
![Windows 偏好设置](docs/images/win-settings.png)

### macOS 版（SwiftUI + AppKit）

#### 1. 深色模式 — 状态栏常驻与近 7 天总览
![深色模式近 7 天总览](docs/images/dark-overview.jpg)

#### 2. 浅色模式 — 今日按小时分项趋势（横坐标动态截止当前小时）
![浅色模式今日按小时分项趋势](docs/images/light-hourly.jpg)

#### 3. 状态栏多形态与偏好设置
![状态栏多形态与偏好设置](docs/images/settings-modes.jpg)

---

## 低开销架构与实测数据

双端核心引擎均遵循四层底层优化：

1. **窗口按需销毁**：关闭主面板后立即或延迟销毁面板视图与快照缓存，后台仅保留轻量级聚合计数。
2. **64KB 流式字节剪枝**：按 64KB 分块从上次字节偏移增量读取 `transcript.jsonl`，用 `memmem`（Windows 版基于 SIMD `memchr::memmem`）字节预过滤跳过 90%+ 不含 Token 的日志行，零整文件加载、零多余堆分配。
3. **小时级预聚合缓存**：增量结果直接归并写入本地 SQLite（WAL 模式，`PRAGMA cache_size = -512` 硬限 512 KB 页缓存）。
4. **事件驱动零轮询**：macOS 通过 `FSEvents`（2 秒合并）、Windows 通过 `ReadDirectoryChangesW`（2 秒防抖）+ 休眠唤醒通知 + 整点定时器触发更新，后台低优先级执行。

| 指标 | macOS（Apple Silicon / Swift） | Windows（x64 / Rust + GPUI） |
| :--- | :--- | :--- |
| 后台待机物理内存 | **~15 MB**（面板关闭） | **~75–89 MB**（私有内存，含 D3D11 + 悬浮胶囊） |
| 后台待机 CPU 占用 | **0.0%** | **0.0%** |
| 首次全量解析 | **149 ms**（87 个会话） | **36.1 ms**（17 个会话） |
| 二次增量同步耗时 | **0.67 ms** | **1.43 ms** |
| 本地 SQLite WAL 缓存体积 | **~181 KB** | **~108–153 KB** |
| 发布包体积（压缩包 / 可执行） | **1.7 MB** zip（`.app` 2.1 MB） | **5.41 MB** zip（`.exe` 13.32 MB） |

---

## 数据源与统计口径

- **读取路径**（自动忽略 `transcript_full.jsonl`）：
  - **macOS**：`~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl`
  - **Windows**：`%USERPROFILE%\.gemini\antigravity\brain\*\.system_generated\logs\transcript.jsonl`
- **本地缓存位置**：
  - **macOS**：`~/Library/Application Support/AgyTokenMonitor/cache.sqlite`
  - **Windows**：`%LOCALAPPDATA%\AgyTokenMonitor\cache.sqlite`（配置位于同目录 `preferences.json`）
- **字段映射**：
  - `input_tokens`：未命中缓存的新增输入 Token
  - `cache_read_tokens`：命中上下文缓存的输入 Token
  - `output_tokens`：模型输出 Token
- **汇总口径**：
  - 全口径总计 = `input_tokens + cache_read_tokens + output_tokens`
  - 净消耗 = `input_tokens + output_tokens`
  - 缓存命中率 = `cache_read_tokens / (input_tokens + cache_read_tokens)`

---

## 安装与使用

### 方式一：直接下载预打包发布版

前往本仓库 **[Releases 页面](https://github.com/opslos/AGY-Token-Monitor/releases)** 或直接下载 `dist/` 中的预打包压缩包：

- **macOS（macOS 14+ / Apple Silicon）**：下载 [dist/AgyTokenMonitor-1.0.0-macOS-arm64.zip](dist/AgyTokenMonitor-1.0.0-macOS-arm64.zip)，解压后将 `AgyTokenMonitor.app` 拖入 `/Applications` 双击启动（首次运行若触发未公证提示，右键点击「打开」即可）。
- **Windows（Windows 10/11 x64）**：下载 [dist/AgyTokenMonitor-1.0.0-windows-x64.zip](dist/AgyTokenMonitor-1.0.0-windows-x64.zip)，解压后直接双击 `AgyTokenMonitor.exe` 即可常驻运行（免安装便携版；首次运行若弹出 SmartScreen 提示，点击「更多信息」→「仍要运行」）。
  - Windows 可选启动参数：`--open-dashboard`（启动并直接展开主面板）、`--open-settings`（启动并打开设置页）。

### 方式二：源码编译与打包

#### macOS（仅需 Command Line Tools，无需安装 Xcode）

```bash
git clone https://github.com/opslos/AGY-Token-Monitor.git
cd AGY-Token-Monitor

# 运行单元测试
swift test

# 编译 Release 并组装 dist/AgyTokenMonitor.app
./scripts/build_app.sh

# 编译并直接安装到 /Applications
./scripts/build_app.sh --install
open /Applications/AgyTokenMonitor.app
```

#### Windows（需 Rust 工具链 + MSVC Build Tools）

```powershell
git clone https://github.com/opslos/AGY-Token-Monitor.git
cd AGY-Token-Monitor

# 运行全部工作区单元测试（agy-core + agy-platform）
cargo test --manifest-path windows\Cargo.toml

# 编译 Release 并生成便携包 dist/AgyTokenMonitor-1.0.0-windows-x64.zip
powershell -ExecutionPolicy Bypass -File windows\scripts\build_windows.ps1
```

---

## 目录结构

```text
AGY-Token-Monitor/
├── Package.swift                               # macOS SwiftPM 配置（macOS 14+, Swift 6, 零第三方依赖）
├── Resources/                                  # macOS Info.plist (LSUIElement=true) & AppIcon.icns
├── Sources/
│   ├── AgyTokenMonitorCore/                    # macOS 核心数据引擎（Swift）
│   └── AgyTokenMonitor/                        # macOS 状态栏与 SwiftUI 界面
├── Tests/AgyTokenMonitorTests/                 # macOS Swift Testing 单元测试
├── scripts/                                    # macOS 编译打包与图标生成脚本
├── windows/
│   ├── Cargo.toml                              # Windows Rust Cargo Workspace
│   ├── crates/
│   │   ├── agy-core/                           # Windows 核心数据引擎（流式扫描、SQLite、notify 监听）
│   │   ├── agy-platform/                       # Win32 托盘、窗口样式、DPI 定位、开机自启与偏好
│   │   └── agy-win/                            # GPUI 悬浮小胶囊、420×570 仪表盘、趋势图与设置页
│   └── scripts/build_windows.ps1               # Windows Release 编译与便携 zip 打包脚本
├── shared/fixtures/                            # 双端共用的日志测试样本与预期统计校验标准
├── .github/workflows/
│   ├── windows-ci.yml                          # Windows 构建与单元测试 CI
│   └── release.yml                             # 打 v* Tag 自动发布 macOS + Windows 双平台 GitHub Release
├── docs/images/                                # README 界面预览图（macOS + Windows）
└── dist/
    ├── AgyTokenMonitor-1.0.0-macOS-arm64.zip   # macOS 预打包发布版
    └── AgyTokenMonitor-1.0.0-windows-x64.zip   # Windows 预打包发布版
```
