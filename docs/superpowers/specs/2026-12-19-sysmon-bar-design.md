# sysmon-bar 轻量任务栏监控条 — 设计文档

- 日期：2026-12-19
- 状态：已确认（用户已审阅设计）
- 项目目录：`d:\msa2\Pictures\winos\status`
- 参考效果：Windows 任务栏托盘区左侧的紧凑双行监控条（截图中显示 `CPU 3.89% GPU 0.00% 内存 81.9% ▲15.0KB` / `CCLK 2.5GHz GPU 0.00℃ 磁盘 31.0℃ ▼18.8KB`）

## 1. 背景与目标

做一个轻量级的系统监控条，直接嵌入系统任务栏/面板显示主机核心指标与占用率。要求：

- 轻量：Rust 单二进制，不引入 GUI 框架；目标体积 1~2 MB，常驻内存约 10~20 MB。
- 可自定义：右键菜单勾选要展示的指标、切换单行/双行、主题、刷新间隔等，配置持久化到 TOML。
- 跨平台：Windows 原生嵌入任务栏；Linux（X11）尝试嵌入面板，失败回退 dock 贴边条。

## 2. 范围

**本版包含：**

- 指标：`cpu_usage`、`cpu_freq`、`gpu_usage`、`gpu_temp`、`mem_usage`、`net_up`、`net_down`、`cpu_temp`、`disk_temp`。
- Windows：任务栏嵌入、GDI 双缓冲自绘、原生右键菜单、开机自启（注册表 Run）。
- Linux（X11）：面板嵌入/dock 回退、fontdue 软件渲染、自绘右键菜单、XDG 自启 `.desktop`。
- TOML 配置：默认值、首次生成、读写、损坏回退。
- CLI：`--config <path>`、`--check`（采集一次打印指标后退出）、`--help`、`--version`。

**本版不包含：**

- 独立设置窗口、托盘图标、鼠标悬停提示/点击历史曲线。
- Windows CPU/磁盘温度的驱动程序级采集（只做 WMI 尽力采集）。
- Wayland 原生面板集成（waybar/polybar 模块输出不在本版；纯 Wayland 仅输出提示并退出）。
- 开机自启之外的安装包/安装器。

## 3. 技术选型

候选方案：

| 方案 | 描述 | 结论 |
|---|---|---|
| A. 原生 API 直写 | Windows 用 `windows` crate 调 Win32（子窗口 SetParent 嵌入 + GDI 自绘 + TrackPopupMenu）；Linux 用 `x11rb` + `fontdue` | **采用**：最轻、效果最贴近截图，代价是平台层代码量最大 |
| B. winit + softbuffer | 一套窗口层跨平台 | 否：winit 不支持被外部窗口 SetParent 接管，事件/尺寸兼容风险高 |
| C. egui/slint | GUI 框架 | 否：二进制 10 MB+、内存几十 MB，不符合轻量目标 |

依赖（尽量少）：

- 公用：`sysinfo`、`serde`（derive）、`toml`
- Windows：`windows`（Win32 API：窗口、GDI、菜单、PDH、注册表、Shell）
- Linux：`x11rb`、`fontdue`
- GPU：`nvml-wrapper`（动态加载 NVML，缺失/失败时静默降级不崩溃）

## 4. 总体架构

单一 crate `sysmon-bar`（bin），模块按职责拆分，每个文件聚焦单一职责：

```
src/
├─ main.rs            入口：CLI 参数、加载配置、启动平台事件循环或 --check
├─ config.rs          Config 结构、默认值、路径解析、读写、损坏回退、字段修改方法
├─ metrics.rs         MetricId 枚举（9 个）、显示标签、值类型、阈值判定与取色
├─ format.rs          指标值 → 文本（百分比/频率/温度/网速自动单位）
├─ layout.rs          单行/双行排版：启用项过滤、行切分、每格尺寸与总宽度
├─ collector/
│  ├─ mod.rs          Metrics 快照结构 + 采集调度（先更新 delta 再产出）
│  ├─ sys.rs          sysinfo：CPU 使用率/频率、内存、网速（物理网卡过滤）
│  ├─ gpu.rs          NVML 动态加载（使用率/温度，跨平台）；Windows 回退 PDH GPU Engine
│  ├─ hwmon.rs        Linux /sys/class/hwmon：amdgpu 使用率、GPU/CPU/磁盘温度
│  ├─ wmi.rs          Windows WMI 温度尽力采集（CPU/磁盘，失败为 None，仅 Windows 编译）
│  └─ parse.rs        纯函数：PDH 实例聚合、hwmon 目录解析、网卡过滤（可单测）
└─ platform/
   ├─ mod.rs          平台入口声明与公共常量
   ├─ windows/
   │  ├─ mod.rs       消息循环、定时器、状态机（嵌入/重定位/菜单回调/保存配置）
   │  ├─ taskbar.rs   查找 Shell_TrayWnd/TrayNotifyWnd、SetParent、定位、TaskbarCreated
   │  ├─ gdi.rs       双缓冲绘制：字体、文本测量、背景擦除、逐格绘制
   │  ├─ menu.rs      右键菜单构建与 ID 映射
   │  └─ autostart.rs 注册表 Run 键读写
   └─ linux/
      ├─ mod.rs       X11 连接、事件循环、刷新调度
      ├─ embed.rs     面板检测、reparent 嵌入、dock 回退与 strut
      ├─ font.rs      字体查找、TTC face 选择、字形缓存
      ├─ draw.rs      RGBA 缓冲绘制、PutImage 呈现
      ├─ menu.rs      自绘弹出菜单窗口
      └─ autostart.rs XDG autostart .desktop 读写
```

