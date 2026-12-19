//! Linux（X11）平台层：面板嵌入/dock、软件渲染、自绘菜单与主循环。

mod autostart;
mod draw;
mod embed;
mod font;
mod menu;

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use crate::collector::Collector;
use crate::config::{self, Config, DockPosition, EmbedSide, LayoutMode};
use crate::layout::{self, BarLayout};
use crate::menu::{apply_config_action, MenuAction, MenuOutcome};
use crate::metrics::{Metrics, Rgb, Theme};

use embed::Atoms;
use font::FontManager;
use menu::{MenuHit, MenuWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Embedded {
        panel: Window,
        panel_w: u16,
        panel_h: u16,
    },
    Dock,
}

fn dock_height(config: &Config, font: &FontManager) -> u16 {
    let n = config.items.enabled_ids().len();
    let two_rows = config.general.layout == LayoutMode::TwoRows && n >= 2;
    let rows = if two_rows { 2.0 } else { 1.0 };
    ((font.px * 1.35 * rows) + 8.0).ceil() as u16
}

fn resolve_bg(config: &Config, theme: &Theme) -> Rgb {
    if config.style.background.eq_ignore_ascii_case("auto") {
        theme.bg_fallback
    } else {
        Rgb::parse_hex(&config.style.background).unwrap_or(theme.bg_fallback)
    }
}

fn rgb_to_pixel(c: Rgb) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32
}

fn compute_layout(
    config: &Config,
    metrics: &Metrics,
    theme: &Theme,
    font: &mut FontManager,
    height: f32,
) -> BarLayout {
    let mut measure = |text: &str| font.measure(text);
    layout::compute_layout(config, metrics, theme, 1.0, height, &mut measure)
}

#[allow(clippy::too_many_arguments)]
fn create_dock_window(
    conn: &RustConnection,
    root: Window,
    depth: u8,
    visual: Visualid,
    atoms: &Atoms,
    config: &Config,
    bar_w: u16,
    bar_h: u16,
    bg: Rgb,
    screen_w: u16,
    screen_h: u16,
) -> Result<(Window, Gcontext), String> {
    let win = embed::create_bar_window(
        conn,
        root,
        depth,
        visual,
        bar_w,
        bar_h,
        rgb_to_pixel(bg),
        true,
    )
    .map_err(|e| e.to_string())?;
    let gc = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_gc(gc, win, &CreateGCAux::new())
        .map_err(|e| e.to_string())?;
    embed::make_dock(
        conn,
        win,
        atoms,
        config.linux.dock_position,
        screen_w as i32,
        screen_h as i32,
        bar_w,
        bar_h,
    )
    .map_err(|e| e.to_string())?;
    Ok((win, gc))
}

