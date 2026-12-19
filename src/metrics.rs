//! 指标枚举、采集快照与主题配色。

use crate::config::{Config, ThemeName};

/// 支持的监控指标。`ALL` 的顺序即默认展示顺序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricId {
    CpuUsage,
    GpuUsage,
    MemUsage,
    NetUp,
    CpuFreq,
    GpuTemp,
    DiskTemp,
    NetDown,
    CpuTemp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Percent,
    Temp,
    Other,
}

impl MetricId {
    pub const ALL: [MetricId; 9] = [
        MetricId::CpuUsage,
        MetricId::GpuUsage,
        MetricId::MemUsage,
        MetricId::NetUp,
        MetricId::CpuFreq,
        MetricId::GpuTemp,
        MetricId::DiskTemp,
        MetricId::NetDown,
        MetricId::CpuTemp,
    ];

    pub fn key(self) -> &'static str {
        match self {
            MetricId::CpuUsage => "cpu_usage",
            MetricId::GpuUsage => "gpu_usage",
            MetricId::MemUsage => "mem_usage",
            MetricId::NetUp => "net_up",
            MetricId::CpuFreq => "cpu_freq",
            MetricId::GpuTemp => "gpu_temp",
            MetricId::DiskTemp => "disk_temp",
            MetricId::NetDown => "net_down",
            MetricId::CpuTemp => "cpu_temp",
        }
    }

    pub fn from_key(key: &str) -> Option<MetricId> {
        MetricId::ALL.iter().copied().find(|id| id.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            MetricId::CpuUsage => "CPU",
            MetricId::GpuUsage => "GPU",
            MetricId::MemUsage => "内存",
            MetricId::NetUp => "▲",
            MetricId::CpuFreq => "CCLK",
            MetricId::GpuTemp => "GPU",
            MetricId::DiskTemp => "磁盘",
            MetricId::NetDown => "▼",
            MetricId::CpuTemp => "CPU",
        }
    }

    pub fn kind(self) -> MetricKind {
        match self {
            MetricId::CpuUsage | MetricId::GpuUsage | MetricId::MemUsage => MetricKind::Percent,
            MetricId::GpuTemp | MetricId::CpuTemp | MetricId::DiskTemp => MetricKind::Temp,
            MetricId::CpuFreq | MetricId::NetUp | MetricId::NetDown => MetricKind::Other,
        }
    }
}

/// 一次采集的快照；None 表示不可用（显示 `--`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Metrics {
    pub cpu_usage: Option<f32>, // %
    pub cpu_freq: Option<f32>,  // GHz
    pub gpu_usage: Option<f32>, // %
    pub gpu_temp: Option<f32>,  // ℃
    pub mem_usage: Option<f32>, // %
    pub net_up: Option<f32>,    // 字节/秒（上行）
    pub net_down: Option<f32>,  // 字节/秒（下行）
    pub cpu_temp: Option<f32>,  // ℃
    pub disk_temp: Option<f32>, // ℃
}

impl Metrics {
    pub fn get(&self, id: MetricId) -> Option<f32> {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Normal,
    Warn,
    Crit,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// 解析 `#RRGGBB` / `RRGGBB`；其他格式（如 `auto`）返回 None。
    pub fn parse_hex(s: &str) -> Option<Rgb> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(Rgb::new(
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
        ))
    }

    /// Win32 COLORREF：0x00BBGGRR
    pub fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub label: Rgb,
    pub value: Rgb,
    pub warn: Rgb,
    pub crit: Rgb,
    pub unavailable: Rgb,
    pub bg_fallback: Rgb,
}

impl Theme {
    pub fn from_config(cfg: &Config) -> Theme {
        let (label, value, warn, crit, bg) = match cfg.style.theme {
            ThemeName::Light => (
                Rgb::new(0x1A, 0x1A, 0x1A),
                Rgb::new(0x1A, 0x9E, 0x4B),
                Rgb::new(0xE6, 0xA2, 0x3C),
                Rgb::new(0xE5, 0x39, 0x35),
                Rgb::new(0xF3, 0xF3, 0xF3),
            ),
            ThemeName::Dark => (
                Rgb::new(0xE6, 0xE6, 0xE6),
                Rgb::new(0x3D, 0xDC, 0x84),
                Rgb::new(0xFF, 0xC1, 0x07),
                Rgb::new(0xF4, 0x43, 0x36),
                Rgb::new(0x20, 0x20, 0x20),
            ),
        };
        let style = &cfg.style;
        Theme {
            label: Rgb::parse_hex(&style.label_color).unwrap_or(label),
            value: Rgb::parse_hex(&style.value_color).unwrap_or(value),
            warn: Rgb::parse_hex(&style.warn_color).unwrap_or(warn),
            crit: Rgb::parse_hex(&style.crit_color).unwrap_or(crit),
            unavailable: Rgb::new(0x80, 0x80, 0x80),
            bg_fallback: bg,
        }
    }

