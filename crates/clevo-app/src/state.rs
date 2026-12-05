use crate::hotkey::{AppConfig, HotkeyBinding, HotkeyController, load_config, save_config};
use crate::tray::build_tray_menu;
use clevo_core::{autostart, oem_service};
use clevo_core::{
    BatteryChargeLimit, FanMode, GpuMuxMode, GpuMuxState, HardwareCapabilities,
    HardwareDiagnostics, HwService, KeyboardHwSettings, KeyboardLightingState, KeyboardZone,
    MockHwService, PowerMode, RgbColor, RgbEffectMode, TelemetryData, create_hw_service_with_diag,
    query_system_metrics, query_system_power_state,
};
use rune::Tray;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Performance,
    Cooling,
    Lighting,
    Devices,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Performance,
        Tab::Cooling,
        Tab::Lighting,
        Tab::Devices,
        Tab::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Performance => "性能模式",
            Self::Cooling => "散热与风扇",
            Self::Lighting => "键盘灯效",
            Self::Devices => "设备与电池",
            Self::Settings => "系统与设置",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Performance => "nav-performance",
            Self::Cooling => "nav-cooling",
            Self::Lighting => "nav-lighting",
            Self::Devices => "nav-devices",
            Self::Settings => "nav-settings",
        }
    }
}

/// Shared control flags read by the background worker thread so EC I/O never runs on the UI thread.
pub struct BgShared {
    pub emergency_cooling_enabled: bool,
    pub emergency_active: bool,
    pub kb_powered: bool,
    pub kb_sleep_timeout_seconds: i32,
    pub kb_mode: RgbEffectMode,
    pub kb_speed: u8,
    pub kb_color: RgbColor,
}

pub struct TelemetrySnapshot {
    pub telemetry: TelemetryData,
    pub cpu_load: f64,
    pub ram_percent: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub on_battery: bool,
    pub battery_percent: Option<u8>,
    pub power_mode: PowerMode,
    pub fan_mode: FanMode,
    pub turbo_fan: bool,
    pub emergency_active: bool,
}

pub struct AppState {
    pub hw: Arc<dyn HwService>,
    pub bg: Arc<Mutex<BgShared>>,
    pub hotkey_ctrl: Arc<HotkeyController>,
    pub hotkey: HotkeyBinding,
    pub recording_hotkey: bool,
    pub hotkey_registered: bool,
    pub capabilities: HardwareCapabilities,
    pub diagnostics: HardwareDiagnostics,
    pub is_live_hardware: bool,

    pub tab: Tab,
    pub nav_drag_x: Option<f32>,
    pub theme_drag_x: Option<f32>,
    pub dark: bool,
    pub accent_idx: usize,
    pub glass_transparency: f32,

    pub power_mode: PowerMode,
    pub fan_mode: FanMode,
    pub fan_offset: u8,
    pub turbo_fan: bool,

    pub kb: KeyboardLightingState,
    pub live_left: RgbColor,
    pub live_mid: RgbColor,
    pub live_right: RgbColor,
    pub battery_limit: BatteryChargeLimit,
    pub kb_hw: KeyboardHwSettings,
    pub gpu_mux: GpuMuxState,
    pub touchpad_enabled: bool,
    pub refresh_hz: u32,
    pub available_refresh_rates: Vec<u32>,
    pub blue_light_level: u8,

    pub telemetry: TelemetryData,
    pub temp_history: Vec<(u8, u8)>,
    pub cpu_load: f64,
    pub ram_percent: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub on_battery: bool,
    pub battery_percent: Option<u8>,

    pub emergency_cooling_enabled: bool,
    pub emergency_active: bool,
    pub minimize_to_tray: bool,
    pub auto_start: bool,
    pub oem_installed: bool,
    pub oem_running: bool,
    pub status_message: Option<String>,
    pub status_expires_at: Option<Instant>,
    pub tray: Option<Arc<Tray>>,
    last_tray_menu: Option<(PowerMode, bool)>,
    last_tray_tip: String,
}

