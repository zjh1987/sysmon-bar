//! Windows 平台层：顶层置顶窗口覆盖任务栏托盘区左侧、GDI 绘制、右键菜单与消息循环。
//!
//! 说明：Windows 11 任务栏由 XAML/DirectComposition 合成，挂到 `Shell_TrayWnd` 下的
//! GDI 子窗口不可见，因此这里使用 WS_POPUP 置顶窗口悬浮在任务栏上方，并通过
//! 采样任务栏背景色让 `background = "auto"` 与任务栏融为一体。

mod autostart;
mod gdi;
mod menu;
mod taskbar;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, HBRUSH, HDC, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::collector::Collector;
use crate::config::{self, Config};
use crate::layout::{self, BarLayout};
use crate::menu::{apply_config_action, MenuAction, MenuOutcome};
use crate::metrics::{Metrics, Rgb, Theme};

const CLASS_NAME: &str = "SysmonBarWnd";
const TIMER_ID: usize = 1;

pub fn run(config: Config, config_path: PathBuf) -> i32 {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hmodule = GetModuleHandleW(None).unwrap_or_default();
        let hinstance = HINSTANCE(hmodule.0);
        let class_wide = wide(CLASS_NAME);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: HICON::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_wide.as_ptr()),
        };
        RegisterClassW(&wc);

        let taskbar_msg = taskbar::taskbar_created_message();
        let state = Box::new(AppState::new(config, config_path, taskbar_msg));
        let state_ptr = Box::into_raw(state);
        let title = wide("sysmon-bar");
        let hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            PCWSTR(class_wide.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_CLIPSIBLINGS,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(hinstance),
            Some(state_ptr as *const _),
        ) {
            Ok(h) => h,
            Err(e) => {
                // 创建失败：清理状态并退出
                eprintln!("创建窗口失败：{e}");
                drop(Box::from_raw(state_ptr));
                return 1;
            }
        };

        // 初始尝试定位到任务栏
        {
            let app = &mut *state_ptr;
            app.metrics = app.collector.update();
            app.attach_taskbar(hwnd);
            app.relayout(hwnd);
        }
        SetTimer(Some(hwnd), TIMER_ID, (*state_ptr).config.general.refresh_ms, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        drop(Box::from_raw(state_ptr));
        msg.wParam.0 as i32
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_dpi(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

fn open_config_file(path: &std::path::Path) {
    let wide_path: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}

struct AppState {
    config: Config,
    config_path: PathBuf,
    collector: Collector,
    metrics: Metrics,
    theme: Theme,
    layout: Option<BarLayout>,
    gdi: Option<gdi::GdiResources>,
    dpi: u32,
    taskbar_msg: u32,
    taskbar: Option<HWND>,
    tray: Option<HWND>,
    attached: bool,
    last_attempt: Option<Instant>,
    last_place: Option<taskbar::PlaceKey>,
    /// 采样的任务栏背景色（`background = "auto"` 时使用）
    sampled_bg: Option<Rgb>,
}

impl AppState {
    fn new(config: Config, config_path: PathBuf, taskbar_msg: u32) -> Self {
        let theme = Theme::from_config(&config);
        Self {
            config,
            config_path,
            collector: Collector::new(),
            metrics: Metrics::default(),
            theme,
            layout: None,
            gdi: None,
            dpi: 96,
            taskbar_msg,
            taskbar: None,
            tray: None,
            attached: false,
            last_attempt: None,
            last_place: None,
            sampled_bg: None,
        }
    }

    fn reset_attachment(&mut self) {
        self.attached = false;
        self.taskbar = None;
        self.tray = None;
        self.last_place = None;
        self.sampled_bg = None;
    }

    /// 查找任务栏与托盘区，并采样任务栏背景色。
    fn attach_taskbar(&mut self, hwnd: HWND) {
        let Some(taskbar) = taskbar::find_taskbar() else {
            self.reset_attachment();
            return;
        };
        let Some(tray) = taskbar::find_tray_notify(taskbar) else {
            self.reset_attachment();
            return;
        };
        self.taskbar = Some(taskbar);
        self.tray = Some(tray);
        self.attached = true;
        self.last_place = None;
        self.last_attempt = Some(Instant::now());
        // 采样前先隐藏自身，避免采到自己的颜色
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        self.sampled_bg = taskbar::window_screen_rect(taskbar).and_then(|tb| {
            let tray_rc = taskbar::window_screen_rect(tray)?;
            let y = (tb.top + tb.bottom) / 2;
            let x = (tray_rc.left - 80).max(tb.left + 8);
            gdi::sample_screen_color(x, y)
        });
    }

    /// 当前实际使用的背景色。
    fn resolved_bg(&self) -> Rgb {
        if self.config.style.background.eq_ignore_ascii_case("auto") {
            self.sampled_bg.unwrap_or(self.theme.bg_fallback)
        } else {
            gdi::parse_bg_color(&self.config.style.background).unwrap_or(self.theme.bg_fallback)
        }
    }

    fn on_timer(&mut self, hwnd: HWND) {
        if !self.attached {
            // 节流重试（1 秒一次）
            let now = Instant::now();
            let can_try = self
                .last_attempt
                .map_or(true, |t| now.duration_since(t) >= Duration::from_secs(1));
            if can_try {
                self.attach_taskbar(hwnd);
                if self.attached {
                    self.metrics = self.collector.update();
                    self.relayout(hwnd);
                    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                }
            }
            return;
        }
        let Some(taskbar) = self.taskbar else {
            self.reset_attachment();
            return;
        };
        if taskbar::window_screen_rect(taskbar).is_none() {
            // 任务栏消失（可能 explorer 重启）
            self.reset_attachment();
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            return;
        }
        if !taskbar::taskbar_visible(taskbar) {
            // 自动隐藏：隐藏自身，但仍采集数据
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            self.metrics = self.collector.update();
            return;
        }
        if self.tray.and_then(taskbar::window_screen_rect).is_none() {
            match taskbar::find_tray_notify(taskbar) {
                Some(t) => {
                    self.tray = Some(t);
                    self.last_place = None;
                }
                None => {
                    self.reset_attachment();
                    return;
                }
            }
        }
        self.metrics = self.collector.update();
        self.relayout(hwnd);
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }

    /// 重新排版、调整缓冲尺寸并（必要时）重新定位。
    fn relayout(&mut self, hwnd: HWND) {
        let (Some(taskbar), Some(tray)) = (self.taskbar, self.tray) else {
            return;
        };
        if !taskbar::taskbar_visible(taskbar) {
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            return;
        }
        let Some(taskbar_rc) = taskbar::window_screen_rect(taskbar) else {
            return;
        };
        let bar_h = (taskbar_rc.bottom - taskbar_rc.top).max(16);
        let dpi = get_dpi(hwnd);
        self.dpi = dpi;
        let scale = dpi as f32 / 96.0;
        let mut gdi = self.gdi.take().unwrap_or_else(gdi::GdiResources::new);
        gdi.ensure_font(&self.config, dpi);
        let layout = {
            let mut measure = |text: &str| gdi.measure(text);
            layout::compute_layout(
                &self.config,
                &self.metrics,
                &self.theme,
                scale,
                bar_h as f32,
                &mut measure,
            )
        };
        let bar_w = (layout.width.ceil() as i32).max(8);
        gdi.ensure_buffer(bar_w, bar_h);
        self.gdi = Some(gdi);
        self.layout = Some(layout);
        let key = taskbar::compute_place_key(taskbar, tray, bar_w, bar_h, dpi);
        if let Some(k) = key {
            if self.last_place != Some(k) {
                if taskbar::place_bar(hwnd, &k) {
                    self.last_place = Some(k);
                } else {
                    self.reset_attachment();
                }
            } else {
                // 保持置顶，避免被重新激活的任务栏盖住
                let _ = taskbar::raise_bar(hwnd);
            }
        }
    }

    fn paint(&mut self, paint_dc: HDC) {
        let bg = self.resolved_bg();
        let (Some(layout), Some(gdi)) = (self.layout.as_ref(), self.gdi.as_mut()) else {
            return;
        };
        gdi.render(paint_dc, layout, &self.theme, bg);
    }

    fn on_taskbar_created(&mut self, hwnd: HWND) {
        self.reset_attachment();
        self.last_attempt = None;
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        self.attach_taskbar(hwnd);
        if self.attached {
            self.metrics = self.collector.update();
            self.relayout(hwnd);
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
    }

    fn on_menu(&mut self, hwnd: HWND) {
        if !self.attached {
            return;
        }
        let autostart = autostart::is_enabled();
        let Some(action) = menu::show_menu(hwnd, &self.config, autostart) else {
            return;
        };
        match action {
            MenuAction::ToggleAutostart => {
                if !autostart::set_enabled(!autostart) {
                    eprintln!("设置开机自启失败");
                }
            }
            MenuAction::OpenConfig => open_config_file(&self.config_path),
            MenuAction::Quit => unsafe { PostQuitMessage(0) },
            other => {
                if apply_config_action(&other, &mut self.config) == MenuOutcome::Changed {
                    self.config.normalize();
                    if let Err(e) = config::save(&self.config_path, &self.config) {
                        eprintln!("保存配置失败（{}）：{e}", self.config_path.display());
                    }
                    self.theme = Theme::from_config(&self.config);
                    self.last_place = None;
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_ID);
                        SetTimer(Some(hwnd), TIMER_ID, self.config.general.refresh_ms, None);
                    }
                    self.relayout(hwnd);
                    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                }
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = lparam.0 as *const CREATESTRUCTW;
            if !cs.is_null() {
                let ptr = (*cs).lpCreateParams as *mut AppState;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
        match msg {
            WM_CREATE => return LRESULT(0),
            WM_TIMER => {
                if !state_ptr.is_null() && wparam.0 == TIMER_ID {
                    (*state_ptr).on_timer(hwnd);
                    return LRESULT(0);
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !state_ptr.is_null() {
                    (*state_ptr).paint(hdc);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                if !state_ptr.is_null() {
                    (*state_ptr).on_menu(hwnd);
                    return LRESULT(0);
                }
            }
            WM_DPICHANGED => {
                if !state_ptr.is_null() {
                    (*state_ptr).dpi = get_dpi(hwnd);
                    (*state_ptr).last_place = None;
                    (*state_ptr).relayout(hwnd);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {
                if !state_ptr.is_null() {
                    let taskbar_msg = (*state_ptr).taskbar_msg;
                    if taskbar_msg != 0 && msg == taskbar_msg {
                        (*state_ptr).on_taskbar_created(hwnd);
                        return LRESULT(0);
                    }
                }
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
