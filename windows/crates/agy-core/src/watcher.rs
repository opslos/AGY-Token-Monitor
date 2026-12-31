use chrono::{Datelike, Local, Timelike};
use crossbeam_channel::{self, Receiver, RecvTimeoutError, Sender};
use notify::event::{CreateKind, ModifyKind, RemoveKind};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

enum WatcherMsg {
    FileEvent,
    ManualWake,
    Stop,
}

pub struct DirectoryWatcher {
    watch_path: PathBuf,
    control_tx: Option<Sender<WatcherMsg>>,
    worker: Option<JoinHandle<()>>,
    _fs_watcher: Option<RecommendedWatcher>,
}

impl DirectoryWatcher {
    const DEBOUNCE_WINDOW: Duration = Duration::from_secs(2);
    const CLOCK_POLL_INTERVAL: Duration = Duration::from_secs(30);
    const CLOCK_JUMP_THRESHOLD: Duration = Duration::from_secs(15);

    /// Default Antigravity brain root on Windows: `%USERPROFILE%\.gemini\antigravity\brain`.
    pub fn default_brain_root() -> PathBuf {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let base = PathBuf::from(profile);
            if !base.as_os_str().is_empty() {
                return base.join(".gemini").join("antigravity").join("brain");
            }
        }
        if let Some(home) = dirs::home_dir() {
            return home.join(".gemini").join("antigravity").join("brain");
        }
        PathBuf::from(".gemini").join("antigravity").join("brain")
    }

    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            watch_path: path.into(),
            control_tx: None,
            worker: None,
            _fs_watcher: None,
        }
    }

    pub fn watch_path(&self) -> &Path {
        &self.watch_path
    }

    pub fn is_running(&self) -> bool {
        self.control_tx.is_some()
    }

    pub fn start<F, G>(&mut self, on_file_change: F, on_hour_or_wake: G)
    where
        F: Fn() + Send + Sync + 'static,
        G: Fn() + Send + Sync + 'static,
    {
        if self.is_running() {
            return;
        }

        let (tx, rx) = crossbeam_channel::unbounded::<WatcherMsg>();
        let fs_tx = tx.clone();

        let mut fs_watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(event) = res {
                if is_relevant_event(&event) {
                    let _ = fs_tx.send(WatcherMsg::FileEvent);
                }
            }
        })
        .ok();

        if let Some(ref mut watcher) = fs_watcher {
            if self.watch_path.exists() {
                let _ = watcher.watch(&self.watch_path, RecursiveMode::Recursive);
            }
        }

        let on_file_change = Arc::new(on_file_change);
        let on_hour_or_wake = Arc::new(on_hour_or_wake);

        let handle = thread::Builder::new()
            .name("agy-core-watcher".to_string())
            .spawn(move || {
                run_watcher_loop(rx, on_file_change, on_hour_or_wake);
            })
            .ok();

        self.control_tx = Some(tx);
        self.worker = handle;
        self._fs_watcher = fs_watcher;
    }

    /// Manually triggers an immediate wake/hour refresh (e.g., from Windows `WM_POWERBROADCAST`).
    pub fn notify_wake(&self) {
        if let Some(ref tx) = self.control_tx {
            let _ = tx.send(WatcherMsg::ManualWake);
        }
    }

    pub fn stop(&mut self) {
        self._fs_watcher = None;
        if let Some(tx) = self.control_tx.take() {
            let _ = tx.send(WatcherMsg::Stop);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for DirectoryWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_watcher_loop(
    rx: Receiver<WatcherMsg>,
    on_file_change: Arc<dyn Fn() + Send + Sync>,
    on_hour_or_wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut debounce_deadline: Option<Instant> = None;
    let mut last_wall = SystemTime::now();
    let mut last_mono = Instant::now();
    let mut last_hour_key = current_local_hour_key();

    loop {
        let now_mono = Instant::now();
        let next_hour_wait = duration_until_next_local_hour();
        let mut wait = next_hour_wait.min(DirectoryWatcher::CLOCK_POLL_INTERVAL);

        if let Some(deadline) = debounce_deadline {
            let rem = deadline.saturating_duration_since(now_mono);
            wait = wait.min(rem);
        }

        match rx.recv_timeout(wait) {
            Ok(WatcherMsg::FileEvent) => {
                // Coalesce bursts with a 2-second batch window (matching macOS FSEvents 2.0s latency).
                if debounce_deadline.is_none() {
                    debounce_deadline = Some(Instant::now() + DirectoryWatcher::DEBOUNCE_WINDOW);
                }
            }
            Ok(WatcherMsg::ManualWake) => {
                last_wall = SystemTime::now();
                last_mono = Instant::now();
                last_hour_key = current_local_hour_key();
                on_hour_or_wake();
            }
            Ok(WatcherMsg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        // Fire debounced file change if deadline reached.
        if let Some(deadline) = debounce_deadline {
            if Instant::now() >= deadline {
                debounce_deadline = None;
                on_file_change();
            }
        }

        // Check for hour rollover OR system sleep/wake / clock jump.
        let now_wall = SystemTime::now();
        let now_mono = Instant::now();
        let mono_elapsed = now_mono.saturating_duration_since(last_mono);
        let clock_jumped = match now_wall.duration_since(last_wall) {
            Ok(wall_elapsed) => {
                let diff = wall_elapsed.abs_diff(mono_elapsed);
                diff >= DirectoryWatcher::CLOCK_JUMP_THRESHOLD
            }
            Err(_) => true, // Wall clock moved backwards
        };

        let hour_key = current_local_hour_key();
        let hour_changed = hour_key != last_hour_key;

        if clock_jumped || hour_changed {
            last_wall = now_wall;
            last_mono = now_mono;
            last_hour_key = hour_key;
            on_hour_or_wake();
        } else if mono_elapsed >= DirectoryWatcher::CLOCK_POLL_INTERVAL {
            last_wall = now_wall;
            last_mono = now_mono;
        }
    }
}

fn current_local_hour_key() -> (i32, u32, u32, u32) {
    let now = Local::now();
    (now.year(), now.month(), now.day(), now.hour())
}

fn duration_until_next_local_hour() -> Duration {
    let now = Local::now();
    let elapsed_in_hour = now.minute() as u64 * 60 + now.second() as u64;
    let remaining_secs = 3600u64.saturating_sub(elapsed_in_hour);
    Duration::from_secs(remaining_secs.max(1)) + Duration::from_millis(500)
}

fn is_relevant_event(event: &Event) -> bool {
    if event.need_rescan() {
        return true;
    }

    for path in &event.paths {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.eq_ignore_ascii_case("transcript.jsonl") {
                return true;
            }
            // Ignore transcript_full.jsonl explicitly.
            if name.eq_ignore_ascii_case("transcript_full.jsonl") {
                continue;
            }
        }
    }

    // Catch newly created/removed/renamed conversation folders or logs folders.
    match event.kind {
        EventKind::Create(CreateKind::Folder | CreateKind::Any)
        | EventKind::Remove(RemoveKind::Folder | RemoveKind::Any)
        | EventKind::Modify(ModifyKind::Name(_)) => event.paths.iter().any(|p| {
            p.is_dir()
                || p.extension().is_none()
                || p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("logs") || n.eq_ignore_ascii_case(".system_generated"))
                    .unwrap_or(false)
        }),
        _ => false,
    }
}