impl AppState {
    pub fn new(live_probe: bool) -> Self {
        let (hw, diagnostics): (Arc<dyn HwService>, HardwareDiagnostics) = if live_probe {
            create_hw_service_with_diag()
        } else {
            (Arc::new(MockHwService::new()), HardwareDiagnostics::default())
        };
        let capabilities = hw.capabilities();
        let is_live_hardware = hw.is_live_hardware();
        let power_mode = hw.get_power_mode();
        let fan_mode = hw.get_fan_mode();
        let fan_offset = hw.get_fan_offset();
        let turbo_fan = hw.get_turbo_fan();
        let kb = hw.get_keyboard_state();
        let battery_limit = hw.get_battery_charge_limit();
        let kb_hw = hw.get_keyboard_hw_settings();
        let gpu_mux = hw.get_gpu_mux_state();
        let touchpad_enabled = hw.is_touchpad_enabled();
        let telemetry = hw.read_telemetry().unwrap_or_default();
        let metrics = query_system_metrics();
        let pwr = query_system_power_state();

        let (oem_installed, oem_running) = if live_probe {
            (
                oem_service::is_oem_service_installed(),
                oem_service::is_oem_service_running(),
            )
        } else {
            (false, false)
        };

        let bg = Arc::new(Mutex::new(BgShared {
            emergency_cooling_enabled: true,
            emergency_active: false,
            kb_powered: kb.is_powered,
            kb_sleep_timeout_seconds: kb.sleep_timeout_seconds,
            kb_mode: kb.mode,
            kb_speed: kb.speed,
            kb_color: kb.left_color,
        }));

        let cfg = if live_probe {
            load_config()
        } else {
            AppConfig::default()
        };
        let hotkey_ctrl = Arc::new(HotkeyController::new(cfg.hotkey.clone()));

        let (refresh_hz, available_refresh_rates) = if live_probe {
            clevo_core::query_refresh_rates()
        } else {
            (165, vec![60, 165])
        };

        Self {
            hw,
            bg,
            hotkey_ctrl,
            hotkey: cfg.hotkey,
            recording_hotkey: false,
            hotkey_registered: true,
            capabilities,
            diagnostics,
            is_live_hardware,
            tab: Tab::Performance,
            nav_drag_x: None,
            theme_drag_x: None,
            dark: cfg.dark,
            accent_idx: cfg.accent_idx,
            glass_transparency: cfg.glass_transparency.clamp(0.0, 0.90),
            power_mode,
            fan_mode,
            fan_offset,
            turbo_fan,
            live_left: kb.left_color,
            live_mid: kb.middle_color,
            live_right: kb.right_color,
            battery_limit,
            kb_hw,
            gpu_mux,
            touchpad_enabled,
            refresh_hz,
            available_refresh_rates,
            blue_light_level: 0,
            kb,
            temp_history: vec![
                (telemetry.cpu_temp_c.max(48), telemetry.gpu_temp_c.max(42));
                16
            ],
            telemetry,
            cpu_load: 18.0,
            ram_percent: metrics.ram_usage_percent,
            ram_used_gb: metrics.ram_used_gb,
            ram_total_gb: metrics.ram_total_gb,
            on_battery: pwr.on_battery,
            battery_percent: pwr.battery_percent,
            emergency_cooling_enabled: true,
            emergency_active: false,
            minimize_to_tray: cfg.minimize_to_tray,
            auto_start: if live_probe {
                autostart::is_auto_start_enabled()
            } else {
                false
            },
            oem_installed,
            oem_running,
            status_message: None,
            status_expires_at: None,
            tray: None,
            last_tray_menu: None,
            last_tray_tip: String::new(),
        }
    }

    pub fn sync_tray(&mut self) {
        let Some(tray) = &self.tray else {
            return;
        };
        let gpu_part = if self.telemetry.is_gpu_active {
            format!("GPU {}°C", self.telemetry.gpu_temp_c)
        } else {
            "GPU 休眠".to_string()
        };
        let tip = format!(
            "Clevo Control · CPU {}°C · {} · {}{}",
            self.telemetry.cpu_temp_c,
            gpu_part,
            self.power_mode.label(),
            if self.turbo_fan { " (强冷)" } else { "" }
        );
        if tip != self.last_tray_tip {
            tray.set_tooltip(&tip);
            self.last_tray_tip = tip;
        }
        let sig = (self.power_mode, self.turbo_fan);
        if self.last_tray_menu != Some(sig) {
            tray.set_menu(build_tray_menu(self.power_mode, self.turbo_fan));
            self.last_tray_menu = Some(sig);
        }
    }

