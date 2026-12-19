//! 平台入口（占位，后续任务实现 Windows / Linux 平台层）。

pub fn run(_config: crate::config::Config, _config_path: std::path::PathBuf) -> i32 {
    eprintln!("平台层尚未实现");
    1
}
