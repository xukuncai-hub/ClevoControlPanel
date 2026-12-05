use clevo_core::auto_mode::{AutoModeController, AutoModeOptions, compute_power_index};
use clevo_core::capabilities::detect_capabilities;
use clevo_core::constants::{self, app_settings};
use clevo_core::hw::{ClevoHwService, HwService, MockHwService};
use clevo_core::models::{FanMode, KeyboardZone, PowerMode, RgbColor, TelemetryData};
use clevo_core::native::DchuTransport;
use clevo_core::telemetry::{calculate_duty_percent, calculate_rpm, parse_package_12};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct FakeDchu {
    wmi_ints: Mutex<HashMap<i32, i32>>,
    wmi_buffers: Mutex<HashMap<i32, Vec<u8>>>,
    settings: Mutex<HashMap<i32, Vec<u8>>>,
    commands: Mutex<Vec<(i32, Vec<u8>)>>,
    telemetry: Mutex<Vec<u8>>,
}

impl FakeDchu {
    fn new() -> Self {
        let mut wmi_ints = HashMap::new();
        wmi_ints.insert(constants::CMD_GET_SUPPORT_FEATURE, 1);
        wmi_ints.insert(constants::CMD_WMI_FAN_OFFSET_CAP, 0);
        wmi_ints.insert(constants::CMD_BIOS_SPECIAL_FEATURE, 0);

        let mut buf13 = vec![0u8; 256];
        buf13[15] = 2; // RGB 3-zone keyboard

        let mut wmi_buffers = HashMap::new();
        wmi_buffers.insert(constants::CMD_HW_CAPABILITIES, buf13);

        let mut telemetry = vec![0u8; 256];
        telemetry[2..4].copy_from_slice(&600u16.to_be_bytes()); // ~3594 RPM
        telemetry[4..6].copy_from_slice(&800u16.to_be_bytes()); // ~2695 RPM
        telemetry[16] = 128; // ~50%
        telemetry[18] = 65; // CPU 65C
        telemetry[19] = 102; // ~40%
        telemetry[21] = 58; // GPU 58C
        telemetry[40] = 42; // SYS 42C

        Self {
            wmi_ints: Mutex::new(wmi_ints),
            wmi_buffers: Mutex::new(wmi_buffers),
            settings: Mutex::new(HashMap::new()),
            commands: Mutex::new(Vec::new()),
            telemetry: Mutex::new(telemetry),
        }
    }
}

impl DchuTransport for FakeDchu {
    fn probe(&self) -> bool {
        true
    }

    fn read_telemetry(&self, buffer: &mut [u8]) -> i32 {
        let src = self.telemetry.lock().unwrap();
        let len = buffer.len().min(src.len());
        buffer[..len].copy_from_slice(&src[..len]);
        1
    }

    fn try_read_wmi(&self, command: i32) -> Option<i32> {
        self.wmi_ints.lock().unwrap().get(&command).copied()
    }

    fn try_read_wmi_buffer(&self, command: i32, buffer: &mut [u8]) -> bool {
        let map = self.wmi_buffers.lock().unwrap();
        if let Some(src) = map.get(&command) {
            let len = buffer.len().min(src.len());
            buffer[..len].copy_from_slice(&src[..len]);
            true
        } else {
            false
        }
    }

    fn try_read_settings(&self, key: i32, length: usize) -> Option<Vec<u8>> {
        let map = self.settings.lock().unwrap();
        map.get(&key).map(|v| {
            let mut out = vec![0u8; length];
            let copy_len = out.len().min(v.len());
            out[..copy_len].copy_from_slice(&v[..copy_len]);
            out
        })
    }

    fn try_write_settings(&self, key: i32, data: &[u8]) -> bool {
        self.settings.lock().unwrap().insert(key, data.to_vec());
        true
    }

    fn try_send_command(&self, command: i32, payload: &[u8]) -> bool {
        self.commands.lock().unwrap().push((command, payload.to_vec()));
        true
    }
}

