#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod i18n;
mod prefs_bridge;
mod state;
mod theme;
mod views;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use agy_core::{AppLanguage, MenuBarSummary, TimeRange, UsageCoordinator, UsageSnapshot};
use agy_platform::{
    AutoStartManager, LogicalRect, LogicalSize, PowerEventListener, PreferencesStore, RgbaIcon,
    SingleInstanceGuard, SystemTrayManager, TrayConfig, TrayEvent, anchor_popover_near_capsule,
    anchor_popover_near_capsule_hwnd, anchor_popover_near_tray, apply_floating_capsule_style,
    apply_popover_window_style, clamp_capsule_to_visible_monitors, default_tray_tooltip,
    detect_system_language, export_csv_with_dialog_localized, focus_window,
    set_window_position_logical, set_window_rounded_corners,
};
use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedSender};
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, QuitMode, Window, WindowBackgroundAppearance,
    WindowBounds, WindowId, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use gpui_platform::application;
use raw_window_handle::RawWindowHandle;

use crate::i18n::Strings;
use crate::prefs_bridge::{apply_prefs_to_state, snapshot_prefs_from_state};
use crate::state::{AppState, PopoverPage};
use crate::views::capsule::{CAPSULE_HEIGHT, CapsuleView};
use crate::views::popover::{POPOVER_HEIGHT, POPOVER_WIDTH, PopoverView};

enum AppEvent {
    SummaryUpdated(MenuBarSummary),
    SnapshotLoaded(UsageSnapshot),
    ManualSyncDone(MenuBarSummary),
    RebuildDone(MenuBarSummary),
    CsvExportDone(Result<Option<String>, String>),
    Tray(TrayEvent),
}

#[derive(Clone, Copy, Debug)]
enum PopoverAnchor {
    Tray(Option<(i32, i32)>),
    CapsuleRect(f32, f32, f32, f32),
}

struct WindowRegistry {
    capsule: Option<(AnyWindowHandle, Option<isize>)>,
    capsule_opening: bool,
    popover: Option<(AnyWindowHandle, Option<isize>)>,
    popover_opening: bool,
    teardown_generation: u64,
}

impl WindowRegistry {
    fn new() -> Self {
        Self {
            capsule: None,
            capsule_opening: false,
            popover: None,
            popover_opening: false,
            teardown_generation: 0,
        }
    }

    fn capsule_window_id(&self) -> Option<WindowId> {
        self.capsule.as_ref().map(|(h, _)| h.window_id())
    }

    fn popover_window_id(&self) -> Option<WindowId> {
        self.popover.as_ref().map(|(h, _)| h.window_id())
    }

    fn popover_hwnd(&self) -> Option<isize> {
        self.popover.as_ref().and_then(|(_, hwnd)| *hwnd)
    }

    fn capsule_hwnd(&self) -> Option<isize> {
        self.capsule.as_ref().and_then(|(_, hwnd)| *hwnd)
    }
}

struct RuntimeHandles {
    coordinator: Arc<UsageCoordinator>,
    prefs_store: PreferencesStore,
    autostart: AutoStartManager,
    tray: Option<SystemTrayManager>,
    _power_listener: Option<PowerEventListener>,
    _single_instance: SingleInstanceGuard,
    event_tx: UnboundedSender<AppEvent>,
}

