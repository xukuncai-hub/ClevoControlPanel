#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod glass_fx;
mod hotkey;
mod icon_raster;
mod icons;
mod state;
mod theme;
mod tray;
mod views;
mod widgets;

use crate::state::{AppState, Tab, TelemetrySnapshot, compute_rgb_frame};
use crate::views::root_view;
use clevo_core::{
    CpuLoadSampler, PowerMode, RgbEffectMode, query_system_metrics, query_system_power_state,
};
use rune::{
    App, AppSpec, CloseResponse, ColorScheme, FontSmoothing, KeyEvent, Titlebar, Tx,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn init_state() -> AppState {
    let live = !std::env::args().any(|a| a == "--mock");
    AppState::new(live)
}

fn apply_startup_power_mode_restore(
    hw: &dyn clevo_core::HwService,
    mode: PowerMode,
    retry_delay: Duration,
) -> Result<(), String> {
    match hw.set_power_mode(mode) {
        Ok(()) => Ok(()),
        Err(_) => {
            if !retry_delay.is_zero() {
                std::thread::sleep(retry_delay);
            }
            hw.set_power_mode(mode).map_err(|e| e.message)
        }
    }
}

/// Delays and debounces OS sleep/hibernate wake broadcasts before re-applying power mode.
struct ResumeRestoreScheduler {
    settle_delay: Duration,
    cooldown: Duration,
    pending_at: Option<Instant>,
    last_fired: Option<Instant>,
}

impl ResumeRestoreScheduler {
    fn new(settle_delay: Duration, cooldown: Duration) -> Self {
        Self {
            settle_delay,
            cooldown,
            pending_at: None,
            last_fired: None,
        }
    }

    fn note_resume(&mut self, now: Instant) {
        if self.pending_at.is_some() {
            return;
        }
        if self
            .last_fired
            .is_some_and(|prev| now.duration_since(prev) < self.cooldown)
        {
            return;
        }
        self.pending_at = Some(now + self.settle_delay);
    }

    fn poll_due(&mut self, now: Instant) -> bool {
        if let Some(due) = self.pending_at
            && now >= due
        {
            self.pending_at = None;
            self.last_fired = Some(now);
            return true;
        }
        false
    }
}

#[cfg(windows)]
static RESUME_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn take_resume_pending() -> bool {
    RESUME_PENDING.swap(false, std::sync::atomic::Ordering::AcqRel)
}

#[cfg(not(windows))]
fn take_resume_pending() -> bool {
    false
}

#[cfg(windows)]
fn register_suspend_resume_notification() {
    use windows_sys::Win32::System::Power::{
        DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND,
    };

    unsafe extern "system" fn suspend_resume_callback(
        _context: *const core::ffi::c_void,
        event_type: u32,
        _setting: *const core::ffi::c_void,
    ) -> u32 {
        if event_type == PBT_APMRESUMEAUTOMATIC || event_type == PBT_APMRESUMESUSPEND {
            RESUME_PENDING.store(true, std::sync::atomic::Ordering::Release);
        }
        0
    }

    static REGISTERED: std::sync::Once = std::sync::Once::new();
    REGISTERED.call_once(|| {
        let params = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(suspend_resume_callback),
            Context: std::ptr::null_mut(),
        }));
        let mut reg_handle: *mut core::ffi::c_void = std::ptr::null_mut();
        // SAFETY: `params` is leaked for process lifetime and callback only writes an atomic bool.
        let _ = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                (params as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast(),
                &mut reg_handle,
            )
        };
    });
}

#[cfg(not(windows))]
fn register_suspend_resume_notification() {}

fn on_close_request(s: &mut AppState, tx: &mut Tx) -> CloseResponse {
    if !s.minimize_to_tray {
        tx.quit();
    } else {
        hotkey::trim_working_set();
    }
    CloseResponse::Close
}

fn on_key(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if !s.recording_hotkey {
        return false;
    }
    match hotkey::hotkey_from_key_event(ev) {
        Ok(Some(binding)) => s.apply_recorded_hotkey(binding),
        Ok(None) => {}
        Err(msg) => s.set_status_toast(msg),
    }
    true
}

