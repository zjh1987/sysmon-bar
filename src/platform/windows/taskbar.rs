//! Windows 任务栏查找、嵌入与定位。

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::*;

/// 查找任务栏主窗口 `Shell_TrayWnd`。
pub fn find_taskbar() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok() }
}

/// 查找托盘通知区窗口 `TrayNotifyWnd`。
pub fn find_tray_notify(taskbar: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(taskbar), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok() }
}

/// 窗口的屏幕坐标矩形（空矩形视为不可用）。
pub fn window_screen_rect(hwnd: HWND) -> Option<RECT> {
    let mut rc = RECT::default();
    unsafe {
        GetWindowRect(hwnd, &mut rc).ok()?;
    }
    if rc.right <= rc.left || rc.bottom <= rc.top {
        return None;
    }
    Some(rc)
}

/// 任务栏当前是否可见（考虑自动隐藏：隐藏时仅露出约 2px）。
pub fn taskbar_visible(taskbar: HWND) -> bool {
    let Some(rc) = window_screen_rect(taskbar) else {
        return false;
    };
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let vis_w = rc.right.min(sw) - rc.left.max(0);
        let vis_h = rc.bottom.min(sh) - rc.top.max(0);
        vis_w > 0 && vis_h >= 12
    }
}

/// explorer 重启后广播的 `TaskbarCreated` 消息 ID。
pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

pub type RectKey = (i32, i32, i32, i32);

fn rect_key(rc: &RECT) -> RectKey {
    (rc.left, rc.top, rc.right, rc.bottom)
}

/// 定位缓存键：任一部分变化都需要重新 SetWindowPos。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceKey {
    pub bar_w: i32,
    pub bar_h: i32,
    pub taskbar: RectKey,
    pub tray: RectKey,
    pub screen_x: i32,
    pub screen_y: i32,
    pub dpi: u32,
}

/// 计算期望的屏幕位置（托盘区左侧、任务栏高度内垂直居中）。
pub fn compute_place_key(
    taskbar: HWND,
    tray: HWND,
    bar_w: i32,
    bar_h: i32,
    dpi: u32,
) -> Option<PlaceKey> {
    let taskbar_rc = window_screen_rect(taskbar)?;
    let tray_rc = window_screen_rect(tray)?;
    let margin = (4 * dpi as i32 / 96).max(2);
    let mut screen_x = tray_rc.left - bar_w - margin;
    if screen_x < taskbar_rc.left {
        screen_x = taskbar_rc.left;
    }
    let taskbar_h = taskbar_rc.bottom - taskbar_rc.top;
    let screen_y = taskbar_rc.top + ((taskbar_h - bar_h) / 2).max(0);
    Some(PlaceKey {
        bar_w,
        bar_h,
        taskbar: rect_key(&taskbar_rc),
        tray: rect_key(&tray_rc),
        screen_x,
        screen_y,
        dpi,
    })
}

/// 把监控条窗口嵌入任务栏宿主并移动到期望位置。
pub fn embed_and_place(bar: HWND, taskbar: HWND, key: &PlaceKey) -> bool {
    unsafe {
        if GetParent(bar).ok() != Some(taskbar) {
            if SetParent(bar, Some(taskbar)).is_err() {
                return false;
            }
        }
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(taskbar, &mut origin).as_bool() {
            origin = POINT {
                x: key.taskbar.0,
                y: key.taskbar.1,
            };
        }
        let x = key.screen_x - origin.x;
        let y = key.screen_y - origin.y;
        SetWindowPos(
            bar,
            Some(HWND_TOP),
            x,
            y,
            key.bar_w,
            key.bar_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .is_ok()
    }
}