fn extract_hwnd(window: &Window) -> Option<isize> {
    let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

fn format_brain_display_path(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();
    if let Ok(home) = std::env::var("USERPROFILE") {
        if let Some(rest) = raw.strip_prefix(&home) {
            return format!("~{}", rest.replace('\\', "/"));
        }
    }
    raw
}

fn parse_cli_lang_override(args: &[String]) -> Option<AppLanguage> {
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if let Some(val) = arg.strip_prefix("--lang=") {
            if let Ok(lang) = val.parse::<AppLanguage>() {
                return Some(lang);
            }
        } else if arg == "--lang" {
            if let Some(val) = iter.next() {
                if let Ok(lang) = val.parse::<AppLanguage>() {
                    return Some(lang);
                }
            }
        }
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let open_dashboard_on_start = args.iter().any(|a| a == "--open-dashboard");
    let open_settings_on_start = args.iter().any(|a| a == "--open-settings");
    let allow_multi_instance = args.iter().any(|a| a == "--allow-multi");
    let cli_lang_override = parse_cli_lang_override(&args);

    let single_instance = if allow_multi_instance {
        let name = format!("Local\\AgyTokenMonitorInstance_{}", std::process::id());
        match SingleInstanceGuard::acquire(&name) {
            Ok(Some(g)) => g,
            _ => return,
        }
    } else {
        match SingleInstanceGuard::acquire_default() {
            Ok(Some(guard)) => guard,
            Ok(None) => {
                // Another instance is already running; exit cleanly.
                return;
            }
            Err(_) => {
                // Fallback unique guard if mutex creation failed unexpectedly.
                let fallback = format!("Local\\AgyTokenMonitorFallback_{}", std::process::id());
                match SingleInstanceGuard::acquire(&fallback) {
                    Ok(Some(g)) => g,
                    _ => return,
                }
            }
        }
    };

    application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let prefs_store = PreferencesStore::new();
            let mut prefs = prefs_store.load();

            let autostart = AutoStartManager::new();
            prefs.launch_at_login = autostart.is_enabled().unwrap_or(false);

            let system_language = detect_system_language();
            let initial_resolved_lang = cli_lang_override
                .unwrap_or(prefs.language)
                .resolve(system_language);

            let coordinator = Arc::new(UsageCoordinator::new(None, None));
            let brain_display = format_brain_display_path(coordinator.brain_root_path());

            let (event_tx, mut event_rx) = mpsc::unbounded::<AppEvent>();

            // Start Windows System Tray
            let tray_tx = event_tx.clone();
            let tray_config = TrayConfig {
                initial_tooltip: default_tray_tooltip(initial_resolved_lang).to_string(),
                capsule_visible: prefs.capsule_enabled,
                language: initial_resolved_lang,
                icon: RgbaIcon::generate_default(32),
                on_event: Some(Box::new(move |ev| {
                    let _ = tray_tx.unbounded_send(AppEvent::Tray(ev));
                })),
            };
            let tray = SystemTrayManager::start(tray_config).ok();

            // Start Windows Sleep/Wake Listener
            let wake_coord = Arc::clone(&coordinator);
            let power_listener = PowerEventListener::on_wake(move || {
                wake_coord.notify_wake();
            })
            .ok();

            // Start UsageCoordinator background watcher & initial scan
            let summary_tx = event_tx.clone();
            coordinator.start(move |summary| {
                let _ = summary_tx.unbounded_send(AppEvent::SummaryUpdated(summary));
            });

            let runtime = Rc::new(RefCell::new(RuntimeHandles {
                coordinator,
                prefs_store,
                autostart,
                tray,
                _power_listener: power_listener,
                _single_instance: single_instance,
                event_tx: event_tx.clone(),
            }));
            let registry = Rc::new(RefCell::new(WindowRegistry::new()));

            let state = cx.new(|_| {
                let mut s = AppState::new(brain_display, system_language);
                apply_prefs_to_state(&prefs, &mut s);
                s.language_cli_override = cli_lang_override;
                s
            });

            // Wire callbacks from AppState -> Runtime & WindowRegistry
            wire_state_callbacks(&state, &runtime, &registry, cx);

            // Track window close events so registry stays consistent & popover RAM is freed after 3s
            {
                let reg_close = Rc::clone(&registry);
                let state_close = state.clone();
                cx.on_window_closed(move |cx, closed_id| {
                    let mut should_schedule_teardown = false;
                    let mut teardown_gen = 0u64;
                    {
                        let mut reg = reg_close.borrow_mut();
                        if reg.capsule_window_id() == Some(closed_id) {
                            reg.capsule = None;
                        }
                        if reg.popover_window_id() == Some(closed_id) {
                            reg.popover = None;
                            reg.teardown_generation = reg.teardown_generation.wrapping_add(1);
                            teardown_gen = reg.teardown_generation;
                            should_schedule_teardown = true;
                        }
                    }

                    if should_schedule_teardown {
                        let reg_td = Rc::clone(&reg_close);
                        let st_td = state_close.clone();
                        cx.spawn(async move |cx| {
                            cx.background_executor().timer(Duration::from_secs(3)).await;
                            let _ = cx.update(|cx| {
                                let reg = reg_td.borrow();
                                if reg.popover.is_none() && reg.teardown_generation == teardown_gen
                                {
                                    st_td.update(cx, |s, _cx| {
                                        s.snapshot = None;
                                        s.hovered_trend_index = None;
                                    });
                                }
                            });
                        })
                        .detach();
                    }
                })
                .detach();
            }

            // Spawn zero-polling event bridge on GPUI foreground executor
            {
                let st_ev = state.clone();
                let rt_ev = Rc::clone(&runtime);
                let reg_ev = Rc::clone(&registry);
                cx.spawn(async move |cx| {
                    while let Some(event) = event_rx.next().await {
                        let _ = cx.update(|cx| {
                            handle_app_event(event, &st_ev, &rt_ev, &reg_ev, cx);
                        });
                    }
                })
                .detach();
            }

            // Open Floating Capsule if enabled
            if prefs.capsule_enabled {
                open_capsule_window(&state, &registry, cx);
            }

            // Optional CLI flag to immediately open dashboard or settings (great for verification)
            if open_dashboard_on_start || open_settings_on_start {
                let initial_page = if open_settings_on_start {
                    PopoverPage::Settings
                } else {
                    PopoverPage::Dashboard
                };
                open_popover_window(
                    PopoverAnchor::Tray(None),
                    initial_page,
                    &state,
                    &runtime,
                    &registry,
                    cx,
                );
            }
        });
}