    pub fn severity(&self, id: MetricId, value: Option<f32>, cfg: &Config) -> Severity {
        let Some(v) = value else {
            return Severity::Unavailable;
        };
        match id.kind() {
            MetricKind::Percent => {
                if v >= cfg.style.crit_percent {
                    Severity::Crit
                } else if v >= cfg.style.warn_percent {
                    Severity::Warn
                } else {
                    Severity::Normal
                }
            }
            MetricKind::Temp => {
                if v >= cfg.style.temp_crit {
                    Severity::Crit
                } else if v >= cfg.style.temp_warn {
                    Severity::Warn
                } else {
                    Severity::Normal
                }
            }
            MetricKind::Other => Severity::Normal,
        }
    }

    pub fn color_for(&self, sev: Severity) -> Rgb {
        match sev {
            Severity::Normal => self.value,
            Severity::Warn => self.warn,
            Severity::Crit => self.crit,
            Severity::Unavailable => self.unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn metric_keys_roundtrip() {
        for id in MetricId::ALL {
            assert_eq!(MetricId::from_key(id.key()), Some(id));
        }
        assert_eq!(MetricId::from_key("unknown"), None);
    }

    #[test]
    fn default_order_and_labels() {
        let keys: Vec<&str> = MetricId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(
            keys,
            vec![
                "cpu_usage",
                "gpu_usage",
                "mem_usage",
                "net_up",
                "cpu_freq",
                "gpu_temp",
                "disk_temp",
                "net_down",
                "cpu_temp",
            ]
        );
        assert_eq!(MetricId::CpuUsage.label(), "CPU");
        assert_eq!(MetricId::CpuFreq.label(), "CCLK");
        assert_eq!(MetricId::MemUsage.label(), "内存");
        assert_eq!(MetricId::DiskTemp.label(), "磁盘");
        assert_eq!(MetricId::NetUp.label(), "▲");
        assert_eq!(MetricId::NetDown.label(), "▼");
    }

    #[test]
    fn severity_thresholds() {
        let cfg = Config::default();
        let theme = Theme::from_config(&cfg);
        assert_eq!(theme.severity(MetricId::CpuUsage, Some(79.9), &cfg), Severity::Normal);
        assert_eq!(theme.severity(MetricId::CpuUsage, Some(80.0), &cfg), Severity::Warn);
        assert_eq!(theme.severity(MetricId::CpuUsage, Some(89.9), &cfg), Severity::Warn);
        assert_eq!(theme.severity(MetricId::MemUsage, Some(90.0), &cfg), Severity::Crit);
        assert_eq!(theme.severity(MetricId::CpuTemp, Some(74.9), &cfg), Severity::Normal);
        assert_eq!(theme.severity(MetricId::CpuTemp, Some(75.0), &cfg), Severity::Warn);
        assert_eq!(theme.severity(MetricId::DiskTemp, Some(85.0), &cfg), Severity::Crit);
        assert_eq!(theme.severity(MetricId::CpuUsage, None, &cfg), Severity::Unavailable);
        // 非百分比/温度指标固定 Normal
        assert_eq!(theme.severity(MetricId::NetUp, Some(999.0), &cfg), Severity::Normal);
        assert_eq!(theme.severity(MetricId::CpuFreq, Some(99.0), &cfg), Severity::Normal);
    }

    #[test]
    fn color_parse_and_theme_override() {
        assert_eq!(Rgb::parse_hex("#1A9E4B"), Some(Rgb::new(0x1A, 0x9E, 0x4B)));
        assert_eq!(Rgb::parse_hex("1a9e4b"), Some(Rgb::new(0x1A, 0x9E, 0x4B)));
        assert_eq!(Rgb::parse_hex("#AARRGGBB"), None);
        assert_eq!(Rgb::parse_hex("auto"), None);
        let mut cfg = Config::default();
        cfg.style.theme = ThemeName::Dark;
        cfg.style.value_color = "#112233".into();
        let theme = Theme::from_config(&cfg);
        assert_eq!(theme.value, Rgb::new(0x11, 0x22, 0x33));
        assert_eq!(theme.label, Rgb::new(0xE6, 0xE6, 0xE6));
        assert_eq!(Rgb::new(0x1A, 0x9E, 0x4B).to_colorref(), 0x004B9E1A);
    }
}
