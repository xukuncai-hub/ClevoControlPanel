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

            let cpu_sampler = CpuLoadSampler::new();
            let start = Instant::now();
            let mut tick_count: u64 = 0;
            let mut hot_streak: u8 = 0;
            let mut cool_streak: u8 = 0;

            loop {
                std::thread::sleep(Duration::from_millis(100));
                tick_count = tick_count.wrapping_add(1);
                let elapsed = start.elapsed().as_secs_f64();

                // Read shared control flags quickly
                let (emergency_on, mut emergency_active, kb_on, kb_mode, kb_speed, kb_color) = {
                    let g = bg.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.emergency_cooling_enabled,
                        g.emergency_active,
                        g.kb_powered,
                        g.kb_mode,
                        g.kb_speed,
                        g.kb_color,
                    )
                };

                let visible = bg_handle.is_visible();

                // 10 FPS software RGB engine off-thread (only push UI preview when visible)
                if kb_on && kb_mode != RgbEffectMode::Static {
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
}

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
}
