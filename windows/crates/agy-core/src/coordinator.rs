use crate::models::{MenuBarSummary, MetricMode, ResolvedLanguage, TimeRange, UsageSnapshot};
use crate::scanner::TranscriptScanner;
use crate::store::SQLiteStore;
use crate::watcher::DirectoryWatcher;
use crossbeam_channel::{self, Sender};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

type SummaryCallback = Arc<dyn Fn(MenuBarSummary) + Send + Sync>;

enum EngineCommand {
    Start {
        callback: SummaryCallback,
    },
    Stop {
        ack: Sender<()>,
    },
    Sync {
        force_rebuild: bool,
        notify_even_if_unchanged: bool,
        reply: Option<Sender<MenuBarSummary>>,
        on_complete: Option<Box<dyn FnOnce(MenuBarSummary) + Send>>,
    },
    LoadSnapshot {
        range: TimeRange,
        reply: Option<Sender<UsageSnapshot>>,
        on_complete: Option<Box<dyn FnOnce(UsageSnapshot) + Send>>,
    },
    ExportCsv {
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
        with_bom: bool,
        reply: Option<Sender<String>>,
        on_complete: Option<Box<dyn FnOnce(String) + Send>>,
    },
    Shutdown,
}

pub struct UsageCoordinator {
    brain_root_path: PathBuf,
    db_path: PathBuf,
    cmd_tx: Sender<EngineCommand>,
    last_summary: Arc<Mutex<MenuBarSummary>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl UsageCoordinator {
    pub fn new(brain_root: Option<PathBuf>, db_path: Option<PathBuf>) -> Self {
        let brain_root_path = brain_root.unwrap_or_else(DirectoryWatcher::default_brain_root);
        let db_path = db_path.unwrap_or_else(SQLiteStore::default_db_path);
        let (cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<EngineCommand>();
        let last_summary = Arc::new(Mutex::new(MenuBarSummary::EMPTY));

        let worker_brain = brain_root_path.clone();
        let worker_db = db_path.clone();
        let worker_tx = cmd_tx.clone();
        let worker_summary = Arc::clone(&last_summary);

        let handle = thread::Builder::new()
            .name("agy-core-engine".to_string())
            .spawn(move || {
                lower_current_thread_priority();
                run_engine_loop(worker_brain, worker_db, cmd_rx, worker_tx, worker_summary);
            })
            .expect("failed to spawn agy-core-engine worker thread");

        Self {
            brain_root_path,
            db_path,
            cmd_tx,
            last_summary,
            worker: Mutex::new(Some(handle)),
        }
    }

    pub fn brain_root_path(&self) -> &Path {
        &self.brain_root_path
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn last_summary(&self) -> MenuBarSummary {
        *self.last_summary.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts filesystem/hour/wake watching and triggers an initial sync.
    pub fn start<F>(&self, on_summary_update: F)
    where
        F: Fn(MenuBarSummary) + Send + Sync + 'static,
    {
        let _ = self.cmd_tx.send(EngineCommand::Start {
            callback: Arc::new(on_summary_update),
        });
    }

    /// Stops filesystem/hour watching and clears the summary callback.
    pub fn stop(&self) {
        let (ack_tx, ack_rx) = crossbeam_channel::bounded(1);
        if self.cmd_tx.send(EngineCommand::Stop { ack: ack_tx }).is_ok() {
            let _ = ack_rx.recv();
        }
    }

    /// Triggers a manual wake refresh (e.g., when Windows resumes from sleep).
    pub fn notify_wake(&self) {
        let _ = self.cmd_tx.send(EngineCommand::Sync {
            force_rebuild: false,
            notify_even_if_unchanged: true,
            reply: None,
            on_complete: None,
        });
    }

    /// Synchronously triggers a scan/sync on the engine thread and returns the updated summary.
    pub fn trigger_sync(&self, force_rebuild: bool) -> MenuBarSummary {
        let (tx, rx) = crossbeam_channel::bounded(1);
        if self
            .cmd_tx
            .send(EngineCommand::Sync {
                force_rebuild,
                notify_even_if_unchanged: true,
                reply: Some(tx),
                on_complete: None,
            })
            .is_ok()
        {
            rx.recv().unwrap_or(MenuBarSummary::EMPTY)
        } else {
            MenuBarSummary::EMPTY
        }
    }

    /// Non-blocking variant of `trigger_sync` for UI callers.
    pub fn trigger_sync_async<F>(&self, force_rebuild: bool, on_complete: F)
    where
        F: FnOnce(MenuBarSummary) + Send + 'static,
    {
        let _ = self.cmd_tx.send(EngineCommand::Sync {
            force_rebuild,
            notify_even_if_unchanged: true,
            reply: None,
            on_complete: Some(Box::new(on_complete)),
        });
    }

    /// Synchronously loads a `UsageSnapshot` for `range` on the engine thread.
    pub fn load_snapshot(&self, range: TimeRange) -> UsageSnapshot {
        let (tx, rx) = crossbeam_channel::bounded(1);
        if self
            .cmd_tx
            .send(EngineCommand::LoadSnapshot {
                range,
                reply: Some(tx),
                on_complete: None,
            })
            .is_ok()
        {
            rx.recv().unwrap_or_else(|_| UsageSnapshot::empty(range))
        } else {
            UsageSnapshot::empty(range)
        }
    }

    /// Non-blocking variant of `load_snapshot` for UI callers.
    pub fn load_snapshot_async<F>(&self, range: TimeRange, on_complete: F)
    where
        F: FnOnce(UsageSnapshot) + Send + 'static,
    {
        let _ = self.cmd_tx.send(EngineCommand::LoadSnapshot {
            range,
            reply: None,
            on_complete: Some(Box::new(on_complete)),
        });
    }

    /// Synchronously exports CSV (without BOM, matching macOS `SQLiteStore.exportCSV`).
    pub fn export_csv(&self, range: TimeRange, metric_mode: MetricMode) -> String {
        self.export_csv_localized(range, metric_mode, ResolvedLanguage::ZhCn)
    }

    /// Synchronously exports localized CSV (without BOM).
    pub fn export_csv_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
    ) -> String {
        let (tx, rx) = crossbeam_channel::bounded(1);
        if self
            .cmd_tx
            .send(EngineCommand::ExportCsv {
                range,
                metric_mode,
                lang,
                with_bom: false,
                reply: Some(tx),
                on_complete: None,
            })
            .is_ok()
        {
            rx.recv().unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// Synchronously exports CSV prefixed with UTF-8 BOM (`\u{FEFF}`) for Excel compatibility.
    pub fn export_csv_with_bom(&self, range: TimeRange, metric_mode: MetricMode) -> String {
        self.export_csv_with_bom_localized(range, metric_mode, ResolvedLanguage::ZhCn)
    }

    /// Synchronously exports localized CSV prefixed with UTF-8 BOM (`\u{FEFF}`).
    pub fn export_csv_with_bom_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
    ) -> String {
        let (tx, rx) = crossbeam_channel::bounded(1);
        if self
            .cmd_tx
            .send(EngineCommand::ExportCsv {
                range,
                metric_mode,
                lang,
                with_bom: true,
                reply: Some(tx),
                on_complete: None,
            })
            .is_ok()
        {
            rx.recv().unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// Non-blocking variant of `export_csv` for UI callers.
    pub fn export_csv_async<F>(&self, range: TimeRange, metric_mode: MetricMode, on_complete: F)
    where
        F: FnOnce(String) + Send + 'static,
    {
        self.export_csv_async_localized(range, metric_mode, ResolvedLanguage::ZhCn, on_complete);
    }

    /// Non-blocking localized CSV export for UI callers.
    pub fn export_csv_async_localized<F>(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
        on_complete: F,
    ) where
        F: FnOnce(String) + Send + 'static,
    {
        let _ = self.cmd_tx.send(EngineCommand::ExportCsv {
            range,
            metric_mode,
            lang,
            with_bom: false,
            reply: None,
            on_complete: Some(Box::new(on_complete)),
        });
    }
}

impl Drop for UsageCoordinator {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
    }
}

struct EngineState {
    brain_root: PathBuf,
    db_path: PathBuf,
    store: Option<SQLiteStore>,
    watcher: Option<DirectoryWatcher>,
    summary_callback: Option<SummaryCallback>,
    is_started: bool,
    last_summary: Arc<Mutex<MenuBarSummary>>,
}

impl EngineState {
    fn ensure_store(&mut self) -> Option<&SQLiteStore> {
        if self.store.is_none() {
            self.store = SQLiteStore::open(&self.db_path).ok();
        }
        self.store.as_ref()
    }

    fn perform_sync(&mut self, force_rebuild: bool, notify_even_if_unchanged: bool) -> MenuBarSummary {
        let start = Instant::now();
        self.ensure_store();
        let Some(ref store) = self.store else {
            return MenuBarSummary::EMPTY;
        };

        let mut did_change = false;
        if force_rebuild {
            let _ = store.reset_all();
            let empty_states = HashMap::new();
            let batch = TranscriptScanner::scan_all(&self.brain_root, &empty_states);
            if !batch.is_empty() {
                let _ = store.apply_batch(&batch);
                did_change = true;
            }
        } else {
            let existing = store.load_file_states().unwrap_or_default();
            let batch = TranscriptScanner::scan_all(&self.brain_root, &existing);
            if batch.requires_rebuild {
                let _ = store.reset_all();
                let empty_states = HashMap::new();
                let rebuilt = TranscriptScanner::scan_all(&self.brain_root, &empty_states);
                if !rebuilt.is_empty() {
                    let _ = store.apply_batch(&rebuilt);
                }
                did_change = true;
            } else if !batch.is_empty() {
                let _ = store.apply_batch(&batch);
                did_change = true;
            }
        }

        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let mut summary = store.fetch_menu_bar_summary();
        summary.last_sync_duration_ms = elapsed_ms;

        if let Ok(mut guard) = self.last_summary.lock() {
            *guard = summary;
        }

        if did_change || notify_even_if_unchanged {
            if let Some(ref cb) = self.summary_callback {
                cb(summary);
            }
        }

        summary
    }
}

fn run_engine_loop(
    brain_root: PathBuf,
    db_path: PathBuf,
    cmd_rx: crossbeam_channel::Receiver<EngineCommand>,
    cmd_tx: Sender<EngineCommand>,
    last_summary: Arc<Mutex<MenuBarSummary>>,
) {
    let mut state = EngineState {
        brain_root,
        db_path,
        store: None,
        watcher: None,
        summary_callback: None,
        is_started: false,
        last_summary,
    };

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            EngineCommand::Start { callback } => {
                state.summary_callback = Some(Arc::clone(&callback));
                if state.is_started {
                    let current = *state.last_summary.lock().unwrap_or_else(|e| e.into_inner());
                    callback(current);
                    continue;
                }
                state.is_started = true;
                state.ensure_store();

                let mut watcher = DirectoryWatcher::new(state.brain_root.clone());
                let tx_file = cmd_tx.clone();
                let tx_wake = cmd_tx.clone();
                watcher.start(
                    move || {
                        let _ = tx_file.send(EngineCommand::Sync {
                            force_rebuild: false,
                            notify_even_if_unchanged: false,
                            reply: None,
                            on_complete: None,
                        });
                    },
                    move || {
                        let _ = tx_wake.send(EngineCommand::Sync {
                            force_rebuild: false,
                            notify_even_if_unchanged: true,
                            reply: None,
                            on_complete: None,
                        });
                    },
                );
                state.watcher = Some(watcher);
                state.perform_sync(false, true);
            }
            EngineCommand::Stop { ack } => {
                state.is_started = false;
                if let Some(mut watcher) = state.watcher.take() {
                    watcher.stop();
                }
                state.summary_callback = None;
                let _ = ack.send(());
            }
            EngineCommand::Sync {
                force_rebuild,
                notify_even_if_unchanged,
                reply,
                on_complete,
            } => {
                let summary = state.perform_sync(force_rebuild, notify_even_if_unchanged);
                if let Some(tx) = reply {
                    let _ = tx.send(summary);
                }
                if let Some(cb) = on_complete {
                    cb(summary);
                }
            }
            EngineCommand::LoadSnapshot {
                range,
                reply,
                on_complete,
            } => {
                state.ensure_store();
                let snapshot = state
                    .store
                    .as_ref()
                    .map(|s| s.fetch_snapshot(range))
                    .unwrap_or_else(|| UsageSnapshot::empty(range));
                if let Some(tx) = reply {
                    let _ = tx.send(snapshot.clone());
                }
                if let Some(cb) = on_complete {
                    cb(snapshot);
                }
            }
            EngineCommand::ExportCsv {
                range,
                metric_mode,
                lang,
                with_bom,
                reply,
                on_complete,
            } => {
                state.ensure_store();
                let csv = state
                    .store
                    .as_ref()
                    .map(|s| {
                        if with_bom {
                            s.export_csv_with_bom_localized(range, metric_mode, lang)
                        } else {
                            s.export_csv_localized(range, metric_mode, lang)
                        }
                    })
                    .unwrap_or_default();
                if let Some(tx) = reply {
                    let _ = tx.send(csv.clone());
                }
                if let Some(cb) = on_complete {
                    cb(csv);
                }
            }
            EngineCommand::Shutdown => {
                state.is_started = false;
                if let Some(mut watcher) = state.watcher.take() {
                    watcher.stop();
                }
                state.summary_callback = None;
                break;
            }
        }
    }
}

#[cfg(windows)]
fn lower_current_thread_priority() {
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(h_thread: isize, n_priority: i32) -> i32;
    }
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
fn lower_current_thread_priority() {}