#[test]
fn telemetry_parser_extracts_temps_and_fans() {
    let mut buf = vec![0u8; 64];
    buf[2..4].copy_from_slice(&1000u16.to_be_bytes());
    buf[4..6].copy_from_slice(&0u16.to_be_bytes());
    buf[16] = 255;
    buf[18] = 72;
    buf[19] = 128;
    buf[21] = 20; // D3cold standby sentinel -> inactive
    buf[40] = 39;

    let data = parse_package_12(&buf).unwrap();
    assert_eq!(data.cpu_temp_c, 72);
    assert!(!data.is_gpu_active);
    assert_eq!(data.gpu_temp_c, 0);
    assert_eq!(data.fan1_rpm, calculate_rpm(1000));
    assert_eq!(data.fan2_rpm, 0);
    assert_eq!(data.fan1_duty_percent, 100);
    assert_eq!(data.fan2_duty_percent, calculate_duty_percent(128));
    assert_eq!(data.sys_temp_c, 39);
}

#[test]
fn capability_probe_handles_white_and_rgb_keyboards() {
    let fake = FakeDchu::new();
    let caps = detect_capabilities(&fake);
    assert!(caps.has_keyboard_backlight);
    assert!(caps.supports_rgb_keyboard);
    assert!(caps.supports_fan_control);
    assert!(caps.supports_fan_offset);

    fake.wmi_buffers
        .lock()
        .unwrap()
        .get_mut(&constants::CMD_HW_CAPABILITIES)
        .unwrap()[15] = 1; // White backlight
    let caps_white = detect_capabilities(&fake);
    assert!(caps_white.has_keyboard_backlight);
    assert!(!caps_white.supports_rgb_keyboard);

    fake.wmi_buffers
        .lock()
        .unwrap()
        .get_mut(&constants::CMD_HW_CAPABILITIES)
        .unwrap()[15] = 6; // RGB15Color
    let caps_15 = detect_capabilities(&fake);
    assert!(caps_15.has_keyboard_backlight);
    assert!(caps_15.supports_rgb_keyboard);
}

#[test]
fn clevo_hw_service_persists_power_and_fan_profiles() {
    let fake = Arc::new(FakeDchu::new());
    let hw = ClevoHwService::new(fake.clone());

    hw.set_power_mode(PowerMode::Performance).unwrap();
    assert_eq!(hw.get_power_mode(), PowerMode::Performance);

    hw.set_fan_mode(FanMode::Maximum).unwrap();
    hw.set_fan_offset(45).unwrap();
    assert_eq!(hw.get_fan_offset(), 45);

    // Switch to Quiet -> saves Performance profile (Maximum, 45%)
    hw.set_power_mode(PowerMode::Quiet).unwrap();
    hw.set_fan_mode(FanMode::Silent).unwrap();
    hw.set_fan_offset(10).unwrap();

    // Switch back to Performance -> restores Maximum, 45%
    hw.set_power_mode(PowerMode::Performance).unwrap();
    assert_eq!(hw.get_fan_mode(), FanMode::Maximum);
    assert_eq!(hw.get_fan_offset(), 45);

    // Check settings map has power mode saved
    let saved = fake
        .settings
        .lock()
        .unwrap()
        .get(&app_settings::POWER_MODE)
        .cloned()
        .unwrap();
    assert_eq!(saved, vec![PowerMode::Performance as u8]);
}

#[test]
fn keyboard_rgb_sends_scaled_blue_packets() {
    let fake = Arc::new(FakeDchu::new());
    let hw = ClevoHwService::new(fake.clone());
    hw.set_keyboard_color(RgbColor::new(100, 150, 255), KeyboardZone::All);

    let cmds = fake.commands.lock().unwrap();
    let kb_cmds: Vec<&Vec<u8>> = cmds
        .iter()
        .filter(|(c, _)| *c == constants::CMD_KB_LED)
        .map(|(_, p)| p)
        .collect();
    assert_eq!(kb_cmds.len(), 3);
    // [G=150, R=100, B_scaled=200, Zone=0xF0]
    assert_eq!(kb_cmds[0], &vec![150, 100, 200, 0xF0]);
    assert_eq!(kb_cmds[1], &vec![150, 100, 200, 0xF1]);
    assert_eq!(kb_cmds[2], &vec![150, 100, 200, 0xF2]);
}

