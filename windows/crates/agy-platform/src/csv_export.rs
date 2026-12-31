use std::fs;
use std::path::{Path, PathBuf};

use agy_core::ResolvedLanguage;

use crate::error::PlatformResult;

/// UTF-8 Byte Order Mark (`\u{FEFF}`) so Excel / WPS / Numbers display Chinese CSV headers cleanly.
pub const UTF8_BOM: &str = "\u{FEFF}";

/// Returns the localized default title for the native CSV Save File dialog.
pub fn default_save_dialog_title(lang: ResolvedLanguage) -> &'static str {
    match lang {
        ResolvedLanguage::ZhCn => "导出 Token 统计报表",
        ResolvedLanguage::EnUs => "Export Token Usage CSV",
    }
}

/// Returns localized `(csv_filter_label, all_files_filter_label)` for the native Save File dialog.
pub fn csv_filter_labels(lang: ResolvedLanguage) -> (&'static str, &'static str) {
    match lang {
        ResolvedLanguage::ZhCn => ("CSV 报表 (*.csv)", "所有文件 (*.*)"),
        ResolvedLanguage::EnUs => ("CSV Report (*.csv)", "All Files (*.*)"),
    }
}

/// Writes `csv_content` to `path` encoded as UTF-8 with BOM (`\u{FEFF}`).
///
/// If `csv_content` already begins with `\u{FEFF}`, the BOM is not duplicated.
pub fn write_csv_with_bom(path: &Path, csv_content: &str) -> PlatformResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut bytes = Vec::with_capacity(csv_content.len() + UTF8_BOM.len());
    if !csv_content.starts_with(UTF8_BOM) {
        bytes.extend_from_slice(UTF8_BOM.as_bytes());
    }
    bytes.extend_from_slice(csv_content.as_bytes());
    fs::write(path, bytes)?;
    Ok(())
}

/// Shows the native Windows `IFileSaveDialog` configured for `.csv` files.
///
/// Returns `Ok(Some(path))` if the user confirmed a path, or `Ok(None)` if the user cancelled.
pub fn show_save_csv_dialog(
    default_filename: &str,
    title: Option<&str>,
    owner_hwnd: Option<isize>,
) -> PlatformResult<Option<PathBuf>> {
    show_save_csv_dialog_localized(default_filename, title, ResolvedLanguage::ZhCn, owner_hwnd)
}

/// Shows the localized native Windows `IFileSaveDialog` configured for `.csv` files.
pub fn show_save_csv_dialog_localized(
    default_filename: &str,
    title: Option<&str>,
    lang: ResolvedLanguage,
    owner_hwnd: Option<isize>,
) -> PlatformResult<Option<PathBuf>> {
    #[cfg(windows)]
    {
        let title_str = title
            .unwrap_or_else(|| default_save_dialog_title(lang))
            .to_string();
        let filename_str = default_filename.to_string();

        // Check whether current thread can initialize STA COM; if already MTA, run on a helper
        // STA thread so `IFileSaveDialog` always works reliably.
        let init_hr = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED
                    | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE,
            )
        };

        if init_hr == windows::Win32::Foundation::RPC_E_CHANGED_MODE {
            let handle = std::thread::Builder::new()
                .name("agy-save-dialog".to_string())
                .spawn(move || {
                    run_save_dialog_sta(&filename_str, &title_str, lang, owner_hwnd, true)
                })
                .map_err(crate::error::PlatformError::Io)?;
            handle
                .join()
                .map_err(|_| crate::error::PlatformError::Other("save dialog thread panicked".into()))?
        } else {
            let need_uninit = init_hr.is_ok();
            let _com_guard = ComGuard(need_uninit);
            run_save_dialog_sta(&filename_str, &title_str, lang, owner_hwnd, false)
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (default_filename, title, lang, owner_hwnd);
        Ok(None)
    }
}

/// Shows the native Windows Save CSV dialog and writes `csv_content` as UTF-8 with BOM to the
/// chosen path. Returns `Ok(None)` if the user cancelled.
pub fn export_csv_with_dialog(
    csv_content: &str,
    default_filename: &str,
    owner_hwnd: Option<isize>,
) -> PlatformResult<Option<PathBuf>> {
    export_csv_with_dialog_localized(
        csv_content,
        default_filename,
        ResolvedLanguage::ZhCn,
        owner_hwnd,
    )
}

/// Shows the localized native Windows Save CSV dialog and writes `csv_content` as UTF-8 with BOM.
pub fn export_csv_with_dialog_localized(
    csv_content: &str,
    default_filename: &str,
    lang: ResolvedLanguage,
    owner_hwnd: Option<isize>,
) -> PlatformResult<Option<PathBuf>> {
    let Some(path) = show_save_csv_dialog_localized(default_filename, None, lang, owner_hwnd)?
    else {
        return Ok(None);
    };
    write_csv_with_bom(&path, csv_content)?;
    Ok(Some(path))
}

#[cfg(windows)]
struct ComGuard(bool);

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn run_save_dialog_sta(
    default_filename: &str,
    title: &str,
    lang: ResolvedLanguage,
    owner_hwnd: Option<isize>,
    init_com: bool,
) -> PlatformResult<Option<PathBuf>> {
    use crate::error::PlatformError;
    use windows::core::{HRESULT, PCWSTR};
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
        COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileSaveDialog, IFileSaveDialog, FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
        SIGDN_FILESYSPATH,
    };

    let _com_guard = if init_com {
        let hr = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
        };
        ComGuard(hr.is_ok())
    } else {
        ComGuard(false)
    };

    let dialog: IFileSaveDialog =
        unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL) }
            .map_err(|e| PlatformError::from_windows_err("CoCreateInstance(FileSaveDialog)", e))?;

    let (csv_filter_label, all_files_label) = csv_filter_labels(lang);
    let title_w = to_wide_null(title);
    let filename_w = to_wide_null(default_filename);
    let ext_w = to_wide_null("csv");
    let filter_name_w = to_wide_null(csv_filter_label);
    let filter_spec_w = to_wide_null("*.csv");
    let all_name_w = to_wide_null(all_files_label);
    let all_spec_w = to_wide_null("*.*");

    let filters = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(filter_name_w.as_ptr()),
            pszSpec: PCWSTR(filter_spec_w.as_ptr()),
        },
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(all_name_w.as_ptr()),
            pszSpec: PCWSTR(all_spec_w.as_ptr()),
        },
    ];

    unsafe {
        let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));
        let _ = dialog.SetFileName(PCWSTR(filename_w.as_ptr()));
        let _ = dialog.SetDefaultExtension(PCWSTR(ext_w.as_ptr()));
        let _ = dialog.SetFileTypes(&filters);
        let _ = dialog.SetFileTypeIndex(1);

        if let Ok(opts) = dialog.GetOptions() {
            let _ = dialog.SetOptions(
                opts | FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
            );
        }

        let owner = owner_hwnd
            .filter(|&h| h != 0)
            .map(|h| HWND(h as *mut core::ffi::c_void));

        match dialog.Show(owner) {
            Ok(()) => {}
            Err(err) if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {
                return Ok(None);
            }
            Err(err) => {
                return Err(PlatformError::from_windows_err("IFileSaveDialog::Show", err));
            }
        }

        let item = dialog
            .GetResult()
            .map_err(|e| PlatformError::from_windows_err("IFileSaveDialog::GetResult", e))?;
        let pwstr = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| PlatformError::from_windows_err("IShellItem::GetDisplayName", e))?;
        let path_str = pwstr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(pwstr.0 as *const core::ffi::c_void));

        if path_str.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(path_str)))
        }
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
