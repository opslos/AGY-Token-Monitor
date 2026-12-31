use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use agy_core::ResolvedLanguage;
use crossbeam_channel::{unbounded, Receiver};

use crate::error::PlatformResult;

/// Localized strings for the native Windows system tray context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenuLabels {
    pub toggle_capsule: String,
    pub refresh: String,
    pub open_settings: String,
    pub quit: String,
}

impl TrayMenuLabels {
    pub fn for_language(lang: ResolvedLanguage) -> Self {
        match lang {
            ResolvedLanguage::ZhCn => Self {
                toggle_capsule: "显示/隐藏悬浮胶囊".to_string(),
                refresh: "立即刷新".to_string(),
                open_settings: "偏好设置…".to_string(),
                quit: "退出 AGY Token 监控".to_string(),
            },
            ResolvedLanguage::EnUs => Self {
                toggle_capsule: "Show/Hide Floating Capsule".to_string(),
                refresh: "Refresh Now".to_string(),
                open_settings: "Preferences…".to_string(),
                quit: "Quit AGY Token Monitor".to_string(),
            },
        }
    }
}

impl Default for TrayMenuLabels {
    fn default() -> Self {
        Self::for_language(ResolvedLanguage::ZhCn)
    }
}

/// Default tray tooltip text for a given [`ResolvedLanguage`].
pub fn default_tray_tooltip(lang: ResolvedLanguage) -> &'static str {
    match lang {
        ResolvedLanguage::ZhCn => "AGY Token 监控",
        ResolvedLanguage::EnUs => "AGY Token Monitor",
    }
}

/// Events emitted by the Windows system tray icon and its native right-click menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left-click on the tray icon, carrying the physical screen cursor `(x, y)` coordinates if available.
    LeftClick(Option<(i32, i32)>),
    /// Menu item: `显示/隐藏悬浮胶囊`.
    ToggleCapsule,
    /// Menu item: `立即刷新`.
    Refresh,
    /// Menu item: `偏好设置…`.
    OpenSettings,
    /// Menu item: `退出 AGY Token 监控`.
    Quit,
}

