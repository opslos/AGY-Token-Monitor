use std::path::Path;

use crate::error::PlatformResult;

/// Registry subkey under `HKEY_CURRENT_USER` for user login autostart entries.
pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Default registry value name for AGY Token Monitor.
pub const DEFAULT_APP_NAME: &str = "AgyTokenMonitor";

/// Manages Windows launch-at-login registration under
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[derive(Debug, Clone)]
pub struct AutoStartManager {
    app_name: String,
}

impl AutoStartManager {
    /// Creates an autostart manager using the default registry value name (`AgyTokenMonitor`).
    pub fn new() -> Self {
        Self {
            app_name: DEFAULT_APP_NAME.to_string(),
        }
    }

    /// Creates an autostart manager with a custom registry value name (useful for isolated tests).
    pub fn with_app_name(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
        }
    }

    /// Returns the registry value name managed by this instance.
    pub fn app_name(&self) -> &str {
        &self.app_name
    }

    /// Reads the raw command string registered under `HKCU\...\Run\<app_name>`, if present.
    pub fn read_command(&self) -> PlatformResult<Option<String>> {
        read_registered_command(&self.app_name)
    }

    /// Returns `true` if any value is registered under `HKCU\...\Run\<app_name>`.
    pub fn is_enabled(&self) -> PlatformResult<bool> {
        Ok(self.read_command()?.is_some())
    }

    /// Returns `true` if the registered command points to the current running executable.
    pub fn is_enabled_for_current_exe(&self) -> PlatformResult<bool> {
        let Some(cmd) = self.read_command()? else {
            return Ok(false);
        };
        let current = std::env::current_exe()?;
        let normalized_cmd = cmd.trim().trim_matches('"');
        let current_str = current.to_string_lossy();
        Ok(normalized_cmd.eq_ignore_ascii_case(&current_str))
    }

    /// Registers the given executable path in `HKCU\...\Run\<app_name>`.
    pub fn register_exe(&self, exe_path: &Path) -> PlatformResult<()> {
        register_exe(&self.app_name, exe_path)
    }

    /// Registers the current executable path in `HKCU\...\Run\<app_name>`.
    pub fn enable_current_exe(&self) -> PlatformResult<()> {
        let exe = std::env::current_exe()?;
        self.register_exe(&exe)
    }

    /// Removes the registry value `HKCU\...\Run\<app_name>`. Succeeds if already absent.
    pub fn disable(&self) -> PlatformResult<()> {
        unregister(&self.app_name)
    }

    /// Convenience toggle: registers the current executable when `enabled` is `true`, or removes
    /// the entry when `enabled` is `false`.
    pub fn set_enabled(&self, enabled: bool) -> PlatformResult<()> {
        if enabled {
            self.enable_current_exe()
        } else {
            self.disable()
        }
    }
}

impl Default for AutoStartManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience helper: checks if `AgyTokenMonitor` is registered in HKCU Run.
pub fn is_launch_at_login_enabled() -> PlatformResult<bool> {
    AutoStartManager::new().is_enabled()
}

/// Convenience helper: registers or unregisters the current executable as `AgyTokenMonitor`.
pub fn set_launch_at_login(enabled: bool) -> PlatformResult<()> {
    AutoStartManager::new().set_enabled(enabled)
}

/// Reads a named value from `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn read_registered_command(app_name: &str) -> PlatformResult<Option<String>> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
        use windows::Win32::System::Registry::{
            RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_EXPAND_SZ,
            REG_SZ, REG_VALUE_TYPE,
        };

        let subkey_w = to_wide_null(RUN_SUBKEY);
        let value_w = to_wide_null(app_name);

        let mut hkey = HKEY::default();
        let open_res = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey,
            )
        };
        if open_res == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if open_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code("RegOpenKeyExW(Run)", open_res));
        }
        let _guard = HKeyGuard(hkey);

        let mut val_type = REG_VALUE_TYPE(0);
        let mut byte_len: u32 = 0;
        let query_len_res = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                None,
                Some(&mut val_type),
                None,
                Some(&mut byte_len),
            )
        };
        if query_len_res == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if query_len_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code(
                "RegQueryValueExW(size)",
                query_len_res,
            ));
        }
        if val_type != REG_SZ && val_type != REG_EXPAND_SZ {
            return Ok(None);
        }

        let u16_len = (byte_len as usize).div_ceil(2);
        let mut buf: Vec<u16> = vec![0; u16_len.max(1)];
        let mut actual_bytes = (buf.len() * 2) as u32;
        let query_res = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut actual_bytes),
            )
        };
        if query_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code(
                "RegQueryValueExW(data)",
                query_res,
            ));
        }

        let valid_u16s = (actual_bytes as usize) / 2;
        let slice = &buf[..valid_u16s.min(buf.len())];
        let trimmed_len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Ok(Some(String::from_utf16_lossy(&slice[..trimmed_len])))
    }

    #[cfg(not(windows))]
    {
        let _ = app_name;
        Ok(None)
    }
}

/// Registers `exe_path` (properly quoted) under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\<app_name>`.
pub fn register_exe(app_name: &str, exe_path: &Path) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::ERROR_SUCCESS;
        use windows::Win32::System::Registry::{
            RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
            REG_OPTION_NON_VOLATILE, REG_SZ,
        };

        let subkey_w = to_wide_null(RUN_SUBKEY);
        let value_w = to_wide_null(app_name);
        let quoted_cmd = format!("\"{}\"", exe_path.to_string_lossy());
        let data_w = to_wide_null(&quoted_cmd);

        let mut hkey = HKEY::default();
        let create_res = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
        };
        if create_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code(
                "RegCreateKeyExW(Run)",
                create_res,
            ));
        }
        let _guard = HKeyGuard(hkey);

        let bytes = unsafe {
            std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2)
        };
        let set_res = unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            )
        };
        if set_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code("RegSetValueExW(Run)", set_res));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = (app_name, exe_path);
        Ok(())
    }
}

/// Deletes `app_name` from `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
/// Succeeds silently if the value does not exist.
pub fn unregister(app_name: &str) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
        use windows::Win32::System::Registry::{
            RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        };

        let subkey_w = to_wide_null(RUN_SUBKEY);
        let value_w = to_wide_null(app_name);

        let mut hkey = HKEY::default();
        let open_res = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if open_res == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if open_res != ERROR_SUCCESS {
            return Err(PlatformError::from_win32_code(
                "RegOpenKeyExW(Run, delete)",
                open_res,
            ));
        }
        let _guard = HKeyGuard(hkey);

        let del_res = unsafe { RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr())) };
        if del_res == ERROR_FILE_NOT_FOUND || del_res == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(PlatformError::from_win32_code(
                "RegDeleteValueW(Run)",
                del_res,
            ))
        }
    }

    #[cfg(not(windows))]
    {
        let _ = app_name;
        Ok(())
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
struct HKeyGuard(windows::Win32::System::Registry::HKEY);

#[cfg(windows)]
impl Drop for HKeyGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Registry::RegCloseKey(self.0);
        }
    }
}
