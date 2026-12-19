//! 纯函数解析与聚合工具（可跨平台单测）。

use std::path::{Path, PathBuf};

/// 判断网卡名是否属于回环/虚拟网卡（这些不计入网速统计）。
pub fn is_virtual_nic(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if n == "lo" {
        return true;
    }
    const VIRTUAL_PREFIXES: &[&str] = &[
        "loopback",
        "docker",
        "veth",
        "br-",
        "virbr",
        "vmnet",
        "vethernet",
        "teredo",
        "isatap",
        "wsl",
        "tailscale",
        "zerotier",
        "wg",
        "tun",
        "tap",
        "nordlynx",
        "utun",
        "npcap",
        "bluetooth",
        "hyper-v",
        "vmware",
        "virtualbox",
        "pseudo",
    ];
    VIRTUAL_PREFIXES.iter().any(|p| n.starts_with(p))
}

/// 从 PDH GPU Engine 实例名（或计数器路径）中提取引擎类型，如 `..._engtype_3D` → `Some("3D")`。
pub fn pdh_engtype(instance: &str) -> Option<&str> {
    let idx = instance.rfind("_engtype_")?;
    let rest = &instance[idx + "_engtype_".len()..];
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

/// 聚合 GPU Engine 利用率实例（实例名, 百分比值）→ 使用率百分比。
/// 3D 引擎的所有实例求和并钳制到 100；没有 3D 实例时取所有实例最大值。
pub fn aggregate_gpu_engine(instances: &[(String, f64)]) -> Option<f32> {
    let valid: Vec<&(String, f64)> = instances
        .iter()
        .filter(|(_, v)| v.is_finite() && *v >= 0.0)
        .collect();
    if valid.is_empty() {
        return None;
    }
    let is_3d = |name: &str| {
        pdh_engtype(name).map_or(false, |t| t.eq_ignore_ascii_case("3D"))
    };
    if valid.iter().any(|(n, _)| is_3d(n)) {
        let sum: f64 = valid
            .iter()
            .filter(|(n, _)| is_3d(n))
            .map(|(_, v)| *v)
            .sum();
        Some(sum.min(100.0) as f32)
    } else {
        let max = valid.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
        Some(max.min(100.0) as f32)
    }
}

/// 字节增量 / 间隔秒数 → 速率（字节/秒）；间隔非正返回 None。
pub fn rate_from_delta(delta_bytes: u64, elapsed_secs: f32) -> Option<f32> {
    if !elapsed_secs.is_finite() || elapsed_secs <= 0.0 {
        return None;
    }
    Some((delta_bytes as f64 / elapsed_secs as f64) as f32)
}

/// 一个 hwmon 芯片的解析结果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HwmonChip {
    pub name: String,
    /// (标签, 摄氏度)
    pub temps: Vec<(String, f32)>,
    pub gpu_busy: Option<f32>,
}

fn read_int_file(path: &Path) -> Option<i64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// 解析单个 hwmon 目录（`/sys/class/hwmon/hwmonN`）；没有 name 文件返回 None。
pub fn parse_hwmon_dir(dir: &Path) -> Option<HwmonChip> {
    let name = std::fs::read_to_string(dir.join("name")).ok()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let mut input_files: Vec<(u32, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let file_name = entry.file_name();
        let s = file_name.to_string_lossy();
        if let Some(rest) = s.strip_prefix("temp") {
            if let Some(num) = rest.strip_suffix("_input") {
                if let Ok(n) = num.parse::<u32>() {
                    input_files.push((n, entry.path()));
                }
            }
        }
    }
    input_files.sort_by_key(|(n, _)| *n);
    let mut temps = Vec::new();
    for (n, path) in input_files {
        let Some(raw) = read_int_file(&path) else { continue; };
        let celsius = raw as f32 / 1000.0;
        // 过滤明显无效值（<=0 或 >150℃）
        if celsius <= 0.0 || celsius > 150.0 {
            continue;
        }
        let label = std::fs::read_to_string(dir.join(format!("temp{n}_label")))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        temps.push((label, celsius));
    }
    let gpu_busy = std::fs::read_to_string(dir.join("gpu_busy_percent"))
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| (0.0..=100.0).contains(v));
    Some(HwmonChip {
        name,
        temps,
        gpu_busy,
    })
}