数据流（单线程，无后台线程）：

```
定时器(每 refresh_ms) → Collector::update(&mut self) → Metrics 快照
      → metrics 阈值判定 + format 文本 → layout 计算行/坐标
      → 平台绘制（GDI / RGBA 软渲染）→ 呈现
菜单事件 → Config 修改（校验） → 保存 TOML → 重新 layout → 立即重绘
```

`--check` 模式：初始化 Collector，调用两次 update（间隔约 200 ms，保证使用率/网速 delta 有效），打印 `id=值` 文本后退出。

## 5. 指标定义与采集

| id | 显示标签 | 文本格式 | 类型 | Windows 来源 | Linux 来源 |
|---|---|---|---|---|---|
| `cpu_usage` | `CPU` | `{:.2}%` | 百分比 | sysinfo 全局 CPU | sysinfo 全局 CPU |
| `cpu_freq` | `CCLK` | `{:.1}GHz` | 频率 | sysinfo 主频（失败回退 NtPowerInformation） | sysinfo（/proc/cpuinfo） |
| `gpu_usage` | `GPU` | `{:.2}%` | 百分比 | NVML 利用率 → 回退 PDH `\GPU Engine(*)\Utilization Percentage` | NVML → 回退 amdgpu hwmon `gpu_busy_percent` |
| `gpu_temp` | `GPU` | `{:.1}℃` | 温度 | NVML 温度 | NVML 温度 → 回退 hwmon（amdgpu 等） |
| `mem_usage` | `内存` | `{:.1}%` | 百分比 | sysinfo 内存 used/total | sysinfo 内存 used/total |
| `net_up` | `▲` | 网速格式 | 速率 | sysinfo Networks delta / 实际间隔 | 同左 |
| `net_down` | `▼` | 网速格式 | 速率 | 同左 | 同左 |
| `cpu_temp` | `CPU` | `{:.1}℃` | 温度 | WMI `MSAcpi_ThermalZoneTemperature` 尽力（需管理员，失败为 None） | hwmon（coretemp/k10temp/zenpower，优先 `temp1_input`/Package 标签） |
| `disk_temp` | `磁盘` | `{:.1}℃` | 温度 | WMI `MSFT_StorageReliabilityCounter` 尽力（失败为 None） | hwmon（nvme/drivetemp，取最高有效温度） |

采集规则：

- 值为 `Option<f32>`（速率为 `Option<f64>` 字节/秒）；`None` 表示不可用，显示 `--`（不带单位）。
- 网速单位：`< 1024 KB/s` 显示 `{:.1}KB/s`；`< 1024 MB/s` 显示 `{:.1}MB/s`；否则 `{:.2}GB/s`。按 1024 进制，字节/秒 → KB/s 除以 1024。
- 网速统计排除 `lo`/回环与常见虚拟网卡名（`docker`、`veth`、`br-`、`virbr`、`vmnet`、`vEthernet`、`Loopback`、`Teredo`、`isatap`、`WSL` 等），按“接口列表过滤后总和”计算。
- PDH GPU Engine 聚合（纯函数）：枚举 `\GPU Engine(*)\Utilization Percentage` 实例；实例名含 `engtype_3D` 的实例求和并 `clamp(0, 100)` 作为使用率；若无 3D 实例则取所有实例最大值；实例名解析必须容错（含 `pid_..._luid_..._phys_..._eng_..._engtype_...` 结构）。
- NVML 动态加载失败（无 NVIDIA 驱动/库）时静默降级，不报错弹窗。
- Linux hwmon 解析：读取 `/sys/class/hwmon/hwmon*/name` 与 `temp*_input`（毫摄氏度 → 摄氏度，过滤无效值 ≤0 或 >150℃）。
- 所有采集失败路径都不得 panic。
- `--check` 输出：每个启用指标一行 `id=显示值`（如 `cpu_usage=3.89%`、`gpu_temp=--`），按 `order` 顺序。

