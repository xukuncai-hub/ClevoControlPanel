use crate::models::HwError;

#[cfg(windows)]
mod imp {
    use super::HwError;
    use std::collections::BTreeSet;
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        CDS_UPDATEREGISTRY, ChangeDisplaySettingsW, DEVMODEW, DISP_CHANGE_SUCCESSFUL,
        DM_DISPLAYFREQUENCY, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetDC, ReleaseDC,
    };

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn SetDeviceGammaRamp(hdc: *mut core::ffi::c_void, lp_ramp: *const core::ffi::c_void)
            -> i32;
    }

    pub fn query_refresh_rates() -> (u32, Vec<u32>) {
        unsafe {
            let mut cur: DEVMODEW = std::mem::zeroed();
            cur.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut cur) == 0 {
                return (60, vec![60]);
            }
            let current_hz = cur.dmDisplayFrequency;
            let w = cur.dmPelsWidth;
            let h = cur.dmPelsHeight;
            let bpp = cur.dmBitsPerPel;

            let mut rates = BTreeSet::new();
            rates.insert(current_hz);

            let mut idx = 0u32;
            loop {
                let mut mode: DEVMODEW = std::mem::zeroed();
                mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
                if EnumDisplaySettingsW(std::ptr::null(), idx, &mut mode) == 0 {
                    break;
                }
                if mode.dmPelsWidth == w
                    && mode.dmPelsHeight == h
                    && mode.dmBitsPerPel == bpp
                    && mode.dmDisplayFrequency >= 30
                {
                    rates.insert(mode.dmDisplayFrequency);
                }
                idx += 1;
            }
            (current_hz, rates.into_iter().collect())
        }
    }

    pub fn set_refresh_rate(hz: u32) -> Result<(), HwError> {
        unsafe {
            let mut mode: DEVMODEW = std::mem::zeroed();
            mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) == 0 {
                return Err(HwError::new("无法读取当前显示模式"));
            }
            mode.dmDisplayFrequency = hz;
            mode.dmFields |= DM_DISPLAYFREQUENCY;
            let rc = ChangeDisplaySettingsW(&mut mode, CDS_UPDATEREGISTRY);
            if rc == DISP_CHANGE_SUCCESSFUL {
                Ok(())
            } else {
                Err(HwError::new(format!(
                    "切换刷新率 {}Hz 失败 (code {})",
                    hz, rc
                )))
            }
        }
    }

    pub fn set_blue_light_filter(level: u8) -> Result<(), HwError> {
        // Matches CC30 FnKey\BlueLightFilter.cs gamma ramp scaling
        let (g_scale, b_scale) = match level {
            0 => (1.0_f64, 1.0_f64),
            1 => (0.95, 0.84),
            2 => (0.90, 0.70),
            _ => (0.84, 0.56),
        };
        #[repr(C)]
        struct Ramp {
            r: [u16; 256],
            g: [u16; 256],
            b: [u16; 256],
        }
        let mut ramp = Ramp {
            r: [0; 256],
            g: [0; 256],
            b: [0; 256],
        };
        for i in 0..256 {
            let base = (i * 256) as f64;
            ramp.r[i] = base.min(65535.0) as u16;
            ramp.g[i] = (base * g_scale).min(65535.0) as u16;
            ramp.b[i] = (base * b_scale).min(65535.0) as u16;
        }
        unsafe {
            let hdc = GetDC(null_mut());
            if hdc.is_null() {
                return Err(HwError::new("无法获取屏幕 DC"));
            }
            let ok = SetDeviceGammaRamp(hdc, (&mut ramp as *mut Ramp).cast());
            ReleaseDC(null_mut(), hdc);
            if ok != 0 {
                Ok(())
            } else {
                Err(HwError::new("系统或 HDR 模式禁止修改屏幕 Gamma 滤镜"))
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::HwError;

    pub fn query_refresh_rates() -> (u32, Vec<u32>) {
        (165, vec![60, 165])
    }

    pub fn set_refresh_rate(_hz: u32) -> Result<(), HwError> {
        Ok(())
    }

    pub fn set_blue_light_filter(_level: u8) -> Result<(), HwError> {
        Ok(())
    }
}

pub use imp::{query_refresh_rates, set_blue_light_filter, set_refresh_rate};
