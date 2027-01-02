use crate::hotkey::{AppConfig, HotkeyBinding, HotkeyController, load_config, save_config};
use crate::tray::build_tray_menu;
use clevo_core::{autostart, oem_service};
use clevo_core::{
    BatteryChargeLimit, EmergencyThermalProfile, FanMode, GpuMuxMode, GpuMuxState,
    HardwareCapabilities, HardwareDiagnostics, HwService, KeyboardHwSettings,
    KeyboardLightingState, KeyboardZone, MockHwService, PowerMode, RgbColor, RgbEffectMode,
    TelemetryData, create_hw_service_with_diag, query_system_metrics, query_system_power_state,
    recommended_thermal_profile,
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
    About,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Performance,
        Tab::Cooling,
        Tab::Lighting,
        Tab::Devices,
        Tab::Settings,
        Tab::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Performance => "概览",
            Self::Cooling => "散热与风扇",
            Self::Lighting => "键盘灯效",
            Self::Devices => "设备与电池",
            Self::Settings => "系统与设置",
            Self::About => "关于软件",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Performance => "nav-performance",
            Self::Cooling => "nav-cooling",
            Self::Lighting => "nav-lighting",
            Self::Devices => "nav-devices",
            Self::Settings => "nav-settings",
            Self::About => "nav-about",
        }
    }
}

/// Capacity of the rolling 1 Hz thermal telemetry history buffer (5 minutes).
pub const TEMP_HISTORY_CAP: usize = 300;
/// Number of 1 Hz samples displayed in the visible temperature trend viewport (60 seconds).
pub const TEMP_WINDOW: usize = 60;

/// Single 1 Hz thermal & fan telemetry sample stored in `AppState::temp_history`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempSample {
    pub cpu_c: u8,
    pub gpu_c: u8,
    pub cpu_rpm: u16,
    pub gpu_rpm: u16,
}

/// Allowed temperature range (°C) for draggable 2D curve nodes.
pub const CURVE_TEMP_MIN: u8 = 30;
pub const CURVE_TEMP_MAX: u8 = 95;
/// Plotted X-axis span (°C) in the interactive fan curve editor.
pub const CURVE_AXIS_MIN: f32 = 30.0;
pub const CURVE_AXIS_MAX: f32 = 100.0;

/// Factory baseline 2D fan curve `(temp_c, duty_pct)` across 6 control points.
pub const FACTORY_FAN_CURVE: [(u8, u8); 6] = [
    (40, 20),
    (50, 30),
    (60, 45),
    (70, 62),
    (80, 78),
    (90, 94),
];

/// Computes the factory fan curve uniformly boosted by `offset_percent` (0..=100).
pub fn factory_curve_with_offset(offset_percent: u8) -> [(u8, u8); 6] {
    let off = f32::from(offset_percent.min(100)) / 100.0;
    let mut out = FACTORY_FAN_CURVE;
    for (_, d) in &mut out {
        let base = f32::from(*d);
        *d = (base + (100.0 - base) * off).round().clamp(10.0, 100.0) as u8;
    }
    out
}

/// Piecewise-linearly interpolates a 2D `[(temp_c, duty_pct); 6]` fan curve at `temp_c`,
/// clamping below the first node to `curve[0].1` and above the last node to `curve[5].1`.
pub fn eval_fan_curve(curve: &[(u8, u8); 6], temp_c: f32) -> f32 {
    if temp_c <= f32::from(curve[0].0) {
        return f32::from(curve[0].1);
    }
    if temp_c >= f32::from(curve[5].0) {
        return f32::from(curve[5].1);
    }
    for w in curve.windows(2) {
        let t0 = f32::from(w[0].0);
        let t1 = f32::from(w[1].0);
        if temp_c <= t1 {
            let span = (t1 - t0).max(1.0);
            let frac = ((temp_c - t0) / span).clamp(0.0, 1.0);
            let y0 = f32::from(w[0].1);
            let y1 = f32::from(w[1].1);
            return y0 + (y1 - y0) * frac;
        }
    }
    f32::from(curve[5].1)
}

