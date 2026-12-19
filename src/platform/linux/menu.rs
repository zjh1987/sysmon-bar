//! Linux 自绘右键弹出菜单（override-redirect 窗口 + 指针抓取）。

use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

use crate::config::Config;
use crate::menu::{build_menu, MenuAction, MenuEntry, MenuItemKind};
use crate::metrics::Rgb;

use super::draw;
use super::embed;
use super::font::FontManager;

const MENU_BG: Rgb = Rgb::new(0x20, 0x20, 0x20);
const MENU_BORDER: Rgb = Rgb::new(0x3A, 0x3A, 0x3A);
const MENU_TEXT: Rgb = Rgb::new(0xE6, 0xE6, 0xE6);
const MENU_ACCENT: Rgb = Rgb::new(0x3D, 0xDC, 0x84);
const ITEM_MIN_H: f32 = 22.0;

#[derive(Debug, Clone)]
pub struct MenuRow {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub entry: MenuEntry,
}

pub struct MenuWindow {
    pub win: Window,
    pub gc: Gcontext,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub rows: Vec<MenuRow>,
    pub opened_at: Instant,
}

#[derive(Debug, Clone)]
pub enum MenuHit {
    Action(MenuAction),
    Separator,
    Outside,
}

impl MenuWindow {
    /// 以根窗口坐标做命中检测。
    pub fn hit_test(&self, root_x: i16, root_y: i16) -> MenuHit {
        if root_x < self.x
            || root_y < self.y
            || root_x >= self.x + self.width as i16
            || root_y >= self.y + self.height as i16
        {
            return MenuHit::Outside;
        }
        let lx = (root_x - self.x) as i32;
        let ly = (root_y - self.y) as i32;
        for row in &self.rows {
            if lx >= row.x && lx < row.x + row.w && ly >= row.y && ly < row.y + row.h {
                return match &row.entry {
                    MenuEntry::Item(it) => MenuHit::Action(it.action.clone()),
                    MenuEntry::Separator => MenuHit::Separator,
                };
            }
        }
        MenuHit::Separator
    }

    /// 菜单刚打开时忽略点击，避免吞掉打开它的那一下点击。
    pub fn just_opened(&self) -> bool {
        self.opened_at.elapsed() < Duration::from_millis(120)
    }
}

/// 打开右键菜单，返回菜窗口句柄与布局数据（调用方负责在点击后调用 `close_menu`）。
#[allow(clippy::too_many_arguments)]
pub fn open_menu(
    conn: &RustConnection,
    root: Window,
    depth: u8,
    visual: Visualid,
    bpp: u8,
    cursor_x: i16,
    cursor_y: i16,
    screen_w: u16,
    screen_h: u16,
    config: &Config,
    autostart: bool,
    font: &mut FontManager,
) -> Result<MenuWindow, Box<dyn std::error::Error>> {
    let entries = build_menu(config, autostart);
    let item_h = (font.px * 1.75).round().max(ITEM_MIN_H) as i32;
    let sep_h = (font.px * 0.55).round().max(6.0) as i32;
    let pad_y = 5i32;
    let pad_x = 10.0f32;
    let indent = 20.0f32;

    let mut max_text_w = 0.0f32;
    for entry in &entries {
        if let MenuEntry::Item(it) = entry {
            max_text_w = max_text_w.max(font.measure(&it.label));
        }
    }
    let width = (indent + max_text_w + pad_x * 2.0).ceil().max(150.0) as u16;

    let mut y_cursor = pad_y;
    let mut rows: Vec<MenuRow> = Vec::new();
    for entry in entries {
        let h = match &entry {
            MenuEntry::Separator => sep_h,
            MenuEntry::Item(_) => item_h,
        };
        rows.push(MenuRow {
            x: 0,
            y: y_cursor,
            w: width as i32,
            h,
            entry,
        });
        y_cursor += h;
    }
    let height = (y_cursor + pad_y) as u16;

    let mut x = cursor_x;
    let mut y = cursor_y;
    if x as i32 + width as i32 > screen_w as i32 - 2 {
        x = (screen_w as i32 - width as i32 - 2).max(2) as i16;
    }
    if y as i32 + height as i32 > screen_h as i32 - 2 {
        y = (cursor_y as i32 - height as i32).max(2) as i16;
    }

    let bg_pixel = ((MENU_BG.r as u32) << 16) | ((MENU_BG.g as u32) << 8) | MENU_BG.b as u32;
    let win = embed::create_bar_window(conn, root, depth, visual, width, height, bg_pixel, true)?;
    let gc = conn.generate_id()?;
    conn.create_gc(gc, win, &CreateGCAux::new())?;

    let mut buf = draw::new_buffer(width, height, MENU_BG);
    let w = width as usize;
    let h = height as usize;
    let bw = width as i32;
    let bh = height as i32;
    // 1px 边框
    draw::fill_rect(&mut buf, w, h, 0, 0, bw, 1, MENU_BORDER);
    draw::fill_rect(&mut buf, w, h, 0, bh - 1, bw, 1, MENU_BORDER);
    draw::fill_rect(&mut buf, w, h, 0, 0, 1, bh, MENU_BORDER);
    draw::fill_rect(&mut buf, w, h, bw - 1, 0, 1, bh, MENU_BORDER);

    let text_h = font.ascent + font.descent;
    for row in &rows {
        match &row.entry {
            MenuEntry::Item(it) => {
                let baseline = row.y as f32 + (row.h as f32 - text_h) / 2.0 + font.ascent;
                let (marker, marker_color) = match it.kind {
                    MenuItemKind::Checkbox(true) => ("✓", MENU_ACCENT),
                    MenuItemKind::Radio(true) => ("●", MENU_ACCENT),
                    _ => ("", MENU_TEXT),
                };
                if !marker.is_empty() {
                    font.draw_text(&mut buf, w, h, pad_x, baseline, marker, marker_color);
                }
                font.draw_text(&mut buf, w, h, pad_x + indent, baseline, &it.label, MENU_TEXT);
            }
            MenuEntry::Separator => {
                let ly = row.y + row.h / 2;
                draw::fill_rect(
                    &mut buf,
                    w,
                    h,
                    pad_x as i32,
                    ly,
                    bw - 2 * pad_x as i32,
                    1,
                    MENU_BORDER,
                );
            }
        }
    }
    draw::present(conn, win, gc, &buf, width, height, depth, bpp)?;

    conn.configure_window(win, &ConfigureWindowAux::new().x(x as i32).y(y as i32))?;
    conn.map_window(win)?;
    conn.flush()?;
    // 抓取指针：菜单打开期间所有点击都发送到菜单窗口
    let _ = conn
        .grab_pointer(
            false,
            win,
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        )?
        .reply();

    Ok(MenuWindow {
        win,
        gc,
        x,
        y,
        width,
        height,
        rows,
        opened_at: Instant::now(),
    })
}

/// 关闭菜单窗口并释放指针抓取。
pub fn close_menu(conn: &RustConnection, menu: MenuWindow) {
    let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME);
    let _ = conn.destroy_window(menu.win);
    let _ = conn.free_gc(menu.gc);
    let _ = conn.flush();
}