    pub fn set_status_toast(&mut self, msg: impl Into<String>) {
        self.status_message = Some(msg.into());
        self.status_expires_at = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn clear_status(&mut self) {
        self.status_message = None;
        self.status_expires_at = None;
    }

    pub fn apply_telemetry_snapshot(&mut self, snap: TelemetrySnapshot) {
        if let Some(exp) = self.status_expires_at
            && Instant::now() >= exp
        {
            self.clear_status();
        }
        let cpu_t = snap.telemetry.cpu_temp_c;
        let gpu_t = if snap.telemetry.is_gpu_active {
            snap.telemetry.gpu_temp_c
        } else {
            0
        };
        if self.temp_history.len() >= 45 {
            self.temp_history.remove(0);
        }
        self.temp_history.push((cpu_t, gpu_t));

        self.telemetry = snap.telemetry;
        self.cpu_load = snap.cpu_load;
        self.ram_percent = snap.ram_percent;
        self.ram_used_gb = snap.ram_used_gb;
        self.ram_total_gb = snap.ram_total_gb;
        self.on_battery = snap.on_battery;
        self.battery_percent = snap.battery_percent;
        self.power_mode = snap.power_mode;
        self.fan_mode = snap.fan_mode;
        self.turbo_fan = snap.turbo_fan;
        self.emergency_active = snap.emergency_active;
        self.sync_tray();
    }

    pub fn set_power_mode(&mut self, mode: PowerMode) {
        match self.hw.set_power_mode(mode) {
            Ok(()) => {
                self.power_mode = mode;
                self.fan_mode = self.hw.get_fan_mode();
                self.fan_offset = self.hw.get_fan_offset();
                self.turbo_fan = self.hw.get_turbo_fan();
                self.status_message = None;
                self.sync_tray();
            }
            Err(e) => self.status_message = Some(e.message),
        }
    }

    pub fn toggle_emergency_cooling(&mut self) {
        self.emergency_cooling_enabled = !self.emergency_cooling_enabled;
        if let Ok(mut bg) = self.bg.lock() {
            bg.emergency_cooling_enabled = self.emergency_cooling_enabled;
        }
    }

    pub fn set_fan_mode(&mut self, mode: FanMode) {
        match self.hw.set_fan_mode(mode) {
            Ok(()) => {
                self.fan_mode = mode;
                self.turbo_fan = self.hw.get_turbo_fan();
                self.status_message = None;
                self.sync_tray();
            }
            Err(e) => self.status_message = Some(e.message),
        }
    }

    pub fn step_fan_offset(&mut self, delta: i16) {
        let next = (i16::from(self.fan_offset) + delta).clamp(0, 100) as u8;
        match self.hw.set_fan_offset(next) {
            Ok(()) => {
                self.fan_offset = next;
                self.status_message = None;
            }
            Err(e) => self.status_message = Some(e.message),
        }
    }

    pub fn toggle_turbo(&mut self) {
        let next = !self.turbo_fan;
        match self.hw.set_turbo_fan(next) {
            Ok(()) => {
                self.turbo_fan = next;
                self.fan_mode = self.hw.get_fan_mode();
                self.status_message = None;
                self.sync_tray();
            }
            Err(e) => self.status_message = Some(e.message),
        }
    }

    pub fn set_kb_power(&mut self, on: bool) {
        if on {
            crate::touch_keyboard_activity();
        }
        self.hw.set_keyboard_power(on);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_powered = self.kb.is_powered;
        }
        if !on {
            self.live_left = RgbColor::new(20, 20, 24);
            self.live_mid = self.live_left;
            self.live_right = self.live_left;
        } else {
            self.live_left = self.kb.left_color;
            self.live_mid = self.kb.middle_color;
            self.live_right = self.kb.right_color;
        }
    }

