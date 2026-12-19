//! GPU 采集：NVML 动态加载（跨平台），Windows 下回退 PDH GPU Engine 计数器。

use std::ffi::c_void;

use libloading::Library;

#[repr(C)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

type InitFn = unsafe extern "C" fn() -> i32;
type ShutdownFn = unsafe extern "C" fn() -> i32;
type CountFn = unsafe extern "C" fn(*mut u32) -> i32;
type HandleFn = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type UtilFn = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32;
type TempFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

#[cfg(windows)]
const NVML_LIB: &str = "nvml.dll";
#[cfg(not(windows))]
const NVML_LIB: &str = "libnvidia-ml.so.1";

unsafe fn nvml_shutdown(lib: &Library) {
    if let Ok(f) = unsafe { lib.get::<ShutdownFn>(b"nvmlShutdown\0") } {
        unsafe { f(); }
    }
}

struct Nvml {
    lib: Library,
    handles: Vec<*mut c_void>,
}

impl Nvml {
    fn load() -> Option<Nvml> {
        let lib = unsafe { Library::new(NVML_LIB) }.ok()?;
        let init = unsafe {
            lib.get::<InitFn>(b"nvmlInit_v2\0")
                .or_else(|_| lib.get::<InitFn>(b"nvmlInit\0"))
        }
        .ok()?;
        if unsafe { init() } != 0 {
            return None;
        }
        let count_fn = match unsafe {
            lib.get::<CountFn>(b"nvmlDeviceGetCount_v2\0")
                .or_else(|_| lib.get::<CountFn>(b"nvmlDeviceGetCount\0"))
        } {
            Ok(f) => f,
            Err(_) => {
                unsafe { nvml_shutdown(&lib) };
                return None;
            }
        };
        let mut count = 0u32;
        if unsafe { count_fn(&mut count) } != 0 || count == 0 {
            unsafe { nvml_shutdown(&lib) };
            return None;
        }
        let handle_fn = match unsafe {
            lib.get::<HandleFn>(b"nvmlDeviceGetHandleByIndex_v2\0")
                .or_else(|_| lib.get::<HandleFn>(b"nvmlDeviceGetHandleByIndex\0"))
        } {
            Ok(f) => f,
            Err(_) => {
                unsafe { nvml_shutdown(&lib) };
                return None;
            }
        };
        let mut handles = Vec::new();
        for i in 0..count {
            let mut h = std::ptr::null_mut();
            if unsafe { handle_fn(i, &mut h) } == 0 && !h.is_null() {
                handles.push(h);
            }
        }
        if handles.is_empty() {
            unsafe { nvml_shutdown(&lib) };
            return None;
        }
        Some(Nvml { lib, handles })
    }

    /// 返回 (最大 GPU 使用率 %, 最高 GPU 温度 ℃)
    fn read(&self) -> (Option<f32>, Option<f32>) {
        let Ok(util_fn) = (unsafe { self.lib.get::<UtilFn>(b"nvmlDeviceGetUtilizationRates\0") }) else {
            return (None, None);
        };
        let temp_fn = unsafe { self.lib.get::<TempFn>(b"nvmlDeviceGetTemperature\0") }.ok();
        let mut max_usage: Option<f32> = None;
        let mut max_temp: Option<f32> = None;
        for &h in &self.handles {
            let mut u = NvmlUtilization { gpu: 0, memory: 0 };
            if unsafe { util_fn(h, &mut u) } == 0 {
                let v = u.gpu as f32;
                max_usage = Some(max_usage.map_or(v, |m| m.max(v)));
            }
            if let Some(tf) = &temp_fn {
                let mut t = 0u32;
                if unsafe { tf(h, 0, &mut t) } == 0 {
                    let v = t as f32;
                    max_temp = Some(max_temp.map_or(v, |m| m.max(v)));
                }
            }
        }
        (max_usage, max_temp)
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe { nvml_shutdown(&self.lib) };
    }
}

#[cfg(windows)]
mod pdh {
    use windows::core::{w, PCWSTR, PWSTR};
    use windows::Win32::System::Performance::*;