const CPU_CHIP_NAMES: &[&str] = &[
    "coretemp",
    "k10temp",
    "zenpower",
    "cpu_thermal",
    "soc_thermal",
    "cpu-thermal",
];
const GPU_CHIP_NAMES: &[&str] = &["amdgpu", "radeon", "nouveau"];
const DISK_CHIP_NAMES: &[&str] = &["nvme", "drivetemp"];

/// 从 hwmon 芯片列表中提取 CPU 温度：优先 Package/Tctl/Tdie 标签，其次第一项。
pub fn cpu_temp_from_chips(chips: &[HwmonChip]) -> Option<f32> {
    for chip in chips {
        if CPU_CHIP_NAMES
            .iter()
            .any(|n| chip.name.eq_ignore_ascii_case(n))
        {
            let best = chip
                .temps
                .iter()
                .find(|(label, _)| {
                    let l = label.to_ascii_lowercase();
                    l.contains("package") || l.contains("tctl") || l.contains("tdie")
                })
                .or_else(|| chip.temps.first());
            if let Some((_, t)) = best {
                return Some(*t);
            }
        }
    }
    None
}

/// 从 hwmon 芯片列表中提取 GPU 使用率（amdgpu/radeon 的 gpu_busy_percent）。
pub fn gpu_usage_from_chips(chips: &[HwmonChip]) -> Option<f32> {
    chips
        .iter()
        .filter(|c| matches!(c.name.as_str(), "amdgpu" | "radeon"))
        .find_map(|c| c.gpu_busy)
}

/// 从 hwmon 芯片列表中提取 GPU 温度（多传感器取最大）。
pub fn gpu_temp_from_chips(chips: &[HwmonChip]) -> Option<f32> {
    for chip in chips {
        if GPU_CHIP_NAMES.iter().any(|n| chip.name.eq_ignore_ascii_case(n)) {
            let best = chip.temps.iter().map(|(_, t)| *t).fold(None, |acc: Option<f32>, t| {
                Some(acc.map_or(t, |a| a.max(t)))
            });
            if best.is_some() {
                return best;
            }
        }
    }
    None
}

