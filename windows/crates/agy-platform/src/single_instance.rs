use crate::error::PlatformResult;

/// Default Windows named mutex name for single-instance enforcement.
pub const DEFAULT_MUTEX_NAME: &str = r"Local\AgyTokenMonitorSingleInstance";

/// RAII single-instance guard backed by a Win32 Named Mutex (`CreateMutexW`).
///
/// While this guard is alive, subsequent calls to [`SingleInstanceGuard::acquire`] with the same
/// name return `Ok(None)`. When the guard is dropped, the mutex handle is closed so a future
/// process (or test) can acquire it again.
#[derive(Debug)]
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows::Win32::Foundation::HANDLE,
    name: String,
}

// The mutex is created with `bInitialOwner = false`, so it has no thread affinity and
// `CloseHandle` may safely be called from any thread on drop.
unsafe impl Send for SingleInstanceGuard {}

impl SingleInstanceGuard {
    /// Attempts to acquire the default single-instance mutex (`Local\AgyTokenMonitorSingleInstance`).
    ///
    /// Returns:
    /// - `Ok(Some(guard))` if this process is the primary instance.
    /// - `Ok(None)` if another instance already holds the mutex.
    pub fn acquire_default() -> PlatformResult<Option<Self>> {
        Self::acquire(DEFAULT_MUTEX_NAME)
    }

    /// Attempts to acquire a named single-instance mutex.
    pub fn acquire(name: &str) -> PlatformResult<Option<Self>> {
        #[cfg(windows)]
        {
            use crate::error::PlatformError;
            use windows::core::PCWSTR;
            use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
            use windows::Win32::System::Threading::CreateMutexW;

            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) }
                .map_err(|e| PlatformError::from_windows_err("CreateMutexW", e))?;

            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_ALREADY_EXISTS {
                let _ = unsafe { CloseHandle(handle) };
                return Ok(None);
            }

            Ok(Some(Self {
                handle,
                name: name.to_string(),
            }))
        }

        #[cfg(not(windows))]
        {
            Ok(Some(Self {
                name: name.to_string(),
            }))
        }
    }

    /// Returns the mutex name held by this guard.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}
