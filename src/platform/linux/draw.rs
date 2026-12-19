//! Linux 软件绘制：RGBA 缓冲、文本渲染、像素格式转换与 PutImage 呈现。

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

use crate::layout::BarLayout;
use crate::metrics::{Rgb, Theme};

use super::font::FontManager;

/// 新建 RGBA 缓冲并填充背景色。
pub fn new_buffer(width: u16, height: u16, bg: Rgb) -> Vec<u8> {
    let mut buf = vec![0u8; width as usize * height as usize * 4];
    for chunk in buf.chunks_exact_mut(4) {
        chunk[0] = bg.r;
        chunk[1] = bg.g;
        chunk[2] = bg.b;
        chunk[3] = 255;
    }
    buf
}

/// 在 RGBA 缓冲上填充一个纯色矩形（用于分隔线/边框）。
#[allow(clippy::too_many_arguments)]
pub fn fill_rect(
    buf: &mut [u8],
    buf_w: usize,
    buf_h: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: Rgb,
) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(buf_w as i32);
    let y1 = (y + h).min(buf_h as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            let idx = (py as usize * buf_w + px as usize) * 4;
            buf[idx] = color.r;
            buf[idx + 1] = color.g;
            buf[idx + 2] = color.b;
            buf[idx + 3] = 255;
        }
    }
}

/// 把 BarLayout 渲染进 RGBA 缓冲。
pub fn render_bar(
    buf: &mut [u8],
    buf_w: u16,
    buf_h: u16,
    layout: &BarLayout,
    theme: &Theme,
    font: &mut FontManager,
) {
    if buf_w == 0 || buf_h == 0 || layout.rows == 0 {
        return;
    }
    let rows = layout.rows as f32;
    let row_h = buf_h as f32 / rows;
    let text_h = font.ascent + font.descent;
    for cell in &layout.cells {
        let row_top = cell.row as f32 * row_h;
        let baseline = row_top + (row_h - text_h) / 2.0 + font.ascent;
        let w = buf_w as usize;
        let h = buf_h as usize;
        font.draw_text(buf, w, h, cell.label_x, baseline, &cell.label, theme.label);
        let color = theme.color_for(cell.severity);
        font.draw_text(buf, w, h, cell.value_x, baseline, &cell.value, color);
    }
}

/// RGBA → X11 ZPixmap 像素字节（32bpp: B,G,R,0；24bpp: B,G,R）。
pub fn to_x11_pixels(rgba: &[u8], bits_per_pixel: u8) -> Vec<u8> {
    match bits_per_pixel {
        24 => {
            let mut out = Vec::with_capacity(rgba.len() / 4 * 3);
            for px in rgba.chunks_exact(4) {
                out.push(px[2]);
                out.push(px[1]);
                out.push(px[0]);
            }
            out
        }
        // 32bpp（含 depth 24 的常见情况）按 BGRX 输出
        _ => {
            let mut out = Vec::with_capacity(rgba.len());
            for px in rgba.chunks_exact(4) {
                out.push(px[2]);
                out.push(px[1]);
                out.push(px[0]);
                out.push(0);
            }
            out
        }
    }
}

/// 用 PutImage 把缓冲呈现到窗口并 flush。
#[allow(clippy::too_many_arguments)]
pub fn present(
    conn: &impl Connection,
    win: Window,
    gc: Gcontext,
    rgba: &[u8],
    width: u16,
    height: u16,
    depth: u8,
    bits_per_pixel: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    let data = to_x11_pixels(rgba, bits_per_pixel);
    conn.put_image(
        ImageFormat::Z_PIXMAP,
        win,
        gc,
        width,
        height,
        0,
        0,
        0,
        depth,
        &data,
    )?;
    conn.flush()?;
    Ok(())
}
