use crate::error::PlatformResult;

/// Physical screen point in virtual-screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

/// Physical screen rectangle in virtual-screen pixels (`left <= right`, `top <= bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysicalRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PhysicalRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub const fn center(self) -> PhysicalPoint {
        PhysicalPoint {
            x: self.left + self.width() / 2,
            y: self.top + self.height() / 2,
        }
    }

    pub const fn contains(self, pt: PhysicalPoint) -> bool {
        pt.x >= self.left && pt.x < self.right && pt.y >= self.top && pt.y < self.bottom
    }

    /// Converts this physical rectangle into logical pixels using `dpi_scale` (where 1.0 = 96 DPI).
    pub fn to_logical(self, dpi_scale: f32) -> LogicalRect {
        let scale = sanitize_dpi_scale(dpi_scale);
        LogicalRect {
            x: self.left as f32 / scale,
            y: self.top as f32 / scale,
            width: self.width() as f32 / scale,
            height: self.height() as f32 / scale,
        }
    }
}

/// Logical 2D point (DPI-scaled pixels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LogicalPoint {
    pub x: f32,
    pub y: f32,
}

impl LogicalPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Logical 2D size (DPI-scaled pixels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LogicalSize {
    pub width: f32,
    pub height: f32,
}

impl LogicalSize {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// Logical 2D rectangle (DPI-scaled pixels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LogicalRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LogicalRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn center_x(self) -> f32 {
        self.x + self.width * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.y + self.height * 0.5
    }

    pub fn center(self) -> LogicalPoint {
        LogicalPoint::new(self.center_x(), self.center_y())
    }

    pub fn contains_point(self, pt: LogicalPoint) -> bool {
        pt.x >= self.x && pt.x <= self.right() && pt.y >= self.y && pt.y <= self.bottom()
    }

    pub fn intersection_area(self, other: LogicalRect) -> f32 {
        let x_overlap = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let y_overlap = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        x_overlap * y_overlap
    }

    /// Squared Euclidean distance from `pt` to the nearest point inside `self` (0 if inside).
    pub fn distance_sq_to_point(self, pt: LogicalPoint) -> f32 {
        let dx = if pt.x < self.x {
            self.x - pt.x
        } else if pt.x > self.right() {
            pt.x - self.right()
        } else {
            0.0
        };
        let dy = if pt.y < self.y {
            self.y - pt.y
        } else if pt.y > self.bottom() {
            pt.y - self.bottom()
        } else {
            0.0
        };
        dx * dx + dy * dy
    }
}

/// Edge of the screen where the Windows taskbar is docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskbarEdge {
    Left,
    Top,
    Right,
    #[default]
    Bottom,
}

/// Queried Windows taskbar rectangle and docked edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarInfo {
    pub edge: TaskbarEdge,
    pub rect: PhysicalRect,
}

/// Monitor geometry and DPI scale information.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorInfo {
    pub monitor_rect: PhysicalRect,
    pub work_area: PhysicalRect,
    pub dpi_scale: f32,
    pub is_primary: bool,
}

impl MonitorInfo {
    /// Returns this monitor's work area in logical pixels (divided by `dpi_scale`).
    pub fn work_area_logical(&self) -> LogicalRect {
        self.work_area.to_logical(self.dpi_scale)
    }

    /// Returns this monitor's full bounds in logical pixels (divided by `dpi_scale`).
    pub fn monitor_rect_logical(&self) -> LogicalRect {
        self.monitor_rect.to_logical(self.dpi_scale)
    }

    /// Converts a physical screen point into logical coordinates using this monitor's DPI scale.
    pub fn physical_to_logical(&self, pt: PhysicalPoint) -> LogicalPoint {
        let scale = sanitize_dpi_scale(self.dpi_scale);
        LogicalPoint::new(pt.x as f32 / scale, pt.y as f32 / scale)
    }

    /// Converts a logical point into physical screen pixels using this monitor's DPI scale.
    pub fn logical_to_physical(&self, pt: LogicalPoint) -> PhysicalPoint {
        let scale = sanitize_dpi_scale(self.dpi_scale);
        PhysicalPoint {
            x: (pt.x * scale).round() as i32,
            y: (pt.y * scale).round() as i32,
        }
    }
}

/// Default spacing between a popup window and the monitor work-area edge in logical pixels.
pub const DEFAULT_EDGE_MARGIN: f32 = 12.0;

