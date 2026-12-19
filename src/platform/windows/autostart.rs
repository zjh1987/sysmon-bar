//! Windows 开机自启：注册表 HKCU Run 键读写。

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "sysmon-bar";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_key(sam: REG_SAM_FLAGS) -> Option<HKEY> {
    let key_wide = wide(RUN_KEY);
    let mut hkey = HKEY::default();
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            Some(0),
            sam,
            &mut hkey,
        )
    };
    if rc == ERROR_SUCCESS {
        Some(hkey)
    } else {
        None
    }
}

/// 注册表 Run 键中是否已有本程序项。
pub fn is_enabled() -> bool {
    unsafe {
        let Some(key) = open_key(KEY_QUERY_VALUE) else {
            return false;
        };
        let name_wide = wide(VALUE_NAME);
        let mut len: u32 = 0;
        let rc = RegQueryValueExW(
            key,
            PCWSTR(name_wide.as_ptr()),
            None,
            None,
            None,
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        rc == ERROR_SUCCESS && len > 0
    }
}

/// 启用/禁用开机自启（写入当前 exe 绝对路径，带引号）。
pub fn set_enabled(enabled: bool) -> bool {
    unsafe {
        if enabled {
            let Some(key) = open_key(KEY_SET_VALUE) else {
                return false;
            };
            let exe = match std::env::current_exe() {
                Ok(p) => p,
                Err(_) => {
                    let _ = RegCloseKey(key);
                    return false;
                }
            };
            let value = format!("\"{}\"", exe.display());
            let name_wide = wide(VALUE_NAME);
            let data_wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(
                data_wide.as_ptr() as *const u8,
                data_wide.len() * 2,
            );
            let rc = RegSetValueExW(
                key,
                PCWSTR(name_wide.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            );
            let _ = RegCloseKey(key);
            rc == ERROR_SUCCESS
        } else {
            match open_key(KEY_SET_VALUE) {
                Some(key) => {
                    let name_wide = wide(VALUE_NAME);
                    let rc = RegDeleteValueW(key, PCWSTR(name_wide.as_ptr()));
                    let _ = RegCloseKey(key);
                    rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND
                }
                // 键不存在视为已禁用
                None => true,
            }
        }
    }
}
