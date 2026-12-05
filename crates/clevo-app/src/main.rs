#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hotkey;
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
    WindowBackdrop, WindowOptions,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn init_state() -> AppState {
    let live = !std::env::args().any(|a| a == "--mock");
    AppState::new(live)
}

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
            ("settings", |s| {
                s.tab = Tab::Settings;
            }),
            ("dark", |s| {
                s.dark = true;
            }),
        ],
        ..AppSpec::new(
            "Clevo Control Panel",
            (880.0, 620.0),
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
        .font_smoothing(FontSmoothing::WindfoilChromium)
        .window_options(WindowOptions {
            transparent: true,
            ..Default::default()
        })
        .window_backdrop(WindowBackdrop::Acrylic)
        .color_scheme(if init_dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        })
        .titlebar(Titlebar::new(48.0));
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
                ));
            });
            let Ok((hw, bg, hotkey_ctrl)) = rx_init.recv() else {
                return;
            };
            hotkey::spawn_global_hotkey_listener(hotkey_ctrl, bg_handle.clone());

            spawn_keyboard_idle_hook();
            let cpu_sampler = CpuLoadSampler::new();
            let start = Instant::now();
            let mut tick_count: u64 = 0;
            let mut hot_streak: u8 = 0;
            let mut cool_streak: u8 = 0;
            let mut kb_auto_slept = false;

            loop {
                std::thread::sleep(Duration::from_millis(100));
                tick_count = tick_count.wrapping_add(1);
                let elapsed = start.elapsed().as_secs_f64();

                // Read shared control flags quickly
                let (
                    emergency_on,
                    mut emergency_active,
                    kb_on,
                    kb_sleep_timeout,
                    kb_mode,
                    kb_speed,
                    kb_color,
                ) = {
                    let g = bg.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.emergency_cooling_enabled,
                        g.emergency_active,
                        g.kb_powered,
                        g.kb_sleep_timeout_seconds,
                        g.kb_mode,
                        g.kb_speed,
                        g.kb_color,
                    )
                };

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
                    let telemetry = hw.read_telemetry().unwrap_or_default();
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
                        let hot = telemetry.cpu_temp_c >= 94
                            || (telemetry.is_gpu_active && telemetry.gpu_temp_c >= 86);
                        let cooled = telemetry.cpu_temp_c <= 82
                            && (!telemetry.is_gpu_active || telemetry.gpu_temp_c <= 76);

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
                        turbo_fan: hw.get_turbo_fan(),
                        emergency_active,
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

#[cfg(windows)]
fn spawn_keyboard_idle_hook() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RegisterRawInputDevices};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
        RegisterClassExW, TranslateMessage, WM_INPUT, WNDCLASSEXW,
    };

    unsafe extern "system" fn raw_input_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_INPUT {
            touch_keyboard_activity();
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    touch_keyboard_activity();
    std::thread::spawn(|| unsafe {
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
        let mut rt = Runtime::new(AppState::new(false), root_view, (880.0, 620.0), env);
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
        let env = Env::new(false, 1.0);
        let mut rt = Runtime::new(AppState::new(false), root_view, (880.0, 620.0), env);
        rt.frame(0.0);

        let (lx, ly) = rt.find("nav-lighting").expect("lighting nav");
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }

        let (_, before_y) = rt.find("kb-sleep-30").expect("kb-sleep-30");
        rt.fling(260.0, 300.0, -1800.0);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        let (_, after_y) = rt.find("kb-sleep-30").expect("kb-sleep-30 after scroll");
        assert!(
            after_y < before_y - 5.0,
            "expected lighting tab to scroll up: before_y={before_y}, after_y={after_y}"
        );
    }
}