/// Raw 32-bit RGBA bitmap used to construct a Win32 `HICON` without external files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RgbaIcon {
    /// Generates a crisp procedural anti-aliased RGBA icon (rounded indigo-to-cyan squircle badge
    /// with a bright white 4-point sparkle star in the center) matching the AGY Token Monitor
    /// branding.
    pub fn generate_default(size: u32) -> Self {
        let size = size.max(16);
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        let s = size as f32;
        let half = s * 0.5;
        let radius = s * 0.44;
        let corner = s * 0.14;

        for y in 0..size {
            for x in 0..size {
                let px = x as f32 + 0.5 - half;
                let py = y as f32 + 0.5 - half;

                // Rounded-square SDF for the outer badge.
                let qx = px.abs() - (radius - corner);
                let qy = py.abs() - (radius - corner);
                let dist_badge =
                    (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - corner;
                let badge_alpha = (0.75 - dist_badge).clamp(0.0, 1.0);

                if badge_alpha <= 0.001 {
                    continue;
                }

                // Smooth diagonal gradient from indigo (#4F46E5) to cyan (#06B6D4).
                let t = ((x as f32 / s) * 0.65 + (y as f32 / s) * 0.35).clamp(0.0, 1.0);
                let mut r = 79.0 * (1.0 - t) + 6.0 * t;
                let mut g = 70.0 * (1.0 - t) + 182.0 * t;
                let mut b = 229.0 * (1.0 - t) + 212.0 * t;

                // Subtle top-left specular highlight.
                let highlight = (1.0 - ((px + radius * 0.35).hypot(py + radius * 0.35) / (s * 0.65)))
                    .clamp(0.0, 1.0)
                    * 0.18;
                r = (r + 255.0 * highlight).min(255.0);
                g = (g + 255.0 * highlight).min(255.0);
                b = (b + 255.0 * highlight).min(255.0);

                // 4-point sparkle star in center (astroid curve: |x|^0.62 + |y|^0.62 <= R^0.62).
                let star_r = s * 0.30;
                let ax = (px.abs() / star_r).powf(0.62);
                let ay = (py.abs() / star_r).powf(0.62);
                let star_metric = (ax + ay).powf(1.0 / 0.62) * star_r - star_r;
                let star_alpha = (0.75 - star_metric * 0.9).clamp(0.0, 1.0);

                if star_alpha > 0.0 {
                    r = r * (1.0 - star_alpha) + 255.0 * star_alpha;
                    g = g * (1.0 - star_alpha) + 255.0 * star_alpha;
                    b = b * (1.0 - star_alpha) + 255.0 * star_alpha;
                }

                let idx = ((y * size + x) * 4) as usize;
                rgba[idx] = r.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (badge_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        Self {
            width: size,
            height: size,
            rgba,
        }
    }
}

/// Optional callback type invoked immediately when a [`TrayEvent`] arrives.
pub type TrayEventCallback = Box<dyn Fn(TrayEvent) + Send + Sync + 'static>;

/// Configuration options for [`SystemTrayManager`].
pub struct TrayConfig {
    pub initial_tooltip: String,
    pub capsule_visible: bool,
    pub language: ResolvedLanguage,
    pub icon: RgbaIcon,
    pub on_event: Option<TrayEventCallback>,
}

impl TrayConfig {
    pub fn for_language(language: ResolvedLanguage) -> Self {
        Self {
            initial_tooltip: default_tray_tooltip(language).to_string(),
            capsule_visible: true,
            language,
            icon: RgbaIcon::generate_default(32),
            on_event: None,
        }
    }
}

impl Default for TrayConfig {
    fn default() -> Self {
        Self::for_language(ResolvedLanguage::ZhCn)
    }
}

/// Native Windows System Tray Manager powered by `Shell_NotifyIconW` and a native Win32 popup menu
/// running on a dedicated lightweight Win32 message thread so tray interactions never block GPUI's
/// UI thread.
///
/// Dropping `SystemTrayManager` automatically removes the tray icon (`NIM_DELETE`) and joins the
/// background thread cleanly.
pub struct SystemTrayManager {
    receiver: Receiver<TrayEvent>,
    tooltip_state: Arc<Mutex<String>>,
    menu_labels: Arc<Mutex<TrayMenuLabels>>,
    language: Arc<Mutex<ResolvedLanguage>>,
    capsule_visible: Arc<AtomicBool>,
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
}

impl std::fmt::Debug for SystemTrayManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemTrayManager")
            .field("capsule_visible", &self.capsule_visible.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl SystemTrayManager {
    /// Starts a new system tray icon with default configuration (`AGY Token 监控` tooltip and
    /// embedded procedural RGBA icon).
    pub fn start_default() -> PlatformResult<Self> {
        Self::start(TrayConfig::default())
    }

    /// Starts a new system tray icon with custom configuration.
    pub fn start(config: TrayConfig) -> PlatformResult<Self> {
        let (tx, rx) = unbounded::<TrayEvent>();
        let tooltip_state = Arc::new(Mutex::new(config.initial_tooltip));
        let menu_labels = Arc::new(Mutex::new(TrayMenuLabels::for_language(config.language)));
        let language = Arc::new(Mutex::new(config.language));
        let capsule_visible = Arc::new(AtomicBool::new(config.capsule_visible));

        #[cfg(windows)]
        {
            let (hwnd, thread) = win_impl::spawn_tray_thread(
                tx,
                Arc::clone(&tooltip_state),
                Arc::clone(&menu_labels),
                Arc::clone(&language),
                Arc::clone(&capsule_visible),
                config.icon,
                config.on_event,
            )?;
            Ok(Self {
                receiver: rx,
                tooltip_state,
                menu_labels,
                language,
                capsule_visible,
                hwnd,
                thread: Some(thread),
            })
        }

        #[cfg(not(windows))]
        {
            let _ = (tx, config.icon, config.on_event);
            Ok(Self {
                receiver: rx,
                tooltip_state,
                menu_labels,
                language,
                capsule_visible,
            })
        }
    }

    /// Returns a reference to the channel receiver for polling or blocking on [`TrayEvent`]s.
    pub fn receiver(&self) -> &Receiver<TrayEvent> {
        &self.receiver
    }

    /// Non-blocking poll for the next pending [`TrayEvent`].
    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.receiver.try_recv().ok()
    }

    /// Updates the tray icon's hover tooltip dynamically (safely truncated to Windows' 127-char
    /// `NOTIFYICONDATAW.szTip` limit).
    pub fn set_tooltip(&self, tooltip: &str) -> PlatformResult<()> {
        if let Ok(mut guard) = self.tooltip_state.lock() {
            *guard = tooltip.to_string();
        }
        #[cfg(windows)]
        {
            if self.hwnd != 0 {
                unsafe {
                    let hwnd = windows::Win32::Foundation::HWND(
                        self.hwnd as *mut core::ffi::c_void,
                    );
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(hwnd),
                        win_impl::WM_TRAY_UPDATE_TOOLTIP,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    );
                }
            }
        }
        Ok(())
    }

    /// Updates the checked state shown next to the floating capsule menu item.
    pub fn set_capsule_visible(&self, visible: bool) {
        self.capsule_visible.store(visible, Ordering::Relaxed);
    }

    /// Returns whether the capsule visibility flag is currently set to `true`.
    pub fn is_capsule_visible(&self) -> bool {
        self.capsule_visible.load(Ordering::Relaxed)
    }

    /// Dynamically updates the tray context menu language without restarting the tray icon.
    pub fn set_language(&self, lang: ResolvedLanguage) {
        if let Ok(mut guard) = self.language.lock() {
            *guard = lang;
        }
        if let Ok(mut guard) = self.menu_labels.lock() {
            *guard = TrayMenuLabels::for_language(lang);
        }
    }

    /// Returns the currently configured tray language.
    pub fn language(&self) -> ResolvedLanguage {
        self.language
            .lock()
            .map(|g| *g)
            .unwrap_or(ResolvedLanguage::ZhCn)
    }

    /// Dynamically updates custom context menu labels without restarting the tray icon.
    pub fn set_menu_labels(&self, labels: TrayMenuLabels) {
        if let Ok(mut guard) = self.menu_labels.lock() {
            *guard = labels;
        }
    }

    /// Returns a snapshot of the current context menu labels.
    pub fn menu_labels(&self) -> TrayMenuLabels {
        self.menu_labels
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

impl Drop for SystemTrayManager {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            if self.hwnd != 0 {
                unsafe {
                    let hwnd = windows::Win32::Foundation::HWND(
                        self.hwnd as *mut core::ffi::c_void,
                    );
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(hwnd),
                        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    );
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

/// Truncates a string into a null-terminated UTF-16 buffer of fixed length `N` (e.g. `128` for
/// `NOTIFYICONDATAW.szTip`), never splitting a UTF-16 surrogate pair cleanly where possible.
pub fn encode_utf16_fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0u16; N];
    if N == 0 {
        return out;
    }
    let max_units = N - 1;
    let mut idx = 0usize;
    for ch in text.chars() {
        let mut buf = [0u16; 2];
        let encoded = ch.encode_utf16(&mut buf);
        if idx + encoded.len() > max_units {
            break;
        }
        out[idx..idx + encoded.len()].copy_from_slice(encoded);
        idx += encoded.len();
    }
    out[idx] = 0;
    out
}

#[cfg(windows)]
mod win_impl {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    use crossbeam_channel::Sender;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        GetWindowLongPtrW, PostMessageW, PostQuitMessage, RegisterClassExW,
        RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenuEx,
        TranslateMessage, UnregisterClassW, CREATESTRUCTW, GWLP_USERDATA, HICON, ICONINFO,
        MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, TPM_BOTTOMALIGN, TPM_NONOTIFY,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
        WM_DESTROY, WM_LBUTTONUP, WM_NCCREATE, WM_NCDESTROY, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
        WS_OVERLAPPED,
    };

    use agy_core::ResolvedLanguage;
    use super::{
        default_tray_tooltip, encode_utf16_fixed, RgbaIcon, TrayEvent, TrayEventCallback,
        TrayMenuLabels,
    };
    use crate::error::{PlatformError, PlatformResult};

    pub(super) const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    pub(super) const WM_TRAY_UPDATE_TOOLTIP: u32 = WM_APP + 2;

    const TRAY_ICON_ID: u32 = 1;

    const IDM_TOGGLE_CAPSULE: usize = 1001;
    const IDM_REFRESH: usize = 1002;
    const IDM_OPEN_SETTINGS: usize = 1003;
    const IDM_QUIT: usize = 1004;

    static CLASS_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TrayWindowState {
        tx: Sender<TrayEvent>,
        on_event: Option<TrayEventCallback>,
        tooltip_state: Arc<Mutex<String>>,
        menu_labels: Arc<Mutex<TrayMenuLabels>>,
        language: Arc<Mutex<ResolvedLanguage>>,
        capsule_visible: Arc<AtomicBool>,
        hicon: HICON,
        taskbar_created_msg: u32,
        icon_added: bool,
    }

    impl TrayWindowState {
        fn emit(&self, event: TrayEvent) {
            if let Some(cb) = &self.on_event {
                cb(event.clone());
            }
            let _ = self.tx.send(event);
        }

        fn fallback_tooltip(&self) -> String {
            let lang = self
                .language
                .lock()
                .map(|g| *g)
                .unwrap_or(ResolvedLanguage::ZhCn);
            default_tray_tooltip(lang).to_string()
        }

        fn build_nid(&self, hwnd: HWND) -> NOTIFYICONDATAW {
            let tip_text = self
                .tooltip_state
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| self.fallback_tooltip());
            NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: self.hicon,
                szTip: encode_utf16_fixed::<128>(&tip_text),
                ..Default::default()
            }
        }

        fn add_icon(&mut self, hwnd: HWND) -> bool {
            let nid = self.build_nid(hwnd);
            let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
            self.icon_added = ok;
            ok
        }

        fn update_tooltip(&self, hwnd: HWND) {
            if !self.icon_added {
                return;
            }
            let tip_text = self
                .tooltip_state
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| self.fallback_tooltip());
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_TIP,
                szTip: encode_utf16_fixed::<128>(&tip_text),
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }

        fn remove_icon(&mut self, hwnd: HWND) {
            if !self.icon_added {
                return;
            }
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.icon_added = false;
        }
    }

    impl Drop for TrayWindowState {
        fn drop(&mut self) {
            if !self.hicon.is_invalid() {
                unsafe {
                    let _ = DestroyIcon(self.hicon);
                }
            }
        }
    }

    pub(super) fn spawn_tray_thread(
        tx: Sender<TrayEvent>,
        tooltip_state: Arc<Mutex<String>>,
        menu_labels: Arc<Mutex<TrayMenuLabels>>,
        language: Arc<Mutex<ResolvedLanguage>>,
        capsule_visible: Arc<AtomicBool>,
        icon: RgbaIcon,
        on_event: Option<TrayEventCallback>,
    ) -> PlatformResult<(isize, std::thread::JoinHandle<()>)> {
        let (ready_tx, ready_rx) = mpsc::sync_channel::<PlatformResult<isize>>(1);

        let thread = std::thread::Builder::new()
            .name("agy-system-tray".to_string())
            .spawn(move || {
                let hicon = match create_hicon_from_rgba(&icon) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };

                let seq = CLASS_SEQ.fetch_add(1, Ordering::Relaxed);
                let class_name = format!("AgySystemTrayClass_{}_{}", std::process::id(), seq);
                let class_w = to_wide_null(&class_name);
                let taskbar_msg_w = to_wide_null("TaskbarCreated");

                let hinstance: HINSTANCE = unsafe {
                    GetModuleHandleW(None)
                        .map(|m| m.into())
                        .unwrap_or_default()
                };

                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(tray_wnd_proc),
                    hInstance: hinstance,
                    lpszClassName: PCWSTR(class_w.as_ptr()),
                    ..Default::default()
                };

                if unsafe { RegisterClassExW(&wc) } == 0 {
                    unsafe {
                        let _ = DestroyIcon(hicon);
                    }
                    let _ =
                        ready_tx.send(Err(PlatformError::last_os_error("RegisterClassExW(tray)")));
                    return;
                }

                let taskbar_created_msg =
                    unsafe { RegisterWindowMessageW(PCWSTR(taskbar_msg_w.as_ptr())) };

                let state = Box::new(TrayWindowState {
                    tx,
                    on_event,
                    tooltip_state,
                    menu_labels,
                    language,
                    capsule_visible,
                    hicon,
                    taskbar_created_msg,
                    icon_added: false,
                });
                let state_ptr = Box::into_raw(state);

                let hwnd_res = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        PCWSTR(class_w.as_ptr()),
                        PCWSTR(class_w.as_ptr()),
                        WS_OVERLAPPED,
                        0,
                        0,
                        0,
                        0,
                        None,
                        None,
                        Some(hinstance),
                        Some(state_ptr as *const core::ffi::c_void),
                    )
                };

                let hwnd = match hwnd_res {
                    Ok(h) if !h.is_invalid() => h,
                    Ok(_) => {
                        unsafe {
                            drop(Box::from_raw(state_ptr));
                            let _ = UnregisterClassW(PCWSTR(class_w.as_ptr()), Some(hinstance));
                        }
                        let _ =
                            ready_tx.send(Err(PlatformError::last_os_error("CreateWindowExW(tray)")));
                        return;
                    }
                    Err(e) => {
                        unsafe {
                            drop(Box::from_raw(state_ptr));
                            let _ = UnregisterClassW(PCWSTR(class_w.as_ptr()), Some(hinstance));
                        }
                        let _ = ready_tx
                            .send(Err(PlatformError::from_windows_err("CreateWindowExW(tray)", e)));
                        return;
                    }
                };

                // Register tray icon with Windows shell.
                let added = unsafe {
                    let st = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowState);
                    st.add_icon(hwnd)
                };
                if !added {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                        let _ = UnregisterClassW(PCWSTR(class_w.as_ptr()), Some(hinstance));
                    }
                    let _ = ready_tx.send(Err(PlatformError::last_os_error(
                        "Shell_NotifyIconW(NIM_ADD)",
                    )));
                    return;
                }

                let _ = ready_tx.send(Ok(hwnd.0 as isize));

                let mut msg = MSG::default();
                unsafe {
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = UnregisterClassW(PCWSTR(class_w.as_ptr()), Some(hinstance));
                }
            })
            .map_err(PlatformError::Io)?;

        let hwnd = ready_rx
            .recv()
            .map_err(|_| PlatformError::ChannelClosed)??;
        Ok((hwnd, thread))
    }

    /// Creates a Win32 `HICON` from raw 32-bit RGBA pixel data.
    pub(crate) fn create_hicon_from_rgba(icon: &RgbaIcon) -> PlatformResult<HICON> {
        let expected = (icon.width as usize)
            .saturating_mul(icon.height as usize)
            .saturating_mul(4);
        if icon.width == 0 || icon.height == 0 || icon.rgba.len() != expected {
            return Err(PlatformError::Other(
                "invalid RGBA icon dimensions or buffer length".into(),
            ));
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: icon.width as i32,
                // Negative height selects a top-down DIB.
                biHeight: -(icon.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP =
            unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }
                .map_err(|e| PlatformError::from_windows_err("CreateDIBSection", e))?;

        if color_bmp.is_invalid() || bits.is_null() {
            if !color_bmp.is_invalid() {
                unsafe {
                    let _ = DeleteObject(color_bmp.into());
                }
            }
            return Err(PlatformError::last_os_error("CreateDIBSection"));
        }

        // Convert RGBA -> BGRA into the DIB pixel buffer.
        unsafe {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, expected);
            for (src_px, dst_px) in icon.rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                dst_px[0] = src_px[2]; // B
                dst_px[1] = src_px[1]; // G
                dst_px[2] = src_px[0]; // R
                dst_px[3] = src_px[3]; // A
            }
        }

        let mask_bmp: HBITMAP =
            unsafe { CreateBitmap(icon.width as i32, icon.height as i32, 1, 1, None) };
        if mask_bmp.is_invalid() {
            unsafe {
                let _ = DeleteObject(color_bmp.into());
            }
            return Err(PlatformError::last_os_error("CreateBitmap(mask)"));
        }

        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };

        let hicon_res = unsafe { CreateIconIndirect(&icon_info) };
        unsafe {
            let _ = DeleteObject(color_bmp.into());
            let _ = DeleteObject(mask_bmp.into());
        }
        hicon_res.map_err(|e| PlatformError::from_windows_err("CreateIconIndirect", e))
    }

    unsafe fn show_context_menu(hwnd: HWND, state: &TrayWindowState) {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };

        let toggle_flags = MF_STRING
            | if state.capsule_visible.load(Ordering::Relaxed) {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };

        let labels = state
            .menu_labels
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();

        let toggle_w = to_wide_null(&labels.toggle_capsule);
        let refresh_w = to_wide_null(&labels.refresh);
        let settings_w = to_wide_null(&labels.open_settings);
        let quit_w = to_wide_null(&labels.quit);

        let _ = AppendMenuW(
            hmenu,
            toggle_flags,
            IDM_TOGGLE_CAPSULE,
            PCWSTR(toggle_w.as_ptr()),
        );
        let _ = AppendMenuW(hmenu, MF_STRING, IDM_REFRESH, PCWSTR(refresh_w.as_ptr()));
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            IDM_OPEN_SETTINGS,
            PCWSTR(settings_w.as_ptr()),
        );
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(hmenu, MF_STRING, IDM_QUIT, PCWSTR(quit_w.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);

        // Required per MSDN so clicking outside the popup menu dismisses it reliably.
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenuEx(
            hmenu,
            (TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);

        match cmd.0 as usize {
            IDM_TOGGLE_CAPSULE => state.emit(TrayEvent::ToggleCapsule),
            IDM_REFRESH => state.emit(TrayEvent::Refresh),
            IDM_OPEN_SETTINGS => state.emit(TrayEvent::OpenSettings),
            IDM_QUIT => state.emit(TrayEvent::Quit),
            _ => {}
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCCREATE => {
                let cs = lparam.0 as *const CREATESTRUCTW;
                if !cs.is_null() {
                    let state_ptr = (*cs).lpCreateParams as isize;
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_TRAY_CALLBACK => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayWindowState;
                if !state_ptr.is_null() {
                    let state = &*state_ptr;
                    let event_msg = (lparam.0 & 0xFFFF) as u32;
                    match event_msg {
                        WM_LBUTTONUP => {
                            let mut pt = POINT::default();
                            let coords = if GetCursorPos(&mut pt).is_ok() {
                                Some((pt.x, pt.y))
                            } else {
                                None
                            };
                            state.emit(TrayEvent::LeftClick(coords));
                        }
                        WM_RBUTTONUP | WM_CONTEXTMENU => {
                            show_context_menu(hwnd, state);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_TRAY_UPDATE_TOOLTIP => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayWindowState;
                if !state_ptr.is_null() {
                    (*state_ptr).update_tooltip(hwnd);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowState;
                if !state_ptr.is_null() {
                    (*state_ptr).remove_icon(hwnd);
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowState;
                if !state_ptr.is_null() {
                    (*state_ptr).remove_icon(hwnd);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(state_ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowState;
                if !state_ptr.is_null() {
                    let state = &mut *state_ptr;
                    if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                        state.add_icon(hwnd);
                        return LRESULT(0);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}