    pub fn set_kb_brightness(&mut self, level: u8) {
        if level > 0 {
            crate::touch_keyboard_activity();
        }
        self.hw.set_keyboard_brightness(level);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_powered = self.kb.is_powered;
        }
    }

    pub fn set_kb_color(&mut self, color: RgbColor) {
        crate::touch_keyboard_activity();
        self.hw.set_keyboard_color(color, KeyboardZone::All);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_color = color;
        }
        self.live_left = color;
        self.live_mid = color;
        self.live_right = color;
    }

    pub fn set_kb_effect(&mut self, mode: RgbEffectMode) {
        crate::touch_keyboard_activity();
        self.hw.set_keyboard_effect(mode, self.kb.speed);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_mode = mode;
        }
        if mode == RgbEffectMode::Static {
            self.live_left = self.kb.left_color;
            self.live_mid = self.kb.middle_color;
            self.live_right = self.kb.right_color;
        }
    }

    pub fn step_kb_speed(&mut self, delta: i8) {
        let next = (self.kb.speed as i8 + delta).clamp(1, 10) as u8;
        self.hw.set_keyboard_effect(self.kb.mode, next);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_speed = self.kb.speed;
        }
    }

    pub fn persist_config(&self) {
        save_config(&AppConfig {
            hotkey: self.hotkey.clone(),
            dark: self.dark,
            accent_idx: self.accent_idx,
            minimize_to_tray: self.minimize_to_tray,
            glass_transparency: self.glass_transparency,
        });
    }

    pub fn set_glass_transparency(&mut self, value: f32, persist: bool) {
        self.glass_transparency = value.clamp(0.0, 0.90);
        if persist {
            self.persist_config();
        }
    }

    pub fn start_hotkey_recording(&mut self) {
        self.recording_hotkey = true;
        self.hotkey_ctrl.pause();
        self.status_message = Some("请按下新快捷键（再次点击录制按钮取消）".into());
        self.status_expires_at = None;
    }

    pub fn cancel_hotkey_recording(&mut self) {
        self.recording_hotkey = false;
        self.hotkey_ctrl.resume();
        self.clear_status();
    }

    pub fn apply_recorded_hotkey(&mut self, binding: HotkeyBinding) {
        self.recording_hotkey = false;
        self.hotkey = binding.clone();
        self.persist_config();
        self.hotkey_ctrl.update_binding(binding);
        self.set_status_toast(format!("唤起快捷键已设为 {}", self.hotkey.display_label()));
    }

    pub fn toggle_auto_start(&mut self) {
        let next = !self.auto_start;
        match autostart::set_auto_start_enabled(next) {
            Ok(()) => {
                self.auto_start = next;
                self.set_status_toast(if next {
                    "已开启开机自启（静默驻留托盘）"
                } else {
                    "已关闭开机自启"
                });
            }
            Err(e) => self.set_status_toast(e),
        }
    }

    pub fn toggle_oem_service(&mut self) {
        if self.oem_running {
            match oem_service::stop_oem_service() {
                Ok(()) => {
                    self.oem_running = false;
                    self.set_status_toast("已挂起原厂 CCDCHUService");
                }
                Err(e) => self.set_status_toast(format!("挂起失败（需管理员权限）: {e}")),
            }
        } else {
            match oem_service::start_oem_service() {
                Ok(()) => {
                    self.oem_running = true;
                    self.set_status_toast("已恢复原厂 CCDCHUService");
                }
                Err(e) => self.set_status_toast(format!("恢复失败（需管理员权限）: {e}")),
            }
        }
    }

    pub fn set_kb_sleep_timeout(&mut self, seconds: i32) {
        crate::touch_keyboard_activity();
        self.hw.set_keyboard_sleep_timeout(seconds);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_sleep_timeout_seconds = self.kb.sleep_timeout_seconds;
        }
        self.set_status_toast(if seconds <= 0 {
            "键盘背光已设为常亮不休眠".to_string()
        } else {
            format!("键盘背光将在无操作 {seconds} 秒后休眠")
        });
    }

    pub fn toggle_fn_lock(&mut self) {
        let next = !self.kb_hw.fn_lock;
        match self.hw.set_keyboard_hw_settings(
            next,
            self.kb_hw.win_disabled,
            self.kb_hw.win_fn_swapped,
        ) {
            Ok(()) => {
                self.kb_hw.fn_lock = next;
                self.set_status_toast(if next {
                    "已开启 Fn 锁定"
                } else {
                    "已关闭 Fn 锁定"
                });
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn toggle_win_disable(&mut self) {
        let next = !self.kb_hw.win_disabled;
        match self.hw.set_keyboard_hw_settings(
            self.kb_hw.fn_lock,
            next,
            self.kb_hw.win_fn_swapped,
        ) {
            Ok(()) => {
                self.kb_hw.win_disabled = next;
                self.set_status_toast(if next {
                    "已禁用 Win 键防误触"
                } else {
                    "已恢复 Win 键"
                });
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn toggle_win_fn_swap(&mut self) {
        let next = !self.kb_hw.win_fn_swapped;
        match self.hw.set_keyboard_hw_settings(
            self.kb_hw.fn_lock,
            self.kb_hw.win_disabled,
            next,
        ) {
            Ok(()) => {
                self.kb_hw.win_fn_swapped = next;
                self.set_status_toast(if next {
                    "已互换 Win / Fn 键位"
                } else {
                    "已恢复默认 Win / Fn 键位"
                });
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn set_battery_limit_preset(&mut self, enabled: bool, start_pct: u8, stop_pct: u8) {
        let valid_stop = if self.battery_limit.stop_options.contains(&stop_pct) {
            stop_pct
        } else {
            *self
                .battery_limit
                .stop_options
                .last()
                .unwrap_or(&stop_pct)
        };
        let valid_start = self
            .battery_limit
            .start_options
            .iter()
            .copied()
            .filter(|&v| v < valid_stop)
            .min_by_key(|&v| v.abs_diff(start_pct))
            .unwrap_or(start_pct);

        match self
            .hw
            .set_battery_charge_limit(enabled, valid_start, valid_stop)
        {
            Ok(()) => {
                self.battery_limit.enabled = enabled;
                self.battery_limit.start_pct = valid_start;
                self.battery_limit.stop_pct = valid_stop;
                self.set_status_toast(if enabled {
                    format!("电池充电保护已设为 {valid_start}%~{valid_stop}%")
                } else {
                    "已关闭电池充电上限（允许充满 100%）".to_string()
                });
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn adjust_battery_start_pct(&mut self, delta: i8) {
        if !self.battery_limit.enabled {
            return;
        }
        let next = (self.battery_limit.start_pct as i16 + delta as i16).clamp(40, 95) as u8;
        let stop = self.battery_limit.stop_pct;
        if next >= stop {
            return;
        }
        self.set_battery_limit_preset(true, next, stop);
    }

    pub fn set_display_refresh_rate(&mut self, hz: u32) {
        match clevo_core::set_refresh_rate(hz) {
            Ok(()) => {
                self.refresh_hz = hz;
                self.set_status_toast(format!("屏幕刷新率已切换为 {} Hz", hz));
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn set_blue_light(&mut self, level: u8) {
        let lvl = level.min(3);
        match clevo_core::set_blue_light_filter(lvl) {
            Ok(()) => {
                self.blue_light_level = lvl;
                let desc = match lvl {
                    0 => "已关闭护眼蓝光滤镜",
                    1 => "已开启轻度护眼滤镜",
                    2 => "已开启中度护眼滤镜",
                    _ => "已开启高度护眼滤镜",
                };
                self.set_status_toast(desc);
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn set_gpu_mux(&mut self, mode: GpuMuxMode) {
        match self.hw.set_gpu_mux_mode(mode) {
            Ok(()) => {
                self.gpu_mux.current = Some(mode);
                self.set_status_toast(format!("显卡模式已设为「{}」，重启电脑后生效", mode.label()));
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn toggle_touchpad(&mut self) {
        let next = !self.touchpad_enabled;
        match self.hw.set_touchpad_enabled(next) {
            Ok(()) => {
                self.touchpad_enabled = next;
                self.set_status_toast(if next {
                    "已启用精确触控板"
                } else {
                    "已禁用精确触控板"
                });
            }
            Err(e) => self.set_status_toast(e.message),
        }
    }

    pub fn trigger_anti_dust(&mut self) {
        match self.hw.trigger_anti_dust() {
            Ok(()) => self.set_status_toast("已触发风扇除尘程序"),
            Err(e) => self.set_status_toast(format!("当前机型 EC 不支持风扇除尘: {}", e.message)),
        }
    }
}

pub fn compute_rgb_frame(mode: RgbEffectMode, speed_level: u8, base: RgbColor, t: f64) -> RgbColor {
    let speed = f64::from(speed_level) * 0.45;
    let phase = t * speed;
    match mode {
        RgbEffectMode::Breath => {
            let b = ((phase * 1.8).sin() * 0.5 + 0.5).powf(1.4);
            RgbColor::new(
                (f64::from(base.r) * b) as u8,
                (f64::from(base.g) * b) as u8,
                (f64::from(base.b) * b) as u8,
            )
        }
        RgbEffectMode::Cycle | RgbEffectMode::Wave => {
            hsv_to_rgb((phase * 45.0) % 360.0, 0.9, 1.0)
        }
        RgbEffectMode::Flash => {
            if ((phase * 3.0) as u64).is_multiple_of(2) {
                base
            } else {
                RgbColor::new(0, 0, 0)
            }
        }
        _ => base,
    }
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> RgbColor {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h as u32) / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    RgbColor::new(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}
