use crate::error::PlatformResult;

/// Power management events observed from Windows `WM_POWERBROADCAST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    /// System resumed automatically from sleep/hibernation (`PBT_APMRESUMEAUTOMATIC`).
    ResumeAutomatic,
    /// System resumed from sleep/hibernation due to user activity (`PBT_APMRESUMESUSPEND`).
    ResumeSuspend,
    /// System is entering sleep/hibernation (`PBT_APMSUSPEND`).
    Suspend,
}

/// Hidden top-level Win32 window on a dedicated background thread listening for
/// `WM_POWERBROADCAST` events (such as `PBT_APMRESUMEAUTOMATIC` after sleep/wake).
///
/// Dropping this handle cleanly closes the hidden window and joins the listener thread.
pub struct PowerEventListener {
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
}

impl std::fmt::Debug for PowerEventListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PowerEventListener").finish_non_exhaustive()
    }
}

impl PowerEventListener {
    /// Starts listening for Windows power broadcast events and invokes `callback` on each event.
    pub fn start<F>(callback: F) -> PlatformResult<Self>
    where
        F: Fn(PowerEvent) + Send + 'static,
    {
        #[cfg(windows)]
        {
            start_power_listener(Box::new(callback))
        }
        #[cfg(not(windows))]
        {
            let _ = callback;
            Ok(Self {})
        }
    }

    /// Convenience constructor that invokes `callback` whenever Windows wakes from sleep
    /// (`PBT_APMRESUMEAUTOMATIC`).
    pub fn on_wake<F>(callback: F) -> PlatformResult<Self>
    where
        F: Fn() + Send + 'static,
    {
        Self::start(move |event| {
            if event == PowerEvent::ResumeAutomatic {
                callback();
            }
        })
    }

    #[cfg(all(test, windows))]
    pub(crate) fn hwnd(&self) -> isize {
        self.hwnd
    }
}

impl Drop for PowerEventListener {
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

#[cfg(windows)]
mod win_impl {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW,
        TranslateMessage, UnregisterClassW, CREATESTRUCTW, GWLP_USERDATA, MSG,
        PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, WINDOW_EX_STYLE,
        WM_CLOSE, WM_DESTROY, WM_NCCREATE, WM_NCDESTROY, WM_POWERBROADCAST, WNDCLASSEXW,
        WS_OVERLAPPED,
    };

    use super::{PowerEvent, PowerEventListener};
    use crate::error::{PlatformError, PlatformResult};

    static CLASS_SEQ: AtomicU64 = AtomicU64::new(1);

    struct PowerWindowState {
        callback: Box<dyn Fn(PowerEvent) + Send + 'static>,
    }

    pub(super) fn start_power_listener(
        callback: Box<dyn Fn(PowerEvent) + Send + 'static>,
    ) -> PlatformResult<PowerEventListener> {
        let (ready_tx, ready_rx) = mpsc::sync_channel::<PlatformResult<isize>>(1);

        let thread = std::thread::Builder::new()
            .name("agy-power-listener".to_string())
            .spawn(move || {
                let seq = CLASS_SEQ.fetch_add(1, Ordering::Relaxed);
                let class_name = format!("AgyPowerListenerClass_{}_{}", std::process::id(), seq);
                let class_w: Vec<u16> = class_name
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();

                let hinstance: HINSTANCE = unsafe {
                    GetModuleHandleW(None)
                        .map(|m| m.into())
                        .unwrap_or_default()
                };

                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(power_wnd_proc),
                    hInstance: hinstance,
                    lpszClassName: PCWSTR(class_w.as_ptr()),
                    ..Default::default()
                };

                if unsafe { RegisterClassExW(&wc) } == 0 {
                    let _ = ready_tx.send(Err(PlatformError::last_os_error("RegisterClassExW(power)")));
                    return;
                }

                let state = Box::new(PowerWindowState { callback });
                let state_ptr = Box::into_raw(state);

                // IMPORTANT: Use a normal hidden top-level window (parent = None, NOT HWND_MESSAGE),
                // because Windows does NOT deliver WM_POWERBROADCAST to message-only windows.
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
                        let _ = ready_tx
                            .send(Err(PlatformError::last_os_error("CreateWindowExW(power)")));
                        return;
                    }
                    Err(e) => {
                        unsafe {
                            drop(Box::from_raw(state_ptr));
                            let _ = UnregisterClassW(PCWSTR(class_w.as_ptr()), Some(hinstance));
                        }
                        let _ = ready_tx
                            .send(Err(PlatformError::from_windows_err("CreateWindowExW(power)", e)));
                        return;
                    }
                };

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

        Ok(PowerEventListener {
            hwnd,
            thread: Some(thread),
        })
    }

    unsafe extern "system" fn power_wnd_proc(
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
            WM_POWERBROADCAST => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PowerWindowState;
                if !state_ptr.is_null() {
                    let event = match wparam.0 as u32 {
                        PBT_APMRESUMEAUTOMATIC => Some(PowerEvent::ResumeAutomatic),
                        PBT_APMRESUMESUSPEND => Some(PowerEvent::ResumeSuspend),
                        PBT_APMSUSPEND => Some(PowerEvent::Suspend),
                        _ => None,
                    };
                    if let Some(ev) = event {
                        ((*state_ptr).callback)(ev);
                    }
                }
                LRESULT(1)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PowerWindowState;
                if !state_ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(state_ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(windows)]
use win_impl::start_power_listener;
