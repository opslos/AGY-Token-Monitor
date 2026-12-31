[简体中文](README.md) | English

# AGY Token Monitor

A native desktop **Google Antigravity (AGY)** token usage monitor built for **macOS** and **Windows**. It incrementally parses local Antigravity session transcripts in real time to surface token consumption, cache hit rates, per-model breakdowns, and usage trends — with **full English & Simplified Chinese bilingual UI support**.

- **macOS Edition**: Built with **SwiftUI + AppKit + Swift Charts + system SQLite3**, zero third-party dependencies, ultra-lightweight menu bar resident app.
- **Windows Edition**: Built with **Rust + GPUI (D3D11) + Win32 + bundled SQLite3**, featuring an enhanced **System Tray + Optional Floating Mini Capsule + 420×570 Dashboard** experience (Option B).

---

## Key Features

- **Full Bilingual UI (English & Simplified Chinese)**:
  - Automatically follows your OS display language by default (`Auto`), with instant live switching in Settings (`Auto` / `中文` / `English`) — no restart required.
  - Dynamically updates every surface: menu bar / system tray & context menu, desktop floating capsule, 420×570 dashboard, KPI cards, trend charts, model breakdown, settings, toast notifications, and CSV export headers.
  - **Locale-Aware Unit Formatting**: English mode uses natural `Auto / B / M / Exact` formatting (e.g. `342.0M`, `Net 33.0M`, `In 30.0M·Out 4.0M`); Chinese mode uses `自动 / 亿 / M / 精确值` (e.g. `3.42亿`, `净 0.33亿`, `入0.30亿·出0.04亿`).
- **Native Dual-Platform Resident UX**:
  - **macOS Menu Bar**: Supports Minimal (`342.0M`), Net (`Net 33.0M`), and Dual (`In 30.0M·Out 4.0M`) display styles, configurable scope and units, and hidden Dock icon (`LSUIElement`).
  - **Windows System Tray + Optional Floating Mini Capsule**: Native tray icon (live tooltip + right-click context menu) paired with a toggleable always-on-top rounded floating capsule (Minimal / Net / Dual). Excluded from taskbar & `Alt+Tab`, never steals focus, freely draggable with multi-monitor position memory; clicking either the tray icon or capsule opens the dashboard anchored nearby.
- **100% Consistent Dual-Metric Accounting**: Distinguishes **Total Usage (w/ Cache Read)** from **Net Usage (New Input + Output)**, while automatically tracking input cache hit rate, active conversations, and model calls across both platforms.
- **Native Interactive Trend Charts**:
  - Switch across `Today` / `7D` / `30D` / `All`, and toggle between **Total** gradient area chart and **Breakdown** 3-line comparison (New Input / Cache Read / Output).
  - **`Today` dynamically caps at the current hour** (`00:00` through the current hour — never rendering empty future slots), complete with a hover crosshair and live detail tooltip.
- **Model Breakdown & Everyday Utilities**: Per-model share with gradient progress bars, Launch at Login (macOS `SMAppService` / Windows Registry `Run`), one-click local index rebuild, and UTF-8 BOM CSV export with localized column headers.
- **Native Light & Dark Mode**: Automatically adapts to macOS and Windows system appearance.

---

## Screenshots

### Windows (Rust + GPUI)

#### 1. Dark Mode — Last 7 Days Overview (420×570 Dashboard)
![Windows Dark Mode Dashboard](docs/images/win-dashboard.png)

#### 2. Floating Mini Capsule (Always-on-Top, Draggable, Non-Focus-Stealing)
![Windows Floating Mini Capsule](docs/images/win-capsule.png)

#### 3. Preferences (Language Switcher, Floating Capsule, Data Source & Launch at Login)
![Windows Preferences](docs/images/win-settings.png)

### macOS (SwiftUI + AppKit)

#### 1. Dark Mode — Menu Bar & Last 7 Days Overview
![macOS Dark Mode 7-Day Overview](docs/images/dark-overview.jpg)

#### 2. Light Mode — Today Hourly Breakdown (Dynamically Capped at Current Hour)
![macOS Light Mode Hourly Breakdown](docs/images/light-hourly.jpg)

#### 3. Menu Bar Display Modes & Preferences
![macOS Menu Bar Modes and Preferences](docs/images/settings-modes.jpg)

---

## Low-Overhead Architecture & Benchmarks

Both native engines share the same four-layer efficiency architecture:

1. **On-Demand Window Teardown**: Closing the dashboard immediately or promptly tears down panel views and snapshot buffers, keeping only lightweight aggregated counters in background memory.
2. **64KB Streaming Byte-Level Pre-Filtering**: Reads `transcript.jsonl` incrementally in 64KB chunks from the last stored byte offset, using `memmem` (SIMD `memchr::memmem` on Windows) to skip 90%+ of non-token lines without loading whole files or unnecessary heap allocations.
3. **Hourly SQLite WAL Pre-Aggregation**: Incremental deltas merge directly into a local SQLite database in WAL mode with a strict 512 KB page-cache cap (`PRAGMA cache_size = -512`).
4. **Event-Driven Zero Polling**: Uses `FSEvents` (2s coalescing) on macOS and `ReadDirectoryChangesW` (2s debouncing) on Windows, combined with wake-from-sleep notifications and top-of-hour timers running at low background priority.