/// Default gap between the floating capsule and the anchored dashboard popover in logical pixels.
pub const DEFAULT_CAPSULE_GAP: f32 = 8.0;

#[inline]
fn sanitize_dpi_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale >= 0.5 {
        scale
    } else {
        1.0
    }
}

/// Clamps a rectangle of `size` at `origin` so it stays completely within `work_area` inset by
/// `margin`. If `size` is larger than the available work area on either axis, pins cleanly to the
/// work-area start edge without panicking.
pub fn clamp_rect_to_work_area(
    origin: LogicalPoint,
    size: LogicalSize,
    work_area: LogicalRect,
    margin: f32,
) -> LogicalPoint {
    let m = margin.max(0.0);
    let min_x = work_area.x + m;
    let max_x = work_area.right() - m - size.width;
    let x = if max_x >= min_x {
        origin.x.clamp(min_x, max_x)
    } else {
        // Fallback if window is wider than work area minus margins.
        work_area.x + ((work_area.width - size.width) * 0.5).max(0.0)
    };

    let min_y = work_area.y + m;
    let max_y = work_area.bottom() - m - size.height;
    let y = if max_y >= min_y {
        origin.y.clamp(min_y, max_y)
    } else {
        work_area.y + ((work_area.height - size.height) * 0.5).max(0.0)
    };

    LogicalPoint::new(x, y)
}

/// Computes the default floating capsule position (bottom-right of the primary work area,
/// cleanly above the taskbar).
pub fn default_capsule_position(
    capsule_size: LogicalSize,
    work_area: LogicalRect,
    margin_right: f32,
    margin_bottom: f32,
) -> LogicalPoint {
    let desired = LogicalPoint::new(
        work_area.right() - margin_right.max(0.0) - capsule_size.width,
        work_area.bottom() - margin_bottom.max(0.0) - capsule_size.height,
    );
    clamp_rect_to_work_area(desired, capsule_size, work_area, 0.0)
}

/// Computes the anchored logical `(x, y)` origin for a popover opened from the system tray or
/// cursor position, respecting the taskbar edge and keeping the popover strictly inside
/// `work_area`.
pub fn compute_tray_popover_position(
    anchor_logical: LogicalPoint,
    popover_size: LogicalSize,
    work_area: LogicalRect,
    taskbar_edge: TaskbarEdge,
    margin: f32,
) -> LogicalPoint {
    let m = margin.max(0.0);
    let desired = match taskbar_edge {
        TaskbarEdge::Bottom => LogicalPoint::new(
            anchor_logical.x - popover_size.width * 0.5,
            work_area.bottom() - m - popover_size.height,
        ),
        TaskbarEdge::Top => LogicalPoint::new(
            anchor_logical.x - popover_size.width * 0.5,
            work_area.y + m,
        ),
        TaskbarEdge::Right => LogicalPoint::new(
            work_area.right() - m - popover_size.width,
            anchor_logical.y - popover_size.height * 0.5,
        ),
        TaskbarEdge::Left => LogicalPoint::new(
            work_area.x + m,
            anchor_logical.y - popover_size.height * 0.5,
        ),
    };
    clamp_rect_to_work_area(desired, popover_size, work_area, m)
}

/// Computes the anchored logical `(x, y)` origin for a popover opened next to the floating
/// capsule. Places the popover below the capsule when there is sufficient vertical room, otherwise
/// above the capsule (or on whichever side has more space), centered horizontally on the capsule
/// and clamped within `work_area`.
pub fn compute_capsule_popover_position(
    capsule_rect: LogicalRect,
    popover_size: LogicalSize,
    work_area: LogicalRect,
    gap: f32,
    margin: f32,
) -> LogicalPoint {
    let g = gap.max(0.0);
    let m = margin.max(0.0);

    let below_y = capsule_rect.bottom() + g;
    let above_y = capsule_rect.y - g - popover_size.height;

    let space_below = (work_area.bottom() - m) - below_y;
    let space_above = (capsule_rect.y - g) - (work_area.y + m);

    let chosen_y = if space_below >= popover_size.height {
        below_y
    } else if space_above >= popover_size.height {
        above_y
    } else if space_above >= space_below {
        above_y
    } else {
        below_y
    };

    let desired = LogicalPoint::new(
        capsule_rect.center_x() - popover_size.width * 0.5,
        chosen_y,
    );
    clamp_rect_to_work_area(desired, popover_size, work_area, m)
}

