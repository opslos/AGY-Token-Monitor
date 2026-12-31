use chrono::{DateTime, Local, Timelike};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// User-selected application language preference persisted in `preferences.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AppLanguage {
    #[serde(rename = "auto")]
    #[default]
    Auto,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

impl AppLanguage {
    pub const ALL: &'static [AppLanguage] = &[
        AppLanguage::Auto,
        AppLanguage::ZhCn,
        AppLanguage::EnUs,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AppLanguage::Auto => "auto",
            AppLanguage::ZhCn => "zh-CN",
            AppLanguage::EnUs => "en-US",
        }
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match self {
            AppLanguage::Auto => match lang {
                ResolvedLanguage::ZhCn => "跟随系统",
                ResolvedLanguage::EnUs => "Auto",
            },
            AppLanguage::ZhCn => "中文",
            AppLanguage::EnUs => "English",
        }
    }

    pub fn resolve(self, system_language: ResolvedLanguage) -> ResolvedLanguage {
        match self {
            AppLanguage::Auto => system_language,
            AppLanguage::ZhCn => ResolvedLanguage::ZhCn,
            AppLanguage::EnUs => ResolvedLanguage::EnUs,
        }
    }
}

impl fmt::Display for AppLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AppLanguage {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "auto" | "system" => Ok(AppLanguage::Auto),
            "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "cn" => Ok(AppLanguage::ZhCn),
            "en" | "en-us" | "en_us" | "english" => Ok(AppLanguage::EnUs),
            _ => match trimmed {
                "跟随系统" => Ok(AppLanguage::Auto),
                "中文" | "简体中文" => Ok(AppLanguage::ZhCn),
                _ => Err(()),
            },
        }
    }
}

/// Concrete runtime language resolved from `AppLanguage` + OS locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ResolvedLanguage {
    #[serde(rename = "zh-CN")]
    #[default]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

impl ResolvedLanguage {
    /// Resolves a Win32 `LANGID` (e.g. from `GetUserDefaultUILanguage()`) to `ZhCn` or `EnUs`.
    /// Primary language ID `0x04` (`LANG_CHINESE`) maps to `ZhCn`; all other locales map to `EnUs`.
    pub fn from_win32_lang_id(lang_id: u16) -> Self {
        let primary_lang = lang_id & 0x03FF;
        if primary_lang == 0x04 {
            ResolvedLanguage::ZhCn
        } else {
            ResolvedLanguage::EnUs
        }
    }

    pub fn is_zh(self) -> bool {
        matches!(self, ResolvedLanguage::ZhCn)
    }

    pub fn is_en(self) -> bool {
        matches!(self, ResolvedLanguage::EnUs)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ResolvedLanguage::ZhCn => "zh-CN",
            ResolvedLanguage::EnUs => "en-US",
        }
    }
}

impl fmt::Display for ResolvedLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeRange {
    Today,
    Days7,
    Days30,
    All,
}

impl TimeRange {
    pub const ALL: &'static [TimeRange] = &[
        TimeRange::Today,
        TimeRange::Days7,
        TimeRange::Days30,
        TimeRange::All,
    ];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (TimeRange::Today, ResolvedLanguage::ZhCn) => "今日",
            (TimeRange::Days7, ResolvedLanguage::ZhCn) => "7天",
            (TimeRange::Days30, ResolvedLanguage::ZhCn) => "30天",
            (TimeRange::All, ResolvedLanguage::ZhCn) => "全部",
            (TimeRange::Today, ResolvedLanguage::EnUs) => "Today",
            (TimeRange::Days7, ResolvedLanguage::EnUs) => "7D",
            (TimeRange::Days30, ResolvedLanguage::EnUs) => "30D",
            (TimeRange::All, ResolvedLanguage::EnUs) => "All",
        }
    }

    pub fn file_slug(self) -> &'static str {
        match self {
            TimeRange::Today => "today",
            TimeRange::Days7 => "7d",
            TimeRange::Days30 => "30d",
            TimeRange::All => "all",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "今日" | "today" | "Today" => Some(TimeRange::Today),
            "7天" | "7d" | "7D" => Some(TimeRange::Days7),
            "30天" | "30d" | "30D" => Some(TimeRange::Days30),
            "全部" | "all" | "All" => Some(TimeRange::All),
            _ => None,
        }
    }
}