fn wire_state_callbacks(
    state: &Entity<AppState>,
    runtime: &Rc<RefCell<RuntimeHandles>>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    let st_prefs = state.clone();
    let rt_prefs = Rc::clone(runtime);

    let rt_range = Rc::clone(runtime);

    let st_cap_toggle = state.clone();
    let rt_cap_toggle = Rc::clone(runtime);
    let reg_cap_toggle = Rc::clone(registry);

    let st_cap_click = state.clone();
    let rt_cap_click = Rc::clone(runtime);
    let reg_cap_click = Rc::clone(registry);

    let st_cap_settings = state.clone();
    let rt_cap_settings = Rc::clone(runtime);
    let reg_cap_settings = Rc::clone(registry);

    let st_cap_moved = state.clone();
    let rt_cap_moved = Rc::clone(runtime);

    let st_login = state.clone();
    let rt_login = Rc::clone(runtime);

    let rt_refresh = Rc::clone(runtime);
    let rt_rebuild = Rc::clone(runtime);

    let st_export = state.clone();
    let rt_export = Rc::clone(runtime);
    let reg_export = Rc::clone(registry);

    let rt_quit = Rc::clone(runtime);
    let reg_quit = Rc::clone(registry);

    state.update(cx, |s, _cx| {
        s.on_preferences_changed = Some(Box::new(move |cx| {
            let (prefs, tooltip, capsule_enabled, resolved_lang) = {
                let st = st_prefs.read(cx);
                (
                    snapshot_prefs_from_state(st),
                    st.tray_tooltip(),
                    st.capsule_enabled,
                    st.resolved_language(),
                )
            };
            let rt = rt_prefs.borrow();
            let _ = rt.prefs_store.save(&prefs);
            if let Some(tray) = &rt.tray {
                tray.set_language(resolved_lang);
                let _ = tray.set_tooltip(&tooltip);
                tray.set_capsule_visible(capsule_enabled);
            }
        }));

        s.on_range_changed = Some(Box::new(move |range: TimeRange, _cx| {
            request_snapshot(range, &rt_range);
        }));

        s.on_toggle_capsule = Some(Box::new(move |enabled: bool, cx| {
            if enabled {
                open_capsule_window(&st_cap_toggle, &reg_cap_toggle, cx);
            } else {
                close_capsule_window(&reg_cap_toggle, cx);
            }
            let rt = rt_cap_toggle.borrow();
            if let Some(tray) = &rt.tray {
                let _ = tray.set_capsule_visible(enabled);
            }
        }));

        s.on_capsule_click = Some(Box::new(move |(x, y, w, h), cx| {
            toggle_popover_window(
                PopoverAnchor::CapsuleRect(x, y, w, h),
                PopoverPage::Dashboard,
                &st_cap_click,
                &rt_cap_click,
                &reg_cap_click,
                cx,
            );
        }));

        s.on_capsule_open_settings = Some(Box::new(move |(x, y, w, h), cx| {
            open_popover_window(
                PopoverAnchor::CapsuleRect(x, y, w, h),
                PopoverPage::Settings,
                &st_cap_settings,
                &rt_cap_settings,
                &reg_cap_settings,
                cx,
            );
        }));

        s.on_capsule_moved = Some(Box::new(move |_x, _y, cx| {
            let prefs = snapshot_prefs_from_state(st_cap_moved.read(cx));
            let _ = rt_cap_moved.borrow().prefs_store.save(&prefs);
        }));

        s.on_toggle_launch_at_login = Some(Box::new(move |enabled: bool, cx| {
            let res = rt_login.borrow().autostart.set_enabled(enabled);
            let actual = rt_login.borrow().autostart.is_enabled().unwrap_or(false);
            st_login.update(cx, |st, cx| {
                let strings = Strings::of(st.resolved_language());
                st.launch_at_login = actual;
                st.launch_at_login_note = res
                    .err()
                    .map(|e| strings.error_launch_at_login(&e.to_string()));
                cx.notify();
            });
            let prefs = snapshot_prefs_from_state(st_login.read(cx));
            let _ = rt_login.borrow().prefs_store.save(&prefs);
        }));

        s.on_manual_refresh = Some(Box::new(move |_cx| {
            let rt = rt_refresh.borrow();
            let tx = rt.event_tx.clone();
            rt.coordinator.trigger_sync_async(false, move |summary| {
                let _ = tx.unbounded_send(AppEvent::ManualSyncDone(summary));
            });
        }));

        s.on_rebuild_index = Some(Box::new(move |_cx| {
            let rt = rt_rebuild.borrow();
            let tx = rt.event_tx.clone();
            rt.coordinator.trigger_sync_async(true, move |summary| {
                let _ = tx.unbounded_send(AppEvent::RebuildDone(summary));
            });
        }));

        s.on_export_csv = Some(Box::new(move |cx| {
            let (range, metric, lang) = {
                let st = st_export.read(cx);
                (st.time_range, st.metric_mode, st.resolved_language())
            };
            st_export.update(cx, |st, _cx| {
                st.is_exporting_dialog_open = true;
            });
            let owner_hwnd = reg_export.borrow().popover_hwnd();
            let rt = rt_export.borrow();
            let tx = rt.event_tx.clone();
            let default_name = format!("agy_tokens_{}.csv", range.file_slug());
            rt.coordinator
                .export_csv_async_localized(range, metric, lang, move |csv_content| {
                    std::thread::spawn(move || {
                        let outcome = export_csv_with_dialog_localized(
                            &csv_content,
                            &default_name,
                            lang,
                            owner_hwnd,
                        )
                        .map(|opt| {
                            opt.map(|p| {
                                p.file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| default_name.clone())
                            })
                        })
                        .map_err(|e| e.to_string());
                        let _ = tx.unbounded_send(AppEvent::CsvExportDone(outcome));
                    });
                });
        }));

        s.on_quit = Some(Box::new(move |cx| {
            quit_application(&rt_quit, &reg_quit, cx);
        }));
    });
}