## 6. 显示与布局规则

- 每格 = `标签 + 单个空格 + 数值`；格与格之间固定间距 8 px（按 DPI 缩放）。宽度按当前文本测量累计，高度 = 窗口高度。
- 两行模式：启用项按 `order` 排序后，第一行取前 `ceil(n/2)` 项，第二行取剩余项；两行各自左对齐，垂直均分窗口高度。
- 单行模式：所有启用项一行显示。
- 文本垂直居中于所在行；整体左右留 6 px 内边距（按 DPI 缩放）。
- 字号默认 13 px；Windows 按系统 DPI 缩放（PerMonitorV2）；Linux 默认 1x，配置 `font_size` 控制。
- 配色（默认 `theme = "light"`，贴合截图浅色任务栏）：
  - `light`：标签 `#1A1A1A`，数值绿 `#1A9E4B`，警告 `#E6A23C`，严重 `#E53935`
  - `dark`：标签 `#E6E6E6`，数值绿 `#3DDC84`，警告 `#FFC107`，严重 `#F44336`
  - 配置中的 `label_color`/`value_color`/`warn_color`/`crit_color` 非空时覆盖主题默认值。
- 阈值判定：百分比类指标（`cpu_usage`、`gpu_usage`、`mem_usage`）≥ `warn_percent`（默认 80）→ 警告色，≥ `crit_percent`（默认 90）→ 严重色；温度类指标 ≥ `temp_warn`（默认 75℃）→ 警告色，≥ `temp_crit`（默认 85℃）→ 严重色；不可用值为标签色/中性色 `#808080`。
- 背景：`background = "auto"`（默认）或 `#RRGGBB`/`#AARRGGBB`。Windows `auto` 用 `DrawThemeParentBackground` 擦除，失败回退主题底色（light `#F3F3F3`，dark `#202020`）；Linux `auto` 视为不透明 `#202020`。

## 7. Windows 平台实现

- **DPI**：启动时 `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`；尺寸/字高按窗口 DPI（`GetDpiForWindow`）缩放。
- **嵌入**：
  1. 注册自定义窗口类，创建 `WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE` 无边框窗口（不显示在任务栏/Alt-Tab）。
  2. `FindWindowW("Shell_TrayWnd")` 找任务栏，`FindWindowExW(Shell_TrayWnd, "TrayNotifyWnd")` 找托盘区；将子窗口 `SetParent` 到任务栏宿主窗口（主路径 `Shell_TrayWnd`；若实测被遮挡则改用其子容器，以实机验证为准）。
  3. 定位：取 `TrayNotifyWnd` 屏幕矩形，换算为相对宿主客户区坐标，置于托盘区左侧并垂直居中；`SetWindowPos(HWND_TOP, ...)` 保证层级在兄弟子窗口之上。
  4. 记录任务栏自隐藏状态：任务栏不可见（0 高度/移出屏幕）时隐藏监控条，恢复后重新定位。
- **刷新与重定位**：`SetTimer` 定时驱动刷新（`refresh_ms`）；每次刷新检测 `TrayNotifyWnd` 屏幕矩形、任务栏高度/DPI 是否变化，变化则重新计算宽度并定位。另监听 `RegisterWindowMessageW("TaskbarCreated")` 处理 explorer 重启：任务栏消息到达后 1 秒重试查找宿主，直到成功。
- **绘制**：`WM_ERASEBKGND` 擦背景；`WM_PAINT` 用内存 DC 双缓冲绘制全部文本，`BitBlt` 到窗口，避免闪烁。字体 `CreateFontW`，默认 `Microsoft YaHei UI`，`ANTIALIASED_QUALITY`/`CLEARTYPE_QUALITY`，`SetBkMode(TRANSPARENT)`。
- **右键菜单**：`WM_RBUTTONUP` 时 `TrackPopupMenuEx(TPM_RETURNCMD | TPM_RIGHTBUTTON)`，菜单项：
  - 标题/分隔：9 个指标勾选项（带 `MF_CHECKED`）、分隔线、单行/双行（radio 样式）、主题 浅色/深色、刷新间隔（500ms/1s/2s/5s radio）、开机自启（勾选）、打开配置文件、退出。
  - 选中后按 ID 映射修改 Config（至少保留 1 个指标启用；取消最后一个时忽略）、保存并重绘。
  - `打开配置文件`：`ShellExecuteW` 以 `config.toml` 路径调用默认打开方式。
