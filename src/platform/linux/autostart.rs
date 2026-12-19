//! Linux 开机自启：XDG autostart `.desktop` 读写。

use std::fs;
use std::path::PathBuf;

fn autostart_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("autostart").join("sysmon-bar.desktop"));
        }
    }
    let home = std::env::var("HOME").ok()?;
    if home.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("autostart")
            .join("sysmon-bar.desktop"),
    )
}

/// autostart 文件是否存在。
pub fn is_enabled() -> bool {
    autostart_path().map(|p| p.exists()).unwrap_or(false)
}

/// 写入或删除 autostart 文件；成功返回 true。
pub fn set_enabled(enabled: bool) -> bool {
    let Some(path) = autostart_path() else {
        return false;
    };
    if enabled {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=sysmon-bar\nComment=Lightweight system monitor bar\nExec={}\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
            exe.display()
        );
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        fs::write(&path, content).is_ok()
    } else {
        match fs::remove_file(&path) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }
}