pub fn run(config: Config, config_path: PathBuf) -> i32 {
    let (conn, screen_num) = match x11rb::connect(None) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("无法连接 X11 显示（{e}）。Linux 版需要 X11 或 XWayland 会话，纯 Wayland 环境暂不支持。");
            return 2;
        }
    };
    let setup = conn.setup();
    let screen = &setup.roots[screen_num];
    let root = screen.root;
    let depth = screen.root_depth;
    let visual = screen.root_visual;
    let screen_w = screen.width_in_pixels;
    let screen_h = screen.height_in_pixels;
    let bpp = setup
        .pixmap_formats
        .iter()
        .find(|f| f.depth == depth)
        .map(|f| f.bits_per_pixel)
        .unwrap_or(32);

    let font_px = config.style.font_size as f32;
    let mut font = match FontManager::load(&config.linux.font_path, font_px) {
        Ok(f) => f,
        Err(msg) => {
            eprintln!("{msg}");
            return 2;
        }
    };
    let atoms = match Atoms::intern(&conn) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("X11 atoms 初始化失败：{e}");
            return 2;
        }
    };

    let mut collector = Collector::new();
    let metrics = collector.update();
    let theme = Theme::from_config(&config);
    let bg = resolve_bg(&config, &theme);

    // 1. 选择显示模式：有面板则尝试嵌入，否则 dock
    let panel_opt = embed::find_panel(&conn, root, &atoms)
        .and_then(|p| embed::window_abs_rect(&conn, root, p).map(|(_x, _y, w, h)| (p, w, h)));
    let mut mode = match panel_opt {
        Some((p, pw, ph)) if ph >= 16 => Mode::Embedded {
            panel: p,
            panel_w: pw,
            panel_h: ph,
        },
        _ => Mode::Dock,
    };
    let mut bar_h = match mode {
        Mode::Embedded { panel_h, .. } => panel_h,
        Mode::Dock => dock_height(&config, &font),
    };
    let layout = compute_layout(&config, &metrics, &theme, &mut font, bar_h as f32);
    let mut bar_w = (layout.width.ceil() as u16).max(8);

    let (win, gc) = match mode {
        Mode::Embedded {
            panel,
            panel_w,
            panel_h,
        } => {
            let mut embedded: Option<(Window, Gcontext)> = None;
            if let Ok(w) =
                embed::create_bar_window(&conn, root, depth, visual, bar_w, bar_h, rgb_to_pixel(bg), false)
            {
                if let Ok(gc_id) = conn.generate_id() {
                    if conn.create_gc(gc_id, w, &CreateGCAux::new()).is_ok() {
                        match embed::embed_into_panel(
                            &conn,
                            w,
                            panel,
                            panel_w,
                            panel_h,
                            bar_w,
                            bar_h,
                            config.linux.embed_side,
                        ) {
                            Ok(_) => embedded = Some((w, gc_id)),
                            Err(e) => {
                                eprintln!("嵌入面板失败（{e}），回退为 dock 贴边条");
                                let _ = conn.destroy_window(w);
                                let _ = conn.free_gc(gc_id);
                            }
                        }
                    } else {
                        let _ = conn.destroy_window(w);
                    }
                } else {
                    let _ = conn.destroy_window(w);
                }
            }
            match embedded {
                Some(pair) => {
                    embed::watch_panel(&conn, panel);
                    pair
                }
                None => {
                    mode = Mode::Dock;
                    bar_h = dock_height(&config, &font);
                    let l = compute_layout(&config, &metrics, &theme, &mut font, bar_h as f32);
                    bar_w = (l.width.ceil() as u16).max(8);
                    match create_dock_window(
                        &conn, root, depth, visual, &atoms, &config, bar_w, bar_h, bg, screen_w,
                        screen_h,
                    ) {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("创建 dock 窗口失败：{e}");
                            return 2;
                        }
                    }
                }
            }
        }
        Mode::Dock => match create_dock_window(
            &conn, root, depth, visual, &atoms, &config, bar_w, bar_h, bg, screen_w, screen_h,
        ) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("创建 dock 窗口失败：{e}");
                return 2;
            }
        },
    };

    let layout = compute_layout(&config, &metrics, &theme, &mut font, bar_h as f32);
    let mut app = LinuxApp {
        conn,
        root,
        depth,
        visual,
        bpp,
        screen_w,
        screen_h,
        win,
        gc,
        mode,
        config,
        config_path,
        collector,
        metrics,
        theme,
        font,
        bg,
        layout,
        width: bar_w,
        height: bar_h,
        menu: None,
        next_refresh: Instant::now(),
    };
    app.paint();
    loop {
        if app.poll_events() {
            break;
        }
        if Instant::now() >= app.next_refresh {
            app.refresh();
            app.next_refresh =
                Instant::now() + Duration::from_millis(app.config.general.refresh_ms as u64);
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    app.shutdown();
    0
}

struct LinuxApp {
    conn: RustConnection,
    root: Window,
    depth: u8,
    visual: Visualid,
    bpp: u8,
    screen_w: u16,
    screen_h: u16,
    win: Window,
    gc: Gcontext,
    mode: Mode,
    config: Config,
    config_path: PathBuf,
    collector: Collector,
    metrics: Metrics,
    theme: Theme,
    font: FontManager,
    bg: Rgb,
    layout: BarLayout,
    width: u16,
    height: u16,
    menu: Option<MenuWindow>,
    next_refresh: Instant,
}

impl LinuxApp {
    fn paint(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let mut buf = draw::new_buffer(self.width, self.height, self.bg);
        draw::render_bar(
            &mut buf,
            self.width,
            self.height,
            &self.layout,
            &self.theme,
            &mut self.font,
        );
        if let Err(e) = draw::present(
            &self.conn,
            self.win,
            self.gc,
            &buf,
            self.width,
            self.height,
            self.depth,
            self.bpp,
        ) {
            eprintln!("绘制失败：{e}");
        }
    }

    fn refresh(&mut self) {
        self.metrics = self.collector.update();
        let layout = compute_layout(
            &self.config,
            &self.metrics,
            &self.theme,
            &mut self.font,
            self.height as f32,
        );
        let new_w = (layout.width.ceil() as u16).max(8);
        self.layout = layout;
        if new_w != self.width {
            self.width = new_w;
            self.apply_geometry();
        }
        self.paint();
    }

    fn apply_geometry(&mut self) {
        let (x, y) = match self.mode {
            Mode::Embedded {
                panel_w, panel_h, ..
            } => {
                let x = match self.config.linux.embed_side {
                    EmbedSide::Right => (panel_w as i32 - self.width as i32 - 4).max(0),
                    EmbedSide::Left => 4,
                };
                let y = ((panel_h as i32 - self.height as i32) / 2).max(0);
                (x, y)
            }
            Mode::Dock => {
                let y = match self.config.linux.dock_position {
                    DockPosition::Top => 0,
                    DockPosition::Bottom => (self.screen_h as i32 - self.height as i32).max(0),
                };
                (0, y)
            }
        };
        let _ = self.conn.configure_window(
            self.win,
            &ConfigureWindowAux::new()
                .x(x)
                .y(y)
                .width(self.width as u32)
                .height(self.height as u32),
        );
        let _ = self.conn.flush();
    }

    fn poll_events(&mut self) -> bool {
        loop {
            match self.conn.poll_for_event() {
                Ok(Some(ev)) => match ev {
                    Event::Expose(e) => {
                        if e.window == self.win {
                            self.paint();
                        }
                    }
                    Event::ButtonPress(e) => {
                        if self.on_pointer_press(&e) {
                            return true;
                        }
                    }
                    Event::ConfigureNotify(e) => {
                        if let Mode::Embedded { panel, .. } = self.mode {
                            if e.window == panel && e.width >= 16 && e.height >= 16 {
                                if e.height != self.height {
                                    self.height = e.height;
                                    let layout = compute_layout(
                                        &self.config,
                                        &self.metrics,
                                        &self.theme,
                                        &mut self.font,
                                        self.height as f32,
                                    );
                                    self.width = (layout.width.ceil() as u16).max(8);
                                    self.layout = layout;
                                }
                                self.mode = Mode::Embedded {
                                    panel,
                                    panel_w: e.width,
                                    panel_h: e.height,
                                };
                                self.apply_geometry();
                                self.paint();
                            }
                        }
                    }
                    Event::DestroyNotify(e) => {
                        if e.window == self.win {
                            return true;
                        }
                    }
                    _ => {}
                },
                Ok(None) => break,
                Err(_) => break,
            }
        }
        false
    }

    fn on_pointer_press(&mut self, ev: &ButtonPressEvent) -> bool {
        if self.menu.is_some() {
            let Some(m) = self.menu.as_ref() else {
                return false;
            };
            if ev.event != m.win || m.just_opened() {
                return false;
            }
            if ev.detail != 1 {
                self.close_menu();
                return false;
            }
            let hit = m.hit_test(ev.root_x, ev.root_y);
            self.close_menu();
            if let MenuHit::Action(action) = hit {
                return self.handle_action(action);
            }
            return false;
        }
        if ev.event == self.win && ev.detail == 3 {
            self.open_menu(ev.root_x, ev.root_y);
        }
        false
    }

    fn open_menu(&mut self, x: i16, y: i16) {
        let autostart_enabled = autostart::is_enabled();
        match menu::open_menu(
            &self.conn,
            self.root,
            self.depth,
            self.visual,
            self.bpp,
            x,
            y,
            self.screen_w,
            self.screen_h,
            &self.config,
            autostart_enabled,
            &mut self.font,
        ) {
            Ok(m) => self.menu = Some(m),
            Err(e) => eprintln!("打开菜单失败：{e}"),
        }
    }

    fn close_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            menu::close_menu(&self.conn, m);
        }
    }

    /// 处理菜单动作；返回 true 表示退出程序。
    fn handle_action(&mut self, action: MenuAction) -> bool {
        match action {
            MenuAction::ToggleAutostart => {
                let next = !autostart::is_enabled();
                if !autostart::set_enabled(next) {
                    eprintln!("设置开机自启失败");
                }
                false
            }
            MenuAction::OpenConfig => {
                let _ = Command::new("xdg-open").arg(&self.config_path).spawn();
                false
            }
            MenuAction::Quit => true,
            other => {
                if apply_config_action(&other, &mut self.config) == MenuOutcome::Changed {
                    self.config.normalize();
                    if let Err(e) = config::save(&self.config_path, &self.config) {
                        eprintln!("保存配置失败（{}）：{e}", self.config_path.display());
                    }
                    self.theme = Theme::from_config(&self.config);
                    self.bg = resolve_bg(&self.config, &self.theme);
                    self.next_refresh = Instant::now();
                }
                false
            }
        }
    }

    fn shutdown(&mut self) {
        self.close_menu();
        let _ = self.conn.destroy_window(self.win);
        let _ = self.conn.free_gc(self.gc);
        let _ = self.conn.flush();
    }
}
