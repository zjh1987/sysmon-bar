# sysmon-bar 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建轻量跨平台系统监控条 `sysmon-bar`：Windows 原生嵌入任务栏，Linux X11 尝试嵌入面板（失败回退 dock 条）。

**Architecture:** 单一 Rust 二进制 crate。平台无关模块（`config` / `metrics` / `format` / `layout` / `menu` / `collector`）通过简单数据结构交互；平台层（`platform::windows` 用 Win32 + GDI，`platform::linux` 用 x11rb + fontdue）只负责窗口、绘制、菜单事件。单线程事件循环 + 定时刷新。

**Tech Stack:** Rust 1.98 / edition 2021；依赖：`windows = "0.61"`（Win32 API，本机已有缓存）、`sysinfo = "0.40"`、`x11rb = "0.14"`、`fontdue = "0.9"`、`serde` + `toml = "1"`、`libloading = "0.8"`（动态加载 NVML，替代 nvml-wrapper）。

**Spec:** `docs/superpowers/specs/2026-12-19-sysmon-bar-design.md`

**说明：**
- 所有测试用平台无关方式编写，Windows 本机可跑全量 `cargo test`。
- 代码注释使用中文。
- 每个任务结束提交一次 git commit。
- API 细节以编译实测为准（windows 0.61 等版本，若函数签名有出入按编译器提示微调，不改变行为）。

---

## 文件结构

| 文件 | 职责 |
|---|---|
| `Cargo.toml` | 包定义、依赖、release 优化配置（已创建） |
| `src/main.rs` | CLI 解析（`--config`/`--check`/`--help`/`--version`）、`--check` 输出、平台入口分发 |
| `src/lib.rs` | 模块声明（`metrics` `format` `config` `layout` `menu` `collector` `platform`） |
| `src/metrics.rs` | `MetricId`、`Metrics` 快照、`Severity`、`Rgb`、`Theme`（主题默认色、阈值判定、颜色选择） |
| `src/format.rs` | 指标值格式化（百分比 / GHz / ℃ / 网速自动单位 / `--`） |
| `src/config.rs` | 配置结构、默认值模板、路径解析、加载/保存/损坏备份、`normalize`、items 开关与顺序 |
| `src/layout.rs` | `compute_layout`：按配置与文本测量输出每个 `CellLayout` 与 `BarLayout` 宽高 |
| `src/menu.rs` | 平台无关菜单模型 `build_menu` 与配置动作 `apply_config_action` |
| `src/collector/mod.rs` | `Collector`：sysinfo + GPU + 温度调度，输出 `Metrics` |
| `src/collector/parse.rs` | 纯函数：虚拟网卡过滤、PDH 实例解析聚合、速率换算、hwmon 解析与聚合 |
| `src/collector/gpu.rs` | NVML 动态加载（使用率/温度）；Windows 下 PDH GPU Engine 回退 |
| `src/collector/hwmon.rs` | Linux `/sys/class/hwmon` 读取（调用 parse） |
| `src/collector/wmi.rs` | Windows WMI 温度尽力采集（CPU/磁盘，失败为 `None`） |
| `src/platform/mod.rs` | 平台入口 `run(config, config_path) -> i32` |
| `src/platform/windows/mod.rs` | 消息循环、状态机（嵌入/定位/刷新/菜单/保存配置） |
| `src/platform/windows/taskbar.rs` | 任务栏窗口查找、嵌入、定位计算、TaskbarCreated |
| `src/platform/windows/gdi.rs` | 字体、文本测量、双缓冲绘制、背景擦除 |
| `src/platform/windows/menu.rs` | 原生右键菜单构建与动作映射 |
| `src/platform/windows/autostart.rs` | 注册表 Run 键读写 |
| `src/platform/linux/mod.rs` | X11 连接、主循环、刷新/菜单/配置动作处理 |
| `src/platform/linux/font.rs` | CJK 字体查找、TTC face 选择、glyph 缓存、测量与光栅化绘制 |
| `src/platform/linux/draw.rs` | RGBA 缓冲填充/文本绘制、像素格式转换、PutImage |
| `src/platform/linux/embed.rs` | 面板窗口检测、reparent 嵌入、dock 回退、struts/属性设置 |
| `src/platform/linux/menu.rs` | 自绘弹出菜单窗口与命中检测 |
| `src/platform/linux/autostart.rs` | XDG autostart `.desktop` 读写 |

---

### Task 1: 工程骨架与依赖

**Files:**
- Modify: `Cargo.toml`（已初步创建，核对依赖）
- Create: `src/lib.rs`
- Modify: `src/main.rs`
- 目录：`src/collector/`, `src/platform/windows/`, `src/platform/linux/`

- [ ] **Step 1: 建立 lib + bin 结构并声明模块占位**

`src/lib.rs`：

```rust
pub mod config;
pub mod format;
pub mod layout;
pub mod menu;
pub mod metrics;
pub mod collector;
pub mod platform;
```

先创建各模块的最小占位文件（每个文件先写一行中文模块注释，随后任务逐个实现）。

- [ ] **Step 2: 编译检查**

Run: `cargo check`
Expected: 通过（占位模块为空时也可编译；若 `windows` crate 尚未下载完成，等待 fetch 结束）。

- [ ] **Step 3: 提交**

```powershell
git add Cargo.toml Cargo.lock src
git commit -m "chore: scaffold sysmon-bar crate structure"
```

---

### Task 2: `metrics.rs` — 指标枚举与主题配色

**Files:**
- Create: `src/metrics.rs`

- [ ] **Step 1: 写失败测试**（直接放 `src/metrics.rs` 底部 `#[cfg(test)] mod tests`，TDD：先只写测试和空实现导致编译失败/断言失败，再补实现；本计划合并展示最终代码）

测试要点：

```rust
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
        assert_eq!(keys, vec![
            "cpu_usage", "gpu_usage", "mem_usage", "net_up",
            "cpu_freq", "gpu_temp", "disk_temp", "net_down", "cpu_temp",
        ]);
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
        cfg.style.theme = crate::config::ThemeName::Dark;
        cfg.style.value_color = "#112233".into();
        let theme = Theme::from_config(&cfg);
        assert_eq!(theme.value, Rgb::new(0x11, 0x22, 0x33));
        assert_eq!(theme.label, Rgb::new(0xE6, 0xE6, 0xE6)); // dark 默认标签
        assert_eq!(Rgb::new(0x1A, 0x9E, 0x4B).to_colorref(), 0x004B9E1A);
    }
}
```

- [ ] **Step 2: 实现**

