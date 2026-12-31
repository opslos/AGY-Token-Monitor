/// Windows system appearance theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemTheme {
    Light,
    Dark,
}

/// Detects the current Windows app theme from
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`.
///
/// Value `0` indicates Dark mode; non-zero (or missing registry key) defaults to Light mode.
pub fn detect_system_theme() -> SystemTheme {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::ERROR_SUCCESS;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_DWORD, REG_VALUE_TYPE,
        };

        let subkey_w: Vec<u16> =
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
        let value_w: Vec<u16> = "AppsUseLightTheme"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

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
        if open_res != ERROR_SUCCESS {
            return SystemTheme::Light;
        }

        let mut val_type = REG_VALUE_TYPE(0);
        let mut data: u32 = 1;
        let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
        let query_res = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                None,
                Some(&mut val_type),
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut data_len),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }

        if query_res == ERROR_SUCCESS && val_type == REG_DWORD && data == 0 {
            SystemTheme::Dark
        } else {
            SystemTheme::Light
        }
    }

    #[cfg(not(windows))]
    {
        SystemTheme::Light
    }
}

/// Convenience helper returning `true` when Windows is currently in Dark mode.
pub fn is_dark_mode() -> bool {
    detect_system_theme() == SystemTheme::Dark
}