fn handle_app_event(
    event: AppEvent,
    state: &Entity<AppState>,
    runtime: &Rc<RefCell<RuntimeHandles>>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    match event {
        AppEvent::SummaryUpdated(summary) => {
            let (tooltip, popover_open, active_range) = state.update(cx, |s, cx| {
                s.summary = Some(summary);
                cx.notify();
                (s.tray_tooltip(), registry.borrow().popover.is_some(), s.time_range)
            });
            if let Some(tray) = &runtime.borrow().tray {
                let _ = tray.set_tooltip(&tooltip);
            }
            if popover_open {
                request_snapshot(active_range, runtime);
            }
        }
        AppEvent::SnapshotLoaded(snapshot) => {
            state.update(cx, |s, cx| {
                // Discard stale async results if user switched range while loading
                if s.time_range == snapshot.range {
                    s.snapshot = Some(snapshot);
                    s.hovered_trend_index = None;
                    cx.notify();
                }
            });
        }
        AppEvent::ManualSyncDone(summary) => {
            let (tooltip, range) = state.update(cx, |s, cx| {
                let msg = Strings::of(s.resolved_language()).toast_refreshed();
                s.is_syncing = false;
                s.summary = Some(summary);
                s.show_toast(msg, cx);
                (s.tray_tooltip(), s.time_range)
            });
            if let Some(tray) = &runtime.borrow().tray {
                let _ = tray.set_tooltip(&tooltip);
            }
            request_snapshot(range, runtime);
        }
        AppEvent::RebuildDone(summary) => {
            let (tooltip, range) = state.update(cx, |s, cx| {
                let msg = Strings::of(s.resolved_language()).toast_rebuilt();
                s.is_rebuilding = false;
                s.summary = Some(summary);
                s.show_toast(msg, cx);
                (s.tray_tooltip(), s.time_range)
            });
            if let Some(tray) = &runtime.borrow().tray {
                let _ = tray.set_tooltip(&tooltip);
            }
            request_snapshot(range, runtime);
        }
        AppEvent::CsvExportDone(outcome) => {
            state.update(cx, |s, cx| {
                let strings = Strings::of(s.resolved_language());
                s.is_exporting_dialog_open = false;
                match outcome {
                    Ok(Some(filename)) => s.show_toast(strings.toast_exported(&filename), cx),
                    Ok(None) => {}
                    Err(err) => s.show_toast(strings.toast_export_failed(&err), cx),
                }
            });
        }
        AppEvent::Tray(tray_event) => match tray_event {
            TrayEvent::LeftClick(pos) => {
                toggle_popover_window(
                    PopoverAnchor::Tray(pos),
                    PopoverPage::Dashboard,
                    state,
                    runtime,
                    registry,
                    cx,
                );
            }
            TrayEvent::ToggleCapsule => {
                let next = !state.read(cx).capsule_enabled;
                state.update(cx, |s, cx| s.set_capsule_enabled(next, cx));
            }
            TrayEvent::Refresh => {
                state.update(cx, |s, cx| s.trigger_manual_refresh(cx));
            }
            TrayEvent::OpenSettings => {
                open_popover_window(
                    PopoverAnchor::Tray(None),
                    PopoverPage::Settings,
                    state,
                    runtime,
                    registry,
                    cx,
                );
            }
            TrayEvent::Quit => {
                quit_application(runtime, registry, cx);
            }
        },
    }
}

