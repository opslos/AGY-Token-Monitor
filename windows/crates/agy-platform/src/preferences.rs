use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use agy_core::AppLanguage;
use serde::{Deserialize, Serialize};

use crate::error::PlatformResult;

/// Persisted time range preference (maps cleanly to `agy-core::TimeRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PrefTimeRange {
    #[serde(rename = "today")]
    Today,
    #[serde(rename = "days7")]
    #[default]
    Days7,
    #[serde(rename = "days30")]
    Days30,
    #[serde(rename = "all")]
    All,
}

impl PrefTimeRange {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Days7 => "days7",
            Self::Days30 => "days30",
            Self::All => "all",
        }
    }
}

impl fmt::Display for PrefTimeRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PrefTimeRange {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "today" | "今日" => Ok(Self::Today),
            "days7" | "7d" | "7天" => Ok(Self::Days7),
            "days30" | "30d" | "30天" => Ok(Self::Days30),
            "all" | "全部" => Ok(Self::All),
            _ => Err(()),
        }
    }
}

/// Persisted metric mode preference (maps cleanly to `agy-core::MetricMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PrefMetricMode {
    #[serde(rename = "withCache")]
    #[default]
    WithCache,
    #[serde(rename = "netOnly")]
    NetOnly,
}

impl PrefMetricMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WithCache => "withCache",
            Self::NetOnly => "netOnly",
        }
    }
}

impl fmt::Display for PrefMetricMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PrefMetricMode {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "withCache" | "with_cache" | "含缓存" => Ok(Self::WithCache),
            "netOnly" | "net_only" | "仅净消耗" | "净消耗" => Ok(Self::NetOnly),
            _ => Err(()),
        }
    }
}

/// Persisted display unit preference (maps cleanly to `agy-core::UnitMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PrefUnitMode {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "yi")]
    #[default]
    Yi,
    #[serde(rename = "million")]
    Million,
    #[serde(rename = "exact")]
    Exact,
}

impl PrefUnitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Yi => "yi",
            Self::Million => "million",
            Self::Exact => "exact",
        }
    }
}

impl fmt::Display for PrefUnitMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PrefUnitMode {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "auto" | "自动" => Ok(Self::Auto),
            "yi" | "亿" => Ok(Self::Yi),
            "million" | "M" | "m" => Ok(Self::Million),
            "exact" | "精确值" => Ok(Self::Exact),
            _ => Err(()),
        }
    }
}

/// Persisted trend chart mode preference (maps cleanly to `agy-core::ChartMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PrefChartMode {
    #[serde(rename = "total")]
    #[default]
    Total,
    #[serde(rename = "breakdown")]
    Breakdown,
}

impl PrefChartMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Total => "total",
            Self::Breakdown => "breakdown",
        }
    }
}

impl fmt::Display for PrefChartMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PrefChartMode {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "total" | "总计" => Ok(Self::Total),
            "breakdown" | "分项" => Ok(Self::Breakdown),
            _ => Err(()),
        }
    }
}

/// Floating capsule display mode (`minimal` / `net` / `dual`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CapsuleDisplayMode {
    #[serde(rename = "minimal")]
    #[default]
    Minimal,
    #[serde(rename = "net")]
    Net,
    #[serde(rename = "dual")]
    Dual,
}

impl CapsuleDisplayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Net => "net",
            Self::Dual => "dual",
        }
    }
}

impl fmt::Display for CapsuleDisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CapsuleDisplayMode {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "minimal" | "极简" | "极简模式" => Ok(Self::Minimal),
            "net" | "净消耗" | "净消耗模式" => Ok(Self::Net),
            "dual" | "双指标" | "双指标模式" => Ok(Self::Dual),
            _ => Err(()),
        }
    }
}

/// Floating capsule metric scope (`todayWithCache` / `todayNet` / `days7WithCache`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CapsuleScope {
    #[serde(rename = "todayWithCache")]
    #[default]
    TodayWithCache,
    #[serde(rename = "todayNet")]
    TodayNet,
    #[serde(rename = "days7WithCache")]
    Days7WithCache,
}