impl fmt::Display for TimeRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MetricMode {
    WithCache,
    NetOnly,
}

impl MetricMode {
    pub const ALL: &'static [MetricMode] = &[MetricMode::WithCache, MetricMode::NetOnly];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (MetricMode::WithCache, ResolvedLanguage::ZhCn) => "含缓存",
            (MetricMode::NetOnly, ResolvedLanguage::ZhCn) => "仅净消耗",
            (MetricMode::WithCache, ResolvedLanguage::EnUs) => "With Cache",
            (MetricMode::NetOnly, ResolvedLanguage::EnUs) => "Net Only",
        }
    }

    pub fn short_label(self) -> &'static str {
        self.short_label_for(ResolvedLanguage::ZhCn)
    }

    pub fn short_label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (MetricMode::WithCache, ResolvedLanguage::ZhCn) => "含缓存",
            (MetricMode::NetOnly, ResolvedLanguage::ZhCn) => "净消耗",
            (MetricMode::WithCache, ResolvedLanguage::EnUs) => "With Cache",
            (MetricMode::NetOnly, ResolvedLanguage::EnUs) => "Net",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "含缓存" | "With Cache" => Some(MetricMode::WithCache),
            "仅净消耗" | "净消耗" | "Net Only" | "Net" => Some(MetricMode::NetOnly),
            _ => None,
        }
    }
}

impl fmt::Display for MetricMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitMode {
    Auto,
    Yi,
    Million,
    Exact,
}

impl UnitMode {
    pub const ALL: &'static [UnitMode] = &[
        UnitMode::Auto,
        UnitMode::Yi,
        UnitMode::Million,
        UnitMode::Exact,
    ];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (UnitMode::Auto, ResolvedLanguage::ZhCn) => "自动",
            (UnitMode::Yi, ResolvedLanguage::ZhCn) => "亿",
            (UnitMode::Million, ResolvedLanguage::ZhCn) => "M",
            (UnitMode::Exact, ResolvedLanguage::ZhCn) => "精确值",
            (UnitMode::Auto, ResolvedLanguage::EnUs) => "Auto",
            (UnitMode::Yi, ResolvedLanguage::EnUs) => "B",
            (UnitMode::Million, ResolvedLanguage::EnUs) => "M",
            (UnitMode::Exact, ResolvedLanguage::EnUs) => "Exact",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "自动" | "Auto" => Some(UnitMode::Auto),
            "亿" | "B" => Some(UnitMode::Yi),
            "M" => Some(UnitMode::Million),
            "精确值" | "Exact" => Some(UnitMode::Exact),
            _ => None,
        }
    }
}

impl fmt::Display for UnitMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MenuBarDisplayMode {
    Minimal,
    Net,
    Dual,
}

impl MenuBarDisplayMode {
    pub const ALL: &'static [MenuBarDisplayMode] = &[
        MenuBarDisplayMode::Minimal,
        MenuBarDisplayMode::Net,
        MenuBarDisplayMode::Dual,
    ];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (MenuBarDisplayMode::Minimal, ResolvedLanguage::ZhCn) => "极简模式",
            (MenuBarDisplayMode::Net, ResolvedLanguage::ZhCn) => "净消耗模式",
            (MenuBarDisplayMode::Dual, ResolvedLanguage::ZhCn) => "双指标模式",
            (MenuBarDisplayMode::Minimal, ResolvedLanguage::EnUs) => "Minimal",
            (MenuBarDisplayMode::Net, ResolvedLanguage::EnUs) => "Net",
            (MenuBarDisplayMode::Dual, ResolvedLanguage::EnUs) => "Dual",
        }
    }

    pub fn short_label(self) -> &'static str {
        self.short_label_for(ResolvedLanguage::ZhCn)
    }

    pub fn short_label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (MenuBarDisplayMode::Minimal, ResolvedLanguage::ZhCn) => "极简",
            (MenuBarDisplayMode::Net, ResolvedLanguage::ZhCn) => "净消耗",
            (MenuBarDisplayMode::Dual, ResolvedLanguage::ZhCn) => "双指标",
            (MenuBarDisplayMode::Minimal, ResolvedLanguage::EnUs) => "Minimal",
            (MenuBarDisplayMode::Net, ResolvedLanguage::EnUs) => "Net",
            (MenuBarDisplayMode::Dual, ResolvedLanguage::EnUs) => "Dual",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "极简模式" | "极简" | "Minimal" => Some(MenuBarDisplayMode::Minimal),
            "净消耗模式" | "净消耗" | "Net" => Some(MenuBarDisplayMode::Net),
            "双指标模式" | "双指标" | "Dual" => Some(MenuBarDisplayMode::Dual),
            _ => None,
        }
    }
}