fn request_snapshot(range: TimeRange, runtime: &Rc<RefCell<RuntimeHandles>>) {
    let rt = runtime.borrow();
    let tx = rt.event_tx.clone();
    rt.coordinator.load_snapshot_async(range, move |snapshot| {
        let _ = tx.unbounded_send(AppEvent::SnapshotLoaded(snapshot));
    });
}

fn open_capsule_window(
    state: &Entity<AppState>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    {
        let mut reg = registry.borrow_mut();
        if reg.capsule.is_some() || reg.capsule_opening {
            return;
        }
        reg.capsule_opening = true;
    }

    let (width, saved_pos) = {
        let s = state.read(cx);
        (s.desired_capsule_width(), s.capsule_position)
    };
    let capsule_size = LogicalSize::new(width, CAPSULE_HEIGHT);
    let (origin_logical, dpi_scale) =
        match clamp_capsule_to_visible_monitors(saved_pos, capsule_size) {
            Ok((pt, mon)) => (pt, mon.dpi_scale),
            Err(_) => (agy_platform::LogicalPoint::new(120.0, 40.0), 1.0),
        };

    let bounds = Bounds {
        origin: point(px(origin_logical.x), px(origin_logical.y)),
        size: size(px(width), px(CAPSULE_HEIGHT)),
    };

    let st = state.clone();
    let reg_for_open = Rc::clone(registry);
    let reg_for_done = Rc::clone(registry);
    let task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: true,
            ..Default::default()
        },
        move |window, cx| {
            let hwnd = extract_hwnd(window);
            if let Some(h) = hwnd {
                let _ = apply_floating_capsule_style(h);
                let _ = set_window_rounded_corners(h, false);
                let _ = set_window_position_logical(
                    h,
                    origin_logical.x,
                    origin_logical.y,
                    dpi_scale,
                    false,
                );
            }
            let any_handle = window.window_handle();
            {
                let mut reg = reg_for_open.borrow_mut();
                reg.capsule_opening = false;
                reg.capsule = Some((any_handle, hwnd));
            }
            cx.new(|cx| CapsuleView::new(st, window, cx))
        },
    );

    cx.spawn(async move |_cx| {
        if task.await.is_err() {
            reg_for_done.borrow_mut().capsule_opening = false;
        }
    })
    .detach();
}

