//! sysinfo 采集：CPU 使用率/频率、内存、网速。

use std::time::Instant;

use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Networks, RefreshKind, System};

use crate::collector::parse;

pub struct SysCollector {
    system: Option<System>,
    networks: Option<Networks>,
    last_net_refresh: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct SysSample {
    pub cpu_usage: Option<f32>, // %
    pub cpu_freq: Option<f32>,  // GHz
    pub mem_usage: Option<f32>, // %
    pub net_up: Option<f32>,    // 字节/秒
    pub net_down: Option<f32>,  // 字节/秒
}

impl SysCollector {
    pub fn new() -> Self {
        let kind = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_usage().with_frequency())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let system = System::new_with_specifics(kind).ok();
        let networks = Networks::new_with_refreshed_list().ok();
        Self {
            system,
            networks,
            last_net_refresh: Instant::now(),
        }
    }

    pub fn update(&mut self) -> SysSample {
        let mut out = SysSample::default();
        if let Some(sys) = self.system.as_mut() {
            sys.refresh_cpu_usage();
            sys.refresh_cpu_frequency();
            sys.refresh_memory();
            out.cpu_usage = Some(sys.global_cpu_usage());
            out.cpu_freq = sys
                .cpus()
                .first()
                .map(|c| c.frequency() as f32 / 1000.0)
                .filter(|f| *f > 0.0);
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
                if parse::is_virtual_nic(&name.to_string_lossy()) {
                    continue;
                }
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
