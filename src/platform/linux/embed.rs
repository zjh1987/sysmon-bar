//! X11 面板检测、reparent 嵌入与 dock 回退。

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::config::{DockPosition, EmbedSide};

pub struct Atoms {
    pub wm_window_type: Atom,
    pub wm_window_type_panel: Atom,
    pub wm_window_type_dock: Atom,
    pub wm_strut: Atom,
    pub wm_strut_partial: Atom,
    pub wm_state: Atom,
    pub wm_state_skip_taskbar: Atom,
    pub wm_state_skip_pager: Atom,
    pub motif_wm_hints: Atom,
}

impl Atoms {
    pub fn intern(conn: &RustConnection) -> Result<Atoms, Box<dyn std::error::Error>> {
        let intern = |name: &[u8]| -> Result<Atom, Box<dyn std::error::Error>> {
            Ok(conn.intern_atom(false, name)?.reply()?.atom)
        };
        Ok(Atoms {
            wm_window_type: intern(b"_NET_WM_WINDOW_TYPE")?,
            wm_window_type_panel: intern(b"_NET_WM_WINDOW_TYPE_PANEL")?,
            wm_window_type_dock: intern(b"_NET_WM_WINDOW_TYPE_DOCK")?,
            wm_strut: intern(b"_NET_WM_STRUT")?,
            wm_strut_partial: intern(b"_NET_WM_STRUT_PARTIAL")?,
            wm_state: intern(b"_NET_WM_STATE")?,
            wm_state_skip_taskbar: intern(b"_NET_WM_STATE_SKIP_TASKBAR")?,
            wm_state_skip_pager: intern(b"_NET_WM_STATE_SKIP_PAGER")?,
            motif_wm_hints: intern(b"_MOTIF_WM_HINTS")?,
        })
    }
}

fn get_u32_list(conn: &RustConnection, win: Window, atom: Atom, ty: Atom) -> Vec<u32> {
    let Ok(cookie) = conn.get_property(false, win, atom, ty, 0, 1024) else {
        return Vec::new();
    };
    let Ok(reply) = cookie.reply() else {
        return Vec::new();
    };
    reply.value32().map(|it| it.collect()).unwrap_or_default()
}

/// 查找候选面板窗口：`_NET_WM_WINDOW_TYPE_PANEL` 或带非零 strut 的窗口，取面积最大者。
pub fn find_panel(conn: &RustConnection, root: Window, atoms: &Atoms) -> Option<Window> {
    let tree = conn.query_tree(root).ok()?.reply().ok()?;
    let mut best: Option<(Window, u32)> = None;
    for win in tree.children {
        let types = get_u32_list(conn, win, atoms.wm_window_type, AtomEnum::ATOM.into());
        let is_panel_type = types.contains(&atoms.wm_window_type_panel);
        let strut_partial = get_u32_list(conn, win, atoms.wm_strut_partial, AtomEnum::CARDINAL.into());
        let strut_legacy = get_u32_list(conn, win, atoms.wm_strut, AtomEnum::CARDINAL.into());
        let has_strut = strut_partial.iter().any(|&v| v > 0) || strut_legacy.iter().any(|&v| v > 0);
        if !(is_panel_type || has_strut) {
            continue;
        }
        let Ok(geo_cookie) = conn.get_geometry(win) else {
            continue;
        };
        let Ok(geo) = geo_cookie.reply() else {
            continue;
        };
        let area = geo.width as u32 * geo.height as u32;
        if area == 0 {
            continue;
        }
        if best.map_or(true, |(_, a)| area > a) {
            best = Some((win, area));
        }
    }
    best.map(|(w, _)| w)
}

/// 窗口在根窗口坐标系下的位置与大小（x, y, w, h）。
pub fn window_abs_rect(conn: &RustConnection, root: Window, win: Window) -> Option<(i16, i16, u16, u16)> {
    let geo = conn.get_geometry(win).ok()?.reply().ok()?;
    let trans = conn.translate_coordinates(win, root, 0, 0).ok()?.reply().ok()?;
    Some((trans.dst_x, trans.dst_y, geo.width, geo.height))
}

