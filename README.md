# sysmon-bar

轻量级跨平台系统监控条：在 Windows 任务栏 / Linux X11 面板上显示 CPU、GPU、内存、网速、温度等核心指标，支持右键自定义展示项。

Rust 单二进制：release 版约 410 KB，运行期私有内存约 21 MB，不依赖 GUI 框架。

## 特性

- 两行紧凑显示（可切单行），风格参考 TrafficMonitor：
  ```
  CPU 3.89%  GPU 0.00%  内存 81.9%  ▲ 15.0KB/s
  CCLK 2.5GHz  GPU 45.0℃  磁盘 31.0℃  ▼ 18.8KB/s
  ```
- **9 个可选指标**：CPU 使用率、CPU 频率、GPU 使用率、GPU 温度、内存占用率、网络上行、网络下行、CPU 温度、磁盘温度。
- **右键菜单自定义**：勾选/取消任意指标、单行/双行切换、浅色/深色主题、刷新间隔（0.5/1/2/5 秒）、开机自启、打开配置文件、退出。修改立即生效并持久化到 TOML。
- **阈值变色**：百分比 ≥80% 警示色、≥90% 严重色；温度 ≥75℃ / ≥85℃；阈值和颜色可在配置中调整。
- **Windows**：在任务栏托盘区左侧悬浮显示（Win11 任务栏由 XAML/DirectComposition 合成，第三方子窗口不可见，因此采用置顶无边框覆盖窗口 + 采样任务栏背景色无缝融合）；支持 DPI 缩放、任务栏自动隐藏跟随、explorer 重启恢复；原生 GDI 双缓冲绘制。
- **Linux（X11）**：检测面板窗口尝试 reparent 嵌入，失败或无面板自动回退为 dock 贴边条；fontdue 软件渲染系统中文字体，自绘右键菜单，XDG 开机自启。纯 Wayland（无 XWayland）暂不支持。

## 构建

需要 Rust 1.98+。

```bash
cargo test
cargo build --release
```

产物：`target/release/sysmon-bar.exe`（Windows）/ `target/release/sysmon-bar`（Linux）。

## 使用

```bash
sysmon-bar                       # 启动监控条
sysmon-bar --check               # 采集一次并打印各指标后退出
sysmon-bar --config <path>       # 指定配置文件路径
sysmon-bar --help / --version
```

- 配置文件默认位置：
  - Windows：`%APPDATA%\sysmon-bar\config.toml`
  - Linux：`$XDG_CONFIG_HOME/sysmon-bar/config.toml`（缺省 `~/.config/sysmon-bar/config.toml`）
- 首次运行自动生成带注释的默认配置；配置损坏时自动备份为 `config.toml.bak` 并恢复默认值。
- 在监控条上点击右键打开设置菜单。

## 配置说明

```toml
[general]
refresh_ms = 1000          # 刷新间隔（毫秒），范围 200..=10000
layout = "two_rows"        # "two_rows" 双行 | "one_row" 单行

[style]
theme = "light"            # "light" 浅色任务栏 | "dark" 深色任务栏
font_family = "Microsoft YaHei UI"
font_size = 13
background = "auto"        # "auto" 透传/采样背景 | "#RRGGBB" 纯色
label_color = ""           # 留空用主题默认；可填 "#RRGGBB"
value_color = ""
warn_color = ""
crit_color = ""
warn_percent = 80.0
crit_percent = 90.0
temp_warn = 75.0
temp_crit = 85.0

[items]
cpu_usage = true
cpu_freq = true
gpu_usage = true
gpu_temp = true
mem_usage = true
net_up = true
net_down = true
cpu_temp = false
disk_temp = true
order = ["cpu_usage", "gpu_usage", "mem_usage", "net_up", "cpu_freq", "gpu_temp", "disk_temp", "net_down", "cpu_temp"]

[linux]
embed_side = "right"       # 嵌入面板时的位置 "right" | "left"
dock_position = "top"      # dock 回退时贴边 "top" | "bottom"
font_path = ""             # 留空自动查找中文字体
```

注：通过右键菜单保存配置时会全量重写 `config.toml`（手工添加的注释不保留）。

## 指标数据来源

| 指标 | Windows | Linux |
|---|---|---|
| CPU 使用率 / 频率 / 内存 | sysinfo | sysinfo |
| GPU 使用率 | NVML → 回退 PDH `GPU Engine` 计数器 | NVML → 回退 amdgpu hwmon |
| GPU 温度 | NVML | NVML → hwmon |
| 网速 | sysinfo（过滤虚拟网卡） | sysinfo（过滤虚拟网卡） |
| CPU / 磁盘温度 | WMI 尽力采集（权限不足或硬件不支持时显示 `--`） | `/sys/class/hwmon` |

不可用的指标显示 `--`，不影响其他指标。

## 已知限制

- Windows 的 CPU/磁盘温度通过 WMI 尽力采集，部分机器可能长期显示 `--`。
- 任务栏使用主题强调色或半透明效果时，Windows 的 `background = "auto"` 采样底色为近似值，可手动配置 `background = "#RRGGBB"`。
- Linux 各桌面面板对外部子窗口 reparent 兼容性不一，失败会自动回退 dock 条；Linux 侧仅完成交叉编译检查，需在 X11 实机验证（详见 [实施计划](docs/superpowers/plans/2026-12-19-sysmon-bar.md) 末尾步骤）。
- 纯 Wayland 环境不支持。

## 文档

- 设计文档：[docs/superpowers/specs/2026-12-19-sysmon-bar-design.md](docs/superpowers/specs/2026-12-19-sysmon-bar-design.md)
- 实施计划与 Linux 验证步骤：[docs/superpowers/plans/2026-12-19-sysmon-bar.md](docs/superpowers/plans/2026-12-19-sysmon-bar.md)

## 开源协议

[MIT](LICENSE)