| Metric | macOS (Apple Silicon / Swift) | Windows (x64 / Rust + GPUI) |
| :--- | :--- | :--- |
| Idle Background Memory | **~15 MB** (dashboard closed) | **~75–89 MB** (private bytes, incl. D3D11 + capsule) |
| Idle Background CPU | **0.0%** | **0.0%** |
| Initial Full Scan | **149 ms** (87 conversations) | **36.1 ms** (17 conversations) |
| Incremental Sync Latency | **0.67 ms** | **1.43 ms** |
| Local SQLite WAL Cache Size | **~181 KB** | **~108–153 KB** |
| Release Package Size (zip / binary) | **~1.7 MB** zip (`.app` ~2.1 MB) | **~5.4 MB** zip (`.exe` ~13.3 MB) |

---

## Data Sources & Metric Definitions

- **Watched Transcript Paths** (`transcript_full.jsonl` is automatically ignored):
  - **macOS**: `~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl`
  - **Windows**: `%USERPROFILE%\.gemini\antigravity\brain\*\.system_generated\logs\transcript.jsonl`
- **Local Cache & Preferences**:
  - **macOS**: `~/Library/Application Support/AgyTokenMonitor/cache.sqlite` (preferences stored in `UserDefaults`)
  - **Windows**: `%LOCALAPPDATA%\AgyTokenMonitor\cache.sqlite` (preferences stored alongside in `preferences.json`)
- **Field Mapping**:
  - `input_tokens`: Uncached new input tokens
  - `cache_read_tokens`: Context-cache hit input tokens
  - `output_tokens`: Model output tokens
- **Aggregation Formulas**:
  - Total (w/ Cache) = `input_tokens + cache_read_tokens + output_tokens`
  - Net Usage = `input_tokens + output_tokens`
  - Cache Hit Rate = `cache_read_tokens / (input_tokens + cache_read_tokens)`

---

## Installation & Usage

### Option 1: Download from GitHub Releases (Recommended)

Visit the **[GitHub Releases page](https://github.com/opslos/AGY-Token-Monitor/releases)** to download the latest CI-built archives for your platform:

- **macOS (macOS 14+ / Apple Silicon `arm64`)**: Download `AgyTokenMonitor-1.2.0-macOS-arm64.zip`, extract it, drag `AgyTokenMonitor.app` to `/Applications`, and launch it (on first run, if macOS Gatekeeper shows an unnotarized-app prompt, right-click the app and choose **Open**).
- **Windows (Windows 10/11 `x64`)**: Download `AgyTokenMonitor-1.2.0-windows-x64.zip`, extract it, and double-click `AgyTokenMonitor.exe` (portable executable, no installer needed; if SmartScreen prompts on first run, click **More info** → **Run anyway**).
  - Optional Windows CLI flags: `--open-dashboard` (launch and open the dashboard immediately), `--open-settings` (launch directly to Settings).

### Option 2: Build from Source

#### macOS (Command Line Tools only — full Xcode not required)

```bash
git clone https://github.com/opslos/AGY-Token-Monitor.git
cd AGY-Token-Monitor

# Run Swift Testing unit tests
swift test

# Build Release binary and assemble dist/AgyTokenMonitor.app
./scripts/build_app.sh

# Build and install directly into /Applications
./scripts/build_app.sh --install
open /Applications/AgyTokenMonitor.app
```

#### Windows (Rust Stable toolchain + MSVC Build Tools)

```powershell
git clone https://github.com/opslos/AGY-Token-Monitor.git
cd AGY-Token-Monitor

# Run all workspace unit tests (agy-core + agy-platform)
cargo test --manifest-path windows\Cargo.toml

# Build Release binary and create portable zip dist\AgyTokenMonitor-1.2.0-windows-x64.zip
powershell -ExecutionPolicy Bypass -File windows\scripts\build_windows.ps1
```

---

## Repository Structure

```text
AGY-Token-Monitor/
├── README.md                                   # Simplified Chinese documentation
├── README_EN.md                                # English documentation
├── LICENSE                                     # License
├── Package.swift                               # macOS SwiftPM manifest (macOS 14+, Swift 6, zero deps)
├── Resources/                                  # macOS Info.plist (LSUIElement=true) & AppIcon.icns
├── Sources/
│   ├── AgyTokenMonitorCore/                    # macOS core engine (streaming scanner, SQLite, i18n formatting)
│   └── AgyTokenMonitor/                        # macOS menu bar & SwiftUI bilingual UI
├── Tests/AgyTokenMonitorTests/                 # macOS Swift Testing unit tests
├── scripts/                                    # macOS build/packaging (build_app.sh) & icon scripts
├── windows/
│   ├── Cargo.toml                              # Windows Rust Cargo Workspace
│   ├── crates/
│   │   ├── agy-core/                           # Windows core engine (streaming scanner, SQLite, notify, i18n)
│   │   ├── agy-platform/                       # Win32 tray, window styling, DPI positioning, OS locale & startup
│   │   └── agy-win/                            # GPUI floating capsule, 420×570 dashboard, charts & bilingual settings
│   └── scripts/build_windows.ps1               # Windows Release build & portable zip packaging script
├── shared/fixtures/                            # Shared log fixtures & expected stats verification baseline
├── .github/workflows/
│   ├── macos-ci.yml                            # macOS (macos-14) unit test & build CI
│   ├── windows-ci.yml                          # Windows (windows-latest) unit test & build CI
│   └── release.yml                             # Automated dual-platform build & GitHub Release on v* tags
├── docs/images/                                # README UI screenshots (macOS + Windows)
└── dist/                                       # Local build & packaging output directory
```