- **开机自启**：写/删 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 值 `sysmon-bar` = 当前 exe 绝对路径（带引号）；菜单显示实际注册表状态。
- **退出**：销毁窗口、释放资源。

## 8. Linux（X11）平台实现

- **连接**：读取 `DISPLAY` 建立 `x11rb` 连接；无 `DISPLAY`（纯 Wayland）时打印中文提示（建议在 X11 会话或 XWayland 下运行）并以非 0 退出。
- **面板检测**：枚举根窗口子窗口，读取 `_NET_WM_WINDOW_TYPE` 含 `_NET_WM_WINDOW_TYPE_PANEL` 或 `_NET_WM_STRUT_PARTIAL`/`_NET_WM_STRUT` 非零的窗口，选面积最大者作为目标面板。
- **嵌入（主路径）**：
  1. 创建无边框窗口（`override_redirect = false` 以便 reparent），按排版结果计算宽高。
  2. 用 `reparent_window(panel, win, x, y)` 嵌入面板；x/y 取面板内靠右留 4 px（配置项 `[linux] embed_side = "right" | "left"`，默认 right）。
  3. 监听面板的 `ConfigureNotify` 并在变化时重算位置；捕获 `X11` 错误（如 `BadMatch`）时进入回退。
- **回退（dock 条）**：无法找到面板或嵌入失败时，创建 `_NET_WM_WINDOW_TYPE_DOCK` 顶层窗口，设置 `_NET_WM_STATE_SKIP_TASKBAR | SKIP_PAGER`、`_MOTIF_WM_HINTS` 无装饰，设置 `_NET_WM_STRUT_PARTIAL` 占位并贴在屏幕顶部（配置 `[linux] dock_position = "top" | "bottom"`）。状态变化时写 stderr 中文日志说明当前模式。
- **字体**：按候选列表查找系统 CJK 字体（`font_path` 配置优先）：常见 Noto Sans CJK / 文泉驿路径（`/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`、`/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`、`/usr/share/fonts/truetype/wqy/wqy-microhei.ttc` 等），并做 `fc-match` 之外不依赖外部命令的目录扫描兜底；TTC 集合中自动选择能渲染汉字 `中` 的第一个 face；都找不到则中文提示安装 `fonts-noto-cjk` 后退出。
- **渲染**：`fontdue` 渲染字形到 RGBA 缓冲（alpha blend 上色），缓存 `(char, px_size)` 字形位图；用 `x11rb` `PutImage`（ZPixmap，32 位深度按实际 visual 处理）呈现在窗口。
- **事件循环**：非阻塞轮询 X 事件（`poll_for_event`）+ 20 ms 间隔 sleep 驱动输入响应，按 `refresh_ms` 刷新采集与重绘；处理 `Expose`、`ButtonPress`（右键弹菜单）、面板/屏幕 `ConfigureNotify`。
- **右键菜单**：自绘 override-redirect 弹出窗口：菜单项为方形勾选框 + 文字（或 radio 圆点），按坐标命中执行与 Windows 相同的配置修改；点击菜单外/`Escape` 关闭。菜单项与 Windows 一致（开机自启走 XDG autostart）。
- **开机自启**：写入/删除 `~/.config/autostart/sysmon-bar.desktop`（`[Desktop Entry]`，`Type=Application`，`Exec=<exe 绝对路径>`，`X-GNOME-Autostart-enabled=true`）。
- **打开配置文件**：用 `std::process::Command::new("xdg-open")` 调用。

## 9. 配置规范

- 路径：Windows `%APPDATA%\sysmon-bar\config.toml`；Linux `$XDG_CONFIG_HOME/sysmon-bar/config.toml`（缺省 `~/.config/sysmon-bar/config.toml`）；可用 `--config <path>` 覆盖。
- 首次运行若文件不存在：写入带注释的默认配置（由内置默认模板生成）。
- 程序内（菜单）保存配置：以 TOML 全量重写（注释不保留；文档提示）。若写盘失败：stderr 中文提示，内存中配置仍生效。
- 加载失败（IO 非不存在错误、TOML 解析错误、字段类型错误）：把损坏文件备份为 `<原名>.bak`（已存在则覆盖），使用默认配置继续运行并在 stderr 提示。
- 未知字段忽略；`order` 中未知/重复 id 忽略，未出现在 `order` 的已知 id 按内置顺序追加到末尾。
- 字段与默认值：