```rust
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

    pub fn key(self) -> &'static str { /* match 9 个 key */ }
    pub fn from_key(key: &str) -> Option<MetricId> { /* 遍历 ALL 比对 key() */ }
    pub fn label(self) -> &'static str { /* "CPU" "GPU" "内存" "▲" "CCLK" "GPU" "磁盘" "▼" "CPU" */ }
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
pub enum Severity { Normal, Warn, Crit, Unavailable }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb { pub r: u8, pub g: u8, pub b: u8 }

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self { Self { r, g, b } }
    /// 解析 `#RRGGBB` / `RRGGBB`；其他格式返回 None（`auto` 等不算颜色）。
    pub fn parse_hex(s: &str) -> Option<Rgb> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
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
                Rgb::new(0x1A, 0x1A, 0x1A), Rgb::new(0x1A, 0x9E, 0x4B),
                Rgb::new(0xE6, 0xA2, 0x3C), Rgb::new(0xE5, 0x39, 0x35), Rgb::new(0xF3, 0xF3, 0xF3),
            ),
            ThemeName::Dark => (
                Rgb::new(0xE6, 0xE6, 0xE6), Rgb::new(0x3D, 0xDC, 0x84),
                Rgb::new(0xFF, 0xC1, 0x07), Rgb::new(0xF4, 0x43, 0x36), Rgb::new(0x20, 0x20, 0x20),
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
        let Some(v) = value else { return Severity::Unavailable; };
        match id.kind() {
            MetricKind::Percent => {
                if v >= cfg.style.crit_percent { Severity::Crit }
                else if v >= cfg.style.warn_percent { Severity::Warn }
                else { Severity::Normal }
            }
            MetricKind::Temp => {
                if v >= cfg.style.temp_crit { Severity::Crit }
                else if v >= cfg.style.temp_warn { Severity::Warn }
                else { Severity::Normal }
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
```

- [ ] **Step 3: 运行测试**

Run: `cargo test metrics`
Expected: PASS

- [ ] **Step 4: 提交**

```powershell
git add src/metrics.rs
git commit -m "feat: add metric definitions and theme colors"
```

---

### Task 3: `format.rs` — 数值格式化

**Files:**
- Create: `src/format.rs`

- [ ] **Step 1: 测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::MetricId;

    #[test]
    fn percent_formats() {
        assert_eq!(format_value(MetricId::CpuUsage, Some(3.893)), "3.89%");
        assert_eq!(format_value(MetricId::GpuUsage, Some(0.0)), "0.00%");
        assert_eq!(format_value(MetricId::MemUsage, Some(81.94)), "81.9%");
    }

    #[test]
    fn freq_and_temp_formats() {
        assert_eq!(format_value(MetricId::CpuFreq, Some(2.5)), "2.5GHz");
        assert_eq!(format_value(MetricId::GpuTemp, Some(45.03)), "45.0℃");
        assert_eq!(format_value(MetricId::CpuTemp, Some(52.0)), "52.0℃");
        assert_eq!(format_value(MetricId::DiskTemp, Some(31.0)), "31.0℃");
    }

    #[test]
    fn speed_units() {
        assert_eq!(format_speed(15.0 * 1024.0), "15.0KB/s");
        assert_eq!(format_speed(0.0), "0.0KB/s");
        assert_eq!(format_speed(1024.0 * 1024.0), "1.0MB/s");
        assert_eq!(format_speed(1.5 * 1024.0 * 1024.0), "1.5MB/s");
        assert_eq!(format_speed(1024.0 * 1024.0 * 1024.0), "1.00GB/s");
        assert_eq!(format_value(MetricId::NetUp, Some(15360.0)), "15.0KB/s");
        assert_eq!(format_value(MetricId::NetDown, Some(19251.2)), "18.8KB/s");
    }

    #[test]
    fn unavailable_is_dashes() {
        assert_eq!(format_value(MetricId::CpuUsage, None), "--");
        assert_eq!(format_value(MetricId::NetUp, None), "--");
        assert_eq!(format_value(MetricId::DiskTemp, None), "--");
    }
}
```

- [ ] **Step 2: 实现**

```rust
use crate::metrics::MetricId;

pub fn format_value(id: MetricId, value: Option<f32>) -> String {
    let Some(v) = value else { return "--".to_string(); };
    if !v.is_finite() { return "--".to_string(); }
    match id {
        MetricId::CpuUsage | MetricId::GpuUsage => format!("{:.2}%", v),
        MetricId::MemUsage => format!("{:.1}%", v),
        MetricId::CpuFreq => format!("{:.1}GHz", v),
        MetricId::GpuTemp | MetricId::CpuTemp | MetricId::DiskTemp => format!("{:.1}℃", v),
        MetricId::NetUp | MetricId::NetDown => format_speed(v),
    }
}

/// 字节/秒 → 自动 KB/MB/GB（1024 进制，1 位小数，GB 用 2 位）
pub fn format_speed(bytes_per_sec: f32) -> String {
    let kb = bytes_per_sec as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{:.1}KB/s", kb)
    } else if kb < 1024.0 * 1024.0 {
        format!("{:.1}MB/s", kb / 1024.0)
    } else {
        format!("{:.2}GB/s", kb / (1024.0 * 1024.0))
    }
}
```

- [ ] **Step 3: 运行测试并提交**

Run: `cargo test format` → PASS

```powershell
git add src/format.rs
git commit -m "feat: add metric value formatting"
```

---

### Task 4: `config.rs` — 配置结构与读写

**Files:**
- Create: `src/config.rs`

- [ ] **Step 1: 测试要点**

- `Config::default()` 字段核对：`refresh_ms=1000`、`layout=TwoRows`、`theme=Light`、`font_family="Microsoft YaHei UI"`、`font_size=13`、`background="auto"`、空颜色覆盖、阈值 80/90/75/85；`items` 9 个开关（仅 `cpu_temp=false`，其余 true）、`order` 等于 `MetricId::ALL` 的 key 序列；`linux.embed_side=Right`、`dock_position=Top`、`font_path=""`。
- `DEFAULT_CONFIG_TOML` 能被解析且 `toml::from_str::<Config>(DEFAULT_CONFIG_TOML).unwrap()` == `Config::default()`。
- `normalize()`：`refresh_ms=50` → 200、`refresh_ms=99999` → 10000、`font_size=1` → 8、`crit_percent < warn_percent` 时被抬升为 `warn_percent`、`temp_crit < temp_warn` 同理；`order` 含未知/重复 key 被清理，缺失项补到末尾。
- `ItemsConfig::set_enabled`：禁用最后一个启用项返回 `false` 且不改变状态；禁用非最后一项返回 `true`；`enabled_ids()` 按 `order` 顺序过滤启用项。
- `load_or_create`：
  - 文件不存在 → 写出 `DEFAULT_CONFIG_TOML` 到磁盘、返回 `LoadStatus::CreatedDefault`；
  - 合法 TOML → `LoadStatus::Loaded` 且做了 normalize；
  - 非法 TOML → 生成 `<file>.bak` 保留原内容、`status=Recovered{backup}`、`config=默认值`、主文件被重写为合法默认配置。
- `save` 往返：`save` 后再 `load_or_create` 得到等价 `Config`。
- 路径：`default_config_path()` 以 `config.toml` 结尾且包含 `sysmon-bar`。

测试使用临时目录（`std::env::temp_dir().join(format!("sysmon-bar-test-{}-{}", process::id(), name))`），每个测试用独立文件名，结束时清理。

- [ ] **Step 2: 实现**

关键实现约定（完整代码按以下结构编写）：

```rust
pub const APP_DIR: &str = "sysmon-bar";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config { pub general: GeneralConfig, pub style: StyleConfig, pub items: ItemsConfig, pub linux: LinuxConfig }
impl Default for Config { /* 各子结构 Default */ }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneralConfig { pub refresh_ms: u32, pub layout: LayoutMode }
impl Default for GeneralConfig { refresh_ms: 1000, layout: LayoutMode::TwoRows }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode { OneRow, TwoRows }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StyleConfig {
    pub theme: ThemeName, pub font_family: String, pub font_size: u32, pub background: String,
    pub label_color: String, pub value_color: String, pub warn_color: String, pub crit_color: String,
    pub warn_percent: f32, pub crit_percent: f32, pub temp_warn: f32, pub temp_crit: f32,
}
// Default: Light / "Microsoft YaHei UI" / 13 / "auto" / "" ×4 / 80.0 / 90.0 / 75.0 / 85.0

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeName { Light, Dark }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ItemsConfig {
    pub cpu_usage: bool, pub cpu_freq: bool, pub gpu_usage: bool, pub gpu_temp: bool,
    pub mem_usage: bool, pub net_up: bool, pub net_down: bool, pub cpu_temp: bool, pub disk_temp: bool,
    pub order: Vec<String>,
}
// Default: 全 true 除 cpu_temp=false；order = ALL keys

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LinuxConfig { pub embed_side: EmbedSide, pub dock_position: DockPosition, pub font_path: String }
// Default: Right / Top / ""

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EmbedSide { Left, Right }
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition { Top, Bottom }

impl ItemsConfig {
    pub fn is_enabled(&self, id: MetricId) -> bool { /* match */ }
    /// 至少保留 1 项启用；拒绝时返回 false 且不修改
    pub fn set_enabled(&mut self, id: MetricId, enabled: bool) -> bool {
        if !enabled && self.is_enabled(id) && self.enabled_ids().len() <= 1 { return false; }
        match id { /* 9 个字段赋值 */ };
        true
    }
    pub fn enabled_ids(&self) -> Vec<MetricId> {
        self.normalized_order().into_iter().filter(|id| self.is_enabled(*id)).collect()
    }
    /// 过滤未知/重复 key，按 MetricId::ALL 补齐缺失项
    pub fn normalized_order(&self) -> Vec<MetricId> { /* 去重 + 补全 */ }
}

impl Config {
    pub fn normalize(&mut self) {
        self.general.refresh_ms = self.general.refresh_ms.clamp(200, 10_000);
        self.style.font_size = self.style.font_size.clamp(8, 48);
        self.style.warn_percent = self.style.warn_percent.clamp(0.0, 100.0);
        self.style.crit_percent = self.style.crit_percent.clamp(0.0, 100.0).max(self.style.warn_percent);
        self.style.temp_warn = self.style.temp_warn.clamp(0.0, 150.0);
        self.style.temp_crit = self.style.temp_crit.clamp(0.0, 150.0).max(self.style.temp_warn);
        self.items.order = self.items.normalized_order().iter().map(|id| id.key().to_string()).collect();
    }
    pub fn default_config_path() -> PathBuf { /* Windows: %APPDATA%\sysmon-bar\config.toml（回退 USERPROFILE）；
        Linux: $XDG_CONFIG_HOME/sysmon-bar/config.toml（回退 ~/.config/...）；最终回退 ./sysmon-bar/config.toml */ }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadStatus { Loaded, CreatedDefault, Recovered { backup: PathBuf } }
#[derive(Debug, Clone)]
pub struct LoadResult { pub config: Config, pub status: LoadStatus }

pub fn backup_path(path: &Path) -> PathBuf { /* path + ".bak" */ }
pub fn load_or_create(path: &Path) -> LoadResult { /* 见 Step 1 行为 */ }
pub fn save(path: &Path, config: &Config) -> std::io::Result<()> {
    /* create_dir_all(parent)；toml::to_string_pretty(config) → fs::write */
}
pub const DEFAULT_CONFIG_TOML: &str = r#"..."#; // 与上面默认值一致、带中文注释的模板
```

说明：`load_or_create` 在解析失败时 `eprintln!` 中文提示；不可读/不可写路径不 panic（尽量备份+写默认，失败静默继续用默认配置）。

- [ ] **Step 3: 运行测试并提交**

Run: `cargo test config` → PASS

```powershell
git add src/config.rs
git commit -m "feat: add TOML config with defaults, normalization and recovery"
```

---

### Task 5: `layout.rs` — 两行/单行排版

**Files:**
- Create: `src/layout.rs`

- [ ] **Step 1: 测试**

测量闭包：`let mut measure = |s: &str| s.chars().count() as f32 * 7.0;`

测试用例：

1. 默认配置 + 空 `Metrics` → 启用 8 项、`rows == 2`、前 4 个 `row == 0`（`CpuUsage/GpuUsage/MemUsage/NetUp`）、后 4 个 `row == 1`（`CpuFreq/GpuTemp/DiskTemp/NetDown`）；所有 value == `"--"`、severity == `Unavailable`；`width > 0`、`height == 传入高度`。
2. 启用 `cpu_temp = true` → 共 9 项，第一行 5 项、第二行 4 项。
3. `layout = OneRow` → 全部 `row == 0`，`rows == 1`。
4. 仅启用 1 项且 `TwoRows` → `rows == 1`、`row == 0`（内容集中第一行）。
5. 关闭 `net_up`、`mem_usage` → 返回的 id 序列按 order 过滤后为 `[CpuUsage, GpuUsage, CpuFreq, GpuTemp, DiskTemp, NetDown]`，两行 3+3。
6. 顺序覆盖：`order = ["net_down","cpu_usage"]`（其余缺失自动追加）→ 第一项为 `NetDown`。
7. 同一行内 `label_x` 递增且 `value_x == label_x + 标签宽 + 空格宽`（用测量闭包验证）。
8. `style.warn_percent = 50` + `cpu_usage: Some(60.0)` → `severity == Warn`；`Some(5.0)` → `Normal`。

- [ ] **Step 2: 实现**

```rust
pub const PAD_X: f32 = 6.0;
pub const CELL_GAP: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CellLayout {
    pub id: MetricId,
    pub label: String,
    pub value: String,
    pub severity: Severity,
    pub label_x: f32,
    pub value_x: f32,
    pub row: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarLayout {
    pub width: f32,
    pub height: f32,
    pub rows: usize,
    pub cells: Vec<CellLayout>,
}

/// 计算监控条排版。`scale` 缩放内边距/间距；`height` 为窗口高度（决定每行高度 = height / rows）。
pub fn compute_layout(
    config: &Config,
    metrics: &Metrics,
    theme: &Theme,
    scale: f32,
    height: f32,
    measure: &mut dyn FnMut(&str) -> f32,
) -> BarLayout {
    let ids = config.items.enabled_ids();
    if ids.is_empty() {
        return BarLayout { width: 0.0, height, rows: 0, cells: Vec::new() };
    }
    let two_rows = config.general.layout == LayoutMode::TwoRows && ids.len() >= 2;
    let rows = if two_rows { 2 } else { 1 };
    let first_row_len = if two_rows { (ids.len() + 1) / 2 } else { ids.len() };
    let pad_x = PAD_X * scale;
    let gap = CELL_GAP * scale;
    let space_w = measure(" ");
    let mut row_x = [pad_x; 2];
    let mut max_right = pad_x;
    let mut cells = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        let row = if two_rows && i >= first_row_len { 1 } else { 0 };
        let value = metrics.get(*id);
        let severity = theme.severity(*id, value, config);
        let label = id.label().to_string();
        let value_text = format_value(*id, value);
        let label_w = measure(&label);
        let value_w = measure(&value_text);
        let label_x = row_x[row];
        let value_x = label_x + label_w + space_w;
        row_x[row] = value_x + value_w + gap;
        max_right = max_right.max(value_x + value_w);
        cells.push(CellLayout { id: *id, label, value: value_text, severity, label_x, value_x, row });
    }
    BarLayout { width: max_right + pad_x, height, rows, cells }
}
```

- [ ] **Step 3: 运行测试并提交**

Run: `cargo test layout` → PASS

```powershell
git add src/layout.rs
git commit -m "feat: add two-row/one-row bar layout calculation"
```

---

### Task 6: `collector/parse.rs` — 纯函数解析与聚合

**Files:**
- Create: `src/collector/parse.rs`

- [ ] **Step 1: 测试**

- `is_virtual_nic`：`lo`/`Loopback Pseudo-Interface 1`/`vEthernet (WSL)`/`docker0`/`veth12ab`/`br-xxxx`/`virbr0`/`vmnet8`/`Tailscale`/`tun0`/`wg0` 为 true；`eth0`/`enp3s0`/`wlan0`/`Ethernet`/`以太网`/`WLAN`/`Wi-Fi` 为 false。
- `pdh_engtype("pid_123_luid_0x0_0x1_phys_0_eng_0_engtype_3D") == Some("3D")`；无 `_engtype_` → `None`；`engtype_` 为空 → `None`。
- `aggregate_gpu_engine`：
  - 空 → `None`；
  - 两个 3D 实例 35.0 + 40.0 → `Some(75.0)`；
  - 3D 实例 70.0 + 60.0 → `Some(100.0)`（clamp）；
  - 只有非 3D 实例 20.0、55.0 → `Some(55.0)`（取最大）；
  - 含 NaN/负数实例被忽略；
  - 大小写 `engtype_3d` 也视为 3D。
- `rate_from_delta(2048, 2.0) == Some(1024.0)`；`elapsed <= 0.0` → `None`；`delta 0` → `Some(0.0)`。
- `parse_hwmon_dir`（用临时目录 fixture 写文件）：
  - 无 name 文件 → None；
  - 有 `name=coretemp`、`temp1_input=45000`、`temp1_label=Package id 0`、`temp2_input=46000` → `temps` 含 `("Package id 0", 45.0)`；`temp3_input=0`（无效）被过滤；`temp4_input=200000`（>150℃）被过滤；
  - `name=amdgpu`、`gpu_busy_percent=37` → `gpu_busy == Some(37.0)`。
- 聚合函数（用构造的 `HwmonChip`）：
  - `cpu_temp_from_chips`：coretemp 优先标签含 "Package" 的项（45），否则第一项；k10temp 的 "Tctl" 优先；无 CPU 芯片 → None。
  - `gpu_usage_from_chips`：amdgpu 的 `gpu_busy`；无 → None。
  - `gpu_temp_from_chips`：amdgpu 多温度取最大。
  - `disk_temp_from_chips`：nvme 与 drivetemp 合并取最大；无 → None。

- [ ] **Step 2: 实现**

按测试实现以下公开 API（细节见设计文档 §5）：

```rust
pub fn is_virtual_nic(name: &str) -> bool
pub fn pdh_engtype(instance: &str) -> Option<&str>
pub fn aggregate_gpu_engine(instances: &[(String, f64)]) -> Option<f32>
pub fn rate_from_delta(delta_bytes: u64, elapsed_secs: f32) -> Option<f32>
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HwmonChip { pub name: String, pub temps: Vec<(String, f32)>, pub gpu_busy: Option<f32> }
pub fn parse_hwmon_dir(dir: &std::path::Path) -> Option<HwmonChip>
pub fn cpu_temp_from_chips(chips: &[HwmonChip]) -> Option<f32>
pub fn gpu_usage_from_chips(chips: &[HwmonChip]) -> Option<f32>
pub fn gpu_temp_from_chips(chips: &[HwmonChip]) -> Option<f32>
pub fn disk_temp_from_chips(chips: &[HwmonChip]) -> Option<f32>
```

虚拟网卡前缀名单：`lo`（精确）、`loopback`、`docker`、`veth`、`br-`、`virbr`、`vmnet`、`vethernet`、`teredo`、`isatap`、`wsl`、`tailscale`、`zerotier`、`wg`、`tun`、`tap`、`nordlynx`、`utun`、`npcap`、`bluetooth`、`hyper-v`、`vmware`、`virtualbox`、`pseudo`（全部小写比较）。

- [ ] **Step 3: 运行测试并提交**

Run: `cargo test parse` → PASS

```powershell
git add src/collector/parse.rs
git commit -m "feat: add pure parsers for nics, pdh, hwmon and rates"
```

---

### Task 7: `collector/mod.rs` + `collector/sys.rs` — sysinfo 采集

**Files:**
- Create: `src/collector/mod.rs`, `src/collector/sys.rs`

- [ ] **Step 1: 实现 `sys.rs`**

```rust
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Networks, RefreshKind, System};
use crate::collector::parse;

pub struct SysCollector {
    system: Option<System>,
    networks: Option<Networks>,
    last_net_refresh: Instant,
}

pub struct SysSample {
    pub cpu_usage: Option<f32>,
    pub cpu_freq: Option<f32>,
    pub mem_usage: Option<f32>,
    pub net_up: Option<f32>,
    pub net_down: Option<f32>,
}

impl SysCollector {
    pub fn new() -> Self {
        let kind = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage().with_frequency())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let system = System::new_with_specifics(kind).ok();
        let networks = Networks::new_with_refreshed_list().ok();
        Self { system, networks, last_net_refresh: Instant::now() }
    }

    pub fn update(&mut self) -> SysSample {
        let mut out = SysSample { cpu_usage: None, cpu_freq: None, mem_usage: None, net_up: None, net_down: None };
        if let Some(sys) = self.system.as_mut() {
            sys.refresh_cpu_usage();
            sys.refresh_cpu_frequency();
            sys.refresh_memory();
            out.cpu_usage = Some(sys.global_cpu_usage());
            out.cpu_freq = sys.cpus().first().map(|c| c.frequency() as f32 / 1000.0).filter(|f| *f > 0.0);
            let total = sys.total_memory();
            if total > 0 {
                out.mem_usage = Some((sys.used_memory() as f64 / total as f64 * 100.0) as f32);
            }
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_net_refresh).as_secs_f32();
        if let Some(nets) = self.networks.as_mut() {
            nets.refresh(true);
            let mut up = 0u64;
            let mut down = 0u64;
            for (name, data) in nets.iter() {
                if parse::is_virtual_nic(&name.to_string_lossy()) { continue; }
                down = down.saturating_add(data.received());
                up = up.saturating_add(data.transmitted());
            }
            out.net_down = parse::rate_from_delta(down, elapsed);
            out.net_up = parse::rate_from_delta(up, elapsed);
            self.last_net_refresh = now;
        }
        out
    }
}
```

注：`last_net_refresh` 仅在有 networks 时更新；首次 `update()` 的 elapsed 很小 → 速率可能异常放大，因此 `Collector::new()` 中调用一次 `sys.update()` 预热并把 `last_net_refresh` 重置为 `Instant::now()`（预热后重新计时，GUI 首次刷新即正常）。

- [ ] **Step 2: 实现 `collector/mod.rs` 调度**

```rust
pub mod parse;
pub mod sys;
pub mod gpu;
#[cfg(target_os = "linux")] pub mod hwmon;
#[cfg(windows)] pub mod wmi;

pub struct Collector {
    sys: sys::SysCollector,
    gpu: gpu::GpuCollector,
    #[cfg(target_os = "linux")] hwmon: hwmon::Hwmon,
    #[cfg(windows)] wmi: wmi::WmiTemps,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = sys::SysCollector::new();
        let _ = sys.update(); // 预热 CPU/频率基线
        Self { sys, gpu: gpu::GpuCollector::new(), ... }
    }

    pub fn update(&mut self) -> Metrics {
        let s = self.sys.update();
        let mut m = Metrics { cpu_usage: s.cpu_usage, cpu_freq: s.cpu_freq, mem_usage: s.mem_usage, net_up: s.net_up, net_down: s.net_down, ..Default::default() };
        let (gpu_usage, gpu_temp) = self.gpu.read();
        m.gpu_usage = gpu_usage;
        m.gpu_temp = gpu_temp;
        #[cfg(target_os = "linux")]
        {
            let h = self.hwmon.read();
            m.gpu_usage = m.gpu_usage.or(h.gpu_usage);
            m.gpu_temp = m.gpu_temp.or(h.gpu_temp);
            m.cpu_temp = h.cpu_temp;
            m.disk_temp = h.disk_temp;
        }
        #[cfg(windows)]
        {
            let (cpu_t, disk_t) = self.wmi.read();
            m.cpu_temp = cpu_t;
            m.disk_temp = disk_t;
        }
        m
    }
}
```

- [ ] **Step 3: 提交**（此任务依赖 Task 8/9 的模块存在；在 Task 8/9 完成后统一 `cargo test` 并提交）

```powershell
git add src/collector
git commit -m "feat: add sysinfo collector and collector schedule"
```

---

### Task 8: `collector/gpu.rs` — NVML 动态加载 + Windows PDH 回退

**Files:**
- Create: `src/collector/gpu.rs`

- [ ] **Step 1: 实现 NVML 部分（跨平台）**

- 动态库名：Windows `"nvml.dll"`；Linux `"libnvidia-ml.so.1"`。
- 通过 `libloading::Library::new` 加载；符号尝试顺序（v2 优先、旧名回退）：
  - `nvmlInit_v2` / `nvmlInit`
  - `nvmlShutdown`
  - `nvmlDeviceGetCount_v2` / `nvmlDeviceGetCount`
  - `nvmlDeviceGetHandleByIndex_v2` / `nvmlDeviceGetHandleByIndex`
  - `nvmlDeviceGetUtilizationRates`
  - `nvmlDeviceGetTemperature`
- `#[repr(C)] struct NvmlUtilization { gpu: u32, memory: u32 }`；温度传感器参数 `0`（GPU）。
- `Nvml { lib: Library, handles: Vec<*mut c_void> }`；`load() -> Option<Nvml>` 任何一步失败返回 None（并尽量调用 shutdown）。
- `read(&self) -> (Option<f32>, Option<f32>)`：遍历所有 handle 取使用率/温度最大值；单设备失败忽略。
- `Drop`：尝试调用 `nvmlShutdown`。
- 无 unsafe Send/Sync 需求（单线程）。

- [ ] **Step 2: 实现 Windows PDH 回退（`#[cfg(windows)] mod pdh`）**

- `PdhGpu::new() -> Option<PdhGpu>`：
  1. `PdhOpenQueryW(None, 0, &mut query)`；
  2. 用 `PdhExpandWildCardPathW` 展开 `\GPU Engine(*)\Utilization Percentage`（先取所需长度再分配缓冲区）；
  3. 遍历多字符串缓冲，从每个计数器路径提取实例名（`GPU Engine(` 与 `)\` 之间部分）；
  4. `PdhAddEnglishCounterW(query, path, 0, &mut counter)`（失败尝试 `PdhAddCounterW`）；
  5. 若没有计数器 → 关闭查询返回 None；否则 `PdhCollectQueryData(query)` 初始化采样。
- `read(&mut self) -> Option<f32>`：`PdhCollectQueryData` 后对每个计数器 `PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, Some(&mut value))`，取出 double 值，调用 `parse::aggregate_gpu_engine(&samples)`。
- `Drop`：`PdhCloseQuery`。
- 若 windows 0.61 中某函数签名/结构字段名不同（如 `PDH_FMT_COUNTERVALUE` 的 union 字段），按编译错误调整。

- [ ] **Step 3: `GpuCollector`**

```rust
pub struct GpuCollector {
    nvml: Option<gpu_nvml::Nvml>,
    #[cfg(windows)]
    pdh: Option<pdh::PdhGpu>,
}

impl GpuCollector {
    pub fn new() -> Self {
        let nvml = /* load Nvml */;
        #[cfg(windows)]
        let pdh = if nvml.as_ref().map_or(true, |n| n.usage_unavailable()) { pdh::PdhGpu::new() } else { None };
        // 简化：Windows 始终尝试初始化 PDH（作为 NVML 无输出时的回退）
        Self { nvml, pdh }
    }
    pub fn read(&mut self) -> (Option<f32>, Option<f32>) {
        let mut usage = None; let mut temp = None;
        if let Some(n) = &self.nvml { let (u, t) = n.read(); usage = u; temp = t; }
        #[cfg(windows)]
        if usage.is_none() { if let Some(p) = self.pdh.as_mut() { usage = p.read(); } }
        (usage, temp)
    }
}
```

- [ ] **Step 4: 编译测试**

Run: `cargo check`（若 Task 9 未完成会报缺模块，可先创建空占位，在 Task 9 补全后运行 `cargo test` 与 `cargo run -- --check` 人工核对 GPU 数值）。

- [ ] **Step 5: 提交**

```powershell
git add src/collector/gpu.rs
git commit -m "feat: add NVML dynamic loading and Windows PDH GPU fallback"
```

---

### Task 9: `collector/hwmon.rs`（Linux）与 `collector/wmi.rs`（Windows）

**Files:**
- Create: `src/collector/hwmon.rs`
- Create: `src/collector/wmi.rs`

- [ ] **Step 1: `hwmon.rs`**

```rust
use std::path::{Path, PathBuf};
use crate::collector::parse::{self, HwmonChip};

pub struct Hwmon { root: PathBuf }
pub struct HwmonReading { pub cpu_temp: Option<f32>, pub gpu_temp: Option<f32>, pub gpu_usage: Option<f32>, pub disk_temp: Option<f32> }

impl Hwmon {
    pub fn new() -> Self { Self { root: PathBuf::from("/sys/class/hwmon") } }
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

pub fn read_chips(root: &Path) -> Vec<HwmonChip> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new(); };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs.iter().filter_map(|d| parse::parse_hwmon_dir(d)).collect()
}
```

- [ ] **Step 2: `wmi.rs`（Windows）**

使用 COM WMI（`windows` crate，需在 Cargo.toml 的 windows features 中补充 `Win32_System_Com`、`Win32_System_Wmi`、`Win32_System_Variant` 等，以编译实测为准）：

- `WmiTemps` 结构：缓存上次查询结果与时间（5 秒有效期），`read(&mut self) -> (Option<f32>, Option<f32>)`。
- 初始化：`CoInitializeEx(None, COINIT_MULTITHREADED)`（已初始化返回 RPC_E_CHANGED_MODE 可忽略）；`CoCreateInstance::<_, IWbemLocator>(&CLSID_WbemLocator, None, CLSCTX_INPROC_SERVER)`；`ConnectServer(BSTR("ROOT\\WMI"), ...)`；`CoSetProxyBlanket` 设置默认鉴权（如 crate 要求）。
- CPU 温度查询：`ExecQuery("WQL", "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature", ...)`；遍历 `IEnumWbemClassObject`，读取 `CurrentTemperature`（VARIANT 数值，单位 0.1K）→ `t = v / 10.0 - 273.15`，过滤 10..=120℃，取最高值。
- 磁盘温度查询：连接 `ROOT\\Microsoft\\Windows\\Storage` 命名空间，`SELECT Temperature FROM MSFT_StorageReliabilityCounter`（若失败/空 → None）。
- 任何 COM/WMI 错误 → 对应值为 None 并标记该数据源失败（后续不再重试，避免每秒开销）；初始化失败则两个值永久 None。
- 如果 windows 0.61 的 WMI COM 封装导致实现成本过高（无法在合理步骤内编译通过），降级方案：用隐藏子进程 `powershell -NoProfile -NonInteractive -Command "<WMI 查询>"` 每 30 秒查询一次（Windows `CREATE_NO_WINDOW`），仅在启动后执行一次并缓存，失败即 None。**优先使用 COM 方案。**

- [ ] **Step 3: 补充 Cargo.toml 的 windows features 并检查**

Run: `cargo check`
Expected: 通过（Windows）。

- [ ] **Step 4: 提交**

```powershell
git add src/collector/hwmon.rs src/collector/wmi.rs Cargo.toml
git commit -m "feat: add Linux hwmon and Windows WMI temperature collectors"
```

---

### Task 10: `menu.rs` — 平台无关菜单模型

**Files:**
- Create: `src/menu.rs`

- [ ] **Step 1: 测试**

- `build_menu(&Config::default(), false)`：
  - 含 9 个 `ToggleMetric` 项，勾选状态与配置一致（`cpu_temp` 未勾选，其余勾选）；
  - 含 `SetLayout(OneRow)`、`SetLayout(TwoRows)` 两个 radio，当前 `TwoRows` 选中；
  - 含 `SetTheme(Light)`、`SetTheme(Dark)`；
  - 含 4 个刷新间隔选项 500/1000/2000/5000，`1000` 选中；
  - 含 `ToggleAutostart`（按传入 autostart 状态勾选）；
  - 含 `OpenConfig`、`Quit`；
  - 分隔符位置合理（项之间至少有若干 `Separator`）。
- `apply_config_action`：
  - `ToggleMetric(CpuUsage)` 从 true → false，返回 `MenuOutcome::Changed`；
  - 只剩一个启用项时再 `ToggleMetric(该唯一项)` → 返回 `Noop` 且配置不变；
  - `SetLayout(OneRow)` 改变并返回 `Changed`；重复设置相同值 → `Noop`；
  - `SetTheme(Dark)` / `SetRefreshMs(500)` 生效；
  - `ToggleAutostart`/`OpenConfig`/`Quit` → 配置不变，返回 `Noop`（平台层处理）。

- [ ] **Step 2: 实现**

```rust
pub const REFRESH_CHOICES: [u32; 4] = [500, 1000, 2000, 5000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    ToggleMetric(MetricId),
    SetLayout(LayoutMode),
    SetTheme(ThemeName),
    SetRefreshMs(u32),
    ToggleAutostart,
    OpenConfig,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemKind { Checkbox(bool), Radio(bool), Action }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem { pub label: String, pub action: MenuAction, pub kind: MenuItemKind }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry { Item(MenuItem), Separator }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOutcome { Noop, Changed }

pub fn metric_menu_label(id: MetricId) -> &'static str { /* "CPU 使用率" "CPU 频率" "GPU 使用率" "GPU 温度" "内存占用率" "网络上行" "网络下行" "CPU 温度" "磁盘温度" */ }

pub fn build_menu(config: &Config, autostart: bool) -> Vec<MenuEntry> {
    // 1. 9 个指标 Checkbox（顺序按 MetricId::ALL 或归一化顺序：用 normalized_order 更符合界面顺序）
    // 2. Separator
    // 3. 单行显示 / 双行显示（Radio）
    // 4. Separator
    // 5. 浅色主题 / 深色主题（Radio）
    // 6. Separator
    // 7. 刷新间隔 0.5 秒 / 1 秒 / 2 秒 / 5 秒（Radio）
    // 8. Separator
    // 9. 开机自启（Checkbox）
    // 10. Separator
    // 11. 打开配置文件（Action）、退出（Action）
}

pub fn apply_config_action(action: &MenuAction, config: &mut Config) -> MenuOutcome { /* 见测试 */ }
```

- [ ] **Step 3: 运行测试并提交**

Run: `cargo test menu` → PASS

```powershell
git add src/menu.rs
git commit -m "feat: add shared menu model and config action handling"
```

---

### Task 11: Windows 平台基础（任务栏嵌入 + GDI 绘制）

**Files:**
- Create: `src/platform/windows/mod.rs`, `taskbar.rs`, `gdi.rs`

- [ ] **Step 1: `taskbar.rs` — 任务栏查找与定位计算**

公开函数（使用 `windows::Win32::UI::WindowsAndMessaging` / `Foundation`）：

```rust
/// 查找任务栏宿主窗口 Shell_TrayWnd
pub fn find_taskbar() -> Option<HWND>
/// 查找托盘通知区 TrayNotifyWnd
pub fn find_tray_notify(taskbar: HWND) -> Option<HWND>
/// 返回托盘区在屏幕坐标下的矩形；失败 None
pub fn tray_screen_rect(tray: HWND) -> Option<RECT>
/// 获取任务栏窗口矩形（屏幕坐标）
pub fn window_screen_rect(hwnd: HWND) -> Option<RECT>
/// 任务栏是否可见（高度 > 0 且在屏幕内）
pub fn taskbar_visible(taskbar: HWND) -> bool
/// 将监控条窗口嵌入宿主，并定位在托盘区左侧（relative 客户区坐标），垂直居中
pub fn embed_and_place(bar: HWND, taskbar: HWND, tray: HWND, bar_w: i32, dpi: u32) -> bool
```

实现要点：

- `FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())`。
- `FindWindowExW(taskbar, None, w!("TrayNotifyWnd"), PCWSTR::null())`。
- `GetWindowRect(hwnd, &mut rect)`。
- `embed_and_place`：
  1. `SetParent(bar, taskbar)`（若已在宿主下则跳过）；
  2. 取 tray 屏幕 rect 与 taskbar 屏幕 rect；
  3. 监控条高度 = taskbar 高度（满高），顶部 = taskbar.top；屏幕 x = tray.left - bar_w - 4*dpi/96（留 4px 间距，若超出 taskbar.left 则贴齐 taskbar.left）；
  4. 换算为相对 taskbar 客户区坐标：`client_x = screen_x - taskbar_rect.left`；`SetWindowPos(bar, HWND_TOP, client_x, 0, bar_w, taskbar_h, SWP_NOACTIVATE | SWP_SHOWWINDOW)`。
- `register_taskbar_created_msg() -> u32`：`RegisterWindowMessageW(w!("TaskbarCreated"))`（在 mod.rs 中调用一次）。

- [ ] **Step 2: `gdi.rs` — 字体、测量与绘制**

```rust
pub struct GdiResources {
    pub font: HFONT,
    pub font_px: f32,
    pub dpi: u32,
    pub scale: f32,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    width: i32,
    height: i32,
}

impl GdiResources {
    /// 创建内存 DC/位图与字体；font_px = font_size * dpi / 96（若 0 用 fallback 16px）
    pub fn new(hwnd: HWND, config: &Config, dpi: u32) -> Self
    /// 重建资源（配置字体变化 / 尺寸变化 / DPI 变化）
    pub fn rebuild(&mut self, hwnd: HWND, config: &Config, dpi: u32, width: i32, height: i32)
    /// 用 GDI 测量文本像素宽（SelectObject 字体 + GetTextExtentPoint32W）
    pub fn measure(&self, dc: HDC, text: &str) -> f32
    /// 绘制整个条：先擦背景（可选调用方传目标 DC），再画所有 cell；最后 BitBlt 到 paint_dc
    pub fn render(&self, paint_dc: HDC, layout: &BarLayout, theme: &Theme, config: &Config, taskbar_hwnd: HWND, hwnd: HWND)
    pub fn resize(&mut self, hwnd: HWND, width: i32, height: i32)
}
```

绘制规则：

- 背景：`WM_ERASEBKGND`（在 WndProc 中）或渲染前：若 `config.style.background == "auto"`：
  - 调用 `DrawThemeParentBackground(hwnd, hdc, &rect)`（动态加载 `uxtheme.dll` 的 `DrawThemeParentBackground` 函数指针：`GetProcAddress(GetModuleHandleW(w!("uxtheme.dll")), s!("DrawThemeParentBackground"))`；成功返回 S_OK 则不加底色，否则填 `theme.bg_fallback`）。
  - 若 `background` 为 `#RRGGBB` / `#AARRGGBB` 则解析为颜色（忽略 alpha），`FillRect` 纯色。
- 文本：`SetBkMode(hdc, TRANSPARENT)`；`SetTextColor(hdc, rgb.to_colorref())`；`SelectObject(hdc, font)`；`DrawTextW(hdc, &wide, &mut rect, DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_NOPREFIX)`。
  - 每个 cell：`row_top = row as i32 * row_height`，`row_height = height / layout.rows`；label 矩形 `(label_x, row_top, row_right, row_top+row_height)`；value 矩形类似用 `value_x`；右侧边界可给窗口宽度（DT_LEFT 不会溢出我们算的宽）。
  - label 颜色 `theme.label`；value 颜色 `theme.color_for(cell.severity)`。
- 双缓冲：始终画到 `mem_dc`，最后一次 `BitBlt(paint_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY)`。
- `WM_ERASEBKGND` 返回 1 并在 `WM_PAINT` 内擦背景（避免闪烁）。
- 结构体 Drop 时恢复 `old_bitmap`、`DeleteObject(font/bitmap)`、`DeleteDC(mem_dc)`。

- [ ] **Step 3: 编译检查**

Run: `cargo check`
Expected: 通过（此时 platform::windows 尚未接入，先确保模块能编译）。

- [ ] **Step 4: 提交**

```powershell
git add src/platform/windows
git commit -m "feat: add Windows taskbar embedding helpers and GDI rendering"
```

---

### Task 12: Windows 菜单、自启与主循环

**Files:**
- Create: `src/platform/windows/menu.rs`, `autostart.rs`
- Modify: `src/platform/windows/mod.rs`

- [ ] **Step 1: `autostart.rs`**

```rust
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "sysmon-bar";

/// 注册表 Run 键是否已有本程序项
pub fn is_enabled() -> bool
/// 启用/禁用开机自启（使用当前 exe 绝对路径，带引号）
pub fn set_enabled(enabled: bool) -> bool
```

实现：`RegOpenKeyExW(HKEY_CURRENT_USER, w!(RUN_KEY), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key)`；`RegQueryValueExW` / `RegSetValueExW` / `RegDeleteValueW`（`KEY_SET_VALUE` 打开，`KEY_QUERY_VALUE` 查询）；`RegCloseKey`。

- [ ] **Step 2: `menu.rs`**

```rust
/// 构建并弹出右键菜单，返回用户选中的动作（None = 取消）
pub fn show_menu(hwnd: HWND, config: &Config, autostart: bool) -> Option<MenuAction>
```

实现：
- `CreatePopupMenu()`；遍历 `crate::menu::build_menu(config, autostart)`：
  - `Separator` → `AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null())`；
  - `Item` → flags = `MF_STRING` + （勾选/radio 且 checked → `MF_CHECKED`）+ `MF_ENABLED`；`AppendMenuW(hmenu, flags.0, id as usize, PCWSTR(wide.as_ptr()))`；记录 `actions: Vec<MenuAction>`，id = `actions.len()`（1-based）。
- `GetCursorPos(&mut pt)`；`TrackPopupMenuEx(hmenu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, hwnd, None)`；返回值 > 0 → `Some(actions[ret-1].clone())`。
- `DestroyMenu(hmenu)`。

- [ ] **Step 3: `mod.rs` — 主循环与状态机**

```rust
pub fn run(mut config: Config, config_path: PathBuf) -> i32
```

要点：
1. `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`（失败忽略）。
2. 注册窗口类 `SysmonBarWnd`（`WNDCLASSW`：lpfnWndProc = wnd_proc，hInstance = GetModuleHandleW(None)，lpszClassName = w!("SysmonBarWnd")；`RegisterClassW`）。
3. 创建窗口：`CreateWindowExW(WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0), w!("SysmonBarWnd"), w!("sysmon-bar"), WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE, 0, 0, 10, 10, taskbar_hwnd_or_desktop, None, hinstance, None)`。先用 `HWND_MESSAGE`? 不需要：若找不到任务栏则先隐藏（`ShowWindow(SW_HIDE)`），拿到 `TaskbarCreated` 或重试定时器后再显示。
4. 用 `SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr)` 保存状态 `Box<AppState>`（在 WM_NCCREATE/WM_CREATE 时从 CREATESTRUCTW 的 lpCreateParams 取出）。`AppState` 字段：
   - `config: Config`, `config_path: PathBuf`, `collector: Collector`, `metrics: Metrics`, `theme: Theme`, `layout: Option<BarLayout>`, `gdi: Option<GdiResources>`, `dpi: u32`, `embedded: bool`, `taskbar: Option<HWND>`, `tray: Option<HWND>`, `taskbar_created_msg: u32`, `bar_w: i32`, `bar_h: i32`。
5. `SetTimer(hwnd, TIMER_ID=1, refresh_ms, None)`。
6. 主消息循环：`GetMessageW` + `TranslateMessage` + `DispatchMessageW`；`WM_QUIT` 退出返回 0。
7. `wnd_proc` 处理：
   - `WM_TIMER(1)`：调 `state.refresh(hwnd)`：更新 metrics、重新计算 layout（测量用 GDI）、必要时 resize/重定位、`InvalidateRect(hwnd, None, FALSE)`。
   - `WM_PAINT`：`BeginPaint` → 用 `gdi.render(...)` → `EndPaint`。
   - `WM_ERASEBKGND`：直接返回 1（背景在 render 中绘制）。
   - `WM_RBUTTONUP` / `WM_CONTEXTMENU`：`menu::show_menu` → 处理动作：
     - `apply_config_action` → `Changed`：`config.normalize()`、`config::save(&config_path, &config)`（失败 eprintln）、更新 theme、重排重绘；
     - `ToggleAutostart`：`autostart::set_enabled(!autostart::is_enabled())`；
     - `OpenConfig`：`ShellExecuteW(None, w!("open"), path_wide, None, None, SW_SHOW)`；
     - `Quit`：`PostQuitMessage(0)`。
   - `taskbar_created_msg`（wm == `state.taskbar_created_msg && != 0`）：重新执行 `state.attach_taskbar(hwnd)`。
   - `WM_DPICHANGED`：更新 dpi、重建 GDI、重新测量/定位。
   - `WM_DESTROY`：`KillTimer`、`PostQuitMessage(0)`。
   - 其余 `DefWindowProcW`。
8. 首启：`AppState::new` 后立即 `attach_taskbar(hwnd)`（找任务栏 + tray → `SetParent` → 计算 layout → resize 窗口 → 显示）；若失败：`ShowWindow(SW_HIDE)`，让定时器每次重试（内部节流 1 秒重试）。
9. 定位/重建逻辑：`refresh_layout` 计算 `font_px = font_size * dpi / 96`、`scale = dpi / 96.0`、`bar_h = taskbar_height`（从 `taskbar` 矩形取；找不到时 `letter_height*2 + padding` 兜底），调用 `layout::compute_layout` 得宽度；`SetWindowPos` 定位。
10. 退出前 `Drop` GDI 资源。

细节提示：
- Win32 消息里 `WM_TIMER` 的 wparam 是 timer id；`SetTimer` 返回值非 0 成功。
- `GetDpiForWindow(hwnd)` 需要 Win10 1607+；失败 fallback `GetDpiForSystem()` 或 96。
- `WNDCLASSW` 的 `lpfnWndProc` 用 `Some(wnd_proc)`。
- 在 `wnd_proc` 内访问 state：`let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;` 为空则 `DefWindowProcW`。
- 方式：`std::ptr::read`/引用 `&mut *ptr`（仅在消息循环线程访问，安全）。

- [ ] **Step 4: 编译检查**

Run: `cargo check`
Expected: 无错误。

- [ ] **Step 5: 提交**

```powershell
git add src/platform/windows
git commit -m "feat: wire Windows app loop, context menu and autostart"
```

---

### Task 13: `main.rs` + `platform/mod.rs` — CLI 与 `--check`

**Files:**
- Modify: `src/main.rs`
- Create: `src/platform/mod.rs`

- [ ] **Step 1: 实现 CLI**

`main.rs` 行为：

```
用法: sysmon-bar [--config <path>] [--check] [--help] [--version]
```

- `--help` → 打印中文用法并退出 0；
- `--version` → 打印 `sysmon-bar 0.1.0` 并退出 0；
- `--config <path>` 指定配置文件；
- `--check`：加载配置（不强制生成文件？设计文档：首次运行自动生成；`--check` 也走 `load_or_create`），创建 `Collector`，sleep 250ms → `update()` → 按 `enabled_ids()` 输出 `key=value` 每行一项 → 退出 0；
- 默认：`load_or_create` → `platform::run(config, config_path)` → 返回退出码；
- 未知参数：打印错误提示与用法，退出码 1。

`platform/mod.rs`：

```rust
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod linux;

pub fn run(config: crate::config::Config, config_path: std::path::PathBuf) -> i32 {
    #[cfg(windows)] { windows::run(config, config_path) }
    #[cfg(target_os = "linux")] { linux::run(config, config_path) }
    #[cfg(not(any(windows, target_os = "linux")))]
    { eprintln!("sysmon-bar 暂不支持当前操作系统"); 1 }
}
```

注意：`src/lib.rs` 中的 `platform` 模块需要声明 `pub mod windows` / `pub mod linux` 对 bin 可见——`lib.rs` 里 `pub mod platform;`（`platform/mod.rs` 内子模块 `mod windows;` 私有即可，`run` 公开）。

- [ ] **Step 2: 本机 `--check` 验证**

Run: `cargo run -- --check`
Expected: 输出 8 行（默认启用 8 项）`cpu_usage=...` / `mem_usage=...` / `net_up=...` 等；`gpu_*`/`cpu_temp`/`disk_temp` 可能为 `--`（取决于本机硬件）。

- [ ] **Step 3: 提交**

```powershell
git add src/main.rs src/platform/mod.rs
git commit -m "feat: add CLI entrypoint with --check mode and platform dispatch"
```

---

### Task 14: Windows 实机冒烟验证

**Files:** 无新增（可能微调 `src/platform/windows/*`）

- [ ] **Step 1: 构建 release**

Run: `cargo build --release`
Expected: `target\release\sysmon-bar.exe` 生成（体积约 1~2 MB）。

- [ ] **Step 2: 启动并验证任务栏嵌入**

后台启动 `target\release\sysmon-bar.exe`（PowerShell `Start-Process`），等待 2 秒：
- 用 `Get-Process sysmon-bar` 确认进程存活、内存占用（目标 < 30 MB）；
- 用 PowerShell 截图（System.Drawing CopyFromScreen 保存 PNG）并人工查看任务栏托盘区左侧是否出现两行指标文本（标签+绿色数值），与截图效果一致；
- 检查 `%APPDATA%\sysmon-bar\config.toml` 已生成；
- 若有问题（窗口被遮挡/位置不对/字体模糊），调整 `taskbar.rs` 定位（宿主窗口、坐标、层级）后重试。

- [ ] **Step 3: 验证右键菜单与配置持久化**

- 通过发送 `WM_RBUTTONUP` 或（更实际地）直接运行菜单逻辑对应的配置操作做单测验证；手工方式：用户可右键查看。若可行用 PowerShell/自动点击触发菜单并截屏确认菜单弹出；
- 手动验证：在 `config.toml` 中把 `layout = "one_row"` 或 `items.net_up = false`，重启程序确认界面变化；
- 停止测试进程（`Stop-Process -Name sysmon-bar`）。

- [ ] **Step 4: 提交修复与调整**

```powershell
git add -A
git commit -m "fix: tune Windows taskbar embedding based on smoke test"
```

---

### Task 15: Linux 字体渲染（`font.rs` + `draw.rs`）

**Files:**
- Create: `src/platform/linux/font.rs`, `src/platform/linux/draw.rs`
- Create: `src/platform/linux/mod.rs`（本任务先放占位）

- [ ] **Step 1: `font.rs`**

```rust
use std::collections::HashMap;
use std::path::PathBuf;
use fontdue::{Font, FontSettings, Metrics};
use crate::metrics::Rgb;

const CANDIDATE_FONTS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
];

pub struct FontManager {
    font: Font,
    pub px: f32,
    pub ascent: f32,
    pub descent: f32,   // 正数
    glyph_cache: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl FontManager {
    /// 加载字体：font_path 优先；否则遍历候选路径；对 TTC 尝试 collection_index 0..16 选能渲染 '中' 的 face
    pub fn load(font_path: &str, px: f32) -> Result<Self, String>
    /// 文本像素宽度（逐字 advance_width 求和）
    pub fn measure(&mut self, text: &str) -> f32
    /// 将文本绘制到 RGBA 缓冲（blend 到已有像素）
    pub fn draw_text(&mut self, buf: &mut [u8], buf_w: usize, buf_h: usize, x: f32, baseline_y: f32, text: &str, color: Rgb)
}
```

要点：
- `FontSettings { collection_index, scale: 40.0, ..Default::default() }`；对每个候选 index 尝试 `Font::from_bytes(data.clone(), settings)`，并检查 `font.metrics('中', px).width > 0`（或用 `font.has_glyph` 若版本提供；否则 `rasterize('中', px).1.iter().any(|&a| a > 0)`）。
- 候选路径全部不存在时，兜底扫描目录：`/usr/share/fonts` 下递归最多 4 层查找文件名包含 `NotoSansCJK`/`wqy`/`SourceHanSans` 的 `.ttf/.ttc/.otf`（用 std::fs 简单递归，不引入 walkdir）。
- 加载失败返回 `Err("未找到中文字体，请安装 fonts-noto-cjk（Debian/Ubuntu: sudo apt install fonts-noto-cjk）")`。
- `ascent/descent` 从 `font.horizontal_line_metrics(px)` 取（缺省 ascent = px*0.8, descent = px*0.2；descent 取绝对值）。
- glyph 渲染：`let (m, bitmap) = font.rasterize(ch, px);`（缓存于按 `(ch, px.to_bits())`）；绘制：`gx = pen_x as i32 + m.xmin`，`gy = baseline_y as i32 - m.ymin - m.height as i32`；遍历 bitmap（宽 m.width 高 m.height，灰度 alpha）与目标像素做 alpha blend：`dst = dst*(1-a) + color*a`。
- `pen_x` 累加 `m.advance_width`；空格无 bitmap 只推进。

- [ ] **Step 2: `draw.rs`**

```rust
/// 创建 RGBA（实际 4 字节/像素）背景缓冲并用主题底色填充
pub fn new_buffer(width: u16, height: u16, bg: Rgb) -> Vec<u8>
/// 画整个 BarLayout 到缓冲
pub fn render_bar(buf: &mut [u8], buf_w: u16, buf_h: u16, layout: &BarLayout, theme: &Theme, font: &mut FontManager)
/// RGBA 缓冲 → X11 ZPixmap 字节（按 bits_per_pixel: 32 → B,G,R,0；24 → B,G,R）
pub fn to_x11_pixels(rgba: &[u8], bits_per_pixel: u8) -> Vec<u8>
/// PutImage 呈现到窗口
pub fn present(conn: &impl Connection, win: Window, gc: Gcontext, buf: &[u8], width: u16, height: u16, depth: u8, bpp: u8) -> Result<(), Box<dyn std::error::Error>>
```

`render_bar`：每行高度 = `buf_h / layout.rows`；行内垂直居中：`baseline = row_top + (row_h + ascent - descent) / 2`（近似 `row_top + (row_h - (ascent+descent))/2 + ascent`）；label 颜色 `theme.label`，value 颜色 `theme.color_for(cell.severity)`，x 用 `cell.label_x` / `cell.value_x`。

- [ ] **Step 3: 编译（本机 Windows 不编译 linux 模块，仅语法检查经 `cargo check --target x86_64-unknown-linux-gnu` 在 Task 18 做）**

- [ ] **Step 4: 提交**

```powershell
git add src/platform/linux
git commit -m "feat: add Linux font rendering and software drawing"
```

---

### Task 16: Linux X11 嵌入/dock（`embed.rs`）

**Files:**
- Create: `src/platform/linux/embed.rs`

- [ ] **Step 1: 实现**

```rust
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarMode {
    /// 嵌入已有面板窗口（reparent 到 panel）
    Embedded { panel: Window, x: i16, y: i16 },
    /// 独立 dock 窗口贴边
    Dock { position: DockPosition, screen_w: i32, screen_h: i32, height: u16 },
}

/// 查找候选面板窗口（_NET_WM_WINDOW_TYPE 含 _NET_WM_WINDOW_TYPE_PANEL 或带非零 _NET_WM_STRUT/_NET_WM_STRUT_PARTIAL），取面积最大者
pub fn find_panel(conn: &RustConnection, root: Window, atoms: &Atoms) -> Option<Window>

pub struct Atoms { pub wm_window_type: Atom, pub wm_window_type_panel: Atom, pub wm_window_type_dock: Atom,
    pub wm_strut: Atom, pub wm_strut_partial: Atom, pub wm_state: Atom, pub wm_state_skip_taskbar: Atom,
    pub wm_state_skip_pager: Atom, pub motif_wm_hints: Atom }

impl Atoms { pub fn intern(conn: &RustConnection) -> Result<Atoms, Box<dyn std::error::Error>> }

/// 读取窗口 geometry（相对父窗口）与 root 平移后的屏幕坐标；用 translate_coordinates
pub fn window_abs_rect(conn: &RustConnection, root: Window, win: Window) -> Option<(i16, i16, u16, u16)>

/// 创建监控条窗口（无边框）。
/// mode=Embedded: 创建 parent=root 的普通窗口；若嵌入失败由调用方重新创建 dock 窗口
pub fn create_bar_window(conn: &RustConnection, root: Window, depth: u8, visual: Visualid, w: u16, h: u16, event_mask: EventMask) -> Result<Window, Box<dyn std::error::Error>>

/// 把窗口 reparent 进面板并定位（embed_side = Right/Left），返回 (x, y)
pub fn embed_into_panel(conn: &RustConnection, win: Window, panel: Window, panel_w: u16, panel_h: u16, bar_w: u16, bar_h: u16, side: EmbedSide) -> Result<(i16, i16), Box<dyn std::error::Error>>

/// 配置为 dock 模式（窗口类型 DOCK、无装饰、跳过任务栏、置顶、struts 贴边）
pub fn make_dock(conn: &RustConnection, win: Window, atoms: &Atoms, pos: DockPosition, screen_w: i32, screen_h: i32, height: u16) -> Result<(), Box<dyn std::error::Error>>
```

要点：
- intern atoms：`conn.intern_atom(false, b"_NET_WM_WINDOW_TYPE")?.reply()?.atom` 等；`_MOTIF_WM_HINTS`。
- `create_bar_window`：`conn.generate_id()?`；`conn.create_window(0, win, root, 0, 0, w, h, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new().background_pixel(bg).event_mask(mask))?`；`event_mask = EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::STRUCTURE_NOTIFY`。
- 面板检测：`conn.query_tree(root)?.reply()?.children`；对每个子窗口读取 `_NET_WM_WINDOW_TYPE`（`get_property` 按 32 位）；或读取 `_NET_WM_STRUT_PARTIAL`/`_NET_WM_STRUT` 四元组任一非零。取面积最大者。
- 嵌入：`conn.reparent_window(win, panel, x, y)?; conn.map_window(win)?; conn.flush()?;` x/y：`side=Right` → `panel_w.saturating_sub(bar_w)` 留 4px 右距：`(panel_w as i32 - bar_w as i32 - 4).max(0) as i16`；`Left` → 4。y：`(panel_h as i32 - bar_h as i32)/2`。
- dock：`change_property32(PropMode::REPLACE, win, atoms.wm_window_type, AtomEnum::ATOM, &[atoms.wm_window_type_dock])`；`_NET_WM_STATE` = `[skip_taskbar, skip_pager]`；`_MOTIF_WM_HINTS` = `[2u32, 0, 0, 0, 0]`；`_NET_WM_STRUT_PARTIAL`（12 个 u32，按 top/bottom 设置左/右/上/下与起止范围）；同时设 `_NET_WM_STRUT`（4 个 u32）兼容；`configure_window` 定位在屏幕顶部/底部。
- 若 reparent 后收到 `BadMatch` 等 X11 错误：`conn.check()`? x11rb 的错误在 `poll_for_event` 中以 `Event::Error` 出现；`reparent_window` 返回的 cookie `.check()` 会返回 Result（`VoidCookie::check` 存在？x11rb: `cookie.check()` 在 `x11rb::cookie::Cookie` 上存在（`check` 方法）。用它捕获错误 → 调方回退 dock。

- [ ] **Step 2: 提交**

```powershell
git add src/platform/linux/embed.rs
git commit -m "feat: add X11 panel detection and embed/dock windowing"
```

---

### Task 17: Linux 菜单、自启与主循环（`menu.rs` / `autostart.rs` / `mod.rs`）

**Files:**
- Create: `src/platform/linux/menu.rs`, `autostart.rs`
- Modify: `src/platform/linux/mod.rs`

- [ ] **Step 1: `autostart.rs`**

```rust
/// ~/.config/autostart/sysmon-bar.desktop 是否存在且启用
pub fn is_enabled() -> bool
/// 写入或删除 .desktop 文件；成功返回 true
pub fn set_enabled(enabled: bool) -> bool
```

内容模板：

```ini
[Desktop Entry]
Type=Application
Name=sysmon-bar
Comment=Lightweight system monitor bar
Exec=<exe绝对路径>
X-GNOME-Autostart-enabled=true
Terminal=false
```

路径：`$XDG_CONFIG_HOME/autostart/sysmon-bar.desktop`（回退 `$HOME/.config/autostart/...`），目录不存在时 `create_dir_all`。

- [ ] **Step 2: `menu.rs` — 自绘弹出菜单**

```rust
pub struct MenuWindow { /* win, w, h, items: Vec<(Rect, MenuAction)>, ... */ }

/// 打开菜单窗口（override-redirect、置顶），返回菜单窗口句柄与布局数据；绘制用 font 模块
pub fn open_menu(
    conn: &RustConnection,
    root: Window,
    depth: u8,
    visual: Visualid,
    x: i16,
    y: i16,
    config: &Config,
    autostart: bool,
    font: &mut FontManager,
    draw_buf: &mut Vec<u8>, // 可复用缓冲（可为空）
) -> Result<MenuWindow, Box<dyn std::error::Error>>

impl MenuWindow {
    /// 命中检测：返回点击坐标对应的动作（若在窗口外/空白处返回 None 并建议关闭）
    pub fn hit_test(&self, x: i16, y: i16) -> MenuHit
}
pub enum MenuHit { Action(MenuAction), Separator, Outside }
```

实现要点：
- 菜单宽度 = 最长项文本宽 + 勾选列宽（约 18px）+ padding ×2；每项行高 = font.px + 10；分隔线高 7px；总高 = 各行之和 + 上下 padding。
- 新建窗口：`CreateWindowAux::new().override_redirect(1).background_pixel(bg).event_mask(BUTTON_PRESS | BUTTON_RELEASE | EXPOSURE)`，parent=root，置于指针位置，`x = min(cursor_x, screen_w - w)`。
- 绘制：深色背景 `#F0202020`、边框 `#1A1A1A`、文字 `#E6E6E6`；勾选项前画 "✓"（用字体或 "●"），radio 用 "•"/空格；行动项正常显示。用 `draw.rs` 的 PutImage 呈现。
- 事件循环内处理 `ButtonPress`：若 time 在打开后过短（<100ms 防吞点击）忽略；否则 `hit_test` → `Action(a)` 返回给主循环处理，`Outside`/`Separator` 关闭菜单窗口（`destroy_window`）。
- 键盘 Escape 不处理（无键盘抓取）；点击别处即关闭（`grab_pointer` 可选；简化：菜单 `override_redirect` + 事件仅在菜单窗口；点击外部 v1 可能需点击两次，可接受；或 `grab_pointer(true, ...)` 后所有点击都会到菜单窗口，坐标全局 → 需换算到菜单局部坐标，再 `ungrab_pointer`。**采用 grab_pointer 方案**）。

- [ ] **Step 3: `mod.rs` — X11 主循环**

```rust
pub fn run(mut config: Config, config_path: PathBuf) -> i32
```

流程：
1. `x11rb::connect(None)`；失败则打印中文提示（需要 X11/XWayland）返回 2。
2. 取 `screen = &conn.setup().roots[screen_num]`；`root`、width/height、`root_depth`、`root_visual`；查 `pixmap_formats` 得 depth 对应的 `bits_per_pixel`（用于像素转换）。
3. `FontManager::load(&config.linux.font_path, font_px)`；失败 `eprintln!` 提示并返回 2。`font_px = config.style.font_size as f32`。
4. intern atoms；查找 panel；确定模�式：找到 panel → 创建窗口并尝试嵌入（`check()` 捕获失败）→ 失败回退 dock；没找到 → 直接 dock。
5. 初始采集 `let mut collector = Collector::new(); let mut metrics = collector.update();` 计算 layout（scale=1.0，高度：嵌入模式 = panel 高度 → 但条高应取 panel_h，字体垂直居中；dock 模式 = `(font_px * 1.3 * rows + 8).ceil()`）；创建窗口并映射；首次 paint。
6. 主循环（每次 20ms sleep）：
   - 轮询 `conn.poll_for_event()` 直到 None：
     - `Event::Expose` → 重绘；
     - `Event::ButtonPress`：若 `button == 3`（右键）且菜单未开 → 打开菜单；若菜单开 → 命中处理（见 Task 17 Step 2）；
     - `Event::DestroyNotify`/`ConfigureNotify`（panel 变化）→ 重新嵌入/重排；
     - `Event::Error` → 忽略/记录（reparent 失败已在初始处理）；
   - 若到刷新时间：`metrics = collector.update()`；重算 layout；宽度/高度变化则 `configure_window` 并可能需要重新定位（嵌入模式 x 依 panel_w 变）；重绘；`next_refresh = now + Duration::from_millis(config.general.refresh_ms)`；
   - 菜单动作处理：`apply_config_action` → Changed：`config.normalize()`、`save`、重算 layout、重绘；`ToggleAutostart` → `autostart`；`OpenConfig` → `Command::new("xdg-open").arg(&config_path).spawn()`；`Quit` → 清理窗口（destroy_window / 若嵌入父窗口面板无需特殊处理），返回 0。
7. 退出前：`conn.destroy_window(win)`、`conn.flush()`。

轮询 `Event` 变体的具体字段名以 x11rb 0.14 为准（如 `Event::ButtonPress(ev)` / `Event::Expose(ev)` / `Event::ConfigureNotify(ev)`）。

- [ ] **Step 4: 提交**

```powershell
git add src/platform/linux
git commit -m "feat: add Linux X11 main loop, self-drawn menu and autostart"
```

---

### Task 18: 交叉编译检查、最终验收与提交

**Files:** 微调各文件

- [ ] **Step 1: Linux 目标编译检查**

Run:
```powershell
rustup target add x86_64-unknown-linux-gnu
cargo check --target x86_64-unknown-linux-gnu
```
Expected: 全部 Linux 模块编译通过（若有错误，修复 `src/platform/linux/*` 与 `#[cfg(target_os = "linux")]` 代码）。注意：本机无 Linux 链接器，仅做 `cargo check`。

- [ ] **Step 2: 全量测试**

Run: `cargo test`
Expected: 所有单元测试 PASS。

- [ ] **Step 3: Release 构建 + Windows 实机复测**

Run: `cargo build --release`；记录 exe 大小；启动后按 Task 14 的步骤复查任务栏显示、`--check`、配置持久化；确认进程内存占用。

- [ ] **Step 4: 追加 Linux 实机验证说明到本计划文档末尾**

在计划文档末尾添加「Linux 实机验证步骤」小节（`cargo build --release`、`./target/release/sysmon-bar --check`、X11 桌面启动观察嵌入或 dock、右键菜单切换项、检查 `~/.config/sysmon-bar/config.toml` 与 `~/.config/autostart/sysmon-bar.desktop`、Wayland 下的提示行为）。

- [ ] **Step 5: 最终提交**

```powershell
git add -A
git commit -m "chore: final verification and Linux docs"
```

---

## Self-Review 结果

- **Spec 覆盖检查**：
  - 指标 9 项采集/格式/阈值 → Task 2/3/6/7/8/9；显示与布局 → Task 5/11/15；Windows 嵌入、菜单、自启、TaskbarCreated、DPI → Task 11/12/14；Linux 嵌入/dock/字体/菜单/自启 → Task 15/16/17；配置规范与损坏回退 → Task 4；错误处理 → 各模块对应分支；测试策略 → 各任务单测 + Task 14/18；已知限制 → spec §12。
  - CLI `--config/--check/--help/--version` → Task 13。
  - 网速物理网卡过滤 → Task 6/7。PDH 聚合 → Task 6/8。hwmon → Task 6/9。WMI 温度 → Task 9。NVML 动态加载 → Task 8。
- **占位符扫描**：无 TBD/TODO；未定之处仅限“以编译实测为准”的库签名适配说明。
- **类型一致性**：`MetricId` / `Metrics` / `Theme` / `Config` / `CellLayout` / `BarLayout` / `MenuAction` / `Collector::update() -> Metrics` 在各任务间保持一致。

---

## 执行记录：与计划的偏差

- **Windows 任务栏实现**：计划为 "SetParent 子窗口嵌入 Shell_TrayWnd"。实机验证发现 Windows 11 任务栏由 XAML/DirectComposition 合成，GDI 子窗口不可见（`WindowFromPoint` 能命中但屏幕不显示绘制内容）。改为 `WS_POPUP` 顶层置顶覆盖窗口（`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST`）+ 采样任务栏背景色实现无缝背景，最终已在 Win11 实机验证通过。详见 spec §7。
- **NVML 依赖**：计划用 `nvml-wrapper`，实际改用 `libloading` 直接动态加载 `nvml.dll` / `libnvidia-ml.so.1`（少一个依赖、控制更直接）。
- **Windows crate 版本**：`windows = "0.61"`（本机已有缓存；0.101 下载受阻且 API 差异小）。
- **Windows 菜单/指标细节**：`menu.rs` 抽为平台无关模块，两个平台共用同一份菜单模型与 `apply_config_action`；`--check` 输出顺序遵循 `items.order`。
- **Linux `background = "auto"`**：使用主题底色（light `#F3F3F3` / dark `#202020`），而不是 spec 早期写的固定 `#202020`，避免默认浅色主题下深色文字配深色背景不可读。已在 spec §6 同步修订。

## Linux 实机验证步骤

本机为 Windows，无法实机运行 Linux 代码；已完成 `cargo check --target x86_64-unknown-linux-gnu` 交叉编译检查（需 `rustup target add x86_64-unknown-linux-gnu`，仅检查不链接）。在 Linux 实机请按以下步骤验证：

1. **构建与单测**
   ```bash
   # 需要 Rust 工具链（1.98+）
   cargo test
   cargo build --release
   ls -lh target/release/sysmon-bar
   ```
   预期：全部单元测试通过；生成单个可执行文件。

2. **采集自检（不需要图形界面）**
   ```bash
   ./target/release/sysmon-bar --check
   ```
   预期：输出 `cpu_usage=...` 等 8 行（`cpu_temp` 默认关闭）；温度指标来自 `/sys/class/hwmon`，无对应硬件或权限时显示 `--`。

3. **X11 桌面运行**
   ```bash
   echo $XDG_SESSION_TYPE   # 需要 x11（或 XWayland）
   ./target/release/sysmon-bar
   ```
   - 有面板（xfce4-panel / lxpanel / tint2 等）：预期附着在面板右侧（`[linux] embed_side = "right"` 可改 left），日志无报错。
   - 无面板或 reparent 失败：stderr 会提示"嵌入面板失败（…），回退为 dock 贴边条"或直接以 dock 模式出现在屏幕顶部（`dock_position = "bottom"` 可改底部）。
   - 查看是否出现两行指标（标签深色、数值绿色，默认浅色主题、`#F3F3F3` 背景）。
   - 纯 Wayland（无 DISPLAY）：预期输出中文提示并以退出码 2 退出。
   - 缺中文字体：预期提示安装 `fonts-noto-cjk`；安装后重试，或在 `~/.config/sysmon-bar/config.toml` 的 `[linux] font_path` 指定字体文件。

4. **右键菜单与配置持久化**
   - 在监控条上点右键：预期弹出深色自绘菜单（勾选项 ✓、单选 ●、分隔线、中文标签）。
   - 点击"CPU 使用率"取消勾选：预期监控条立即少一项，且 `~/.config/sysmon-bar/config.toml` 中 `cpu_usage = false`；再次勾选恢复。
   - 依次验证：GPU 使用率、内存占用率、网络上行/下行、CPU 频率、GPU 温度、磁盘温度、CPU 温度；单行/双行；浅色/深色主题；刷新间隔 0.5/1/2/5 秒；打开配置文件（调用 `xdg-open`）；退出。
   - 取消最后一个启用项：预期被忽略（至少保留 1 项）。

5. **开机自启**
   - 菜单勾选"开机自启"：预期生成 `~/.config/autostart/sysmon-bar.desktop`，`Exec=` 指向当前可执行文件绝对路径。
   - 取消勾选：预期文件被删除。

6. **panel 变化与退出**
   - 调整/重启面板后观察监控条跟随（面板 `ConfigureNotify` 触发重新定位）。
   - 退出后确认进程结束，无残留窗口或指针抓取。