/// Clamps a persisted floating capsule position across all currently connected monitors' work areas.
///
/// Selection order:
/// 1. Monitor whose work area contains the capsule center.
/// 2. Monitor with the largest overlap area with the capsule rect.
/// 3. Nearest monitor by Euclidean distance to the capsule center (handles unplugged secondary
///    monitors gracefully).
pub fn clamp_capsule_position_across_monitors(
    saved_pos: LogicalPoint,
    capsule_size: LogicalSize,
    monitors_work_areas: &[LogicalRect],
    margin: f32,
) -> LogicalPoint {
    if monitors_work_areas.is_empty() {
        return saved_pos;
    }

    let capsule_rect = LogicalRect::new(
        saved_pos.x,
        saved_pos.y,
        capsule_size.width,
        capsule_size.height,
    );
    let center = capsule_rect.center();

    // 1. Direct center containment.
    if let Some(&target) = monitors_work_areas
        .iter()
        .find(|wa| wa.contains_point(center))
    {
        return clamp_rect_to_work_area(saved_pos, capsule_size, target, margin);
    }

    // 2. Largest intersection area.
    let mut best_overlap: Option<(f32, LogicalRect)> = None;
    for &wa in monitors_work_areas {
        let area = capsule_rect.intersection_area(wa);
        if area > 0.0 && best_overlap.map_or(true, |(best, _)| area > best) {
            best_overlap = Some((area, wa));
        }
    }
    if let Some((_, target)) = best_overlap {
        return clamp_rect_to_work_area(saved_pos, capsule_size, target, margin);
    }

    // 3. Nearest monitor (e.g. saved on a disconnected display).
    let target = monitors_work_areas
        .iter()
        .copied()
        .min_by(|a, b| {
            let da = a.distance_sq_to_point(center);
            let db = b.distance_sq_to_point(center);
            da.total_cmp(&db)
        })
        .unwrap_or(monitors_work_areas[0]);

    clamp_rect_to_work_area(saved_pos, capsule_size, target, margin)
}

// ============================================================================
// Win32 Window & Monitor Implementations
// ============================================================================

#[cfg(windows)]
fn hwnd_from_isize(hwnd: isize) -> PlatformResult<windows::Win32::Foundation::HWND> {
    if hwnd == 0 {
        return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
    }
    Ok(windows::Win32::Foundation::HWND(
        hwnd as *mut core::ffi::c_void,
    ))
}

#[cfg(windows)]
fn set_ex_style_bits(
    hwnd_raw: isize,
    add_bits: u32,
    remove_bits: u32,
    topmost: bool,
) -> PlatformResult<()> {
    use crate::error::PlatformError;
    use windows::Win32::Foundation::{GetLastError, SetLastError, ERROR_SUCCESS};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
        WS_EX_TOPMOST,
    };

    let hwnd = hwnd_from_isize(hwnd_raw)?;
    unsafe {
        SetLastError(ERROR_SUCCESS);
        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if current == 0 {
            let err = GetLastError();
            if err != ERROR_SUCCESS {
                return Err(PlatformError::from_win32_code("GetWindowLongPtrW", err));
            }
        }

        // Per MSDN, WS_EX_TOPMOST must be applied via SetWindowPos(HWND_TOPMOST), not SetWindowLongPtrW.
        let safe_add = add_bits & !WS_EX_TOPMOST.0;
        let updated = ((current as usize) & !(remove_bits as usize)) | (safe_add as usize);

        SetLastError(ERROR_SUCCESS);
        let prev = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated as isize);
        if prev == 0 {
            let err = GetLastError();
            if err != ERROR_SUCCESS {
                return Err(PlatformError::from_win32_code("SetWindowLongPtrW", err));
            }
        }

        if topmost {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
            )
            .map_err(|e| PlatformError::from_windows_err("SetWindowPos(TOPMOST)", e))?;
        } else {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            )
            .map_err(|e| PlatformError::from_windows_err("SetWindowPos(FRAMECHANGED)", e))?;
        }
    }
    Ok(())
}

/// Applies `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE` (and clears `WS_EX_APPWINDOW`)
/// to a floating capsule window so it stays above all windows, does not appear in the taskbar or
/// Alt+Tab, and never steals keyboard focus when shown or clicked.
pub fn apply_floating_capsule_style(hwnd: isize) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        };
        let add = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
        let remove = WS_EX_APPWINDOW.0;
        set_ex_style_bits(hwnd, add, remove, true)
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(())
    }
}