/// Maps a custom 2D 6-point curve at `temp_c` onto the verified EC `SUB_FAN_OFFSET` (0..=100)
/// relative to `FACTORY_FAN_CURVE`.
pub fn curve_to_ec_offset(curve: &[(u8, u8); 6], temp_c: u8) -> u8 {
    let t = f32::from(temp_c);
    let target = eval_fan_curve(curve, t);
    let base = eval_fan_curve(&FACTORY_FAN_CURVE, t);
    if target <= base {
        0
    } else {
        (((target - base) / (100.0 - base).max(1.0)) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    }
}

pub fn resolve_restore_power_mode(
    capabilities: HardwareCapabilities,
    current: PowerMode,
) -> PowerMode {
    if capabilities.supports_power_mode(current) {
        current
    } else if capabilities.supports_power_mode(PowerMode::Entertainment) {
        PowerMode::Entertainment
    } else {
        *capabilities
            .supported_power_modes()
            .first()
            .unwrap_or(&PowerMode::Entertainment)
    }
}

/// Shared control flags read by the background worker thread so EC I/O never runs on the UI thread.
pub struct BgShared {
    pub emergency_cooling_enabled: bool,
    pub emergency_active: bool,
    pub thermal_profile: EmergencyThermalProfile,
    pub restore_power_mode_on_startup: bool,
    pub kb_powered: bool,
    pub kb_sleep_timeout_seconds: i32,
    pub kb_mode: RgbEffectMode,
    pub kb_speed: u8,
    pub kb_color: RgbColor,
    pub custom_fan_curve: [(u8, u8); 6],
    pub custom_curve_active: bool,
    pub pending_hw_error: Option<String>,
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
    pub fan_offset: u8,
    pub turbo_fan: bool,
    pub emergency_active: bool,
    pub pending_hw_error: Option<String>,
}

enum HwCommand {
    PowerMode(PowerMode),
    FanMode(FanMode),
    FanOffset(u8),
}

fn spawn_hw_command_worker(
    hw: Arc<dyn HwService>,
    bg: Arc<Mutex<BgShared>>,
) -> std::sync::mpsc::Sender<HwCommand> {
    let (tx, rx) = std::sync::mpsc::channel::<HwCommand>();
    std::thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            let res = match cmd {
                HwCommand::PowerMode(mode) => hw.set_power_mode(mode),
                HwCommand::FanMode(mode) => hw.set_fan_mode(mode),
                HwCommand::FanOffset(offset) => hw.set_fan_offset(offset),
            };
            if let Err(e) = res
                && let Ok(mut g) = bg.lock()
            {
                g.pending_hw_error = Some(e.message);
            }
        }
    });
    tx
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
    pub fan_anim_drag_key: Option<&'static str>,
    pub fan_anim_drag_x: Option<f32>,
    pub power_drag_frac: Option<f32>,
    pub fan_drag_frac: Option<f32>,
    pub active_slider_key: Option<&'static str>,
    pub active_switch_key: Option<&'static str>,
    pub switch_drag_frac: Option<f32>,
    pub dark: bool,
    pub accent_idx: usize,
    pub glass_transparency: f32,

    pub power_mode: PowerMode,
    pub fan_mode: FanMode,
    pub fan_offset: u8,
    pub turbo_fan: bool,
    pub custom_fan_curve: [(u8, u8); 6],
    pub custom_curve_active: bool,
    pub dragging_curve_idx: Option<usize>,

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
    pub temp_history: Vec<TempSample>,
    pub temp_hover_slot: Option<usize>,
    pub temp_pan_offset: usize,
    pub temp_dragging: bool,
    pub cpu_load: f64,
    pub ram_percent: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub on_battery: bool,
    pub battery_percent: Option<u8>,

    pub emergency_cooling_enabled: bool,
    pub emergency_active: bool,
    pub thermal_profile: EmergencyThermalProfile,
    pub minimize_to_tray: bool,
    pub fan_animation: bool,
    pub restore_power_mode_on_startup: bool,
    pub auto_start: bool,
    pub oem_installed: bool,
    pub oem_running: bool,
    pub status_message: Option<String>,
    pub status_expires_at: Option<Instant>,
    pub tray: Option<Arc<Tray>>,
    last_tray_menu: Option<(PowerMode, bool)>,
    last_tray_tip: String,
    last_kb_drag_send: Option<Instant>,
    last_fan_drag_send: Option<Instant>,
    last_mode_change_at: Option<Instant>,
    hw_cmd_tx: Option<std::sync::mpsc::Sender<HwCommand>>,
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

        let cfg = if live_probe {
            load_config()
        } else {
            AppConfig::default()
        };
        let (custom_fan_curve, custom_curve_active) = match cfg.custom_fan_curve {
            Some(curve) => (curve, true),
            None => (factory_curve_with_offset(fan_offset), false),
        };
        let thermal_profile = recommended_thermal_profile(&diagnostics.cpu_brand);
        let bg = Arc::new(Mutex::new(BgShared {
            emergency_cooling_enabled: true,
            emergency_active: false,
            thermal_profile,
            restore_power_mode_on_startup: cfg.restore_power_mode_on_startup,
            kb_powered: kb.is_powered,
            kb_sleep_timeout_seconds: kb.sleep_timeout_seconds,
            kb_mode: kb.mode,
            kb_speed: kb.speed,
            kb_color: kb.left_color,
            custom_fan_curve,
            custom_curve_active,
            pending_hw_error: None,
        }));
        let hotkey_ctrl = Arc::new(HotkeyController::new(cfg.hotkey.clone()));

        let (refresh_hz, available_refresh_rates) = if live_probe {
            clevo_core::query_refresh_rates()
        } else {
            (165, vec![60, 165])
        };

        let cpu_rpm0 = telemetry.fan1_rpm.min(u32::from(u16::MAX)) as u16;
        let gpu_rpm0 = telemetry.fan2_rpm.min(u32::from(u16::MAX)) as u16;
        let temp_history = if live_probe {
            vec![
                TempSample {
                    cpu_c: telemetry.cpu_temp_c.max(48),
                    gpu_c: if telemetry.is_gpu_active {
                        telemetry.gpu_temp_c
                    } else {
                        0
                    },
                    cpu_rpm: cpu_rpm0,
                    gpu_rpm: gpu_rpm0,
                };
                16
            ]
        } else {
            // Seed 120 realistic samples (2 minutes at 1 Hz) in mock mode so horizontal panning
            // through historical thermal peaks and fan RPM ramps is immediately testable.
            let base_cpu = f32::from(telemetry.cpu_temp_c.max(54));
            let base_gpu = f32::from(telemetry.gpu_temp_c.max(46));
            let base_c_rpm = f32::from(cpu_rpm0.max(2400));
            let base_g_rpm = f32::from(gpu_rpm0.max(2200));
            (0..120usize)
                .map(|i| {
                    let t = i as f32;
                    // Realistic warm gaming burst around -85s (i ≈ 35) + gentler wave near -20s
                    let burst1 = (-((t - 34.0) / 14.0).powi(2)).exp() * 14.0;
                    let burst2 = (-((t - 96.0) / 10.0).powi(2)).exp() * 6.0;
                    let ripple = (t * 0.24).sin() * 2.0 + (t * 0.61).cos() * 1.1;
                    let cpu_f = (base_cpu + burst1 + burst2 + ripple - 2.0).clamp(38.0, 96.0);
                    let gpu_f =
                        (base_gpu + burst1 * 0.85 + burst2 * 0.7 + ripple * 0.8 - 1.5)
                            .clamp(34.0, 90.0);
                    let rpm_boost = (burst1 * 115.0 + burst2 * 70.0).max(0.0);
                    TempSample {
                        cpu_c: cpu_f.round() as u8,
                        gpu_c: gpu_f.round() as u8,
                        cpu_rpm: (base_c_rpm + rpm_boost).round().clamp(1200.0, 6200.0) as u16,
                        gpu_rpm: (base_g_rpm + rpm_boost * 0.92).round().clamp(1100.0, 6000.0)
                            as u16,
                    }
                })
                .collect()
        };

        let hw_cmd_tx = is_live_hardware
            .then(|| spawn_hw_command_worker(Arc::clone(&hw), Arc::clone(&bg)));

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
            fan_anim_drag_key: None,
            fan_anim_drag_x: None,
            power_drag_frac: None,
            fan_drag_frac: None,
            active_slider_key: None,
            active_switch_key: None,
            switch_drag_frac: None,
            dark: cfg.dark,
            accent_idx: cfg.accent_idx,
            glass_transparency: cfg.glass_transparency.clamp(0.0, 0.90),
            power_mode,
            fan_mode,
            fan_offset,
            turbo_fan,
            custom_fan_curve,
            custom_curve_active,
            dragging_curve_idx: None,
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
            temp_history,
            temp_hover_slot: None,
            temp_pan_offset: 0,
            temp_dragging: false,
            telemetry,
            cpu_load: 18.0,
            ram_percent: metrics.ram_usage_percent,
            ram_used_gb: metrics.ram_used_gb,
            ram_total_gb: metrics.ram_total_gb,
            on_battery: pwr.on_battery,
            battery_percent: pwr.battery_percent,
            emergency_cooling_enabled: true,
            emergency_active: false,
            thermal_profile,
            minimize_to_tray: cfg.minimize_to_tray,
            fan_animation: cfg.fan_animation,
            restore_power_mode_on_startup: cfg.restore_power_mode_on_startup,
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
            last_kb_drag_send: None,
            last_fan_drag_send: None,
            last_mode_change_at: None,
            hw_cmd_tx,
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
            tray.set_menu(build_tray_menu(
                self.power_mode,
                self.turbo_fan,
                self.capabilities,
            ));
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
        if self.temp_history.len() >= TEMP_HISTORY_CAP {
            self.temp_history.remove(0);
        }
        self.temp_history.push(TempSample {
            cpu_c: cpu_t,
            gpu_c: gpu_t,
            cpu_rpm: snap.telemetry.fan1_rpm.min(u32::from(u16::MAX)) as u16,
            gpu_rpm: snap.telemetry.fan2_rpm.min(u32::from(u16::MAX)) as u16,
        });
        if self.temp_pan_offset > 0 {
            self.temp_pan_offset = (self.temp_pan_offset + 1).min(self.max_temp_pan_offset());
        }

        self.telemetry = snap.telemetry;
        self.cpu_load = snap.cpu_load;
        self.ram_percent = snap.ram_percent;
        self.ram_used_gb = snap.ram_used_gb;
        self.ram_total_gb = snap.ram_total_gb;
        self.on_battery = snap.on_battery;
        self.battery_percent = snap.battery_percent;
        if let Some(err) = snap.pending_hw_error {
            self.set_status_toast(err);
        }
        let in_mode_grace = self
            .last_mode_change_at
            .is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
        if !in_mode_grace {
            self.power_mode = snap.power_mode;
            self.fan_mode = snap.fan_mode;
            if !self.custom_curve_active
                && self.active_slider_key != Some("fan-offset-slider")
            {
                self.fan_offset = snap.fan_offset;
            }
        }
        self.turbo_fan = snap.turbo_fan;
        self.emergency_active = snap.emergency_active;
        self.sync_tray();
    }

    pub fn select_tab(&mut self, next: Tab) {
        self.tab = next;
        self.power_drag_frac = None;
        self.fan_drag_frac = None;
        self.active_slider_key = None;
        self.active_switch_key = None;
        self.switch_drag_frac = None;
        self.dragging_curve_idx = None;
        self.temp_hover_slot = None;
        self.temp_dragging = false;
    }

    pub fn max_temp_pan_offset(&self) -> usize {
        self.temp_history.len().saturating_sub(TEMP_WINDOW)
    }

    /// Returns `(visible_slice, right_edge_age_secs)` for the 60s viewport at `temp_pan_offset`.
    pub fn visible_temp_window(&self) -> (&[TempSample], usize) {
        let len = self.temp_history.len();
        if len <= TEMP_WINDOW {
            return (&self.temp_history[..], 0);
        }
        let offset = self.temp_pan_offset.min(len - TEMP_WINDOW);
        let end = len - offset;
        let start = end - TEMP_WINDOW;
        (&self.temp_history[start..end], offset)
    }

    pub fn set_temp_hover_frac(&mut self, frac: f32) {
        let len = self.visible_temp_window().0.len();
        if len == 0 {
            self.temp_hover_slot = None;
            return;
        }
        let max_idx = len.saturating_sub(1);
        let slot = (frac.clamp(0.0, 1.0) * max_idx as f32).round() as usize;
        self.temp_hover_slot = Some(slot.min(max_idx));
    }

    pub fn clear_temp_hover(&mut self) {
        if !self.temp_dragging {
            self.temp_hover_slot = None;
        }
    }

    #[allow(dead_code)]
    pub fn pan_temp_history(&mut self, delta_samples: isize) {
        let max_off = self.max_temp_pan_offset() as isize;
        self.temp_pan_offset = (self.temp_pan_offset as isize + delta_samples).clamp(0, max_off) as usize;
    }

    pub fn set_temp_pan_offset(&mut self, offset: usize) {
        self.temp_pan_offset = offset.min(self.max_temp_pan_offset());
    }

    pub fn snap_temp_live(&mut self) {
        self.temp_pan_offset = 0;
    }

    fn dispatch_hw_cmd(&self, cmd: HwCommand) {
        if let Some(tx) = &self.hw_cmd_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn set_power_mode(&mut self, mode: PowerMode) {
        self.last_mode_change_at = Some(Instant::now());
        if self.is_live_hardware {
            self.power_mode = mode;
            self.status_message = None;
            self.dispatch_hw_cmd(HwCommand::PowerMode(mode));
            return;
        }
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

    pub fn set_emergency_cooling(&mut self, enabled: bool) {
        if self.emergency_cooling_enabled != enabled {
            self.toggle_emergency_cooling();
        }
    }

    pub fn set_fan_mode(&mut self, mode: FanMode) {
        self.last_mode_change_at = Some(Instant::now());
        if self.is_live_hardware {
            self.fan_mode = mode;
            self.status_message = None;
            self.dispatch_hw_cmd(HwCommand::FanMode(mode));
            return;
        }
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

    fn sync_bg_curve(&self) {
        if let Ok(mut bg) = self.bg.lock() {
            bg.custom_fan_curve = self.custom_fan_curve;
            bg.custom_curve_active = self.custom_curve_active;
        }
    }

    /// Peak thermal reading (°C) across CPU and active GPU for live fan curve evaluation.
    pub fn peak_thermal_temp_c(&self) -> u8 {
        if self.telemetry.is_gpu_active {
            self.telemetry.cpu_temp_c.max(self.telemetry.gpu_temp_c)
        } else {
            self.telemetry.cpu_temp_c
        }
    }

    /// Active 2D 6-point curve displayed in the editor and evaluated against live thermals.
    pub fn active_fan_curve(&self) -> [(u8, u8); 6] {
        if self.custom_curve_active {
            self.custom_fan_curve
        } else {
            factory_curve_with_offset(self.fan_offset)
        }
    }

    /// Updates a single 2D node `idx` (0..6) of the custom fan curve in BOTH temperature (`30..=95°C`,
    /// keeping a clean 3°C gap from neighboring nodes) and duty (`10..=100%`, smooth monotonic push),
    /// evaluates the live EC offset, and persists config when `persist == true`.
    pub fn set_curve_point(&mut self, idx: usize, temp_c: u8, duty: u8, persist: bool) {
        if idx >= self.custom_fan_curve.len() {
            return;
        }
        if !self.custom_curve_active {
            self.custom_fan_curve = factory_curve_with_offset(self.fan_offset);
        }
        let left_min = if idx > 0 {
            self.custom_fan_curve[idx - 1].0.saturating_add(3)
        } else {
            CURVE_TEMP_MIN
        };
        let right_max = if idx + 1 < self.custom_fan_curve.len() {
            self.custom_fan_curve[idx + 1].0.saturating_sub(3)
        } else {
            CURVE_TEMP_MAX
        };
        let clamped_t = temp_c.clamp(left_min, right_max);
        let clamped_d = duty.clamp(10, 100);
        self.custom_fan_curve[idx] = (clamped_t, clamped_d);
        for j in (idx + 1)..self.custom_fan_curve.len() {
            if self.custom_fan_curve[j].1 < clamped_d {
                self.custom_fan_curve[j].1 = clamped_d;
            }
        }
        for pt in self.custom_fan_curve.iter_mut().take(idx) {
            if pt.1 > clamped_d {
                pt.1 = clamped_d;
            }
        }
        self.custom_curve_active = true;
        self.sync_bg_curve();

        let desired_offset = curve_to_ec_offset(&self.custom_fan_curve, self.peak_thermal_temp_c());
        let now = Instant::now();
        let due = !self.is_live_hardware
            || persist
            || self
                .last_fan_drag_send
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(80));
        if due && !self.turbo_fan && !self.emergency_active {
            self.last_fan_drag_send = Some(now);
            if self.is_live_hardware {
                self.fan_offset = desired_offset;
                self.status_message = None;
                self.dispatch_hw_cmd(HwCommand::FanOffset(desired_offset));
            } else {
                match self.hw.set_fan_offset(desired_offset) {
                    Ok(()) => {
                        self.fan_offset = desired_offset;
                        self.status_message = None;
                    }
                    Err(e) => self.status_message = Some(e.message),
                }
            }
        } else {
            self.fan_offset = desired_offset;
        }

        if persist {
            self.persist_config();
        }
    }

    pub fn reset_fan_curve(&mut self) {
        self.custom_curve_active = false;
        self.dragging_curve_idx = None;
        self.fan_offset = 0;
        self.custom_fan_curve = FACTORY_FAN_CURVE;
        self.sync_bg_curve();
        if self.is_live_hardware {
            self.dispatch_hw_cmd(HwCommand::FanOffset(0));
            self.set_status_toast("已恢复出厂 EC 风扇曲线");
        } else {
            match self.hw.set_fan_offset(0) {
                Ok(()) => self.set_status_toast("已恢复出厂 EC 风扇曲线"),
                Err(e) => self.status_message = Some(e.message),
            }
        }
        self.persist_config();
    }

    pub fn step_fan_offset(&mut self, delta: i16) {
        let next = (i16::from(self.fan_offset) + delta).clamp(0, 100) as u8;
        self.preview_fan_offset(next, true);
    }

    pub fn preview_fan_offset(&mut self, value: u8, commit_hw: bool) {
        let next = value.min(100);
        self.custom_curve_active = false;
        self.custom_fan_curve = factory_curve_with_offset(next);
        self.sync_bg_curve();
        let now = Instant::now();
        let due = !self.is_live_hardware
            || commit_hw
            || self
                .last_fan_drag_send
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(75));
        if due {
            self.last_fan_drag_send = Some(now);
            if self.is_live_hardware {
                self.fan_offset = next;
                self.status_message = None;
                self.dispatch_hw_cmd(HwCommand::FanOffset(next));
            } else {
                match self.hw.set_fan_offset(next) {
                    Ok(()) => {
                        self.fan_offset = next;
                        self.status_message = None;
                    }
                    Err(e) => self.status_message = Some(e.message),
                }
            }
        } else {
            self.fan_offset = next;
        }
        if commit_hw {
            self.persist_config();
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

    pub fn set_turbo_fan(&mut self, enabled: bool) {
        if self.turbo_fan != enabled {
            self.toggle_turbo();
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
        let clamped = level.min(4);
        if self.kb.brightness == clamped && self.kb.is_powered == (clamped > 0) {
            return;
        }
        if clamped > 0 {
            crate::touch_keyboard_activity();
        }
        self.hw.set_keyboard_brightness(clamped);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_powered = self.kb.is_powered;
        }
    }

    pub fn preview_kb_color(&mut self, color: RgbColor, commit_hw: bool) {
        crate::touch_keyboard_activity();
        let now = Instant::now();
        let due = commit_hw
            || self
                .last_kb_drag_send
                .is_none_or(|t| now.duration_since(t) >= std::time::Duration::from_millis(75));
        if due {
            self.last_kb_drag_send = Some(now);
            self.hw.set_keyboard_color(color, KeyboardZone::All);
            self.kb = self.hw.get_keyboard_state();
        } else {
            self.kb.left_color = color;
            self.kb.middle_color = color;
            self.kb.right_color = color;
        }
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_color = color;
        }
        self.live_left = color;
        self.live_mid = color;
        self.live_right = color;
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
        self.set_kb_speed(next);
    }

    pub fn set_kb_speed(&mut self, speed: u8) {
        let next = speed.clamp(1, 10);
        if self.kb.speed == next {
            return;
        }
        self.hw.set_keyboard_effect(self.kb.mode, next);
        self.kb = self.hw.get_keyboard_state();
        if let Ok(mut bg) = self.bg.lock() {
            bg.kb_speed = self.kb.speed;
        }
    }

    pub fn persist_config(&self) {
        if cfg!(test) || rune::is_headless() {
            return;
        }
        save_config(&AppConfig {
            hotkey: self.hotkey.clone(),
            dark: self.dark,
            accent_idx: self.accent_idx,
            minimize_to_tray: self.minimize_to_tray,
            glass_transparency: self.glass_transparency,
            fan_animation: self.fan_animation,
            restore_power_mode_on_startup: self.restore_power_mode_on_startup,
            custom_fan_curve: self.custom_curve_active.then_some(self.custom_fan_curve),
        });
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

    pub fn set_minimize_to_tray(&mut self, enabled: bool) {
        if self.minimize_to_tray != enabled {
            self.minimize_to_tray = enabled;
            self.persist_config();
        }
    }

    pub fn set_fan_animation(&mut self, enabled: bool) {
        if self.fan_animation != enabled {
            self.fan_animation = enabled;
            self.persist_config();
            self.set_status_toast(if enabled {
                "风扇图标已设为动态（柔和防眩晕转速）"
            } else {
                "风扇图标已设为静态显示"
            });
        }
    }

    pub fn startup_restore_power_mode(&self) -> PowerMode {
        resolve_restore_power_mode(self.capabilities, self.power_mode)
    }

    pub fn set_restore_power_mode_on_startup(&mut self, enabled: bool) {
        if self.restore_power_mode_on_startup != enabled {
            self.restore_power_mode_on_startup = enabled;
            if let Ok(mut bg) = self.bg.lock() {
                bg.restore_power_mode_on_startup = enabled;
            }
            self.persist_config();
            self.set_status_toast(if enabled {
                "已开启启动/唤醒恢复性能模式（开机与睡醒自动解除 EC 限频）"
            } else {
                "已关闭启动/唤醒恢复性能模式"
            });
        }
    }

    pub fn set_auto_start(&mut self, enabled: bool) {
        if self.auto_start != enabled {
            self.toggle_auto_start();
        }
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
        if !self.oem_installed {
            self.set_status_toast("原厂服务 CCDCHUService 未安装，无需操作");
            return;
        }
        if self.oem_running {
            match oem_service::stop_oem_service() {
                Ok(()) => {
                    self.oem_running = false;
                    self.set_status_toast("已挂起原厂 CCDCHUService");
                }
                Err(e) => self.set_status_toast(format!("挂起失败：{e}")),
            }
        } else {
            match oem_service::start_oem_service() {
                Ok(()) => {
                    self.oem_running = true;
                    self.set_status_toast("已恢复原厂 CCDCHUService");
                }
                Err(e) => self.set_status_toast(format!("恢复失败：{e}")),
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
        if !self.battery_limit.enabled || delta == 0 {
            return;
        }
        let stop = self.battery_limit.stop_pct;
        let mut valid_starts: Vec<u8> = self
            .battery_limit
            .start_options
            .iter()
            .copied()
            .filter(|&v| v < stop)
            .collect();
        valid_starts.sort_unstable();
        valid_starts.dedup();
        let next = if !valid_starts.is_empty() {
            let cur_idx = valid_starts
                .iter()
                .enumerate()
                .min_by_key(|&(_, &v)| v.abs_diff(self.battery_limit.start_pct))
                .map(|(i, _)| i)
                .unwrap_or(0);
            let target_idx = if delta > 0 {
                (cur_idx + 1).min(valid_starts.len() - 1)
            } else {
                cur_idx.saturating_sub(1)
            };
            let picked = valid_starts[target_idx];
            if picked == self.battery_limit.start_pct {
                return;
            }
            picked
        } else {
            let fallback = (self.battery_limit.start_pct as i16 + delta as i16).clamp(40, 95) as u8;
            if fallback >= stop {
                return;
            }
            fallback
        };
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

    pub fn set_touchpad_enabled(&mut self, enabled: bool) {
        if self.touchpad_enabled != enabled {
            self.toggle_touchpad();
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
