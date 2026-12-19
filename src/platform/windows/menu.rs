//! Windows 原生右键菜单（TrackPopupMenuEx）。

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::config::Config;
use crate::menu::{build_menu, MenuAction, MenuEntry, MenuItemKind};

/// 构建并弹出右键菜单，返回用户选中的动作（None = 取消）。
pub fn show_menu(hwnd: HWND, config: &Config, autostart: bool) -> Option<MenuAction> {
    unsafe {
        let hmenu = CreatePopupMenu().ok()?;
        let mut actions: Vec<MenuAction> = Vec::new();
        for entry in build_menu(config, autostart) {
            match entry {
                MenuEntry::Separator => {
                    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                MenuEntry::Item(it) => {
                    let mut flags = MF_STRING;
                    match it.kind {
                        MenuItemKind::Checkbox(true) | MenuItemKind::Radio(true) => {
                            flags |= MF_CHECKED;
                        }
                        _ => {}
                    }
                    let wide: Vec<u16> = it.label.encode_utf16().chain(std::iter::once(0)).collect();
                    actions.push(it.action);
                    let id = actions.len();
                    let _ = AppendMenuW(hmenu, flags, id, PCWSTR(wide.as_ptr()));
                }
            }
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let flags = TPM_RETURNCMD.0 | TPM_RIGHTBUTTON.0 | TPM_NONOTIFY.0;
        let ret = TrackPopupMenuEx(hmenu, flags, pt.x, pt.y, hwnd, None);
        let _ = DestroyMenu(hmenu);
        let cmd = ret.0 as usize;
        if cmd >= 1 && cmd <= actions.len() {
            Some(actions[cmd - 1].clone())
        } else {
            None
        }
    }
}