fn close_capsule_window(registry: &Rc<RefCell<WindowRegistry>>, cx: &mut App) {
    let existing = {
        let mut reg = registry.borrow_mut();
        reg.capsule_opening = false;
        reg.capsule.take()
    };
    if let Some((handle, _)) = existing {
        let _ = cx.update_window(handle, |_, window, _| {
            window.remove_window();
        });
    }
}

fn toggle_popover_window(
    anchor: PopoverAnchor,
    initial_page: PopoverPage,
    state: &Entity<AppState>,
    runtime: &Rc<RefCell<RuntimeHandles>>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    if let Some((handle, _)) = registry.borrow().popover {
        let _ = cx.update_window(handle, |_, window, _| {
            window.remove_window();
        });
        return;
    }
    open_popover_window(anchor, initial_page, state, runtime, registry, cx);
}

fn open_popover_window(
    anchor: PopoverAnchor,
    initial_page: PopoverPage,
    state: &Entity<AppState>,
    runtime: &Rc<RefCell<RuntimeHandles>>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    let active_range = state.update(cx, |s, cx| {
        s.current_page = initial_page;
        cx.notify();
        s.time_range
    });
    request_snapshot(active_range, runtime);

    // If popover is already open, switch page and bring it to foreground
    if let Some((handle, hwnd)) = registry.borrow().popover {
        let _ = cx.update_window(handle, |_, window, _| {
            window.activate_window();
        });
        if let Some(h) = hwnd {
            let _ = focus_window(h);
        }
        return;
    }

    {
        let mut reg = registry.borrow_mut();
        if reg.popover_opening {
            return;
        }
        reg.popover_opening = true;
    }

    let pop_size = LogicalSize::new(POPOVER_WIDTH, POPOVER_HEIGHT);
    let (origin_logical, dpi_scale) = match anchor {
        PopoverAnchor::Tray(click_phys) => match anchor_popover_near_tray(click_phys, pop_size) {
            Ok((pt, mon)) => (pt, mon.dpi_scale),
            Err(_) => (agy_platform::LogicalPoint::new(120.0, 80.0), 1.0),
        },
        PopoverAnchor::CapsuleRect(x, y, w, h) => {
            let via_hwnd = registry
                .borrow()
                .capsule_hwnd()
                .and_then(|hwnd| anchor_popover_near_capsule_hwnd(hwnd, pop_size).ok());
            if let Some((pt, mon)) = via_hwnd {
                (pt, mon.dpi_scale)
            } else {
                match anchor_popover_near_capsule(LogicalRect::new(x, y, w, h), pop_size) {
                    Ok((pt, mon)) => (pt, mon.dpi_scale),
                    Err(_) => (agy_platform::LogicalPoint::new(x, y + h + 8.0), 1.0),
                }
            }
        }
    };

    let bounds = Bounds {
        origin: point(px(origin_logical.x), px(origin_logical.y)),
        size: size(px(POPOVER_WIDTH), px(POPOVER_HEIGHT)),
    };

    let st = state.clone();
    let reg_for_open = Rc::clone(registry);
    let reg_for_done = Rc::clone(registry);
    let task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            focus: true,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            ..Default::default()
        },
        move |window, cx| {
            let hwnd = extract_hwnd(window);
            if let Some(h) = hwnd {
                let _ = apply_popover_window_style(h);
                let _ = set_window_rounded_corners(h, true);
                let _ = set_window_position_logical(
                    h,
                    origin_logical.x,
                    origin_logical.y,
                    dpi_scale,
                    true,
                );
                let _ = focus_window(h);
            }
            let any_handle = window.window_handle();
            {
                let mut reg = reg_for_open.borrow_mut();
                reg.popover_opening = false;
                reg.teardown_generation = reg.teardown_generation.wrapping_add(1);
                reg.popover = Some((any_handle, hwnd));
            }
            cx.new(|cx| PopoverView::new(st, window, cx))
        },
    );

    cx.spawn(async move |_cx| {
        if task.await.is_err() {
            reg_for_done.borrow_mut().popover_opening = false;
        }
    })
    .detach();
}

