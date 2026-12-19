//! 配置结构与 TOML 读写。首次运行生成默认配置，损坏配置自动备份并回退默认值。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::metrics::MetricId;

pub const APP_DIR: &str = "sysmon-bar";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub style: StyleConfig,
    pub items: ItemsConfig,
    pub linux: LinuxConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            style: StyleConfig::default(),
            items: ItemsConfig::default(),
            linux: LinuxConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneralConfig {
    pub refresh_ms: u32,
    pub layout: LayoutMode,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            refresh_ms: 1000,
            layout: LayoutMode::TwoRows,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    OneRow,
    TwoRows,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StyleConfig {
    pub theme: ThemeName,
    pub font_family: String,
    pub font_size: u32,
    pub background: String,
    pub label_color: String,
    pub value_color: String,
    pub warn_color: String,
    pub crit_color: String,
    pub warn_percent: f32,
    pub crit_percent: f32,
    pub temp_warn: f32,
    pub temp_crit: f32,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            theme: ThemeName::Light,
            font_family: "Microsoft YaHei UI".to_string(),
            font_size: 13,
            background: "auto".to_string(),
            label_color: String::new(),
            value_color: String::new(),
            warn_color: String::new(),
            crit_color: String::new(),
            warn_percent: 80.0,
            crit_percent: 90.0,
            temp_warn: 75.0,
            temp_crit: 85.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeName {
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ItemsConfig {
    pub cpu_usage: bool,
    pub cpu_freq: bool,
    pub gpu_usage: bool,
    pub gpu_temp: bool,
    pub mem_usage: bool,
    pub net_up: bool,
    pub net_down: bool,
    pub cpu_temp: bool,
    pub disk_temp: bool,
    pub order: Vec<String>,
}

impl Default for ItemsConfig {
    fn default() -> Self {
        Self {
            cpu_usage: true,
            cpu_freq: true,
            gpu_usage: true,
            gpu_temp: true,
            mem_usage: true,
            net_up: true,
            net_down: true,
            cpu_temp: false,
            disk_temp: true,
            order: MetricId::ALL.iter().map(|id| id.key().to_string()).collect(),
        }
    }
}

impl ItemsConfig {
    pub fn is_enabled(&self, id: MetricId) -> bool {
        match id {
            MetricId::CpuUsage => self.cpu_usage,
            MetricId::GpuUsage => self.gpu_usage,
            MetricId::MemUsage => self.mem_usage,
            MetricId::NetUp => self.net_up,
            MetricId::CpuFreq => self.cpu_freq,
            MetricId::GpuTemp => self.gpu_temp,
            MetricId::DiskTemp => self.disk_temp,
            MetricId::NetDown => self.net_down,
            MetricId::CpuTemp => self.cpu_temp,
        }
    }

    /// 修改启用开关；至少保留 1 项启用，拒绝时返回 false 且不修改。
    pub fn set_enabled(&mut self, id: MetricId, enabled: bool) -> bool {
        if !enabled && self.is_enabled(id) && self.enabled_ids().len() <= 1 {
            return false;
        }
        match id {
            MetricId::CpuUsage => self.cpu_usage = enabled,
            MetricId::GpuUsage => self.gpu_usage = enabled,
            MetricId::MemUsage => self.mem_usage = enabled,
            MetricId::NetUp => self.net_up = enabled,
            MetricId::CpuFreq => self.cpu_freq = enabled,
            MetricId::GpuTemp => self.gpu_temp = enabled,
            MetricId::DiskTemp => self.disk_temp = enabled,
            MetricId::NetDown => self.net_down = enabled,
            MetricId::CpuTemp => self.cpu_temp = enabled,
        }
        true
    }

    /// 按归一化顺序返回启用的指标列表。
    pub fn enabled_ids(&self) -> Vec<MetricId> {
        self.normalized_order()
            .into_iter()
            .filter(|id| self.is_enabled(*id))
            .collect()
    }

    /// 过滤未知/重复 key，并按 `MetricId::ALL` 补齐缺失项。
    pub fn normalized_order(&self) -> Vec<MetricId> {
        let mut out: Vec<MetricId> = Vec::with_capacity(MetricId::ALL.len());
        for key in &self.order {
            if let Some(id) = MetricId::from_key(key) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        for id in MetricId::ALL {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LinuxConfig {
    pub embed_side: EmbedSide,
    pub dock_position: DockPosition,
    pub font_path: String,
}

impl Default for LinuxConfig {
    fn default() -> Self {
        Self {
            embed_side: EmbedSide::Right,
            dock_position: DockPosition::Top,
            font_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EmbedSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    Top,
    Bottom,
}

impl Config {
    /// 钳制非法数值并把 order 归一化。
    pub fn normalize(&mut self) {
        self.general.refresh_ms = self.general.refresh_ms.clamp(200, 10_000);
        self.style.font_size = self.style.font_size.clamp(8, 48);
        self.style.warn_percent = self.style.warn_percent.clamp(0.0, 100.0);
        self.style.crit_percent = self
            .style
            .crit_percent
            .clamp(0.0, 100.0)
            .max(self.style.warn_percent);
        self.style.temp_warn = self.style.temp_warn.clamp(0.0, 150.0);
        self.style.temp_crit = self
            .style
            .temp_crit
            .clamp(0.0, 150.0)
            .max(self.style.temp_warn);
        self.items.order = self
            .items
            .normalized_order()
            .iter()
            .map(|id| id.key().to_string())
            .collect();
    }

    /// 默认配置路径：Windows `%APPDATA%\sysmon-bar\config.toml`；
    /// Linux `$XDG_CONFIG_HOME/sysmon-bar/config.toml`（缺省 `~/.config/...`）。
    pub fn default_config_path() -> PathBuf {
        #[cfg(windows)]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                if !appdata.is_empty() {
                    return PathBuf::from(appdata).join(APP_DIR).join("config.toml");
                }
            }
            if let Ok(profile) = std::env::var("USERPROFILE") {
                if !profile.is_empty() {
                    return PathBuf::from(profile)
                        .join(".config")
                        .join(APP_DIR)
                        .join("config.toml");
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
                if !xdg.is_empty() {
                    return PathBuf::from(xdg).join(APP_DIR).join("config.toml");
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home)
                        .join(".config")
                        .join(APP_DIR)
                        .join("config.toml");
                }
            }
        }
        PathBuf::from(APP_DIR).join("config.toml")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadStatus {
    Loaded,
    CreatedDefault,
    Recovered { backup: PathBuf },
}

#[derive(Debug, Clone)]
pub struct LoadResult {
    pub config: Config,
    pub status: LoadStatus,
}

/// 备份路径：`<原名>.bak`
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}

fn write_text(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, text)
}

/// 加载配置：不存在则生成默认配置；损坏则备份 `.bak` 并恢复默认配置。
pub fn load_or_create(path: &Path) -> LoadResult {
    if !path.exists() {
        let config = Config::default();
        if let Err(e) = write_text(path, DEFAULT_CONFIG_TOML) {
            eprintln!("无法写入默认配置 {}：{e}", path.display());
        }
        return LoadResult {
            config,
            status: LoadStatus::CreatedDefault,
        };
    }
    let outcome: Result<Config, String> = fs::read_to_string(path)
        .map_err(|e| format!("读取失败: {e}"))
        .and_then(|text| toml::from_str::<Config>(&text).map_err(|e| format!("解析失败: {e}")));
    match outcome {
        Ok(mut config) => {
            config.normalize();
            LoadResult {
                config,
                status: LoadStatus::Loaded,
            }
        }
        Err(err) => {
            let backup = backup_path(path);
            let _ = fs::copy(path, &backup);
            let config = Config::default();
            let _ = write_text(path, DEFAULT_CONFIG_TOML);
            eprintln!(
                "配置加载失败（{err}），已备份到 {} 并恢复默认配置",
                backup.display()
            );
            LoadResult {
                config,
                status: LoadStatus::Recovered { backup },
            }
        }
    }
}

/// 保存配置到文件（TOML 全量重写，不保留注释）。
pub fn save(path: &Path, config: &Config) -> std::io::Result<()> {
    let body = toml::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    write_text(path, &body)
}

pub const DEFAULT_CONFIG_TOML: &str = r##"# sysmon-bar 配置文件
# 提示：通过右键菜单保存配置时会重写本文件（注释不保留）
# 手工修改后重启程序生效；菜单里可切换的项立即生效

[general]
refresh_ms = 1000          # 刷新间隔（毫秒），范围 200..=10000
layout = "two_rows"        # "two_rows" 双行 | "one_row" 单行

[style]
theme = "light"            # "light" 浅色任务栏 | "dark" 深色任务栏
font_family = "Microsoft YaHei UI"
font_size = 13
background = "auto"        # "auto" 透传背景 | "#RRGGBB" 纯色
label_color = ""           # 留空用主题默认；可填 "#RRGGBB"
value_color = ""
warn_color = ""
crit_color = ""
warn_percent = 80.0
crit_percent = 90.0
temp_warn = 75.0
temp_crit = 85.0

[items]
# 每个指标是否启用（右键菜单勾选会改写这里）
cpu_usage = true
cpu_freq = true
gpu_usage = true
gpu_temp = true
mem_usage = true
net_up = true
net_down = true
cpu_temp = false
disk_temp = true
# 显示顺序（两行时按顺序自动均分到两行）
order = ["cpu_usage", "gpu_usage", "mem_usage", "net_up", "cpu_freq", "gpu_temp", "disk_temp", "net_down", "cpu_temp"]

[linux]
embed_side = "right"       # 嵌入面板时的位置 "right" | "left"
dock_position = "top"      # dock 回退时贴边 "top" | "bottom"
font_path = ""             # 留空自动查找中文字体
"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sysmon-bar-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    #[test]
    fn defaults_are_as_designed() {
        let cfg = Config::default();
        assert_eq!(cfg.general.refresh_ms, 1000);
        assert_eq!(cfg.general.layout, LayoutMode::TwoRows);
        assert_eq!(cfg.style.theme, ThemeName::Light);
        assert_eq!(cfg.style.font_family, "Microsoft YaHei UI");
        assert_eq!(cfg.style.font_size, 13);
        assert_eq!(cfg.style.background, "auto");
        assert_eq!(cfg.style.warn_percent, 80.0);
        assert_eq!(cfg.style.crit_percent, 90.0);
        assert_eq!(cfg.style.temp_warn, 75.0);
        assert_eq!(cfg.style.temp_crit, 85.0);
        assert_eq!(
            cfg.items.enabled_ids(),
            vec![
                MetricId::CpuUsage,
                MetricId::GpuUsage,
                MetricId::MemUsage,
                MetricId::NetUp,
                MetricId::CpuFreq,
                MetricId::GpuTemp,
                MetricId::DiskTemp,
                MetricId::NetDown,
            ]
        );
        assert!(!cfg.items.cpu_temp);
        assert_eq!(cfg.linux.embed_side, EmbedSide::Right);
        assert_eq!(cfg.linux.dock_position, DockPosition::Top);
        assert_eq!(cfg.linux.font_path, "");
    }

    #[test]
    fn default_template_matches_defaults() {
        let parsed: Config = toml::from_str(DEFAULT_CONFIG_TOML).unwrap();
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn normalize_clamps_and_cleans_order() {
        let mut cfg = Config::default();
        cfg.general.refresh_ms = 50;
        cfg.style.font_size = 1;
        cfg.style.warn_percent = 95.0;
        cfg.style.crit_percent = 50.0;
        cfg.style.temp_warn = 90.0;
        cfg.style.temp_crit = 70.0;
        cfg.items.order = vec![
            "bogus".into(),
            "net_down".into(),
            "net_down".into(),
            "cpu_usage".into(),
        ];
        cfg.normalize();
        assert_eq!(cfg.general.refresh_ms, 200);
        assert_eq!(cfg.style.font_size, 8);
        assert_eq!(cfg.style.warn_percent, 95.0);
        assert_eq!(cfg.style.crit_percent, 95.0);
        assert_eq!(cfg.style.temp_warn, 90.0);
        assert_eq!(cfg.style.temp_crit, 90.0);
        assert_eq!(cfg.items.order[0], "net_down");
        assert_eq!(cfg.items.order[1], "cpu_usage");
        assert_eq!(cfg.items.order.len(), MetricId::ALL.len());
        assert_eq!(
            MetricId::from_key(cfg.items.order.last().unwrap()),
            Some(MetricId::CpuTemp)
        );

        let mut cfg = Config::default();
        cfg.general.refresh_ms = 99999;
        cfg.style.font_size = 100;
        cfg.normalize();
        assert_eq!(cfg.general.refresh_ms, 10_000);
        assert_eq!(cfg.style.font_size, 48);
    }

    #[test]
    fn set_enabled_keeps_at_least_one() {
        let mut items = ItemsConfig::default();
        for id in [
            MetricId::CpuUsage,
            MetricId::CpuFreq,
            MetricId::GpuUsage,
            MetricId::GpuTemp,
            MetricId::MemUsage,
            MetricId::NetUp,
            MetricId::NetDown,
        ] {
            assert!(items.set_enabled(id, false));
        }
        assert_eq!(items.enabled_ids(), vec![MetricId::DiskTemp]);
        // 不能禁用最后一个
        assert!(!items.set_enabled(MetricId::DiskTemp, false));
        assert!(items.is_enabled(MetricId::DiskTemp));
        // 启用另一个后就可以禁用
        assert!(items.set_enabled(MetricId::CpuTemp, true));
        assert!(items.set_enabled(MetricId::DiskTemp, false));
        assert_eq!(items.enabled_ids(), vec![MetricId::CpuTemp]);
    }

    #[test]
    fn load_or_create_creates_default_file() {
        let path = temp_config_path("create");
        let res = load_or_create(&path);
        assert_eq!(res.status, LoadStatus::CreatedDefault);
        assert_eq!(res.config, Config::default());
        assert!(path.exists());
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, DEFAULT_CONFIG_TOML);
    }

    #[test]
    fn load_valid_and_save_roundtrip() {
        let path = temp_config_path("roundtrip");
        let mut cfg = Config::default();
        cfg.style.theme = ThemeName::Dark;
        cfg.general.layout = LayoutMode::OneRow;
        cfg.items.set_enabled(MetricId::NetUp, false);
        cfg.normalize();
        save(&path, &cfg).unwrap();
        let res = load_or_create(&path);
        assert_eq!(res.status, LoadStatus::Loaded);
        assert_eq!(res.config, cfg);
    }

    #[test]
    fn recover_from_corrupt_file() {
        let path = temp_config_path("corrupt");
        fs::write(&path, "this is not = valid [toml").unwrap();
        let res = load_or_create(&path);
        let backup = backup_path(&path);
        match res.status {
            LoadStatus::Recovered { backup: b } => assert_eq!(b, backup),
            other => panic!("unexpected status: {other:?}"),
        }
        assert_eq!(fs::read_to_string(&backup).unwrap(), "this is not = valid [toml");
        assert_eq!(res.config, Config::default());
        // 主文件恢复为合法默认配置
        let reparsed = load_or_create(&path);
        assert_eq!(reparsed.status, LoadStatus::Loaded);
        assert_eq!(reparsed.config, Config::default());
    }

    #[test]
    fn config_path_mentions_app_dir() {
        let p = Config::default_config_path();
        assert!(p.ends_with("config.toml"));
        assert!(p.to_string_lossy().contains(APP_DIR));
    }
}
