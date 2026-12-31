//! Windows platform integration crate (`agy-platform`) for AGY Token Monitor.
//!
//! Provides:
//! - Persistent JSON preferences (`AppPreferences`, `PreferencesStore`)
//! - Win32 Named Mutex single-instance guard (`SingleInstanceGuard`)
//! - Windows Registry launch-at-login (`AutoStartManager`)
//! - Native Windows System Tray icon & context menu (`SystemTrayManager`, `TrayEvent`, `RgbaIcon`)
//! - Win32 window styling, monitor/DPI/taskbar queries, and anchor positioning math (`window`)
//! - Windows system dark mode detection (`detect_system_theme`, `is_dark_mode`)
//! - Native CSV save dialog with UTF-8 BOM output (`csv_export`)
//! - Sleep/wake `WM_POWERBROADCAST` listener (`PowerEventListener`, `PowerEvent`)

pub mod autostart;
pub mod csv_export;
pub mod error;
pub mod locale;
pub mod power;
pub mod preferences;
pub mod single_instance;
pub mod theme;
pub mod tray;
pub mod window;

pub use agy_core::{AppLanguage, ResolvedLanguage};
pub use autostart::{
    is_launch_at_login_enabled, read_registered_command, register_exe, set_launch_at_login,
    unregister, AutoStartManager, DEFAULT_APP_NAME, RUN_SUBKEY,
};
pub use csv_export::{
    csv_filter_labels, default_save_dialog_title, export_csv_with_dialog,
    export_csv_with_dialog_localized, show_save_csv_dialog, show_save_csv_dialog_localized,
    write_csv_with_bom, UTF8_BOM,
};
pub use error::{PlatformError, PlatformResult};
pub use locale::{detect_system_language, resolve_language};
pub use power::{PowerEvent, PowerEventListener};
pub use preferences::{
    AppPreferences, CapsuleDisplayMode, CapsuleScope, PrefChartMode, PrefMetricMode,
    PrefTimeRange, PrefUnitMode, PreferencesStore,
};
pub use single_instance::{SingleInstanceGuard, DEFAULT_MUTEX_NAME};
pub use theme::{detect_system_theme, is_dark_mode, SystemTheme};
pub use tray::{
    default_tray_tooltip, RgbaIcon, SystemTrayManager, TrayConfig, TrayEvent, TrayEventCallback,
    TrayMenuLabels,
};
pub use window::{
    anchor_popover_near_capsule, anchor_popover_near_capsule_hwnd, anchor_popover_near_tray,
    apply_floating_capsule_style, apply_popover_window_style,
    clamp_capsule_position_across_monitors, clamp_capsule_to_visible_monitors,
    clamp_rect_to_work_area, compute_capsule_popover_position, compute_tray_popover_position,
    default_capsule_position, enumerate_monitors, focus_window, get_cursor_position,
    get_dpi_scale_for_hwnd, get_monitor_for_point, get_primary_monitor, get_taskbar_info,
    get_window_rect_logical, get_window_rect_physical, hide_window, is_foreground_window,
    set_window_position_logical, set_window_position_physical, set_window_rounded_corners,
    show_window_no_activate, LogicalPoint, LogicalRect, LogicalSize, MonitorInfo, PhysicalPoint,
    PhysicalRect, TaskbarEdge, TaskbarInfo, DEFAULT_CAPSULE_GAP, DEFAULT_EDGE_MARGIN,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(filename: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("agy_platform_test_{}_{}", std::process::id(), nanos))
            .join(filename)
    }

    // ------------------------------------------------------------------------
    // Preferences persistence tests
    // ------------------------------------------------------------------------

    #[test]
    fn preferences_defaults_match_spec() {
        let prefs = AppPreferences::default();
        assert_eq!(prefs.time_range, PrefTimeRange::Days7);
        assert_eq!(prefs.metric_mode, PrefMetricMode::WithCache);
        assert_eq!(prefs.unit_mode, PrefUnitMode::Yi);
        assert_eq!(prefs.chart_mode, PrefChartMode::Total);
        assert_eq!(prefs.capsule_display_mode, CapsuleDisplayMode::Minimal);
        assert_eq!(prefs.capsule_scope, CapsuleScope::TodayWithCache);
        assert!(prefs.capsule_enabled);
        assert_eq!(prefs.capsule_position, None);
        assert!(!prefs.launch_at_login);
        assert_eq!(prefs.language, AppLanguage::Auto);
    }

    #[test]
    fn preferences_round_trip_persistence() {
        let path = unique_temp_path("preferences.json");
        let store = PreferencesStore::with_path(&path);

        // Missing file loads defaults cleanly.
        assert_eq!(store.load(), AppPreferences::default());

        let modified = AppPreferences {
            time_range: PrefTimeRange::Today,
            metric_mode: PrefMetricMode::NetOnly,
            unit_mode: PrefUnitMode::Auto,
            chart_mode: PrefChartMode::Breakdown,
            capsule_display_mode: CapsuleDisplayMode::Dual,
            capsule_scope: CapsuleScope::Days7WithCache,
            capsule_enabled: false,
            capsule_position: Some((1420.5, 980.25)),
            launch_at_login: true,
            language: AppLanguage::EnUs,
        };

        store.save(&modified).expect("save preferences");
        let loaded = store.load_strict().expect("reload preferences");
        assert_eq!(loaded, modified);

        // Verify JSON uses expected wire names.
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"today\""));
        assert!(raw.contains("\"netOnly\""));
        assert!(raw.contains("\"dual\""));
        assert!(raw.contains("\"days7WithCache\""));
        assert!(raw.contains("\"en-US\""));

        // Overwrite existing file atomically.
        let mut updated = modified.clone();
        updated.capsule_enabled = true;
        updated.capsule_position = Some((100.0, 200.0));
        store.save(&updated).expect("overwrite preferences");
        assert_eq!(store.load_strict().unwrap(), updated);

        // Cleanup.
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn preferences_partial_json_fills_defaults() {
        let path = unique_temp_path("partial.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"time_range":"all","capsule_position":[320.0,480.0]}"#).unwrap();

        let store = PreferencesStore::with_path(&path);
        let loaded = store.load_strict().expect("partial json should deserialize");
        assert_eq!(loaded.time_range, PrefTimeRange::All);
        assert_eq!(loaded.capsule_position, Some((320.0, 480.0)));
        assert!(loaded.capsule_enabled);
        assert_eq!(loaded.capsule_display_mode, CapsuleDisplayMode::Minimal);
        assert_eq!(loaded.capsule_scope, CapsuleScope::TodayWithCache);

        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn preferences_default_path_under_localappdata() {
        let p = PreferencesStore::default_path();
        assert!(p.ends_with(PathBuf::from("AgyTokenMonitor").join("preferences.json")));
    }

    // ------------------------------------------------------------------------
    // Anchor positioning & multi-monitor clamping tests
    // ------------------------------------------------------------------------

    #[test]
    fn tray_popover_anchors_bottom_taskbar_and_clamps_right_edge() {
        let work_area = LogicalRect::new(0.0, 0.0, 1920.0, 1040.0);
        let pop_size = LogicalSize::new(420.0, 570.0);
        // Click near bottom-right tray icon at x=1880, y=1060.
        let pos = compute_tray_popover_position(
            LogicalPoint::new(1880.0, 1060.0),
            pop_size,
            work_area,
            TaskbarEdge::Bottom,
            12.0,
        );
        // Right edge clamped to 1920 - 12 - 420 = 1488; bottom clamped to 1040 - 12 - 570 = 458.
        assert!((pos.x - 1488.0).abs() < 0.01, "got x={}", pos.x);
        assert!((pos.y - 458.0).abs() < 0.01, "got y={}", pos.y);
    }

    #[test]
    fn tray_popover_anchors_all_taskbar_edges() {
        let work_area = LogicalRect::new(0.0, 40.0, 1920.0, 1040.0);
        let pop_size = LogicalSize::new(420.0, 570.0);

        // Top taskbar: centered horizontally on anchor.x=1000, pinned to top+margin.
        let top = compute_tray_popover_position(
            LogicalPoint::new(1000.0, 20.0),
            pop_size,
            work_area,
            TaskbarEdge::Top,
            12.0,
        );
        assert!((top.x - 790.0).abs() < 0.01);
        assert!((top.y - 52.0).abs() < 0.01);

        // Right taskbar: pinned to right-margin-width, centered vertically on anchor.y=500.
        let right = compute_tray_popover_position(
            LogicalPoint::new(1930.0, 500.0),
            pop_size,
            work_area,
            TaskbarEdge::Right,
            12.0,
        );
        assert!((right.x - (1920.0 - 12.0 - 420.0)).abs() < 0.01);
        assert!((right.y - (500.0 - 285.0)).abs() < 0.01);

        // Left taskbar: pinned to left+margin.
        let left = compute_tray_popover_position(
            LogicalPoint::new(10.0, 900.0),
            pop_size,
            work_area,
            TaskbarEdge::Left,
            12.0,
        );
        assert!((left.x - 12.0).abs() < 0.01);
        assert!((left.y - (1080.0 - 12.0 - 570.0)).abs() < 0.01);
    }

    #[test]
    fn capsule_popover_opens_below_when_near_top_and_above_when_near_bottom() {
        let work_area = LogicalRect::new(0.0, 0.0, 1920.0, 1040.0);
        let pop_size = LogicalSize::new(420.0, 570.0);

        // Capsule near top-right: should open BELOW capsule.
        let top_capsule = LogicalRect::new(1700.0, 24.0, 110.0, 32.0);
        let below = compute_capsule_popover_position(top_capsule, pop_size, work_area, 8.0, 12.0);
        assert!((below.y - (24.0 + 32.0 + 8.0)).abs() < 0.01);
        assert!(below.x + pop_size.width <= work_area.right() - 12.0 + 0.01);

        // Capsule near bottom-right: not enough room below, should open ABOVE capsule.
        let bottom_capsule = LogicalRect::new(1750.0, 990.0, 110.0, 32.0);
        let above = compute_capsule_popover_position(bottom_capsule, pop_size, work_area, 8.0, 12.0);
        assert!((above.y - (990.0 - 8.0 - 570.0)).abs() < 0.01);
        assert!(above.x + pop_size.width <= work_area.right() - 12.0 + 0.01);
    }

    #[test]
    fn multi_monitor_capsule_clamping_handles_secondary_and_unplugged_monitors() {
        let primary = LogicalRect::new(0.0, 0.0, 1920.0, 1040.0);
        let secondary_left = LogicalRect::new(-1280.0, 0.0, 1280.0, 720.0);
        let capsule_size = LogicalSize::new(110.0, 32.0);

        // Saved inside secondary monitor: stays inside secondary monitor.
        let on_secondary = clamp_capsule_position_across_monitors(
            LogicalPoint::new(-500.0, 300.0),
            capsule_size,
            &[primary, secondary_left],
            12.0,
        );
        assert!((on_secondary.x - (-500.0)).abs() < 0.01);
        assert!((on_secondary.y - 300.0).abs() < 0.01);

        // Partially overhanging secondary left edge: nudged inside secondary.
        let edge_secondary = clamp_capsule_position_across_monitors(
            LogicalPoint::new(-1310.0, 200.0),
            capsule_size,
            &[primary, secondary_left],
            12.0,
        );
        assert!((edge_secondary.x - (-1268.0)).abs() < 0.01);

        // Secondary monitor unplugged (only primary remains): brought back into primary bounds!
        let recovered = clamp_capsule_position_across_monitors(
            LogicalPoint::new(-500.0, 300.0),
            capsule_size,
            &[primary],
            12.0,
        );
        assert!((recovered.x - 12.0).abs() < 0.01);
        assert!((recovered.y - 300.0).abs() < 0.01);
    }

    #[test]
    fn dpi_scaling_round_trips_physical_and_logical() {
        let mon = MonitorInfo {
            monitor_rect: PhysicalRect::new(0, 0, 2880, 1620),
            work_area: PhysicalRect::new(0, 0, 2880, 1548),
            dpi_scale: 1.5,
            is_primary: true,
        };
        let wa = mon.work_area_logical();
        assert!((wa.width - 1920.0).abs() < 0.01);
        assert!((wa.height - 1032.0).abs() < 0.01);

        let pt = PhysicalPoint { x: 2700, y: 1500 };
        let logical = mon.physical_to_logical(pt);
        assert!((logical.x - 1800.0).abs() < 0.01);
        assert!((logical.y - 1000.0).abs() < 0.01);
        assert_eq!(mon.logical_to_physical(logical), pt);
    }

    // ------------------------------------------------------------------------
    // Single-instance Named Mutex tests
    // ------------------------------------------------------------------------

    #[test]
    fn single_instance_mutex_blocks_second_and_reacquires_after_drop() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!(r"Local\AgyPlatformTestMutex_{}_{}", std::process::id(), nanos);

        let first = SingleInstanceGuard::acquire(&name)
            .expect("first acquire should succeed")
            .expect("first guard should be primary");
        assert_eq!(first.name(), name);

        let second = SingleInstanceGuard::acquire(&name).expect("second acquire should not error");
        assert!(second.is_none(), "second acquire must report already running");

        drop(first);

        let third = SingleInstanceGuard::acquire(&name)
            .expect("third acquire after drop should succeed")
            .expect("third guard should acquire after first dropped");
        drop(third);
    }

    // ------------------------------------------------------------------------
    // CSV UTF-8 BOM, Icon generator, Tooltip encoding, Theme & Live Win32 smoke
    // ------------------------------------------------------------------------

    #[test]
    fn write_csv_with_bom_prefixes_once() {
        let path = unique_temp_path("export.csv");
        write_csv_with_bom(&path, "时间,总计\n00:00,100\n").expect("write csv");
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(
            std::str::from_utf8(&bytes[3..]).unwrap(),
            "时间,总计\n00:00,100\n"
        );

        // Passing already-BOM-prefixed content must not duplicate BOM.
        write_csv_with_bom(&path, "\u{FEFF}a,b\n1,2\n").expect("write csv already bom");
        let bytes2 = std::fs::read(&path).unwrap();
        assert!(bytes2.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(std::str::from_utf8(&bytes2[3..]).unwrap(), "a,b\n1,2\n");

        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn procedural_tray_icon_generates_valid_rgba() {
        let icon = RgbaIcon::generate_default(32);
        assert_eq!(icon.width, 32);
        assert_eq!(icon.height, 32);
        assert_eq!(icon.rgba.len(), 32 * 32 * 4);
        // Center pixel should be opaque white (the sparkle star).
        let center = (16 * 32 + 16) * 4;
        assert!(icon.rgba[center + 3] > 200);
        assert!(icon.rgba[center] > 200);
        // Corner pixel should be transparent.
        assert_eq!(icon.rgba[3], 0);
    }

    #[test]
    fn tooltip_utf16_encoding_truncates_safely() {
        let long = "AGY 监控 ".repeat(40);
        let fixed = tray::encode_utf16_fixed::<128>(&long);
        assert_eq!(fixed[127], 0);
        let len = fixed.iter().position(|&c| c == 0).unwrap();
        assert!(len <= 127);
        assert!(len > 100);
    }

    #[test]
    fn live_windows_queries_smoke_test() {
        let _theme = detect_system_theme();
        let monitors = enumerate_monitors().expect("enumerate monitors");
        assert!(!monitors.is_empty());
        let primary = get_primary_monitor().expect("get primary monitor");
        assert!(primary.work_area.width() > 0);
        assert!(primary.work_area.height() > 0);
        assert!(primary.dpi_scale >= 0.5);

        // Power listener starts and drops cleanly without leaking or hanging.
        let listener = PowerEventListener::on_wake(|| {}).expect("start power listener");
        drop(listener);
    }

    #[test]
    fn autostart_registry_round_trip_isolated_value() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let test_name = format!("AgyPlatformUnitTest_{}_{}", std::process::id(), nanos);
        let mgr = AutoStartManager::with_app_name(&test_name);

        // Ensure clean initial state.
        assert!(!mgr.is_enabled().expect("initial is_enabled"));

        let fake_exe = PathBuf::from(r"C:\Program Files\AgyTokenMonitor\agy-win.exe");
        mgr.register_exe(&fake_exe).expect("register_exe");
        assert!(mgr.is_enabled().expect("enabled after register"));
        assert_eq!(
            mgr.read_command().expect("read_command").as_deref(),
            Some("\"C:\\Program Files\\AgyTokenMonitor\\agy-win.exe\"")
        );

        mgr.disable().expect("disable");
        assert!(!mgr.is_enabled().expect("disabled after unregister"));

        // Second disable is idempotent.
        mgr.disable().expect("idempotent disable");
    }

    #[test]
    fn preference_enums_display_and_from_str_round_trip() {
        for r in [
            PrefTimeRange::Today,
            PrefTimeRange::Days7,
            PrefTimeRange::Days30,
            PrefTimeRange::All,
        ] {
            assert_eq!(r.to_string().parse::<PrefTimeRange>().unwrap(), r);
        }
        for m in [PrefMetricMode::WithCache, PrefMetricMode::NetOnly] {
            assert_eq!(m.to_string().parse::<PrefMetricMode>().unwrap(), m);
        }
        for u in [
            PrefUnitMode::Auto,
            PrefUnitMode::Yi,
            PrefUnitMode::Million,
            PrefUnitMode::Exact,
        ] {
            assert_eq!(u.to_string().parse::<PrefUnitMode>().unwrap(), u);
        }
        for c in [PrefChartMode::Total, PrefChartMode::Breakdown] {
            assert_eq!(c.to_string().parse::<PrefChartMode>().unwrap(), c);
        }
        for d in [
            CapsuleDisplayMode::Minimal,
            CapsuleDisplayMode::Net,
            CapsuleDisplayMode::Dual,
        ] {
            assert_eq!(d.to_string().parse::<CapsuleDisplayMode>().unwrap(), d);
        }
        for s in [
            CapsuleScope::TodayWithCache,
            CapsuleScope::TodayNet,
            CapsuleScope::Days7WithCache,
        ] {
            assert_eq!(s.to_string().parse::<CapsuleScope>().unwrap(), s);
        }
    }

    #[test]
    fn clamp_handles_tiny_monitor_without_panicking() {
        let tiny = LogicalRect::new(0.0, 0.0, 300.0, 400.0);
        let popover = LogicalSize::new(420.0, 570.0);
        let pos = clamp_rect_to_work_area(LogicalPoint::new(50.0, 50.0), popover, tiny, 12.0);
        assert!(pos.x.is_finite());
        assert!(pos.y.is_finite());
        assert_eq!(pos.x, 0.0);
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn default_capsule_position_is_bottom_right_inside_work_area() {
        let wa = LogicalRect::new(0.0, 0.0, 1920.0, 1040.0);
        let size = LogicalSize::new(112.0, 32.0);
        let pos = default_capsule_position(size, wa, 16.0, 16.0);
        assert!((pos.x - (1920.0 - 16.0 - 112.0)).abs() < 0.01);
        assert!((pos.y - (1040.0 - 16.0 - 32.0)).abs() < 0.01);
    }

    #[test]
    fn invalid_hwnd_zero_returns_error() {
        assert!(matches!(
            apply_floating_capsule_style(0),
            Err(PlatformError::InvalidHwnd(0))
        ));
        assert!(matches!(
            apply_popover_window_style(0),
            Err(PlatformError::InvalidHwnd(0))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn win32_window_styles_apply_exact_exstyle_bits() {
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetWindowLongPtrW, ShowWindow, GWL_EXSTYLE,
            SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_POPUP,
        };

        let class_w: Vec<u16> = "STATIC".encode_utf16().chain(std::iter::once(0)).collect();
        // Create off-screen and show with SW_SHOWNOACTIVATE so Windows 11 applies WS_EX_TOPMOST
        // via SetWindowPos(HWND_TOPMOST) deterministically without stealing focus or flashing.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(class_w.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                -32000,
                -32000,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        }
        .expect("create off-screen test window");
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        let raw = hwnd.0 as isize;

        // 1. Popover style: TOOLWINDOW | TOPMOST, APPWINDOW cleared, NOACTIVATE not set.
        apply_popover_window_style(raw).expect("apply popover style");
        let ex_pop = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        assert_ne!(ex_pop & WS_EX_TOOLWINDOW.0, 0);
        assert_ne!(ex_pop & WS_EX_TOPMOST.0, 0);
        assert_eq!(ex_pop & WS_EX_APPWINDOW.0, 0);
        assert_eq!(ex_pop & WS_EX_NOACTIVATE.0, 0);

        // 2. Capsule style: TOOLWINDOW | TOPMOST | NOACTIVATE, APPWINDOW cleared.
        apply_floating_capsule_style(raw).expect("apply capsule style");
        let ex_cap = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        assert_ne!(ex_cap & WS_EX_TOOLWINDOW.0, 0);
        assert_ne!(ex_cap & WS_EX_TOPMOST.0, 0);
        assert_ne!(ex_cap & WS_EX_NOACTIVATE.0, 0);
        assert_eq!(ex_cap & WS_EX_APPWINDOW.0, 0);

        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    #[cfg(windows)]
    #[test]
    fn power_listener_delivers_resume_automatic_callback() {
        use std::sync::mpsc;
        use std::time::Duration;
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            PostMessageW, PBT_APMRESUMEAUTOMATIC, WM_POWERBROADCAST,
        };

        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let listener = PowerEventListener::on_wake(move || {
            let _ = tx.send(());
        })
        .expect("start power listener");

        let hwnd = HWND(listener.hwnd() as *mut core::ffi::c_void);
        unsafe {
            PostMessageW(
                Some(hwnd),
                WM_POWERBROADCAST,
                WPARAM(PBT_APMRESUMEAUTOMATIC as usize),
                LPARAM(0),
            )
            .expect("post WM_POWERBROADCAST");
        }

        rx.recv_timeout(Duration::from_secs(2))
            .expect("wake callback should fire on PBT_APMRESUMEAUTOMATIC");
        drop(listener);
    }

    #[cfg(windows)]
    #[test]
    fn system_tray_manager_starts_updates_tooltip_and_drops_cleanly() {
        let tray = SystemTrayManager::start_default().expect("start tray icon");
        assert!(tray.is_capsule_visible());
        assert_eq!(tray.language(), ResolvedLanguage::ZhCn);
        assert_eq!(tray.menu_labels(), TrayMenuLabels::for_language(ResolvedLanguage::ZhCn));

        tray.set_tooltip("AGY Token 监控 · 今日 3.42亿")
            .expect("set tooltip");

        // Dynamically switch tray language without restarting
        tray.set_language(ResolvedLanguage::EnUs);
        assert_eq!(tray.language(), ResolvedLanguage::EnUs);
        assert_eq!(tray.menu_labels(), TrayMenuLabels::for_language(ResolvedLanguage::EnUs));
        assert_eq!(tray.menu_labels().refresh, "Refresh Now");
        assert_eq!(tray.menu_labels().quit, "Quit AGY Token Monitor");

        tray.set_tooltip("AGY Token Monitor · Today 34.2M")
            .expect("set en tooltip");

        tray.set_capsule_visible(false);
        assert!(!tray.is_capsule_visible());
        assert!(tray.try_recv().is_none());
        drop(tray);
    }

    #[test]
    fn locale_detection_and_i18n_platform_helpers() {
        let sys = detect_system_language();
        assert_eq!(resolve_language(AppLanguage::Auto), sys);
        assert_eq!(resolve_language(AppLanguage::ZhCn), ResolvedLanguage::ZhCn);
        assert_eq!(resolve_language(AppLanguage::EnUs), ResolvedLanguage::EnUs);

        assert_eq!(
            default_save_dialog_title(ResolvedLanguage::ZhCn),
            "导出 Token 统计报表"
        );
        assert_eq!(
            default_save_dialog_title(ResolvedLanguage::EnUs),
            "Export Token Usage CSV"
        );
        assert_eq!(
            csv_filter_labels(ResolvedLanguage::EnUs),
            ("CSV Report (*.csv)", "All Files (*.*)")
        );

        let zh_labels = TrayMenuLabels::for_language(ResolvedLanguage::ZhCn);
        let en_labels = TrayMenuLabels::for_language(ResolvedLanguage::EnUs);
        assert_eq!(zh_labels.open_settings, "偏好设置…");
        assert_eq!(en_labels.open_settings, "Preferences…");
        assert_eq!(default_tray_tooltip(ResolvedLanguage::ZhCn), "AGY Token 监控");
        assert_eq!(default_tray_tooltip(ResolvedLanguage::EnUs), "AGY Token Monitor");
    }

    #[test]
    fn preferences_legacy_json_without_language_defaults_to_auto() {
        let legacy = r#"{
            "time_range": "days7",
            "metric_mode": "withCache",
            "unit_mode": "yi",
            "chart_mode": "total",
            "capsule_display_mode": "minimal",
            "capsule_scope": "todayWithCache",
            "capsule_enabled": true,
            "capsule_position": null,
            "launch_at_login": false
        }"#;
        let parsed: AppPreferences = serde_json::from_str(legacy).expect("legacy json");
        assert_eq!(parsed.language, AppLanguage::Auto);
    }
}