/// Applies `WS_EX_TOOLWINDOW | WS_EX_TOPMOST` (and clears `WS_EX_APPWINDOW`) to the 420x570
/// dashboard popover window so it stays out of the taskbar/Alt+Tab and floats above normal windows
/// while still accepting normal focus and blur events.
pub fn apply_popover_window_style(hwnd: isize) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};
        let add = WS_EX_TOOLWINDOW.0;
        let remove = WS_EX_APPWINDOW.0;
        set_ex_style_bits(hwnd, add, remove, true)
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(())
    }
}

/// Optionally sets Windows 11 DWM rounded corner preference on a window (`DWMWCP_ROUND` /
/// `DWMWCP_DONOTROUND`). Silently succeeds on older Windows 10 builds where the attribute is
/// unsupported.
pub fn set_window_rounded_corners(hwnd: isize, rounded: bool) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
        };
        let hwnd = hwnd_from_isize(hwnd)?;
        let pref = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const core::ffi::c_void,
                std::mem::size_of_val(&pref) as u32,
            )
        };
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        let _ = rounded;
        Ok(())
    }
}

/// Moves a topmost window to `(x, y)` in physical pixels without resizing it.
pub fn set_window_position_physical(
    hwnd: isize,
    x: i32,
    y: i32,
    activate: bool,
) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE,
        };
        let hwnd = hwnd_from_isize(hwnd)?;
        let mut flags = SWP_NOSIZE;
        if !activate {
            flags |= SWP_NOACTIVATE;
        }
        unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, 0, 0, flags) }
            .map_err(|e| PlatformError::from_windows_err("SetWindowPos", e))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        let _ = (x, y, activate);
        Ok(())
    }
}

/// Moves a topmost window to logical `(x, y)` scaled by `dpi_scale` without resizing it.
pub fn set_window_position_logical(
    hwnd: isize,
    x: f32,
    y: f32,
    dpi_scale: f32,
    activate: bool,
) -> PlatformResult<()> {
    let scale = sanitize_dpi_scale(dpi_scale);
    set_window_position_physical(hwnd, (x * scale).round() as i32, (y * scale).round() as i32, activate)
}

/// Shows a window without activating or stealing focus (`SW_SHOWNOACTIVATE`).
pub fn show_window_no_activate(hwnd: isize) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
        let hwnd = hwnd_from_isize(hwnd)?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(())
    }
}

/// Hides a window without destroying it (`SW_HIDE`).
pub fn hide_window(hwnd: isize) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        let hwnd = hwnd_from_isize(hwnd)?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(())
    }
}

/// Shows and brings a window to the foreground (`SW_SHOW` + `SetForegroundWindow`).
pub fn focus_window(hwnd: isize) -> PlatformResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOW};
        let hwnd = hwnd_from_isize(hwnd)?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(())
    }
}

/// Returns `true` if `hwnd` is currently the active foreground window.
pub fn is_foreground_window(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        if hwnd == 0 {
            return false;
        }
        let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        fg.0 as isize == hwnd
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Queries the DPI scale factor (`dpi / 96.0`) for a specific `HWND`.
pub fn get_dpi_scale_for_hwnd(hwnd: isize) -> f32 {
    #[cfg(windows)]
    {
        let Ok(hwnd) = hwnd_from_isize(hwnd) else {
            return 1.0;
        };
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) };
        if dpi > 0 {
            sanitize_dpi_scale(dpi as f32 / 96.0)
        } else {
            1.0
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        1.0
    }
}

/// Queries the physical bounding rectangle of a window (`GetWindowRect`).
pub fn get_window_rect_physical(hwnd: isize) -> PlatformResult<PhysicalRect> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        let hwnd = hwnd_from_isize(hwnd)?;
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut rect) }
            .map_err(|e| PlatformError::from_windows_err("GetWindowRect", e))?;
        Ok(PhysicalRect::new(
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
        ))
    }
    #[cfg(not(windows))]
    {
        if hwnd == 0 {
            return Err(crate::error::PlatformError::InvalidHwnd(hwnd));
        }
        Ok(PhysicalRect::default())
    }
}

/// Queries the logical bounding rectangle of a window (using its per-window DPI scale).
pub fn get_window_rect_logical(hwnd: isize) -> PlatformResult<LogicalRect> {
    let phys = get_window_rect_physical(hwnd)?;
    let scale = get_dpi_scale_for_hwnd(hwnd);
    Ok(phys.to_logical(scale))
}