    pub struct PdhGpu {
        query: PDH_HQUERY,
        counters: Vec<(String, PDH_HCOUNTER)>,
    }

    impl PdhGpu {
        pub fn new() -> Option<Self> {
            unsafe {
                let mut query = PDH_HQUERY(std::ptr::null_mut());
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                    return None;
                }
                let path = w!("\\GPU Engine(*)\\Utilization Percentage");
                let mut size: u32 = 0;
                let _ = PdhExpandWildCardPathW(PCWSTR::null(), path, None, &mut size, 0);
                if size == 0 {
                    let _ = PdhCloseQuery(query);
                    return None;
                }
                let mut buf = vec![0u16; size as usize];
                let status = PdhExpandWildCardPathW(
                    PCWSTR::null(),
                    path,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut size,
                    0,
                );
                if status != 0 {
                    let _ = PdhCloseQuery(query);
                    return None;
                }
                let mut counters = Vec::new();
                let mut idx = 0usize;
                while idx < buf.len() {
                    let Some(rel_end) = buf[idx..].iter().position(|&c| c == 0) else {
                        break;
                    };
                    let end = idx + rel_end;
                    if end == idx {
                        break;
                    }
                    let slice = &buf[idx..end];
                    let full = String::from_utf16_lossy(slice);
                    if let Some(inst) = extract_instance(&full) {
                        let mut counter = PDH_HCOUNTER(std::ptr::null_mut());
                        let path_pw = PCWSTR::from_raw(slice.as_ptr());
                        let mut ok =
                            PdhAddEnglishCounterW(query, path_pw, 0, &mut counter) == 0;
                        if !ok {
                            ok = PdhAddCounterW(query, path_pw, 0, &mut counter) == 0;
                        }
                        if ok {
                            counters.push((inst, counter));
                        }
                    }
                    idx = end + 1;
                }
                if counters.is_empty() {
                    let _ = PdhCloseQuery(query);
                    return None;
                }
                let _ = PdhCollectQueryData(query);
                Some(Self { query, counters })
            }
        }

        pub fn read(&mut self) -> Option<f32> {
            unsafe {
                let _ = PdhCollectQueryData(self.query);
                let mut samples = Vec::with_capacity(self.counters.len());
                for (inst, counter) in &self.counters {
                    let mut value = PDH_FMT_COUNTERVALUE::default();
                    if PdhGetFormattedCounterValue(*counter, PDH_FMT_DOUBLE, None, &mut value)
                        == 0
                    {
                        let v = value.Anonymous.doubleValue;
                        samples.push((inst.clone(), v));
                    }
                }
                crate::collector::parse::aggregate_gpu_engine(&samples)
            }
        }
    }

    impl Drop for PdhGpu {
        fn drop(&mut self) {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }

    /// 从 `\GPU Engine(pid_..._engtype_3D)\Utilization Percentage` 提取实例名。
    fn extract_instance(full_path: &str) -> Option<String> {
        let marker = "GPU Engine(";
        let start = full_path.find(marker)? + marker.len();
        let rest = &full_path[start..];
        let end = rest.find(")\\")?;
        Some(rest[..end].to_string())
    }
}

pub struct GpuCollector {
    nvml: Option<Nvml>,
    #[cfg(windows)]
    pdh: Option<pdh::PdhGpu>,
}

impl GpuCollector {
    pub fn new() -> Self {
        let nvml = Nvml::load();
        #[cfg(windows)]
        let pdh = if nvml.is_none() {
            pdh::PdhGpu::new()
        } else {
            None
        };
        Self {
            nvml,
            #[cfg(windows)]
            pdh,
        }
    }

    /// 返回 (GPU 使用率 %, GPU 温度 ℃)
    pub fn read(&mut self) -> (Option<f32>, Option<f32>) {
        let mut usage = None;
        let mut temp = None;
        if let Some(n) = &self.nvml {
            let (u, t) = n.read();
            usage = u;
            temp = t;
        }
        #[cfg(windows)]
        if usage.is_none() {
            if let Some(p) = self.pdh.as_mut() {
                usage = p.read();
            }
        }
        (usage, temp)
    }
}