impl CapsuleScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TodayWithCache => "todayWithCache",
            Self::TodayNet => "todayNet",
            Self::Days7WithCache => "days7WithCache",
        }
    }
}

impl fmt::Display for CapsuleScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CapsuleScope {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "todayWithCache" | "today_with_cache" => Ok(Self::TodayWithCache),
            "todayNet" | "today_net" => Ok(Self::TodayNet),
            "days7WithCache" | "days7_with_cache" => Ok(Self::Days7WithCache),
            _ => Err(()),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Persistent user preferences stored at `%LOCALAPPDATA%\AgyTokenMonitor\preferences.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub time_range: PrefTimeRange,
    pub metric_mode: PrefMetricMode,
    pub unit_mode: PrefUnitMode,
    pub chart_mode: PrefChartMode,
    pub capsule_display_mode: CapsuleDisplayMode,
    pub capsule_scope: CapsuleScope,
    #[serde(default = "default_true")]
    pub capsule_enabled: bool,
    pub capsule_position: Option<(f32, f32)>,
    pub launch_at_login: bool,
    #[serde(default)]
    pub language: AppLanguage,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            time_range: PrefTimeRange::Days7,
            metric_mode: PrefMetricMode::WithCache,
            unit_mode: PrefUnitMode::Yi,
            chart_mode: PrefChartMode::Total,
            capsule_display_mode: CapsuleDisplayMode::Minimal,
            capsule_scope: CapsuleScope::TodayWithCache,
            capsule_enabled: true,
            capsule_position: None,
            launch_at_login: false,
            language: AppLanguage::Auto,
        }
    }
}

/// File-backed JSON store for `AppPreferences`.
#[derive(Debug, Clone)]
pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    /// Returns `%LOCALAPPDATA%\AgyTokenMonitor\preferences.json` (with safe fallbacks).
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|home| PathBuf::from(home).join("AppData").join("Local"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("AgyTokenMonitor").join("preferences.json")
    }

    /// Creates a store targeting the default `%LOCALAPPDATA%\AgyTokenMonitor\preferences.json`.
    pub fn new() -> Self {
        Self {
            path: Self::default_path(),
        }
    }

    /// Creates a store targeting a custom path (useful for tests).
    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the backing JSON file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads preferences from disk, falling back to `AppPreferences::default()` if the file
    /// does not exist or cannot be parsed.
    pub fn load(&self) -> AppPreferences {
        self.load_strict().unwrap_or_default()
    }

    /// Loads preferences from disk, returning any I/O or JSON parse error to the caller.
    pub fn load_strict(&self) -> PlatformResult<AppPreferences> {
        let raw = fs::read_to_string(&self.path)?;
        let prefs = serde_json::from_str::<AppPreferences>(&raw)?;
        Ok(prefs)
    }

    /// Persists preferences atomically (write to sibling temp file, then replace).
    pub fn save(&self, prefs: &AppPreferences) -> PlatformResult<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let serialized = serde_json::to_string_pretty(prefs)?;

        let tmp_name = format!(
            ".{}.tmp.{}",
            self.path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("preferences.json"),
            std::process::id()
        );
        let tmp_path = self.path.with_file_name(tmp_name);
        fs::write(&tmp_path, serialized.as_bytes())?;

        // On Windows `fs::rename` fails if the destination exists unless replaced; handle both.
        if fs::rename(&tmp_path, &self.path).is_err() {
            let _ = fs::remove_file(&self.path);
            if let Err(err) = fs::rename(&tmp_path, &self.path) {
                let _ = fs::remove_file(&tmp_path);
                return Err(err.into());
            }
        }
        Ok(())
    }
}

impl Default for PreferencesStore {
    fn default() -> Self {
        Self::new()
    }
}
