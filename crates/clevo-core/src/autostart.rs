const AUTOSTART_VALUE_NAME: &str = "ClevoControlPanel";

#[cfg(windows)]
mod win_impl {
    use super::AUTOSTART_VALUE_NAME;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
        RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn is_enabled() -> bool {
        let subkey = to_wide(RUN_SUBKEY);
        let name = to_wide(AUTOSTART_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return false;
        }
        let mut typ = 0u32;
        let mut len = 0u32;
        let q = unsafe {
            RegQueryValueExW(
                hkey,
                name.as_ptr(),
                std::ptr::null_mut(),
                &mut typ,
                std::ptr::null_mut(),
                &mut len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        q == ERROR_SUCCESS && len > 2
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let subkey = to_wide(RUN_SUBKEY);
        let name = to_wide(AUTOSTART_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("无法打开启动项注册表 (code {status})"));
        }

        let res = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wide_cmd = to_wide(&cmd);
            let byte_len = (wide_cmd.len() * 2) as u32;
            let s = unsafe {
                RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    wide_cmd.as_ptr() as *const u8,
                    byte_len,
                )
            };
            if s == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("写入开机自启失败 (code {s})"))
            }
        } else {
            let s = unsafe { RegDeleteValueW(hkey, name.as_ptr()) };
            // 2 = ERROR_FILE_NOT_FOUND (already removed)
            if s == ERROR_SUCCESS || s == 2 {
                Ok(())
            } else {
                Err(format!("取消开机自启失败 (code {s})"))
            }
        };

        unsafe { RegCloseKey(hkey) };
        res
    }
}

pub fn is_auto_start_enabled() -> bool {
    #[cfg(windows)]
    {
        win_impl::is_enabled()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_auto_start_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_impl::set_enabled(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}
