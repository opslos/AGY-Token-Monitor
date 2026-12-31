//! Windows OS UI locale detection for AGY Token Monitor.

use agy_core::{AppLanguage, ResolvedLanguage};

/// Detects the current Windows OS UI language using Win32 `GetUserDefaultUILanguage()`.
///
/// Primary language ID `0x04` (`LANG_CHINESE`) resolves to [`ResolvedLanguage::ZhCn`];
/// all other locales resolve to [`ResolvedLanguage::EnUs`].
pub fn detect_system_language() -> ResolvedLanguage {
    #[cfg(windows)]
    {
        let lang_id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        ResolvedLanguage::from_win32_lang_id(lang_id)
    }

    #[cfg(not(windows))]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                let lower = val.to_ascii_lowercase();
                if lower.starts_with("zh") {
                    return ResolvedLanguage::ZhCn;
                }
                if !lower.is_empty() {
                    return ResolvedLanguage::EnUs;
                }
            }
        }
        ResolvedLanguage::EnUs
    }
}

/// Resolves a user [`AppLanguage`] preference against the current Windows OS UI language.
pub fn resolve_language(pref: AppLanguage) -> ResolvedLanguage {
    pref.resolve(detect_system_language())
}
