use crate::state::AppState;
use clevo_core::PowerMode;
use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use std::sync::Arc;

fn render_blue_c_rgba(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let center = (size as f32 - 1.0) * 0.5;
    let outer_r = size as f32 * 0.455;
    let ring_in = size as f32 * 0.225;
    let ring_out = size as f32 * 0.320;
    let gap_x = size as f32 * 0.06;
    let gap_y = size as f32 * 0.14;

    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= outer_r + 0.8 {
                let edge_alpha = ((outer_r + 0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                let on_ring = (ring_in..=ring_out).contains(&dist)
                    && !(dx > gap_x && dy.abs() < gap_y);
                if on_ring {
                    rgba[idx] = 255;
                    rgba[idx + 1] = 255;
                    rgba[idx + 2] = 255;
                    rgba[idx + 3] = edge_alpha;
                } else {
                    rgba[idx] = 28;
                    rgba[idx + 1] = 100;
                    rgba[idx + 2] = 225;
                    rgba[idx + 3] = edge_alpha;
                }
            }
        }
    }
    rgba
}

pub fn build_tray_icon() -> TrayIcon {
    let size = 32usize;
    TrayIcon::rgba(size as u32, size as u32, render_blue_c_rgba(size))
}

pub fn build_app_icon_png() -> Vec<u8> {
    let size = 128u32;
    let rgba = render_blue_c_rgba(size as usize);
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&rgba);
        }
    }
    out
}

pub fn build_tray_menu(power_mode: PowerMode, turbo_fan: bool) -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", "打开控制面板"),
        TrayItem::Separator,
        TrayItem::check("mode_quiet", "安静模式", power_mode == PowerMode::Quiet),
        TrayItem::check(
            "mode_saving",
            "省电模式",
            power_mode == PowerMode::PowerSaving,
        ),
        TrayItem::check(
            "mode_entertainment",
            "娱乐模式",
            power_mode == PowerMode::Entertainment,
        ),
        TrayItem::check(
            "mode_performance",
            "性能模式",
            power_mode == PowerMode::Performance,
        ),
        TrayItem::Separator,
        TrayItem::check("turbo", "Turbo 强冷", turbo_fan),
        TrayItem::Separator,
        TrayItem::action("quit", "退出程序"),
    ]
}

pub fn create_tray(handle: AppHandle<AppState>) -> Option<Arc<Tray>> {
    let icon = build_tray_icon();
    let spec = TraySpec::new("com.clevo.controlpanel", "Clevo Control Panel", icon)
        .tooltip("Clevo Control Panel · 后台运行中")
        .menu(build_tray_menu(PowerMode::Entertainment, false));

    let h = handle.clone();
    Tray::new(spec, move |ev| match ev {
        TrayEvent::Activate { .. } => {
            h.open();
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => h.open(),
            "mode_quiet" => h.update(|s, _| s.set_power_mode(PowerMode::Quiet)),
            "mode_saving" => h.update(|s, _| s.set_power_mode(PowerMode::PowerSaving)),
            "mode_entertainment" => h.update(|s, _| s.set_power_mode(PowerMode::Entertainment)),
            "mode_performance" => h.update(|s, _| s.set_power_mode(PowerMode::Performance)),
            "turbo" => h.update(|s, _| s.toggle_turbo()),
            "quit" => h.quit(),
            _ => {}
        },
        _ => {}
    })
    .ok()
    .map(Arc::new)
}