fn main() {
    if std::env::args().any(|a| a == "--hotkey-daemon") {
        hotkey::run_hotkey_daemon();
        return;
    }

    let is_headless = std::env::args().any(|a| a == "--snap" || a == "--tree" || a == "--script");
    let start_minimized = std::env::args().any(|a| a == "--minimized");

    if !is_headless && hotkey::acquire_main_instance_or_wake() {
        return;
    }

    let spec = AppSpec::<AppState> {
        on_key: Some(on_key),
        scenes: &[
            ("cooling", |s| {
                s.tab = Tab::Cooling;
                s.fan_offset = 30;
            }),
            ("lighting", |s| {
                s.tab = Tab::Lighting;
            }),
            ("devices", |s| {
                s.tab = Tab::Devices;
            }),
            ("settings", |s| {
                s.tab = Tab::Settings;
            }),
            ("about", |s| {
                s.tab = Tab::About;
            }),
            ("about-dark", |s| {
                s.dark = true;
                s.tab = Tab::About;
            }),
            ("dark", |s| {
                s.dark = true;
            }),
            ("cooling-dark", |s| {
                s.dark = true;
                s.tab = Tab::Cooling;
                s.fan_offset = 30;
            }),
            ("cooling-turbo", |s| {
                s.tab = Tab::Cooling;
                s.turbo_fan = true;
                s.fan_offset = 30;
                s.telemetry.fan1_rpm = 5400;
                s.telemetry.fan2_rpm = 5100;
                s.telemetry.fan1_duty_percent = 100;
                s.telemetry.fan2_duty_percent = 100;
            }),
            ("cooling-turbo-dark", |s| {
                s.dark = true;
                s.tab = Tab::Cooling;
                s.turbo_fan = true;
                s.fan_offset = 30;
                s.telemetry.fan1_rpm = 5400;
                s.telemetry.fan2_rpm = 5100;
                s.telemetry.fan1_duty_percent = 100;
                s.telemetry.fan2_duty_percent = 100;
            }),
            ("lighting-dark", |s| {
                s.dark = true;
                s.tab = Tab::Lighting;
            }),
            ("devices-dark", |s| {
                s.dark = true;
                s.tab = Tab::Devices;
            }),
            ("settings-dark", |s| {
                s.dark = true;
                s.tab = Tab::Settings;
            }),
        ],
        ..AppSpec::new(
            "Clevo Control Panel",
            (920.0, 640.0),
            init_state,
            root_view,
        )
    };

    let init_dark = if is_headless {
        false
    } else {
        hotkey::load_config().dark
    };

    let mut app = App::new(spec)
        .compositor(glass_fx::LiquidGlassCompositor::new())
        .font_smoothing(FontSmoothing::WindfoilChromium)
        .color_scheme(if init_dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        })
        .titlebar(Titlebar::new(44.0));
    if !is_headless {
        let _ = rune::set_app_icon(tray::build_app_icon_png());
        if start_minimized {
            app = app.windowless();
            hotkey::trim_working_set();
        } else {
            app = app.keep_running();
        }
        app = app.on_close_request(on_close_request);

        let handle = app.handle();
        if let Some(tray_handle) = tray::create_tray(handle.clone()) {
            let t_clone = tray_handle.clone();
            handle.update(move |s, _| {
                s.tray = Some(t_clone);
                s.sync_tray();
            });
        }

        // Dedicated background worker: all EC/ACPI I/O, system sampling, and 10 FPS
        // software RGB updates run off the UI thread so animations stay lock-free.
        let bg_handle = handle.clone();
        std::thread::spawn(move || {
            // Grab shared Arc<HwService>, Arc<Mutex<BgShared>> & Arc<HotkeyController> once at startup.
            let (tx_init, rx_init) = std::sync::mpsc::channel();
            bg_handle.update(move |s, _| {
                let _ = tx_init.send((
                    Arc::clone(&s.hw),
                    Arc::clone(&s.bg),
                    Arc::clone(&s.hotkey_ctrl),
                    s.is_live_hardware && s.restore_power_mode_on_startup,
                    s.startup_restore_power_mode(),
                ));
            });
            let Ok((hw, bg, hotkey_ctrl, should_restore, startup_mode)) = rx_init.recv() else {
                return;
            };
            hotkey::spawn_global_hotkey_listener(hotkey_ctrl, bg_handle.clone());

            if hw.is_live_hardware() {
                register_suspend_resume_notification();
            }

            spawn_keyboard_idle_hook();
            if should_restore {
                let hw_restore = Arc::clone(&hw);
                let bg_restore = Arc::clone(&bg);
                std::thread::spawn(move || {
                    if let Err(err) = apply_startup_power_mode_restore(
                        hw_restore.as_ref(),
                        startup_mode,
                        Duration::from_millis(1500),
                    ) && let Ok(mut g) = bg_restore.lock()
                    {
                        g.pending_hw_error = Some(format!("启动恢复性能模式失败：{err}"));
                    }
                });
            }
            let cpu_sampler = CpuLoadSampler::new();
            let start = Instant::now();
            let mut resume_sched =
                ResumeRestoreScheduler::new(Duration::from_secs(2), Duration::from_secs(5));
            let mut tick_count: u64 = 0;
            let mut hot_streak: u8 = 0;
            let mut cool_streak: u8 = 0;
            let mut kb_auto_slept = false;
            let mut last_curve_offset: Option<u8> = None;

            loop {
                std::thread::sleep(Duration::from_millis(100));
                tick_count = tick_count.wrapping_add(1);
                let elapsed = start.elapsed().as_secs_f64();

                // Read shared control flags quickly
                let (
                    emergency_on,
                    mut emergency_active,
                    thermal_profile,
                    restore_on_wake,
                    kb_on,
                    kb_sleep_timeout,
                    kb_mode,
                    kb_speed,
                    kb_color,
                    custom_curve_active,
                    custom_fan_curve,
                ) = {
                    let g = bg.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.emergency_cooling_enabled,
                        g.emergency_active,
                        g.thermal_profile,
                        g.restore_power_mode_on_startup,
                        g.kb_powered,
                        g.kb_sleep_timeout_seconds,
                        g.kb_mode,
                        g.kb_speed,
                        g.kb_color,
                        g.custom_curve_active,
                        g.custom_fan_curve,
                    )
                };

                let now = Instant::now();
                if take_resume_pending() {
                    resume_sched.note_resume(now);
                }
                if resume_sched.poll_due(now) {
                    let _ = take_resume_pending();
                    if hw.is_live_hardware() && restore_on_wake {
                        let mode = crate::state::resolve_restore_power_mode(
                            hw.capabilities(),
                            hw.get_power_mode(),
                        );
                        match apply_startup_power_mode_restore(
                            hw.as_ref(),
                            mode,
                            Duration::from_millis(1500),
                        ) {
                            Ok(()) => {
                                last_curve_offset = None;
                            }
                            Err(err) => {
                                if let Ok(mut g) = bg.lock() {
                                    g.pending_hw_error =
                                        Some(format!("唤醒恢复性能模式失败：{err}"));
                                }
                            }
                        }
                    }
                }

                // Software keyboard-only idle-sleep fallback (ignores mouse; handles ECs/drivers that ignore Cmd 121:24)
                if tick_count.is_multiple_of(2) {
                    if !kb_on || kb_sleep_timeout <= 0 {
                        if kb_auto_slept {
                            if kb_on {
                                hw.set_keyboard_sleep_active(false);
                            }
                            kb_auto_slept = false;
                        }
                    } else {
                        let idle_ms = keyboard_idle_ms();
                        let threshold_ms = (kb_sleep_timeout as u32).saturating_mul(1000);
                        if idle_ms >= threshold_ms {
                            if !kb_auto_slept {
                                hw.set_keyboard_sleep_active(true);
                                kb_auto_slept = true;
                            }
                        } else if kb_auto_slept {
                            hw.set_keyboard_sleep_active(false);
                            kb_auto_slept = false;
                        }
                    }
                }

                let visible = bg_handle.is_visible();

                // 10 FPS software RGB engine off-thread (only push UI preview when visible)
                if kb_on && !kb_auto_slept && kb_mode != RgbEffectMode::Static {
                    let c = compute_rgb_frame(kb_mode, kb_speed, kb_color, elapsed);
                    hw.set_keyboard_live_colors(c, c, c);
                    if visible {
                        bg_handle.update(move |s, _| {
                            s.live_left = c;
                            s.live_mid = c;
                            s.live_right = c;
                        });
                    }
                }

                // 1 Hz hardware telemetry when visible; 0.5 Hz when minimized to tray
                let poll_due = if visible {
                    tick_count.is_multiple_of(10)
                } else {
                    tick_count.is_multiple_of(20)
                };
                if poll_due {
                    let Ok(telemetry) = hw.read_telemetry() else {
                        continue;
                    };
                    let power_mode = hw.get_power_mode();
                    let (cpu_load, metrics, pwr) = if visible {
                        let raw_load = cpu_sampler.sample();
                        let cpu_load = if hw.is_live_hardware() {
                            raw_load
                        } else {
                            match power_mode {
                                PowerMode::PowerSaving => 12.0,
                                PowerMode::Quiet => 20.0,
                                PowerMode::Entertainment => 45.0,
                                PowerMode::Performance => 74.0,
                            }
                        };
                        (cpu_load, query_system_metrics(), query_system_power_state())
                    } else {
                        (0.0, Default::default(), Default::default())
                    };

                    if emergency_on {
                        let hot = telemetry.cpu_temp_c >= thermal_profile.cpu_hot_c
                            || (telemetry.is_gpu_active
                                && telemetry.gpu_temp_c >= thermal_profile.gpu_hot_c);
                        let cooled = telemetry.cpu_temp_c <= thermal_profile.cpu_cool_c
                            && (!telemetry.is_gpu_active
                                || telemetry.gpu_temp_c <= thermal_profile.gpu_cool_c);

                        if hot {
                            hot_streak = hot_streak.saturating_add(1);
                            cool_streak = 0;
                        } else if cooled {
                            cool_streak = cool_streak.saturating_add(1);
                            hot_streak = 0;
                        } else {
                            hot_streak = 0;
                            cool_streak = 0;
                        }

                        // Require 4 consecutive seconds of high temp to ignore 1s boost spikes.
                        if hot_streak >= 4 && !emergency_active {
                            emergency_active = true;
                            let _ = hw.set_turbo_fan(true);
                        } else if cool_streak >= 3 && emergency_active {
                            emergency_active = false;
                            let _ = hw.set_turbo_fan(false);
                        }
                        if let Ok(mut g) = bg.lock() {
                            g.emergency_active = emergency_active;
                        }
                    } else if emergency_active {
                        emergency_active = false;
                        hot_streak = 0;
                        cool_streak = 0;
                        let _ = hw.set_turbo_fan(false);
                        if let Ok(mut g) = bg.lock() {
                            g.emergency_active = false;
                        }
                    }

                    let turbo_now = hw.get_turbo_fan();
                    if custom_curve_active && !turbo_now && !emergency_active {
                        let peak_temp = if telemetry.is_gpu_active {
                            telemetry.cpu_temp_c.max(telemetry.gpu_temp_c)
                        } else {
                            telemetry.cpu_temp_c
                        };
                        let desired =
                            crate::state::curve_to_ec_offset(&custom_fan_curve, peak_temp);
                        if last_curve_offset.is_none_or(|prev| prev.abs_diff(desired) >= 2) {
                            let _ = hw.set_fan_offset(desired);
                            last_curve_offset = Some(desired);
                        }
                    } else {
                        last_curve_offset = None;
                    }

                    let pending_hw_error = bg.lock().ok().and_then(|mut g| g.pending_hw_error.take());
                    let snap = TelemetrySnapshot {
                        telemetry,
                        cpu_load,
                        ram_percent: metrics.ram_usage_percent,
                        ram_used_gb: metrics.ram_used_gb,
                        ram_total_gb: metrics.ram_total_gb,
                        on_battery: pwr.on_battery,
                        battery_percent: pwr.battery_percent,
                        power_mode,
                        fan_mode: hw.get_fan_mode(),
                        fan_offset: hw.get_fan_offset(),
                        turbo_fan: turbo_now,
                        emergency_active,
                        pending_hw_error,
                    };
                    bg_handle.update(move |s, _| s.apply_telemetry_snapshot(snap));
                }
            }
        });
    }

    app.run();
    hotkey::stop_hotkey_daemon();
}

