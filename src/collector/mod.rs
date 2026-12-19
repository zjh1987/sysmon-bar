//! 指标采集调度：整合 sysinfo、GPU、温度数据源。

pub mod gpu;
pub mod parse;
pub mod sys;

#[cfg(target_os = "linux")]
pub mod hwmon;
#[cfg(windows)]
pub mod wmi;

use crate::metrics::Metrics;

pub struct Collector {
    sys: sys::SysCollector,
    gpu: gpu::GpuCollector,
    #[cfg(target_os = "linux")]
    hwmon: hwmon::Hwmon,
    #[cfg(windows)]
    wmi: wmi::WmiTemps,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = sys::SysCollector::new();
        // 预热一次：建立 CPU/网速 delta 基线（结果丢弃）
        let _ = sys.update();
        Self {
            sys,
            gpu: gpu::GpuCollector::new(),
            #[cfg(target_os = "linux")]
            hwmon: hwmon::Hwmon::new(),
            #[cfg(windows)]
            wmi: wmi::WmiTemps::new(),
        }
    }

    /// 采集一次全部指标。
    pub fn update(&mut self) -> Metrics {
        let s = self.sys.update();
        let mut m = Metrics {
            cpu_usage: s.cpu_usage,
            cpu_freq: s.cpu_freq,
            mem_usage: s.mem_usage,
            net_up: s.net_up,
            net_down: s.net_down,
            ..Default::default()
        };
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