/// Queries the current cursor position in physical screen pixels (`GetCursorPos`).
pub fn get_cursor_position() -> PlatformResult<PhysicalPoint> {
    #[cfg(windows)]
    {
        use crate::error::PlatformError;
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) }
            .map_err(|e| PlatformError::from_windows_err("GetCursorPos", e))?;
        Ok(PhysicalPoint { x: pt.x, y: pt.y })
    }
    #[cfg(not(windows))]
    {
        Ok(PhysicalPoint::default())
    }
}

/// Queries the Windows taskbar rectangle and docked edge (`SHAppBarMessage(ABM_GETTASKBARPOS)`).
pub fn get_taskbar_info() -> Option<TaskbarInfo> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS,
            APPBARDATA,
        };

        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let res = unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) };
        if res == 0 {
            return None;
        }
        let edge = match data.uEdge {
            x if x == ABE_LEFT => TaskbarEdge::Left,
            x if x == ABE_TOP => TaskbarEdge::Top,
            x if x == ABE_RIGHT => TaskbarEdge::Right,
            x if x == ABE_BOTTOM => TaskbarEdge::Bottom,
            _ => TaskbarEdge::Bottom,
        };
        Some(TaskbarInfo {
            edge,
            rect: PhysicalRect::new(
                data.rc.left,
                data.rc.top,
                data.rc.right,
                data.rc.bottom,
            ),
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn monitor_info_from_hmonitor(
    hmonitor: windows::Win32::Graphics::Gdi::HMONITOR,
) -> PlatformResult<MonitorInfo> {
    use crate::error::PlatformError;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GetMonitorInfoW(hmonitor, &mut info) }.as_bool();
    if !ok {
        return Err(PlatformError::last_os_error("GetMonitorInfoW"));
    }

    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let dpi_scale =
        if unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
            && dpi_x > 0
        {
            sanitize_dpi_scale(dpi_x as f32 / 96.0)
        } else {
            1.0
        };

    Ok(MonitorInfo {
        monitor_rect: PhysicalRect::new(
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        ),
        work_area: PhysicalRect::new(
            info.rcWork.left,
            info.rcWork.top,
            info.rcWork.right,
            info.rcWork.bottom,
        ),
        dpi_scale,
        is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
    })
}

/// Queries the monitor info (work area + DPI scale) nearest to the given physical point.
pub fn get_monitor_for_point(pt: PhysicalPoint) -> PlatformResult<MonitorInfo> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};

        let hmon = unsafe {
            MonitorFromPoint(POINT { x: pt.x, y: pt.y }, MONITOR_DEFAULTTONEAREST)
        };
        monitor_info_from_hmonitor(hmon)
    }
    #[cfg(not(windows))]
    {
        let _ = pt;
        Ok(MonitorInfo {
            monitor_rect: PhysicalRect::new(0, 0, 1920, 1080),
            work_area: PhysicalRect::new(0, 0, 1920, 1040),
            dpi_scale: 1.0,
            is_primary: true,
        })
    }
}

/// Queries the primary monitor's info (work area + DPI scale).
pub fn get_primary_monitor() -> PlatformResult<MonitorInfo> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};

        let hmon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        monitor_info_from_hmonitor(hmon)
    }
    #[cfg(not(windows))]
    {
        get_monitor_for_point(PhysicalPoint::default())
    }
}

/// Enumerates all currently connected monitors with their work areas and DPI scales.
pub fn enumerate_monitors() -> PlatformResult<Vec<MonitorInfo>> {
    #[cfg(windows)]
    {
        use windows::core::BOOL;
        use windows::Win32::Foundation::{LPARAM, RECT};
        use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

        unsafe extern "system" fn enum_proc(
            hmonitor: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            data: LPARAM,
        ) -> BOOL {
            let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
            if let Ok(info) = monitor_info_from_hmonitor(hmonitor) {
                list.push(info);
            }
            BOOL(1)
        }

        let mut monitors: Vec<MonitorInfo> = Vec::new();
        let _ = unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(enum_proc),
                LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
            )
        };
        if monitors.is_empty() {
            monitors.push(get_primary_monitor()?);
        }
        Ok(monitors)
    }
    #[cfg(not(windows))]
    {
        Ok(vec![get_primary_monitor()?])
    }
}