#[cfg(windows)]
static LAST_KB_TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(windows)]
pub fn touch_keyboard_activity() {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    LAST_KB_TICK.store(unsafe { GetTickCount() }, Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn touch_keyboard_activity() {}

#[cfg(windows)]
fn keyboard_idle_ms() -> u32 {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    let last = LAST_KB_TICK.load(Ordering::Relaxed);
    unsafe { GetTickCount() }.wrapping_sub(last)
}

#[cfg(not(windows))]
fn keyboard_idle_ms() -> u32 {
    0
}

fn is_builtin_acpi_keyboard_path(device_name: &str) -> bool {
    device_name.to_ascii_uppercase().starts_with(r"\\?\ACPI#")
}

fn should_wake_kb_backlight_for_device(
    device_name: Option<&str>,
    has_builtin_acpi_kb: bool,
) -> bool {
    let Some(name) = device_name else {
        return false;
    };
    if name.is_empty() {
        return false;
    }
    if has_builtin_acpi_kb {
        is_builtin_acpi_keyboard_path(name)
    } else {
        let upper = name.to_ascii_uppercase();
        !upper.contains("RDP_KBD") && !upper.contains("MICROSOFT KEYBOARD RID")
    }
}

#[cfg(windows)]
fn spawn_keyboard_idle_hook() {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, GetRawInputDeviceList, HRAWINPUT, RAWINPUTDEVICE,
        RAWINPUTDEVICELIST, RAWINPUTHEADER, RID_HEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME,
        RIM_TYPEKEYBOARD, RegisterRawInputDevices,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
        RegisterClassExW, TranslateMessage, WM_INPUT, WNDCLASSEXW,
    };

    const MAX_DEVICE_CACHE_ENTRIES: usize = 64;

    thread_local! {
        static HAS_BUILTIN_ACPI_KB: Cell<bool> = const { Cell::new(false) };
        static DEVICE_WAKE_CACHE: RefCell<HashMap<usize, bool>> = RefCell::new(HashMap::new());
    }

    fn query_raw_input_device_name(hdevice: HANDLE) -> Option<String> {
        let mut len: u32 = 0;
        // SAFETY: Querying required UTF-16 character length with null buffer.
        let rc = unsafe {
            GetRawInputDeviceInfoW(hdevice, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len)
        };
        if rc == u32::MAX || len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` has `len` writable UTF-16 elements.
        let rc2 = unsafe {
            GetRawInputDeviceInfoW(hdevice, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut len)
        };
        if rc2 == u32::MAX {
            return None;
        }
        let s = String::from_utf16_lossy(&buf);
        let trimmed = s.trim_end_matches('\0');
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    fn detect_has_builtin_acpi_keyboard() -> bool {
        let item_size = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
        let mut count: u32 = 0;
        // SAFETY: Querying device count with null buffer.
        if unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, item_size) } == u32::MAX
            || count == 0
        {
            return false;
        }
        let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize];
        // SAFETY: `list` holds `count` writable RAWINPUTDEVICELIST elements.
        let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, item_size) };
        if got == u32::MAX {
            return false;
        }
        list.truncate(got as usize);
        list.into_iter().any(|dev| {
            dev.dwType == RIM_TYPEKEYBOARD
                && !dev.hDevice.is_null()
                && query_raw_input_device_name(dev.hDevice)
                    .is_some_and(|name| is_builtin_acpi_keyboard_path(&name))
        })
    }

    unsafe extern "system" fn raw_input_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_INPUT {
            let mut header = RAWINPUTHEADER::default();
            let mut size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
            // SAFETY: Reading only RAWINPUTHEADER for the current WM_INPUT handle.
            let got = unsafe {
                GetRawInputData(
                    lparam as HRAWINPUT,
                    RID_HEADER,
                    (&raw mut header).cast(),
                    &raw mut size,
                    std::mem::size_of::<RAWINPUTHEADER>() as u32,
                )
            };
            if got != u32::MAX && header.dwType == RIM_TYPEKEYBOARD && !header.hDevice.is_null() {
                let key = header.hDevice as usize;
                let has_acpi = HAS_BUILTIN_ACPI_KB.with(Cell::get);
                let should_wake = DEVICE_WAKE_CACHE.with(|cache| {
                    if let Some(&cached) = cache.borrow().get(&key) {
                        return cached;
                    }
                    let name = query_raw_input_device_name(header.hDevice);
                    let allowed = should_wake_kb_backlight_for_device(name.as_deref(), has_acpi);
                    let mut map = cache.borrow_mut();
                    if map.len() >= MAX_DEVICE_CACHE_ENTRIES {
                        map.clear();
                    }
                    map.insert(key, allowed);
                    allowed
                });
                if should_wake {
                    touch_keyboard_activity();
                }
            }
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    touch_keyboard_activity();
    std::thread::spawn(|| unsafe {
        HAS_BUILTIN_ACPI_KB.with(|flag| flag.set(detect_has_builtin_acpi_keyboard()));
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "ClevoKbRawInput\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(raw_input_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        // Subscribe to HID Generic Desktop (0x01) Keyboard (0x06) hardware input only.
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        if RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, hwnd, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(not(windows))]
fn spawn_keyboard_idle_hook() {}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn switching_tabs_and_power_mode_updates_state() {
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        let (px, py) = rt.find("power-performance").expect("performance card");
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.power_mode, clevo_core::PowerMode::Performance);

        let (cx, cy) = rt.find("nav-cooling").expect("cooling nav");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::Cooling);

        let (inc_x, inc_y) = rt.find("offset-inc").expect("offset +10%");
        rt.pointer_down(inc_x, inc_y);
        rt.pointer_up(inc_x, inc_y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.fan_offset, 10);

        let (dx, dy) = rt.find("nav-devices").expect("devices nav");
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::Devices);

        let (bx, by) = rt.find("bat-limit-80").expect("bat limit 80");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.battery_limit.enabled);

        let (tx, ty) = rt.find("touchpad-switch").expect("touchpad switch");
        let prev_tp = rt.state.touchpad_enabled;
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert_ne!(rt.state.touchpad_enabled, prev_tp);

        let (fx, fy) = rt.find("kb-fn-lock").expect("fn lock btn");
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.kb_hw.fn_lock);

        let (mx, my) = rt.find("mux-hybrid").expect("mux hybrid btn");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.gpu_mux.current, Some(clevo_core::GpuMuxMode::MsHybrid));
    }

    #[test]
    fn lighting_tab_scrolls_vertically_when_overflowing() {
        // Default 920×640 viewport: Lighting tab fits cleanly above the bottom floating dock at scroll=0.
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        let (lx, ly) = rt.find("nav-lighting").expect("lighting nav");
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }

        let (_, default_sleep_y) = rt.find("kb-sleep-30").expect("kb-sleep-30");
        assert!(
            default_sleep_y < 564.0,
            "expected lighting tab to clear bottom floating dock (y=572) at scroll=0: sleep_y={default_sleep_y}"
        );

        // Shorter overflowing viewport: vertical scrolling still works smoothly.
        let env_short = Env::new(false, 1.0);
        let mut rt_short = Runtime::new(AppState::new(false), root_view, (920.0, 460.0), env_short);
        rt_short.frame(0.0);
        let (slx, sly) = rt_short.find("nav-lighting").expect("lighting nav short");
        rt_short.pointer_down(slx, sly);
        rt_short.pointer_up(slx, sly);
        for _ in 0..10 {
            rt_short.frame(1.0 / 60.0);
        }

        let (_, before_y) = rt_short.find("kb-sleep-30").expect("kb-sleep-30 short");
        rt_short.fling(260.0, 260.0, -1800.0);
        for _ in 0..10 {
            rt_short.frame(1.0 / 60.0);
        }
        let (_, after_y) = rt_short.find("kb-sleep-30").expect("kb-sleep-30 after scroll");
        assert!(
            after_y < before_y - 5.0,
            "expected lighting tab to scroll up when overflowing: before_y={before_y}, after_y={after_y}"
        );
    }

    #[test]
    fn drag_interactions_on_mode_bars_and_sliders() {
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        // Drag power-mode-bar from Quiet (slot 0) to Performance (slot 3):
        // must NOT switch while dragging, only after pointer release.
        let initial_mode = rt.state.power_mode;
        let (qx, qy) = rt.find("power-quiet").expect("power-quiet");
        let (px, _) = rt.find("power-performance").expect("power-performance");
        rt.pointer_down(qx, qy);
        rt.pointer_move((qx + px) * 0.5, qy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.power_drag_frac.is_some());
        assert_eq!(rt.state.power_mode, initial_mode);
        rt.pointer_move(px, qy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.power_mode, initial_mode);
        rt.pointer_up(px, qy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.power_mode, clevo_core::PowerMode::Performance);
        assert!(rt.state.power_drag_frac.is_none());

        // Drag bottom nav capsule from Performance to Cooling: only switches on release.
        let (nx0, ny0) = rt.find("nav-performance").expect("nav-performance");
        let (cx, cy) = rt.find("nav-cooling").expect("nav-cooling");
        rt.pointer_down(nx0, ny0);
        rt.pointer_move(cx, cy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.nav_drag_x.is_some());
        assert_eq!(rt.state.tab, Tab::Performance);
        rt.pointer_up(cx, cy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::Cooling);
        assert!(rt.state.nav_drag_x.is_none());

        let (ax, ay) = rt.find("fan-auto").expect("fan-auto");
        let (sx, _) = rt.find("fan-silent").expect("fan-silent");
        rt.pointer_down(ax, ay);
        rt.pointer_move(sx, ay);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.fan_drag_frac.is_some());
        assert_eq!(rt.state.fan_mode, clevo_core::FanMode::Auto);
        rt.pointer_up(sx, ay);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.fan_mode, clevo_core::FanMode::Silent);
        assert!(rt.state.fan_drag_frac.is_none());

        // Drag fan-offset-slider to ~60%
        let (slx, sly) = rt.find("fan-offset-slider").expect("fan-offset-slider");
        rt.pointer_down(slx, sly);
        rt.pointer_move(slx + 40.0, sly);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_slider_key, Some("fan-offset-slider"));
        rt.pointer_up(slx + 40.0, sly);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.active_slider_key.is_none());
        assert!(rt.state.fan_offset > 0);

        // Clicking topbar mini telemetry pill jumps back to 概览 (Tab::Performance)
        let (tx, ty) = rt
            .find("topbar-telemetry-pill")
            .expect("topbar telemetry pill");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::Performance);

        // Clicking About tab opens the About page with repo/release buttons.
        let (abx, aby) = rt.find("nav-about").expect("nav-about");
        rt.pointer_down(abx, aby);
        rt.pointer_up(abx, aby);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::About);
        assert!(rt.find("about-open-repo").is_some());
        assert!(rt.find("about-open-releases").is_some());
    }

    #[test]
    fn live_turbine_fans_rotate_and_respond_to_clicks() {
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        let glyph_angles = |instances: &[rune::render::Instance]| -> (f32, usize) {
            let mut max_a = 0.0_f32;
            let mut rotating_count = 0usize;
            for inst in instances {
                if inst.params[1] == rune::render::KIND_GLYPH {
                    let a = inst.params[0].abs();
                    if a > 0.05 {
                        rotating_count += 1;
                    }
                    max_a = max_a.max(a);
                }
            }
            (max_a, rotating_count)
        };

        assert!(rt.frame(0.0), "expected spinning turbine icons to animate");
        let (r0, _) = glyph_angles(&rt.instances);
        assert!(rt.frame(0.15), "expected turbine rotation loop to stay active");
        let (r1, rotated_glyphs) = glyph_angles(&rt.instances);
        assert!(
            (r1 - r0).abs() > 0.05 && rotated_glyphs >= 2,
            "expected live CPU/GPU turbine icon glyphs to rotate on GPU: r0={r0}, r1={r1}, rotated_glyphs={rotated_glyphs}"
        );

        // Quick Turbo pill on Overview toggles Turbo directly
        let (tp_x, tp_y) = rt.find("perf-turbo-pill").expect("perf turbo pill");
        rt.pointer_down(tp_x, tp_y);
        rt.pointer_up(tp_x, tp_y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.turbo_fan);

        // Clicking a turbine on Overview navigates directly to Cooling
        let (fx, fy) = rt.find("turbine-cpu").expect("overview cpu turbine");
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, Tab::Cooling);

        // Clicking a turbine on Cooling toggles Turbo back off
        let (cfx, cfy) = rt.find("cooling-fan-cpu").expect("cooling cpu turbine");
        rt.pointer_down(cfx, cfy);
        rt.pointer_up(cfx, cfy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.turbo_fan);

        // Switching fan mode to Static stops GPU rotation cleanly
        let (sx, sy) = rt
            .find("cooling-fan-anim-static")
            .expect("cooling static fan toggle");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.fan_animation);
        rt.frame(0.20);
        let (_, static_rotated) = glyph_angles(&rt.instances);
        assert_eq!(
            static_rotated, 0,
            "expected static fan mode to keep turbine glyphs completely stationary"
        );

        // Anti-dizziness period bounds: always >= 2.2s/rev (<= ~4.1 Hz blade-pass for 9 blades)
        assert_eq!(widgets::turbine_spin_period(0, 0, false), None);
        let turbo_period = widgets::turbine_spin_period(5600, 100, true).unwrap();
        let idle_period = widgets::turbine_spin_period(1200, 20, false).unwrap();
        assert!(
            (2.2..=7.5).contains(&turbo_period) && (2.2..=7.5).contains(&idle_period),
            "expected gentle anti-dizziness spin period: turbo={turbo_period}, idle={idle_period}"
        );
        assert!(turbo_period < idle_period);
    }

    #[test]
    fn draggable_ec_fan_curve_updates_monotonically_and_resets() {
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        let (cx, cy) = rt.find("nav-cooling").expect("cooling nav");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        assert!(!rt.state.custom_curve_active);

        // Drag curve-pt-2 (factory 60°C, 45%) diagonally right (+24pt) & upward (-62pt)
        let (p2x, p2y) = rt.find("curve-pt-2").expect("curve-pt-2 handle");
        rt.pointer_down(p2x, p2y);
        rt.pointer_move(p2x + 24.0, p2y - 62.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.dragging_curve_idx, Some(2));
        assert!(rt.state.custom_curve_active);
        let (t2, d2) = rt.state.custom_fan_curve[2];
        assert!(
            t2 > 60 && t2 <= 67,
            "expected dragged node temp_c to move right freely within neighbor gap: {:?}",
            rt.state.custom_fan_curve
        );
        assert!(
            d2 >= 75,
            "expected dragged node duty to rise sharply: {:?}",
            rt.state.custom_fan_curve
        );
        // Smooth monotonic order in both temp (>= 3°C spacing) and duty
        assert!(
            rt.state
                .custom_fan_curve
                .windows(2)
                .all(|w| w[0].0 + 3 <= w[1].0 && w[0].1 <= w[1].1),
            "expected strictly spaced temps & monotonic duties: {:?}",
            rt.state.custom_fan_curve
        );
        // Floating 2D tooltip pill should be mounted while dragging
        assert!(
            rt.find("fan-curve-tooltip").is_some(),
            "expected floating 2D tooltip while dragging curve node"
        );

        rt.pointer_up(p2x + 24.0, p2y - 62.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.dragging_curve_idx.is_none());
        assert!(rt.state.custom_curve_active);

        // Click reset pill -> restores factory 2D curve & clears custom mode
        let (rx, ry) = rt.find("fan-curve-reset").expect("fan-curve-reset button");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.custom_curve_active);
        assert_eq!(rt.state.fan_offset, 0);
        assert_eq!(rt.state.custom_fan_curve, crate::state::FACTORY_FAN_CURVE);
    }

    #[test]
    fn temp_trend_hover_inspect_and_horizontal_pan_work() {
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (920.0, 640.0), env);
        rt.frame(0.0);
        assert!(rt.state.temp_history.len() >= 120);
        assert_eq!(rt.state.temp_pan_offset, 0);
        assert!(rt.find("temp-trend-tooltip").is_none());

        // Hover over temp-trend-plot without clicking -> mounts live tooltip & sets hover slot
        let (px, py) = rt.find("temp-trend-plot").expect("temp-trend-plot");
        rt.pointer_move(px - 40.0, py);
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.temp_hover_slot.is_some(),
            "expected hover move over plot to select a sample slot"
        );
        assert!(
            rt.find("temp-trend-tooltip").is_some(),
            "expected hover tooltip card to appear on hover"
        );

        // Horizontal drag right pulls older history into view (temp_pan_offset > 0)
        rt.pointer_down(px - 60.0, py);
        rt.pointer_move(px + 90.0, py);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.temp_dragging);
        assert!(
            rt.state.temp_pan_offset > 0,
            "expected horizontal right drag to pan back in history: offset={}",
            rt.state.temp_pan_offset
        );
        assert!(rt.find("temp-trend-tooltip").is_some());

        rt.pointer_up(px + 90.0, py);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.temp_dragging);
        assert!(rt.state.temp_pan_offset > 0);

        // Clicking `回实时` (`temp-snap-live`) snaps back to live offset 0
        let (sx, sy) = rt.find("temp-snap-live").expect("temp-snap-live pill");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.temp_pan_offset, 0);
    }

    #[test]
    fn battery_start_steps_non_uniform_ec_options() {
        let mut s = AppState::new(false);
        s.battery_limit.supported = true;
        s.battery_limit.enabled = true;
        s.battery_limit.start_options = vec![40, 50, 60, 70, 80, 95];
        s.battery_limit.stop_options = vec![60, 70, 80, 90, 100];
        s.battery_limit.start_pct = 70;
        s.battery_limit.stop_pct = 100;

        s.adjust_battery_start_pct(10);
        assert_eq!(s.battery_limit.start_pct, 80);
        s.adjust_battery_start_pct(10);
        assert_eq!(s.battery_limit.start_pct, 95);
        s.adjust_battery_start_pct(10);
        assert_eq!(s.battery_limit.start_pct, 95);
        s.adjust_battery_start_pct(-10);
        assert_eq!(s.battery_limit.start_pct, 80);

        s.battery_limit.stop_pct = 80;
        s.battery_limit.start_pct = 60;
        s.adjust_battery_start_pct(10);
        assert_eq!(s.battery_limit.start_pct, 70);
        s.adjust_battery_start_pct(10);
        assert_eq!(s.battery_limit.start_pct, 70);
    }

    #[test]
    fn three_mode_bar_and_hidden_anti_dust_respect_capabilities() {
        let mut s = AppState::new(false);
        s.capabilities.power_mode_mask = 0b1101;
        s.capabilities.supports_anti_dust = false;

        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(s, root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        assert!(rt.find("power-quiet").is_some());
        assert!(rt.find("power-entertainment").is_some());
        assert!(rt.find("power-performance").is_some());
        assert!(rt.find("power-saving").is_none());

        let (qx, qy) = rt.find("power-quiet").expect("power-quiet button");
        rt.pointer_down(qx, qy);
        rt.pointer_up(qx, qy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.power_mode, PowerMode::Quiet);

        let (cx, cy) = rt.find("nav-cooling").expect("cooling nav");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("fan-anti-dust").is_none());
    }

    #[test]
    fn startup_power_mode_restore_respects_capabilities_and_settings_toggle() {
        let mut s = AppState::new(false);
        assert!(!s.restore_power_mode_on_startup);
        s.capabilities.power_mode_mask = 0b1101;
        s.power_mode = PowerMode::PowerSaving;
        assert_eq!(s.startup_restore_power_mode(), PowerMode::Entertainment);
        s.power_mode = PowerMode::Quiet;
        assert_eq!(s.startup_restore_power_mode(), PowerMode::Quiet);
        s.power_mode = PowerMode::Performance;
        assert_eq!(s.startup_restore_power_mode(), PowerMode::Performance);

        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(s, root_view, (920.0, 640.0), env);
        rt.frame(0.0);

        let (sx, sy) = rt.find("nav-settings").expect("settings nav");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);

        let (tx, ty) = rt
            .find("restore-power-mode-switch")
            .expect("restore-power-mode-switch");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.restore_power_mode_on_startup);

        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.restore_power_mode_on_startup);
    }

    #[test]
    fn startup_power_mode_restore_retries_once_on_transient_error() {
        use clevo_core::{
            BatteryChargeLimit, FanMode, GpuMuxMode, GpuMuxState, HardwareCapabilities, HwError,
            HwService, KeyboardHwSettings, KeyboardLightingState, KeyboardZone, MockHwService,
            RgbColor, RgbEffectMode, TelemetryData,
        };
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct FlakyStartupHw {
            inner: MockHwService,
            attempts: AtomicUsize,
        }

        impl HwService for FlakyStartupHw {
            fn is_live_hardware(&self) -> bool {
                self.inner.is_live_hardware()
            }
            fn capabilities(&self) -> HardwareCapabilities {
                self.inner.capabilities()
            }
            fn read_telemetry(&self) -> Result<TelemetryData, HwError> {
                self.inner.read_telemetry()
            }
            fn get_power_mode(&self) -> PowerMode {
                self.inner.get_power_mode()
            }
            fn set_power_mode(&self, mode: PowerMode) -> Result<(), HwError> {
                let n = self.attempts.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    return Err(HwError::new("transient EC busy"));
                }
                self.inner.set_power_mode(mode)
            }
            fn get_fan_mode(&self) -> FanMode {
                self.inner.get_fan_mode()
            }
            fn set_fan_mode(&self, mode: FanMode) -> Result<(), HwError> {
                self.inner.set_fan_mode(mode)
            }
            fn get_fan_offset(&self) -> u8 {
                self.inner.get_fan_offset()
            }
            fn set_fan_offset(&self, offset_percent: u8) -> Result<(), HwError> {
                self.inner.set_fan_offset(offset_percent)
            }
            fn get_turbo_fan(&self) -> bool {
                self.inner.get_turbo_fan()
            }
            fn set_turbo_fan(&self, enabled: bool) -> Result<(), HwError> {
                self.inner.set_turbo_fan(enabled)
            }
            fn get_keyboard_state(&self) -> KeyboardLightingState {
                self.inner.get_keyboard_state()
            }
            fn set_keyboard_color(&self, color: RgbColor, zone: KeyboardZone) {
                self.inner.set_keyboard_color(color, zone)
            }
            fn set_keyboard_live_colors(&self, left: RgbColor, mid: RgbColor, right: RgbColor) {
                self.inner.set_keyboard_live_colors(left, mid, right)
            }
            fn set_keyboard_effect(&self, mode: RgbEffectMode, speed: u8) {
                self.inner.set_keyboard_effect(mode, speed)
            }
            fn set_keyboard_brightness(&self, level: u8) {
                self.inner.set_keyboard_brightness(level)
            }
            fn set_keyboard_power(&self, on: bool) {
                self.inner.set_keyboard_power(on)
            }
            fn set_keyboard_sleep_timeout(&self, seconds: i32) {
                self.inner.set_keyboard_sleep_timeout(seconds)
            }
            fn set_keyboard_sleep_active(&self, sleeping: bool) {
                self.inner.set_keyboard_sleep_active(sleeping)
            }
            fn get_battery_charge_limit(&self) -> BatteryChargeLimit {
                self.inner.get_battery_charge_limit()
            }
            fn set_battery_charge_limit(
                &self,
                enabled: bool,
                start_pct: u8,
                stop_pct: u8,
            ) -> Result<(), HwError> {
                self.inner
                    .set_battery_charge_limit(enabled, start_pct, stop_pct)
            }
            fn get_keyboard_hw_settings(&self) -> KeyboardHwSettings {
                self.inner.get_keyboard_hw_settings()
            }
            fn set_keyboard_hw_settings(
                &self,
                fn_lock: bool,
                win_disabled: bool,
                win_fn_swapped: bool,
            ) -> Result<(), HwError> {
                self.inner
                    .set_keyboard_hw_settings(fn_lock, win_disabled, win_fn_swapped)
            }
            fn get_gpu_mux_state(&self) -> GpuMuxState {
                self.inner.get_gpu_mux_state()
            }
            fn set_gpu_mux_mode(&self, mode: GpuMuxMode) -> Result<(), HwError> {
                self.inner.set_gpu_mux_mode(mode)
            }
            fn is_touchpad_enabled(&self) -> bool {
                self.inner.is_touchpad_enabled()
            }
            fn set_touchpad_enabled(&self, enabled: bool) -> Result<(), HwError> {
                self.inner.set_touchpad_enabled(enabled)
            }
            fn trigger_anti_dust(&self) -> Result<(), HwError> {
                self.inner.trigger_anti_dust()
            }
        }

        let hw = FlakyStartupHw {
            inner: MockHwService::new(),
            attempts: AtomicUsize::new(0),
        };
        let res = apply_startup_power_mode_restore(&hw, PowerMode::Performance, Duration::ZERO);
        assert!(res.is_ok(), "expected retry to succeed: {res:?}");
        assert_eq!(hw.attempts.load(Ordering::SeqCst), 2);
        assert_eq!(hw.get_power_mode(), PowerMode::Performance);
    }

    #[test]
    fn resume_restore_scheduler_debounces_duplicate_wake_events_and_delays_apply() {
        let mut sched = ResumeRestoreScheduler::new(Duration::from_secs(2), Duration::from_secs(5));
        let t0 = Instant::now();

        sched.note_resume(t0);
        assert!(!sched.poll_due(t0 + Duration::from_millis(1900)));

        // Second wake broadcast inside settle window must neither push back nor double-fire.
        sched.note_resume(t0 + Duration::from_millis(500));
        assert!(sched.poll_due(t0 + Duration::from_secs(2)));
        assert!(!sched.poll_due(t0 + Duration::from_millis(2500)));

        // Broadcast inside cooldown window is ignored.
        sched.note_resume(t0 + Duration::from_secs(3));
        assert!(!sched.poll_due(t0 + Duration::from_secs(6)));

        // Next real sleep/wake after cooldown schedules and fires normally.
        sched.note_resume(t0 + Duration::from_secs(8));
        assert!(!sched.poll_due(t0 + Duration::from_millis(9900)));
        assert!(sched.poll_due(t0 + Duration::from_secs(10)));
    }

    #[test]
    fn builtin_keyboard_filter_ignores_external_hid_when_acpi_keyboard_present() {
        // When a built-in ACPI PS/2 keyboard exists, only ACPI keyboard paths wake the backlight.
        assert!(should_wake_kb_backlight_for_device(
            Some(r"\\?\ACPI#MSFT0001#4&2574f154&0#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            true
        ));
        assert!(should_wake_kb_backlight_for_device(
            Some(r"\\?\acpi#pnp0303#4&12345&0#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            true
        ));
        assert!(!should_wake_kb_backlight_for_device(
            Some(r"\\?\HID#VID_41E4&PID_2203&MI_00#9&56fe6b4&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            true
        ));
        assert!(!should_wake_kb_backlight_for_device(
            Some(r"\\?\HID#pendriver&Col05#1&2d595ca7&0&0004#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            true
        ));
        assert!(!should_wake_kb_backlight_for_device(
            Some(r"\\?\Microsoft Keyboard RID\0"),
            true
        ));
        assert!(!should_wake_kb_backlight_for_device(None, true));
        assert!(!should_wake_kb_backlight_for_device(Some(""), true));

        // Fallback when no ACPI keyboard exists: allow physical HID keyboards but reject virtual/RDP ones.
        assert!(should_wake_kb_backlight_for_device(
            Some(r"\\?\HID#VID_048D&PID_C100&MI_00#7&1234&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            false
        ));
        assert!(!should_wake_kb_backlight_for_device(
            Some(r"\\?\Microsoft Keyboard RID\0"),
            false
        ));
        assert!(!should_wake_kb_backlight_for_device(
            Some(r"\\?\ROOT#RDP_KBD#0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"),
            false
        ));
        assert!(!should_wake_kb_backlight_for_device(None, false));
    }
}
