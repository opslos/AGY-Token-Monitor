use thiserror::Error;

/// Unified error type for `agy-platform`.
#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Win32 error in {context} (code {code:#010X}): {message}")]
    Win32 {
        context: &'static str,
        code: u32,
        message: String,
    },

    #[error("invalid HWND: {0}")]
    InvalidHwnd(isize),

    #[error("platform worker channel closed")]
    ChannelClosed,

    #[error("{0}")]
    Other(String),
}

pub type PlatformResult<T> = Result<T, PlatformError>;

impl PlatformError {
    pub fn win32(context: &'static str, code: u32, message: impl Into<String>) -> Self {
        Self::Win32 {
            context,
            code,
            message: message.into(),
        }
    }

    #[cfg(windows)]
    pub fn from_windows_err(context: &'static str, err: windows::core::Error) -> Self {
        Self::Win32 {
            context,
            code: err.code().0 as u32,
            message: err.message(),
        }
    }

    #[cfg(windows)]
    pub fn from_win32_code(context: &'static str, err: windows::Win32::Foundation::WIN32_ERROR) -> Self {
        let win_err = windows::core::Error::from(err);
        Self::Win32 {
            context,
            code: err.0,
            message: win_err.message(),
        }
    }

    #[cfg(windows)]
    pub fn last_os_error(context: &'static str) -> Self {
        let err = unsafe { windows::Win32::Foundation::GetLastError() };
        Self::from_win32_code(context, err)
    }
}
