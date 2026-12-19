//! GDI 双缓冲绘制：字体、文本测量、背景擦除与逐格绘制。

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

use crate::config::Config;
use crate::layout::BarLayout;
use crate::metrics::{Rgb, Theme};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 解析背景配置：`#RRGGBB` 或 `#AARRGGBB`（忽略 alpha）；其他返回 None。
fn parse_bg_color(s: &str) -> Option<Rgb> {
    let hex = s.trim().trim_start_matches('#');
    match hex.len() {
        6 => Rgb::parse_hex(hex),
        8 => Rgb::parse_hex(&hex[2..8]),
        _ => None,
    }
}

/// 调用 uxtheme!DrawThemeParentBackground 把父窗口（任务栏）背景画进内存 DC。
fn draw_theme_parent_background(hwnd: HWND, hdc: HDC, rect: &RECT) -> bool {
    type DrawFn = unsafe extern "system" fn(HWND, HDC, *const RECT) -> i32;
    unsafe {
        let Ok(uxtheme) = GetModuleHandleW(w!("uxtheme.dll")) else {
            return false;
        };
        let Some(proc) = GetProcAddress(uxtheme, windows::core::s!("DrawThemeParentBackground")) else {
            return false;
        };
        let f: DrawFn = std::mem::transmute(proc);
        f(hwnd, hdc, rect) >= 0
    }
}

pub struct GdiResources {
    font: HFONT,
    prev_font: Option<HGDIOBJ>,
    font_spec: Option<(String, u32, u32)>,
    font_px: f32,
    mem_dc: HDC,
    bitmap: HBITMAP,
    orig_bitmap: HGDIOBJ,
    width: i32,
    height: i32,
}

impl GdiResources {
    pub fn new() -> Self {
        unsafe {
            let mem_dc = CreateCompatibleDC(None);
            let screen_dc = GetDC(None);
            let bitmap = CreateCompatibleBitmap(screen_dc, 1, 1);
            let _ = ReleaseDC(None, screen_dc);
            let orig_bitmap = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
            Self {
                font: HFONT::default(),
                prev_font: None,
                font_spec: None,
                font_px: 13.0,
                mem_dc,
                bitmap,
                orig_bitmap,
                width: 1,
                height: 1,
            }
        }
    }

    /// 确保字体与配置/DPI 匹配，返回计算后的字体像素高度。
    pub fn ensure_font(&mut self, config: &Config, dpi: u32) -> f32 {
        let px = (config.style.font_size as f32 * dpi as f32 / 96.0).clamp(8.0, 96.0);
        let spec = (config.style.font_family.clone(), config.style.font_size, dpi);
        let changed = self.font_spec.as_ref() != Some(&spec) || self.font.0.is_null();
        if changed && self.mem_dc.0.is_null() == false {
            unsafe {
                let face = wide(&config.style.font_family);
                let new_font = CreateFontW(
                    -px.round() as i32,
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    0,
                    PCWSTR(face.as_ptr()),
                );
                if !new_font.0.is_null() {
                    let ret = SelectObject(self.mem_dc, HGDIOBJ(new_font.0));
                    if self.prev_font.is_none() {
                        // 首次选入：保存原 stock 字体句柄，退出时恢复
                        self.prev_font = Some(ret);
                    } else if !self.font.0.is_null() {
                        // 非首次：ret 是我们的旧字体，直接删除
                        let _ = DeleteObject(ret);
                    }
                    self.font = new_font;
                    self.font_px = px;
                    self.font_spec = Some(spec);
                }
            }
        }
        self.font_px
    }

    /// 确保内存位图尺寸匹配。
    pub fn ensure_buffer(&mut self, width: i32, height: i32) {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height && !self.bitmap.0.is_null() {
            return;
        }
        unsafe {
            let screen_dc = GetDC(None);
            let new_bmp = CreateCompatibleBitmap(screen_dc, width, height);
            let _ = ReleaseDC(None, screen_dc);
            if new_bmp.0.is_null() || self.mem_dc.0.is_null() {
                return;
            }
            let _ = SelectObject(self.mem_dc, HGDIOBJ(new_bmp.0));
            if !self.bitmap.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            self.bitmap = new_bmp;
            self.width = width;
            self.height = height;
        }
    }

    /// 用当前字体测量文本像素宽度。
    pub fn measure(&mut self, text: &str) -> f32 {
        let chars: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let _ = GetTextExtentPoint32W(self.mem_dc, &chars, &mut size);
        }
        size.cx as f32
    }

    /// 绘制到内存缓冲并 BitBlt 到目标 DC。
    pub fn render(
        &mut self,
        paint_dc: HDC,
        layout: &BarLayout,
        theme: &Theme,
        config: &Config,
        hwnd: HWND,
    ) {
        if self.width <= 1 || self.height <= 1 || self.mem_dc.0.is_null() {
            return;
        }
        unsafe {
            let full = RECT {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            };
            let bg = if config.style.background.eq_ignore_ascii_case("auto") {
                if draw_theme_parent_background(hwnd, self.mem_dc, &full) {
                    None
                } else {
                    Some(theme.bg_fallback)
                }
            } else {
                Some(parse_bg_color(&config.style.background).unwrap_or(theme.bg_fallback))
            };
            if let Some(color) = bg {
                let brush = CreateSolidBrush(COLORREF(color.to_colorref()));
                let _ = FillRect(self.mem_dc, &full, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            let _ = SetBkMode(self.mem_dc, TRANSPARENT);
            let rows = layout.rows.max(1) as i32;
            let row_h = (self.height / rows).max(1);
            let fmt = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_LEFT;
            for cell in &layout.cells {
                let row_top = cell.row as i32 * row_h;
                let _ = SetTextColor(self.mem_dc, COLORREF(theme.label.to_colorref()));
                draw_text_at(
                    self.mem_dc,
                    &cell.label,
                    cell.label_x.round() as i32,
                    row_top,
                    row_h,
                    self.width,
                    fmt,
                );
                let value_color = theme.color_for(cell.severity);
                let _ = SetTextColor(self.mem_dc, COLORREF(value_color.to_colorref()));
                draw_text_at(
                    self.mem_dc,
                    &cell.value,
                    cell.value_x.round() as i32,
                    row_top,
                    row_h,
                    self.width,
                    fmt,
                );
            }
            let _ = BitBlt(
                paint_dc,
                0,
                0,
                self.width,
                self.height,
                Some(self.mem_dc),
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

unsafe fn draw_text_at(
    hdc: HDC,
    text: &str,
    x: i32,
    top: i32,
    row_h: i32,
    right: i32,
    fmt: DRAW_TEXT_FORMAT,
) {
    if text.is_empty() {
        return;
    }
    let mut chars: Vec<u16> = text.encode_utf16().collect();
    let mut rc = RECT {
        left: x,
        top,
        right,
        bottom: top + row_h,
    };
    unsafe {
        let _ = DrawTextW(hdc, &mut chars, &mut rc, fmt);
    }
}

impl Drop for GdiResources {
    fn drop(&mut self) {
        unsafe {
            if !self.orig_bitmap.0.is_null() && !self.mem_dc.0.is_null() {
                let _ = SelectObject(self.mem_dc, self.orig_bitmap);
            }
            if let Some(pf) = self.prev_font {
                if !pf.0.is_null() && !self.mem_dc.0.is_null() {
                    let _ = SelectObject(self.mem_dc, pf);
                }
            }
            if !self.font.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.font.0));
            }
            if !self.bitmap.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            if !self.mem_dc.0.is_null() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}
