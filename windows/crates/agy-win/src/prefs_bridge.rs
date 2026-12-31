use agy_core::{ChartMode, MenuBarDisplayMode, MenuBarScope, MetricMode, TimeRange, UnitMode};
use agy_platform::{
    AppPreferences, CapsuleDisplayMode, CapsuleScope, PrefChartMode, PrefMetricMode,
    PrefTimeRange, PrefUnitMode,
};

use crate::state::AppState;

pub fn to_core_time_range(v: PrefTimeRange) -> TimeRange {
    match v {
        PrefTimeRange::Today => TimeRange::Today,
        PrefTimeRange::Days7 => TimeRange::Days7,
        PrefTimeRange::Days30 => TimeRange::Days30,
        PrefTimeRange::All => TimeRange::All,
    }
}

pub fn from_core_time_range(v: TimeRange) -> PrefTimeRange {
    match v {
        TimeRange::Today => PrefTimeRange::Today,
        TimeRange::Days7 => PrefTimeRange::Days7,
        TimeRange::Days30 => PrefTimeRange::Days30,
        TimeRange::All => PrefTimeRange::All,
    }
}

pub fn to_core_metric_mode(v: PrefMetricMode) -> MetricMode {
    match v {
        PrefMetricMode::WithCache => MetricMode::WithCache,
        PrefMetricMode::NetOnly => MetricMode::NetOnly,
    }
}

pub fn from_core_metric_mode(v: MetricMode) -> PrefMetricMode {
    match v {
        MetricMode::WithCache => PrefMetricMode::WithCache,
        MetricMode::NetOnly => PrefMetricMode::NetOnly,
    }
}

pub fn to_core_unit_mode(v: PrefUnitMode) -> UnitMode {
    match v {
        PrefUnitMode::Auto => UnitMode::Auto,
        PrefUnitMode::Yi => UnitMode::Yi,
        PrefUnitMode::Million => UnitMode::Million,
        PrefUnitMode::Exact => UnitMode::Exact,
    }
}

pub fn from_core_unit_mode(v: UnitMode) -> PrefUnitMode {
    match v {
        UnitMode::Auto => PrefUnitMode::Auto,
        UnitMode::Yi => PrefUnitMode::Yi,
        UnitMode::Million => PrefUnitMode::Million,
        UnitMode::Exact => PrefUnitMode::Exact,
    }
}

pub fn to_core_chart_mode(v: PrefChartMode) -> ChartMode {
    match v {
        PrefChartMode::Total => ChartMode::Total,
        PrefChartMode::Breakdown => ChartMode::Breakdown,
    }
}

pub fn from_core_chart_mode(v: ChartMode) -> PrefChartMode {
    match v {
        ChartMode::Total => PrefChartMode::Total,
        ChartMode::Breakdown => PrefChartMode::Breakdown,
    }
}

pub fn to_core_display_mode(v: CapsuleDisplayMode) -> MenuBarDisplayMode {
    match v {
        CapsuleDisplayMode::Minimal => MenuBarDisplayMode::Minimal,
        CapsuleDisplayMode::Net => MenuBarDisplayMode::Net,
        CapsuleDisplayMode::Dual => MenuBarDisplayMode::Dual,
    }
}

pub fn from_core_display_mode(v: MenuBarDisplayMode) -> CapsuleDisplayMode {
    match v {
        MenuBarDisplayMode::Minimal => CapsuleDisplayMode::Minimal,
        MenuBarDisplayMode::Net => CapsuleDisplayMode::Net,
        MenuBarDisplayMode::Dual => CapsuleDisplayMode::Dual,
    }
}

pub fn to_core_scope(v: CapsuleScope) -> MenuBarScope {
    match v {
        CapsuleScope::TodayWithCache => MenuBarScope::TodayWithCache,
        CapsuleScope::TodayNet => MenuBarScope::TodayNet,
        CapsuleScope::Days7WithCache => MenuBarScope::Days7WithCache,
    }
}

pub fn from_core_scope(v: MenuBarScope) -> CapsuleScope {
    match v {
        MenuBarScope::TodayWithCache => CapsuleScope::TodayWithCache,
        MenuBarScope::TodayNet => CapsuleScope::TodayNet,
        MenuBarScope::Days7WithCache => CapsuleScope::Days7WithCache,
    }
}

pub fn apply_prefs_to_state(prefs: &AppPreferences, state: &mut AppState) {
    state.time_range = to_core_time_range(prefs.time_range);
    state.metric_mode = to_core_metric_mode(prefs.metric_mode);
    state.unit_mode = to_core_unit_mode(prefs.unit_mode);
    state.chart_mode = to_core_chart_mode(prefs.chart_mode);
    state.capsule_display_mode = to_core_display_mode(prefs.capsule_display_mode);
    state.capsule_scope = to_core_scope(prefs.capsule_scope);
    state.capsule_enabled = prefs.capsule_enabled;
    state.capsule_position = prefs.capsule_position;
    state.launch_at_login = prefs.launch_at_login;
    state.language = prefs.language;
}

pub fn snapshot_prefs_from_state(state: &AppState) -> AppPreferences {
    AppPreferences {
        time_range: from_core_time_range(state.time_range),
        metric_mode: from_core_metric_mode(state.metric_mode),
        unit_mode: from_core_unit_mode(state.unit_mode),
        chart_mode: from_core_chart_mode(state.chart_mode),
        capsule_display_mode: from_core_display_mode(state.capsule_display_mode),
        capsule_scope: from_core_scope(state.capsule_scope),
        capsule_enabled: state.capsule_enabled,
        capsule_position: state.capsule_position,
        launch_at_login: state.launch_at_login,
        language: state.language,
    }
}
