# AGY Token Monitor

专为 macOS 打造的原生 **Google Antigravity (AGY)** Token 用量状态栏监控应用。基于 **SwiftUI + AppKit + Swift Charts + 内置 SQLite3** 构建，零第三方依赖，直接增量解析本机 Antigravity 会话日志，实时展示多维度 Token 消耗与趋势曲线。

## 核心特性

- **状态栏常驻**：支持极简（`3.42亿`）、净消耗（`净 0.33亿`）、双指标（`入0.30亿·出0.04亿`）三种显示形态，可自由切换统计周期与单位（自动 / 亿 / M / 精确值），隐藏 Dock 图标（`LSUIElement`）。
- **双口径精确统计**：区分**全口径总计（含缓存读取）**与**净消耗（新增输入 + 输出）**，自动计算输入缓存命中率、活跃会话数与模型调用次数。
- **原生趋势曲线（Swift Charts）**：
  - 支持 `今日` / `7天` / `30天` / `全部` 四档周期切换，及「总计渐变面积图」与「新增输入 / 缓存读取 / 输出三线分项对比」两种模式。
  - **「今日」横坐标动态截止当前小时**（`00:00` 至当前小时，不渲染未来时段），支持鼠标悬停垂直标尺与实时明细浮窗。
- **模型分布与实用工具**：按模型维度统计消耗占比与进度条；内置登录自启（`SMAppService`）、一键重建索引与当前范围 CSV 导出。
- **原生深浅色适配**：自动跟随 macOS Light / Dark Mode 与系统毛玻璃材质。

---

## 界面预览

### 1. 深色模式 — 状态栏常驻与近 7 天总览
![深色模式近 7 天总览](docs/images/dark-overview.jpg)

### 2. 浅色模式 — 今日按小时分项趋势（横坐标动态截止当前小时）
![浅色模式今日按小时分项趋势](docs/images/light-hourly.jpg)

### 3. 状态栏多形态与偏好设置
![状态栏多形态与偏好设置](docs/images/settings-modes.jpg)

---

## 低 CPU / 低内存架构与实测数据

应用在不缩减任何功能的前提下，针对常驻开销做了四层底层优化：

1. **窗口按需销毁**：采用 `NSStatusItem` + 懒加载 `NSPopover`，关闭面板 3 秒后彻底销毁 `NSHostingController` 与图表缓存，后台仅保留几个 `Int64` 聚合计数。
2. **64KB 流式字节剪枝**：使用 POSIX `open` / `pread` 按 64KB 分块从上次字节偏移增量读取 `transcript.jsonl`，用 `memmem` 字节预过滤跳过 90%+ 不含 Token 的日志行，零整文件加载。
3. **小时级预聚合缓存**：增量结果直接归并写入 `~/Library/Application Support/AgyTokenMonitor/cache.sqlite`（WAL 模式，`PRAGMA cache_size = -512` 硬限 512 KB 页缓存）。
4. **事件驱动零轮询**：通过 `FSEvents`（2 秒内核事件合并）+ 睡眠唤醒 + 整点定时器触发更新，任务运行在 `.utility` 效能核（E-Core）队列。

| 指标（Apple Silicon / macOS 实测） | 实测值 |
| :--- | :--- |
| 后台待机物理内存（`footprint`，面板关闭） | **~15 MB**（SQLite 页缓存 0 B dirty / 96 KB reclaimable） |
| 后台待机 CPU 占用 | **0.0%** |
| 首次全量解析（87 个会话） | **149 ms** |
| 二次增量同步耗时 | **0.67 ms** |
| 本地 WAL 缓存体积 | **~181 KB** |
| Release 应用体积（剥离符号后 arm64 二进制） | **2.1 MB**（可执行文件 676 KB） |

---

## 数据源与统计口径

- **读取路径**：`~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl`（自动忽略 `transcript_full.jsonl`）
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

### 方式一：直接使用预打包版本（macOS 14+ / Apple Silicon）
1. 下载本仓库 [dist/AgyTokenMonitor-1.0.0-macOS-arm64.zip](dist/AgyTokenMonitor-1.0.0-macOS-arm64.zip) 并解压得到 `AgyTokenMonitor.app`。
2. 拖入 `/Applications` 后双击启动（首次运行若触发未公证提示，右键点击「打开」即可）。

### 方式二：源码编译与打包（仅需 Command Line Tools，无需安装 Xcode）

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

---

## 目录结构

```text
AGY-Token-Monitor/
├── Package.swift                             # SwiftPM 配置（macOS 14+, Swift 6, 零第三方依赖）
├── Resources/
│   ├── Info.plist                            # LSUIElement=true, Bundle 配置
│   └── AppIcon.icns                          # 原生矢量应用图标
├── Sources/
│   ├── AgyTokenMonitorCore/                  # 核心数据引擎（流式扫描、SQLite 缓存、FSEvents 监听）
│   └── AgyTokenMonitor/                      # AppKit 状态栏生命周期 + SwiftUI 视图与图表
├── Tests/AgyTokenMonitorTests/               # Swift Testing 单元测试
├── scripts/
│   ├── build_app.sh                          # Release 编译、符号剥离、ad-hoc 签名与打包脚本
│   └── generate_icon.swift                   # 矢量图标生成脚本
├── docs/images/                              # README 渲染图
└── dist/
    └── AgyTokenMonitor-1.0.0-macOS-arm64.zip # 预打包发布版
```
