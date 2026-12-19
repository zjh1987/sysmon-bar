//! Linux `/sys/class/hwmon` 温度与 AMD GPU 使用率采集。

use std::path::{Path, PathBuf};

use crate::collector::parse::{self, HwmonChip};

pub struct Hwmon {
    root: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct HwmonReading {
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub gpu_usage: Option<f32>,
    pub disk_temp: Option<f32>,
}

impl Hwmon {
    pub fn new() -> Self {
        Self {
            root: PathBuf::from("/sys/class/hwmon"),
        }
    }

    pub fn read(&self) -> HwmonReading {
        let chips = read_chips(&self.root);
        HwmonReading {
            cpu_temp: parse::cpu_temp_from_chips(&chips),
            gpu_temp: parse::gpu_temp_from_chips(&chips),
            gpu_usage: parse::gpu_usage_from_chips(&chips),
            disk_temp: parse::disk_temp_from_chips(&chips),
        }
    }
}

/// 读取 hwmon 根目录下所有芯片（按目录名排序保证稳定）。
pub fn read_chips(root: &Path) -> Vec<HwmonChip> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|d| parse::parse_hwmon_dir(d))
        .collect()
}