/// 创建监控条窗口（无边框）。
#[allow(clippy::too_many_arguments)]
pub fn create_bar_window(
    conn: &RustConnection,
    parent: Window,
    depth: u8,
    visual: Visualid,
    w: u16,
    h: u16,
    bg_pixel: u32,
    override_redirect: bool,
) -> Result<Window, Box<dyn std::error::Error>> {
    let win = conn.generate_id()?;
    let mut aux = CreateWindowAux::new()
        .background_pixel(bg_pixel)
        .event_mask(
            EventMask::EXPOSURE
                | EventMask::BUTTON_PRESS
                | EventMask::BUTTON_RELEASE
                | EventMask::STRUCTURE_NOTIFY,
        );
    if override_redirect {
        aux = aux.override_redirect(1);
    }
    conn.create_window(
        depth,
        win,
        parent,
        0,
        0,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &aux,
    )?;
    Ok(win)
}

/// 把窗口 reparent 进面板窗口并按 embed_side 定位。
#[allow(clippy::too_many_arguments)]
pub fn embed_into_panel(
    conn: &RustConnection,
    win: Window,
    panel: Window,
    panel_w: u16,
    panel_h: u16,
    bar_w: u16,
    bar_h: u16,
    side: EmbedSide,
) -> Result<(i16, i16), Box<dyn std::error::Error>> {
    let x = match side {
        EmbedSide::Right => (panel_w as i32 - bar_w as i32 - 4).max(0) as i16,
        EmbedSide::Left => 4,
    };
    let y = ((panel_h as i32 - bar_h as i32) / 2).max(0) as i16;
    conn.reparent_window(win, panel, x, y)?.check()?;
    conn.map_window(win)?.check()?;
    conn.flush()?;
    Ok((x, y))
}

/// 配置为 dock 模式（DOCK 窗口类型、无装饰、跳过任务栏、置顶、struts 贴边）。
#[allow(clippy::too_many_arguments)]
pub fn make_dock(
    conn: &RustConnection,
    win: Window,
    atoms: &Atoms,
    pos: DockPosition,
    screen_w: i32,
    screen_h: i32,
    bar_w: u16,
    height: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atoms.wm_window_type,
        AtomEnum::ATOM,
        &[atoms.wm_window_type_dock],
    )?;
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atoms.wm_state,
        AtomEnum::ATOM,
        &[atoms.wm_state_skip_taskbar, atoms.wm_state_skip_pager],
    )?;
    // _MOTIF_WM_HINTS: flags=2 (decorations), decorations=0 (无边框)
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atoms.motif_wm_hints,
        atoms.motif_wm_hints,
        &[2, 0, 0, 0, 0],
    )?;
    let h = height as u32;
    let sw = screen_w.max(1) as u32;
    let (y, strut, strut_partial) = match pos {
        DockPosition::Top => (
            0i32,
            [h, 0, 0, 0],
            [0, 0, h, 0, 0, 0, 0, 0, 0, sw.saturating_sub(1), 0, 0],
        ),
        DockPosition::Bottom => (
            (screen_h - height as i32).max(0),
            [0, 0, 0, h],
            [0, 0, 0, h, 0, 0, 0, 0, 0, 0, 0, sw.saturating_sub(1)],
        ),
    };
    conn.change_property32(PropMode::REPLACE, win, atoms.wm_strut, AtomEnum::CARDINAL, &strut)?;
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atoms.wm_strut_partial,
        AtomEnum::CARDINAL,
        &strut_partial,
    )?;
    conn.configure_window(
        win,
        &ConfigureWindowAux::new()
            .x(0)
            .y(y)
            .width(bar_w as u32)
            .height(height as u32),
    )?;
    conn.map_window(win)?.check()?;
    conn.flush()?;
    Ok(())
}

/// 订阅面板窗口的几何变化事件（用于跟随面板移动/缩放）。
pub fn watch_panel(conn: &RustConnection, panel: Window) {
    let _ = conn.change_window_attributes(
        panel,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
    );
    let _ = conn.flush();
}