impl fmt::Display for MenuBarDisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MenuBarScope {
    TodayWithCache,
    TodayNet,
    Days7WithCache,
}

impl MenuBarScope {
    pub const ALL: &'static [MenuBarScope] = &[
        MenuBarScope::TodayWithCache,
        MenuBarScope::TodayNet,
        MenuBarScope::Days7WithCache,
    ];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (MenuBarScope::TodayWithCache, ResolvedLanguage::ZhCn) => "今日总计 (含缓存)",
            (MenuBarScope::TodayNet, ResolvedLanguage::ZhCn) => "今日净消耗",
            (MenuBarScope::Days7WithCache, ResolvedLanguage::ZhCn) => "近 7 天 (含缓存)",
            (MenuBarScope::TodayWithCache, ResolvedLanguage::EnUs) => "Today (w/ Cache)",
            (MenuBarScope::TodayNet, ResolvedLanguage::EnUs) => "Today Net",
            (MenuBarScope::Days7WithCache, ResolvedLanguage::EnUs) => "Last 7D (w/ Cache)",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "今日总计 (含缓存)" | "Today (w/ Cache)" => Some(MenuBarScope::TodayWithCache),
            "今日净消耗" | "Today Net" => Some(MenuBarScope::TodayNet),
            "近 7 天 (含缓存)" | "Last 7D (w/ Cache)" => Some(MenuBarScope::Days7WithCache),
            _ => None,
        }
    }
}

impl fmt::Display for MenuBarScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChartMode {
    Total,
    Breakdown,
}

impl ChartMode {
    pub const ALL: &'static [ChartMode] = &[ChartMode::Total, ChartMode::Breakdown];

    pub fn label(self) -> &'static str {
        self.label_for(ResolvedLanguage::ZhCn)
    }

    pub fn label_for(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (ChartMode::Total, ResolvedLanguage::ZhCn) => "总计",
            (ChartMode::Breakdown, ResolvedLanguage::ZhCn) => "分项",
            (ChartMode::Total, ResolvedLanguage::EnUs) => "Total",
            (ChartMode::Breakdown, ResolvedLanguage::EnUs) => "Breakdown",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "总计" | "Total" => Some(ChartMode::Total),
            "分项" | "Breakdown" => Some(ChartMode::Breakdown),
            _ => None,
        }
    }
}

impl fmt::Display for ChartMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TokenTotals {
    pub calls: i64,
    pub conversations: usize,
    pub input_tokens: i64,
    pub cache_read_tokens: i64,
    pub output_tokens: i64,
}

impl TokenTotals {
    pub const ZERO: TokenTotals = TokenTotals {
        calls: 0,
        conversations: 0,
        input_tokens: 0,
        cache_read_tokens: 0,
        output_tokens: 0,
    };

    pub fn new(
        calls: i64,
        conversations: usize,
        input_tokens: i64,
        cache_read_tokens: i64,
        output_tokens: i64,
    ) -> Self {
        Self {
            calls,
            conversations,
            input_tokens,
            cache_read_tokens,
            output_tokens,
        }
    }

    pub fn total_with_cache(&self) -> i64 {
        self.input_tokens + self.cache_read_tokens + self.output_tokens
    }

    pub fn net_total(&self) -> i64 {
        self.input_tokens + self.output_tokens
    }

    pub fn cache_hit_rate(&self) -> f64 {
        let denom = (self.input_tokens + self.cache_read_tokens).max(1);
        self.cache_read_tokens as f64 / denom as f64
    }