```toml
[general]
refresh_ms = 1000        # 合法范围 200..=10000，越界钳制
layout = "two_rows"      # "two_rows" | "one_row"

[style]
theme = "light"          # "light" | "dark"
font_family = "Microsoft YaHei UI"
font_size = 13
background = "auto"      # "auto" | "#RRGGBB" | "#AARRGGBB"
label_color = ""         # 空 = 用主题默认
value_color = ""
warn_color = ""
crit_color = ""
warn_percent = 80
crit_percent = 90
temp_warn = 75
temp_crit = 85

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
embed_side = "right"       # "left" | "right"
dock_position = "top"      # "top" | "bottom"
font_path = ""             # 空 = 自动查找
```

- 菜单修改持久化的字段：`[items]` 九个开关、`layout`、`theme`、`refresh_ms`、开机自启（不在 TOML，落注册表/.desktop）。其余字段仅通过手工编辑 TOML 生效（重启或 `--config` 重载）。
- 默认启用 `cpu_temp = false`，因此默认启用 8 项、两行 4+4 排列与截图一致。

## 10. 错误处理

| 场景 | 行为 |
|---|---|
| 单个指标采集失败 | 该格显示 `--`，其余正常工作 |
| NVML / PDH / WMI 不可用 | 初始化探测一次，不可用则该数据源本会话恒为 `None`（不再重复探测） |
| Windows 找不到任务栏窗口 | 隐藏窗口，等待 `TaskbarCreated` 消息或 1 s 退避重试 |
| explorer 重启 | 收到 `TaskbarCreated` 后重新查找宿主、SetParent、定位 |
| Linux 无 DISPLAY（纯 Wayland） | stderr 中文提示，退出码 2 |
| Linux 面板缺失/reparent 失败 | 打印提示，回退 dock 条 |
| Linux 找不到 CJK 字体 | stderr 中文提示安装 fonts-noto-cjk，退出码 2 |
| 配置缺失 | 生成默认配置 |
| 配置损坏 | 备份 `.bak`，用默认配置，stderr 提示 |
| 配置保存失败 | stderr 提示，内存配置继续生效 |
| 菜单取消最后一个指标 | 忽略本次取消，保持至少 1 项启用 |

## 11. 测试策略

单元测试（`cargo test`，平台无关模块在任意平台可跑；目标是在 Windows 本机全量通过）：

- `format.rs`：各指标正常值、0 值、`None` 显示 `--`、网速 KB/MB/GB 进位边界、温度/频率/百分比小数位。
- `metrics.rs`：阈值边界（79.9/80/89.9/90，温度 74.9/75/84.9/85）与配色选择；`--check` 输出格式。
- `config.rs`：默认值、TOML 往返、未知字段忽略、order 过滤与补全、非法值钳制、损坏回退（生成 `.bak` 且返回默认）、items 开关/布局修改方法、至少保留 1 项启用。
- `layout.rs`：one_row、two_rows 均分（8 项 4+4、9 项 5+4）、禁用过滤、顺序重排。
- `collector/parse.rs`：PDH 实例名解析与聚合（3D 求和 clamp、无 3D 取最大、畸形实例名忽略）、hwmon 解析（用临时 fixture 目录：name/temp 读取、无效值过滤）、虚拟网卡过滤名单、速率换算。

平台层验证：

- Windows（本机实测）：`cargo build --release` → 启动程序 → 用 PowerShell/截图确认监控条出现在任务栏托盘区左侧且文本正确；验证 `--check` 输出；模拟菜单逻辑通过配置读写单测 + 手工/脚本化触发（写配置、改开关后重启验证变化）；`cargo check --target x86_64-unknown-linux-gnu` 做 Linux 代码编译检查。
- Linux（本机无 Linux 环境，只能静态检查）：实施完成后在文档中给出实机验证步骤（`cargo build --release`、X11 桌面运行、检查面板嵌入或 dock 回退、右键菜单、autostart）。

## 12. 已知限制与风险

- Windows CPU/磁盘温度依赖硬件与管理员权限，部分机器长期显示 `--`（不崩溃）；GPU 使用率无 NVIDIA 时走 PDH 通用计数器（Windows 10 1709+ 可用）。
- Windows 任务栏宿主窗口层级在不同版本（Win10/Win11、任务栏对齐方式、自动隐藏）可能需实测微调；实现以实机验证为准。
- Linux 各面板（xfce4-panel/lxpanel/tint2 等）对外部子窗口 reparent 的兼容性不一；失败时自动回退 dock 条。本机无法实测 Linux，需用户实机验证。
- 菜单保存会重写 config.toml（手工注释不保留）。
- 单线程采集+绘制，若某指标采集异常缓慢可能影响刷新节奏（通过失败标记避免重复重试）。