#[test]
fn keyboard_sleep_timeout_packets_match_cc30_layout() {
    let fake = Arc::new(FakeDchu::new());
    let hw = ClevoHwService::new(fake.clone());

    hw.set_keyboard_sleep_timeout(30);
    hw.set_keyboard_sleep_timeout(0);

    let cmds = fake.commands.lock().unwrap();
    let sleep_cmds: Vec<&Vec<u8>> = cmds
        .iter()
        .filter(|(c, p)| *c == constants::CMD_SYS_CONTROL && p.get(3) == Some(&constants::SUB_SLEEP_TIMER))
        .map(|(_, p)| p)
        .collect();
    assert_eq!(sleep_cmds.len(), 2);
    assert_eq!(sleep_cmds[0], &vec![0xFF, 30, 0, constants::SUB_SLEEP_TIMER]);
    assert_eq!(sleep_cmds[1], &vec![0, 0, 0, constants::SUB_SLEEP_TIMER]);
    drop(cmds);

    hw.set_keyboard_sleep_active(true);
    assert!(hw.get_keyboard_state().is_powered);
    {
        let cmds = fake.commands.lock().unwrap();
        let off_pkts: Vec<&Vec<u8>> = cmds
            .iter()
            .filter(|(c, _)| *c == constants::CMD_KB_LED)
            .map(|(_, p)| p)
            .collect();
        assert_eq!(off_pkts, vec![&vec![0, 0, 0, 0xF4], &vec![7, 0, 0, 0xE0]]);
    }
    hw.set_keyboard_sleep_active(false);
    assert!(hw.get_keyboard_state().is_powered);
}

#[test]
fn auto_mode_switches_on_thermal_override() {
    let hw = Arc::new(MockHwService::new());
    hw.set_power_mode(PowerMode::Quiet).unwrap();

    let mut auto = AutoModeController::new(hw.clone(), AutoModeOptions::default());
    auto.enable();

    let hot = TelemetryData {
        cpu_temp_c: 92,
        gpu_temp_c: 78,
        is_gpu_active: true,
        ..TelemetryData::default()
    };

    assert!(compute_power_index(&hot, 50.0) > 60.0);
    auto.observe(&hot, 50.0, false);
    let mode = auto.observe(&hot, 50.0, false);
    assert_eq!(mode, PowerMode::Performance);
    assert_eq!(hw.get_power_mode(), PowerMode::Performance);
}

#[test]
fn turbo_fan_toggle_does_not_stick_in_maximum_fan_mode() {
    let fake = Arc::new(FakeDchu::new());
    let hw = ClevoHwService::new(fake.clone());

    hw.set_fan_mode(FanMode::Auto).unwrap();
    hw.set_turbo_fan(true).unwrap();
    assert!(hw.get_turbo_fan());
    assert_eq!(hw.get_fan_mode(), FanMode::Auto);

    hw.set_turbo_fan(false).unwrap();
    assert!(!hw.get_turbo_fan());
    assert_eq!(hw.get_fan_mode(), FanMode::Auto);

    let cmds = fake.commands.lock().unwrap();
    // Ensure Turbo mask (SUB_POWER_MODE = 25) was sent with bit 6 set (0x42) then cleared (0x02)
    assert!(cmds.iter().any(|(c, p)| *c == constants::CMD_SYS_CONTROL
        && p.len() == 4
        && p[3] == constants::SUB_POWER_MODE
        && (p[0] & 0x40) != 0));
    assert!(cmds.iter().any(|(c, p)| *c == constants::CMD_SYS_CONTROL
        && p.len() == 4
        && p[3] == constants::SUB_POWER_MODE
        && p[0] == 0x02));
}