fn quit_application(
    runtime: &Rc<RefCell<RuntimeHandles>>,
    registry: &Rc<RefCell<WindowRegistry>>,
    cx: &mut App,
) {
    close_capsule_window(registry, cx);
    let existing_pop = {
        let mut reg = registry.borrow_mut();
        reg.popover_opening = false;
        reg.popover.take()
    };
    if let Some((handle, _)) = existing_pop {
        let _ = cx.update_window(handle, |_, window, _| {
            window.remove_window();
        });
    }
    let mut rt = runtime.borrow_mut();
    rt.coordinator.stop();
    rt.tray = None;
    rt._power_listener = None;
    drop(rt);
    cx.quit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_lang_override_parses_both_forms() {
        let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_cli_lang_override(&args(&["agy-win.exe", "--lang", "en"])),
            Some(AppLanguage::EnUs)
        );
        assert_eq!(
            parse_cli_lang_override(&args(&["agy-win.exe", "--lang=zh"])),
            Some(AppLanguage::ZhCn)
        );
        assert_eq!(
            parse_cli_lang_override(&args(&["agy-win.exe", "--lang", "zh-CN"])),
            Some(AppLanguage::ZhCn)
        );
        assert_eq!(
            parse_cli_lang_override(&args(&["agy-win.exe", "--lang=auto"])),
            Some(AppLanguage::Auto)
        );
        assert_eq!(
            parse_cli_lang_override(&args(&["agy-win.exe", "--open-dashboard"])),
            None
        );
    }
}