/// High-level helper: computes the logical `(x, y)` origin for opening the dashboard popover
/// anchored near the tray click position (or current cursor if `click_physical` is `None`).
pub fn anchor_popover_near_tray(
    click_physical: Option<(i32, i32)>,
    popover_size: LogicalSize,
) -> PlatformResult<(LogicalPoint, MonitorInfo)> {
    let pt = match click_physical {
        Some((x, y)) => PhysicalPoint { x, y },
        None => get_cursor_position()?,
    };
    let monitor = get_monitor_for_point(pt)?;
    let taskbar_edge = get_taskbar_info()
        .map(|tb| tb.edge)
        .unwrap_or(TaskbarEdge::Bottom);
    let anchor_logical = monitor.physical_to_logical(pt);
    let origin = compute_tray_popover_position(
        anchor_logical,
        popover_size,
        monitor.work_area_logical(),
        taskbar_edge,
        DEFAULT_EDGE_MARGIN,
    );
    Ok((origin, monitor))
}

/// High-level helper: computes the logical `(x, y)` origin for opening the dashboard popover
/// anchored above or below a floating capsule whose logical rect is known.
pub fn anchor_popover_near_capsule(
    capsule_rect_logical: LogicalRect,
    popover_size: LogicalSize,
) -> PlatformResult<(LogicalPoint, MonitorInfo)> {
    let monitors = enumerate_monitors()?;
    let center = capsule_rect_logical.center();
    let monitor = monitors
        .iter()
        .copied()
        .find(|m| m.work_area_logical().contains_point(center))
        .or_else(|| {
            monitors.iter().copied().min_by(|a, b| {
                a.work_area_logical()
                    .distance_sq_to_point(center)
                    .total_cmp(&b.work_area_logical().distance_sq_to_point(center))
            })
        })
        .unwrap_or(get_primary_monitor()?);

    let origin = compute_capsule_popover_position(
        capsule_rect_logical,
        popover_size,
        monitor.work_area_logical(),
        DEFAULT_CAPSULE_GAP,
        DEFAULT_EDGE_MARGIN,
    );
    Ok((origin, monitor))
}

/// High-level helper: queries a floating capsule's live Win32 rect from its `HWND` and computes
/// the anchored logical `(x, y)` origin for the dashboard popover on that capsule's monitor.
pub fn anchor_popover_near_capsule_hwnd(
    capsule_hwnd: isize,
    popover_size: LogicalSize,
) -> PlatformResult<(LogicalPoint, MonitorInfo)> {
    let phys_rect = get_window_rect_physical(capsule_hwnd)?;
    let monitor = get_monitor_for_point(phys_rect.center())?;
    let capsule_logical = phys_rect.to_logical(monitor.dpi_scale);
    let origin = compute_capsule_popover_position(
        capsule_logical,
        popover_size,
        monitor.work_area_logical(),
        DEFAULT_CAPSULE_GAP,
        DEFAULT_EDGE_MARGIN,
    );
    Ok((origin, monitor))
}

/// High-level helper: resolves a saved floating capsule position (or computes the default
/// bottom-right position on the primary monitor when `saved_pos` is `None`) and clamps it inside
/// visible monitor bounds.
pub fn clamp_capsule_to_visible_monitors(
    saved_pos: Option<(f32, f32)>,
    capsule_size: LogicalSize,
) -> PlatformResult<(LogicalPoint, MonitorInfo)> {
    let monitors = enumerate_monitors()?;
    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .unwrap_or(monitors[0]);

    let Some((x, y)) = saved_pos else {
        let pos = default_capsule_position(
            capsule_size,
            primary.work_area_logical(),
            16.0,
            16.0,
        );
        return Ok((pos, primary));
    };

    let work_areas: Vec<LogicalRect> = monitors.iter().map(|m| m.work_area_logical()).collect();
    let clamped = clamp_capsule_position_across_monitors(
        LogicalPoint::new(x, y),
        capsule_size,
        &work_areas,
        DEFAULT_EDGE_MARGIN,
    );

    let center = LogicalRect::new(
        clamped.x,
        clamped.y,
        capsule_size.width,
        capsule_size.height,
    )
    .center();
    let chosen_monitor = monitors
        .iter()
        .copied()
        .find(|m| m.work_area_logical().contains_point(center))
        .unwrap_or(primary);

    Ok((clamped, chosen_monitor))
}