    pub fn value_for(&self, mode: MetricMode) -> i64 {
        match mode {
            MetricMode::WithCache => self.total_with_cache(),
            MetricMode::NetOnly => self.net_total(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrendPoint {
    pub id: i64,
    pub timestamp: i64,
    pub label: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub cache_read_tokens: i64,
    pub output_tokens: i64,
}

impl TrendPoint {
    pub fn new(
        id: i64,
        timestamp: i64,
        label: impl Into<String>,
        calls: i64,
        input_tokens: i64,
        cache_read_tokens: i64,
        output_tokens: i64,
    ) -> Self {
        Self {
            id,
            timestamp,
            label: label.into(),
            calls,
            input_tokens,
            cache_read_tokens,
            output_tokens,
        }
    }

    pub fn total_with_cache(&self) -> i64 {
        self.input_tokens + self.cache_read_tokens + self.output_tokens
    }

    pub fn net_total(&self) -> i64 {
        self.input_tokens + self.output_tokens
    }

    pub fn value_for(&self, mode: MetricMode) -> i64 {
        match mode {
            MetricMode::WithCache => self.total_with_cache(),
            MetricMode::NetOnly => self.net_total(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStat {
    pub id: String,
    pub display_name: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub cache_read_tokens: i64,
    pub output_tokens: i64,
}

impl ModelStat {
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        calls: i64,
        input_tokens: i64,
        cache_read_tokens: i64,
        output_tokens: i64,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            calls,
            input_tokens,
            cache_read_tokens,
            output_tokens,
        }
    }

    pub fn total_with_cache(&self) -> i64 {
        self.input_tokens + self.cache_read_tokens + self.output_tokens
    }

    pub fn net_total(&self) -> i64 {
        self.input_tokens + self.output_tokens
    }

    pub fn value_for(&self, mode: MetricMode) -> i64 {
        match mode {
            MetricMode::WithCache => self.total_with_cache(),
            MetricMode::NetOnly => self.net_total(),
        }
    }

    pub fn localized_display_name(&self, lang: ResolvedLanguage) -> String {
        ModelNameMapper::display_name_for(&self.id, lang)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageSnapshot {
    pub range: TimeRange,
    pub generated_at: i64,
    pub totals: TokenTotals,
    pub trend: Vec<TrendPoint>,
    pub models: Vec<ModelStat>,
    pub indexed_conversation_count: usize,
    pub cache_file_size_bytes: i64,
    pub today_end_hour_label: String,
}

impl UsageSnapshot {
    pub fn empty(range: TimeRange) -> Self {
        Self::empty_at(range, Local::now())
    }

    pub fn empty_at(range: TimeRange, now: DateTime<Local>) -> Self {
        let hour = now.hour();
        Self {
            range,
            generated_at: now.timestamp(),
            totals: TokenTotals::ZERO,
            trend: Vec::new(),
            models: Vec::new(),
            indexed_conversation_count: 0,
            cache_file_size_bytes: 0,
            today_end_hour_label: format!("00:00 – {:02}:00", hour),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct MenuBarSummary {
    pub today_with_cache: i64,
    pub today_net: i64,
    pub today_input: i64,
    pub today_output: i64,
    pub days7_with_cache: i64,
    pub days7_net: i64,
    pub days7_input: i64,
    pub days7_output: i64,
    pub indexed_conversations: usize,
    pub last_sync_duration_ms: f64,
}

impl MenuBarSummary {
    pub const EMPTY: MenuBarSummary = MenuBarSummary {
        today_with_cache: 0,
        today_net: 0,
        today_input: 0,
        today_output: 0,
        days7_with_cache: 0,
        days7_net: 0,
        days7_input: 0,
        days7_output: 0,
        indexed_conversations: 0,
        last_sync_duration_ms: 0.0,
    };

    /// Formats the compact text for the floating capsule / tray label,
    /// matching macOS `AppDelegate.updateStatusBarTitle()`.
    pub fn format_display_text(
        &self,
        scope: MenuBarScope,
        display_mode: MenuBarDisplayMode,
        unit: UnitMode,
    ) -> String {
        self.format_display_text_localized(scope, display_mode, unit, ResolvedLanguage::ZhCn)
    }

    /// Localized compact text for the floating capsule / tray label.
    pub fn format_display_text_localized(
        &self,
        scope: MenuBarScope,
        display_mode: MenuBarDisplayMode,
        unit: UnitMode,
        lang: ResolvedLanguage,
    ) -> String {
        let (primary, net, input, output) = match scope {
            MenuBarScope::TodayWithCache => (
                self.today_with_cache,
                self.today_net,
                self.today_input,
                self.today_output,
            ),
            MenuBarScope::TodayNet => (
                self.today_net,
                self.today_net,
                self.today_input,
                self.today_output,
            ),
            MenuBarScope::Days7WithCache => (
                self.days7_with_cache,
                self.days7_net,
                self.days7_input,
                self.days7_output,
            ),
        };

        let compact =
            |value: i64| TokenFormatter::format_localized(value, unit, true, lang).replace(' ', "");
        match (display_mode, lang) {
            (MenuBarDisplayMode::Minimal, _) => compact(primary),
            (MenuBarDisplayMode::Net, ResolvedLanguage::ZhCn) => format!("净 {}", compact(net)),
            (MenuBarDisplayMode::Net, ResolvedLanguage::EnUs) => format!("Net {}", compact(net)),
            (MenuBarDisplayMode::Dual, ResolvedLanguage::ZhCn) => {
                format!("入{}·出{}", compact(input), compact(output))
            }
            (MenuBarDisplayMode::Dual, ResolvedLanguage::EnUs) => {
                format!("In {}·Out {}", compact(input), compact(output))
            }
        }
    }
}

pub struct ModelNameMapper;

impl ModelNameMapper {
    const TIER_SUFFIXES: &'static [&'static str] = &[
        "high", "medium", "low", "fast", "thinking", "preview", "exp", "latest",
    ];

    pub fn display_name(raw: &str) -> String {
        Self::display_name_for(raw, ResolvedLanguage::ZhCn)
    }

    pub fn display_name_for(raw: &str, lang: ResolvedLanguage) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("unknown") {
            return match lang {
                ResolvedLanguage::ZhCn => "未标记模型".to_string(),
                ResolvedLanguage::EnUs => "Unlabeled Model".to_string(),
            };
        }

        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "gemini-4-neon-high" => return "Gemini 4 Neon (High)".to_string(),
            "gemini-4-neon-medium" => return "Gemini 4 Neon (Medium)".to_string(),
            "gemini-4-neon-low" => return "Gemini 4 Neon (Low)".to_string(),
            "gemini-4-carbon-high" => return "Gemini 4 Carbon (High)".to_string(),
            "gemini-4-carbon-medium" => return "Gemini 4 Carbon (Medium)".to_string(),
            "gemini-4-carbon-low" => return "Gemini 4 Carbon (Low)".to_string(),
            "gemini-4-hydrogen-high" => return "Gemini 4 Hydrogen (High)".to_string(),
            "gemini-4-hydrogen-medium" => return "Gemini 4 Hydrogen (Medium)".to_string(),
            "gemini-4-hydrogen-low" => return "Gemini 4 Hydrogen (Low)".to_string(),
            _ => {}
        }

        let parts: Vec<&str> = trimmed
            .split(|c| c == '-' || c == '_')
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            return trimmed.to_string();
        }

        if parts.len() >= 2 {
            let last = parts[parts.len() - 1];
            let last_lower = last.to_ascii_lowercase();
            if Self::TIER_SUFFIXES.contains(&last_lower.as_str()) {
                let head = parts[..parts.len() - 1]
                    .iter()
                    .map(|p| Self::format_token_part(p))
                    .collect::<Vec<_>>()
                    .join(" ");
                return format!("{} ({})", head, Self::format_token_part(last));
            }
        }

        parts
            .iter()
            .map(|p| Self::format_token_part(p))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn format_token_part(part: &str) -> String {
        let lower = part.to_ascii_lowercase();
        if lower == "gpt" {
            return "GPT".to_string();
        }
        if lower == "ai" {
            return "AI".to_string();
        }
        if part.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return part.to_string();
        }
        let mut chars = lower.chars();
        match chars.next() {
            Some(first) => {
                let mut out = String::with_capacity(lower.len());
                for upper in first.to_uppercase() {
                    out.push(upper);
                }
                out.push_str(chars.as_str());
                out
            }
            None => String::new(),
        }
    }
}

pub struct TokenFormatter;

impl TokenFormatter {
    pub fn format(count: i64, unit: UnitMode, compact: bool) -> String {
        Self::format_localized(count, unit, compact, ResolvedLanguage::ZhCn)
    }

    pub fn format_localized(
        count: i64,
        unit: UnitMode,
        compact: bool,
        lang: ResolvedLanguage,
    ) -> String {
        let is_negative = count < 0;
        let abs_count: i64 = if is_negative {
            if count == i64::MIN {
                i64::MAX
            } else {
                -count
            }
        } else {
            count
        };
        let prefix = if is_negative { "-" } else { "" };

        match unit {
            UnitMode::Yi => match lang {
                ResolvedLanguage::ZhCn => {
                    let val = abs_count as f64 / 100_000_000.0;
                    format!("{prefix}{val:.2}亿")
                }
                ResolvedLanguage::EnUs => {
                    let val = abs_count as f64 / 1_000_000_000.0;
                    format!("{prefix}{val:.2}B")
                }
            },
            UnitMode::Million => {
                let val = abs_count as f64 / 1_000_000.0;
                if val >= 1000.0 {
                    if compact {
                        format!("{prefix}{val:.0}M")
                    } else {
                        format!("{prefix}{val:.1}M")
                    }
                } else if val >= 100.0 {
                    format!("{prefix}{val:.1}M")
                } else {
                    format!("{prefix}{val:.2}M")
                }
            }
            UnitMode::Exact => format!("{prefix}{}", Self::format_with_commas(abs_count)),
            UnitMode::Auto => match lang {
                ResolvedLanguage::ZhCn => {
                    if abs_count >= 100_000_000 {
                        let val = abs_count as f64 / 100_000_000.0;
                        format!("{prefix}{val:.2}亿")
                    } else if abs_count >= 1_000_000 {
                        let val = abs_count as f64 / 1_000_000.0;
                        if val >= 100.0 {
                            format!("{prefix}{val:.1}M")
                        } else {
                            format!("{prefix}{val:.2}M")
                        }
                    } else if abs_count >= 1_000 {
                        let val = abs_count as f64 / 1_000.0;
                        if compact {
                            format!("{prefix}{val:.0}K")
                        } else {
                            format!("{prefix}{val:.1}K")
                        }
                    } else {
                        format!("{prefix}{abs_count}")
                    }
                }
                ResolvedLanguage::EnUs => {
                    if abs_count >= 1_000_000_000 {
                        let val = abs_count as f64 / 1_000_000_000.0;
                        format!("{prefix}{val:.2}B")
                    } else if abs_count >= 1_000_000 {
                        let val = abs_count as f64 / 1_000_000.0;
                        if val >= 100.0 {
                            format!("{prefix}{val:.1}M")
                        } else {
                            format!("{prefix}{val:.2}M")
                        }
                    } else if abs_count >= 1_000 {
                        let val = abs_count as f64 / 1_000.0;
                        if compact {
                            format!("{prefix}{val:.0}K")
                        } else {
                            format!("{prefix}{val:.1}K")
                        }
                    } else {
                        format!("{prefix}{abs_count}")
                    }
                }
            },
        }
    }

    pub fn format_bytes(bytes: i64) -> String {
        let safe_bytes = bytes.max(0);
        if safe_bytes < 1024 {
            format!("{safe_bytes} B")
        } else if safe_bytes < 1024 * 1024 {
            format!("{:.1} KB", safe_bytes as f64 / 1024.0)
        } else if safe_bytes < 1024 * 1024 * 1024 {
            format!("{:.2} MB", safe_bytes as f64 / 1_048_576.0)
        } else {
            format!("{:.2} GB", safe_bytes as f64 / 1_073_741_824.0)
        }
    }

    pub fn format_percent(ratio: f64) -> String {
        let clamped = ratio.clamp(0.0, 1.0);
        format!("{:.1}%", clamped * 100.0)
    }

    fn format_with_commas(value: i64) -> String {
        let digits = value.to_string();
        let count = digits.len();
        if count <= 3 {
            return digits;
        }
        let mut result = String::with_capacity(count + (count - 1) / 3);
        let first_group = if count % 3 == 0 { 3 } else { count % 3 };
        for (idx, ch) in digits.chars().enumerate() {
            if idx > 0 && idx >= first_group && (idx - first_group) % 3 == 0 {
                result.push(',');
            }
            result.push(ch);
        }
        result
    }
}
