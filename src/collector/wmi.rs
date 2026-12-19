//! Windows 温度尽力采集：WMI 查询 ACPI 热区（CPU）与磁盘可靠性计数器（磁盘温度）。
//! 权限不足或硬件不支持时返回 None；初始化失败后本会话不再重试。

use std::time::{Duration, Instant};

use windows::core::{GUID, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::{
    VARIANT, VT_I2, VT_I4, VT_R8, VT_UI2, VT_UI4,
};
use windows::Win32::System::Wmi::{
    IEnumWbemClassObject, IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE,
};

/// CLSID_WbemLocator = {4590f811-1d3a-11d0-891f-00aa004b2e24}
const CLSID_WBEM_LOCATOR: GUID = GUID::from_u128(0x4590f811_1d3a_11d0_891f_00aa004b2e24);
const CACHE_TTL: Duration = Duration::from_secs(5);

pub struct WmiTemps {
    services: Option<IWbemServices>,
    storage_services: Option<IWbemServices>,
    last_query: Option<Instant>,
    cached: (Option<f32>, Option<f32>),
    available: bool,
}

impl WmiTemps {
    pub fn new() -> Self {
        let mut this = Self {
            services: None,
            storage_services: None,
            last_query: None,
            cached: (None, None),
            available: false,
        };
        this.init();
        this
    }

    fn init(&mut self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let locator: IWbemLocator =
                match CoCreateInstance(&CLSID_WBEM_LOCATOR, None, CLSCTX_INPROC_SERVER) {
                    Ok(l) => l,
                    Err(_) => return,
                };
            let empty = windows::core::BSTR::new();
            self.services = locator
                .ConnectServer(
                    &windows::core::BSTR::from("ROOT\\WMI"),
                    &empty,
                    &empty,
                    &empty,
                    0,
                    &empty,
                    None,
                )
                .ok();
            self.storage_services = locator
                .ConnectServer(
                    &windows::core::BSTR::from("ROOT\\Microsoft\\Windows\\Storage"),
                    &empty,
                    &empty,
                    &empty,
                    0,
                    &empty,
                    None,
                )
                .ok();
            self.available = self.services.is_some() || self.storage_services.is_some();
        }
    }

    /// 返回 (CPU 温度 ℃, 磁盘温度 ℃)；查询有 5 秒缓存。
    pub fn read(&mut self) -> (Option<f32>, Option<f32>) {
        if !self.available {
            return (None, None);
        }
        if let Some(last) = self.last_query {
            if last.elapsed() < CACHE_TTL {
                return self.cached;
            }
        }
        self.last_query = Some(Instant::now());
        let cpu_raw = match &self.services {
            Some(s) => unsafe {
                query_max_temperature(s, "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature", "CurrentTemperature")
            },
            None => None,
        };
        let cpu_temp = cpu_raw
            .map(|v| (v / 10.0 - 273.15) as f32)
            .filter(|t| (10.0..=120.0).contains(t));
        let disk_temp = match &self.storage_services {
            Some(s) => unsafe {
                query_max_temperature(s, "SELECT Temperature FROM MSFT_StorageReliabilityCounter", "Temperature")
            },
            None => None,
        }
        .map(|v| v as f32)
        .filter(|t| (0.0..=150.0).contains(t));
        self.cached = (cpu_temp, disk_temp);
        self.cached
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn variant_to_f64(v: &VARIANT) -> Option<f64> {
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        let vt = inner.vt;
        if vt == VT_I4 {
            Some(inner.Anonymous.lVal as f64)
        } else if vt == VT_UI4 {
            Some(inner.Anonymous.ulVal as f64)
        } else if vt == VT_I2 {
            Some(inner.Anonymous.iVal as f64)
        } else if vt == VT_UI2 {
            Some(inner.Anonymous.uiVal as f64)
        } else if vt == VT_R8 {
            Some(inner.Anonymous.dblVal)
        } else {
            None
        }
    }
}

unsafe fn query_max_temperature(
    services: &IWbemServices,
    query: &str,
    column: &str,
) -> Option<f64> {
    unsafe {
        let flags = WBEM_GENERIC_FLAG_TYPE(
            WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0,
        );
        let enumerator: IEnumWbemClassObject = services
            .ExecQuery(
                &windows::core::BSTR::from("WQL"),
                &windows::core::BSTR::from(query),
                flags,
                None,
            )
            .ok()?;
        let col_wide = wide(column);
        let mut max_val: Option<f64> = None;
        loop {
            let mut objects: [Option<IWbemClassObject>; 1] = [None];
            let mut returned = 0u32;
            let hr = enumerator.Next(WBEM_INFINITE, &mut objects, &mut returned);
            if hr.0 < 0 || returned == 0 {
                break;
            }
            let Some(obj) = objects[0].take() else {
                continue;
            };
            let mut var = VARIANT::default();
            if obj
                .Get(PCWSTR::from_raw(col_wide.as_ptr()), 0, &mut var, None, None)
                .is_ok()
            {
                if let Some(v) = variant_to_f64(&var) {
                    if v.is_finite() {
                        max_val = Some(max_val.map_or(v, |m| m.max(v)));
                    }
                }
            }
        }
        max_val
    }
}