/// 从 hwmon 芯片列表中提取磁盘温度（nvme/drivetemp 合并取最大）。
pub fn disk_temp_from_chips(chips: &[HwmonChip]) -> Option<f32> {
    let mut best: Option<f32> = None;
    for chip in chips {
        if DISK_CHIP_NAMES
            .iter()
            .any(|n| chip.name.eq_ignore_ascii_case(n))
        {
            for (_, t) in &chip.temps {
                best = Some(best.map_or(*t, |b| b.max(*t)));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_nic_detection() {
        for name in [
            "lo",
            "Loopback Pseudo-Interface 1",
            "vEthernet (WSL)",
            "docker0",
            "veth12ab34",
            "br-abcdef",
            "virbr0",
            "vmnet8",
            "Tailscale",
            "tun0",
            "tap0",
            "wg0",
            "ZeroTier One",
        ] {
            assert!(is_virtual_nic(name), "{name} 应为虚拟网卡");
        }
        for name in [
            "eth0",
            "enp3s0",
            "wlan0",
            "Ethernet",
            "以太网",
            "WLAN",
            "Wi-Fi",
            "eth1",
        ] {
            assert!(!is_virtual_nic(name), "{name} 应为物理网卡");
        }
    }

    #[test]
    fn pdh_engtype_extraction() {
        assert_eq!(
            pdh_engtype("pid_123_luid_0x0_0x1_phys_0_eng_0_engtype_3D"),
            Some("3D")
        );
        assert_eq!(pdh_engtype("pid_1_engtype_Compute_0"), Some("Compute_0"));
        assert_eq!(pdh_engtype("pid_1_engtype_"), None);
        assert_eq!(pdh_engtype("no-suffix-here"), None);
    }

    #[test]
    fn gpu_engine_aggregation() {
        assert_eq!(aggregate_gpu_engine(&[]), None);
        let inst = |name: &str, v: f64| (name.to_string(), v);
        let a = "pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D";
        let b = "pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D";
        let c = "pid_3_luid_0x0_0x1_phys_0_eng_1_engtype_Copy";
        assert_eq!(aggregate_gpu_engine(&[inst(a, 35.0), inst(b, 40.0)]), Some(75.0));
        assert_eq!(aggregate_gpu_engine(&[inst(a, 70.0), inst(b, 60.0)]), Some(100.0));
        assert_eq!(aggregate_gpu_engine(&[inst(c, 20.0), inst("pid_4_engtype_Copy", 55.0)]), Some(55.0));
        let d = "pid_5_x_engtype_3d";
        assert_eq!(aggregate_gpu_engine(&[inst(d, 12.5)]), Some(12.5));
        assert_eq!(
            aggregate_gpu_engine(&[inst(a, f64::NAN), inst(b, -5.0), inst("pid_6_engtype_3D", 33.0)]),
            Some(33.0)
        );
    }

    #[test]
    fn rate_conversion() {
        assert_eq!(rate_from_delta(2048, 2.0), Some(1024.0));
        assert_eq!(rate_from_delta(0, 1.0), Some(0.0));
        assert_eq!(rate_from_delta(100, 0.0), None);
        assert_eq!(rate_from_delta(100, -1.0), None);
        assert_eq!(rate_from_delta(100, f32::NAN), None);
    }

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sysmon-bar-parse-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn hwmon_parse_coretemp_and_filters() {
        let dir = fixture_dir("coretemp");
        std::fs::write(dir.join("name"), "coretemp\n").unwrap();
        std::fs::write(dir.join("temp1_input"), "45000\n").unwrap();
        std::fs::write(dir.join("temp1_label"), "Package id 0\n").unwrap();
        std::fs::write(dir.join("temp2_input"), "46000\n").unwrap();
        std::fs::write(dir.join("temp3_input"), "0\n").unwrap();
        std::fs::write(dir.join("temp4_input"), "200000\n").unwrap();
        let chip = parse_hwmon_dir(&dir).unwrap();
        assert_eq!(chip.name, "coretemp");
        assert_eq!(
            chip.temps,
            vec![
                ("Package id 0".to_string(), 45.0),
                (String::new(), 46.0),
            ]
        );
        assert_eq!(chip.gpu_busy, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hwmon_parse_amdgpu() {
        let dir = fixture_dir("amdgpu");
        std::fs::write(dir.join("name"), "amdgpu\n").unwrap();
        std::fs::write(dir.join("gpu_busy_percent"), "37\n").unwrap();
        std::fs::write(dir.join("temp1_input"), "52000\n").unwrap();
        let chip = parse_hwmon_dir(&dir).unwrap();
        assert_eq!(chip.gpu_busy, Some(37.0));
        assert_eq!(chip.temps, vec![(String::new(), 52.0)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hwmon_dir_without_name_is_none() {
        let dir = fixture_dir("noname");
        assert_eq!(parse_hwmon_dir(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn chip(name: &str, temps: &[(&str, f32)], gpu_busy: Option<f32>) -> HwmonChip {
        HwmonChip {
            name: name.to_string(),
            temps: temps.iter().map(|(l, t)| (l.to_string(), *t)).collect(),
            gpu_busy,
        }
    }

    #[test]
    fn chip_aggregation() {
        // CPU：优先 Package / Tctl
        let coretemp = chip(
            "coretemp",
            &[("Core 0", 40.0), ("Package id 0", 45.0)],
            None,
        );
        assert_eq!(cpu_temp_from_chips(&[coretemp]), Some(45.0));

        let k10 = chip("k10temp", &[("Tctl", 55.0), ("Tdie", 50.0), ("Tccd1", 48.0)], None);
        assert_eq!(cpu_temp_from_chips(&[k10]), Some(55.0));

        let unknown = chip("acpitz", &[("", 30.0)], None);
        assert_eq!(cpu_temp_from_chips(&[unknown]), None);
        assert_eq!(cpu_temp_from_chips(&[]), None);

        // GPU
        let amdgpu = chip("amdgpu", &[("edge", 52.0), ("junction", 61.0)], Some(37.0));
        let nvme = chip("nvme", &[("Composite", 41.0), ("", 39.0)], None);
        let drivetemp = chip("drivetemp", &[("", 33.0)], None);
        assert_eq!(gpu_usage_from_chips(&[amdgpu.clone()]), Some(37.0));
        assert_eq!(gpu_usage_from_chips(&[nvme.clone()]), None);
        assert_eq!(gpu_temp_from_chips(&[amdgpu.clone()]), Some(61.0));
        assert_eq!(gpu_temp_from_chips(&[nvme.clone()]), None);

        // 磁盘：合并取最大
        assert_eq!(disk_temp_from_chips(&[nvme, drivetemp]), Some(41.0));
        assert_eq!(disk_temp_from_chips(&[]), None);
    }
}
