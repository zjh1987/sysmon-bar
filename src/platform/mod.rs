//! 平台入口分发。

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub fn run(config: crate::config::Config, config_path: std::path::PathBuf) -> i32 {
    #[cfg(windows)]
    {
        windows::run(config, config_path)
    }
    #[cfg(target_os = "linux")]
    {
        linux::run(config, config_path)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (config, config_path);
        eprintln!("sysmon-bar 暂不支持当前操作系统");
        1
    }
}
