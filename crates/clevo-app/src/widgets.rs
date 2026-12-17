use crate::icons::{TURBINE_ROTOR, TURBINE_ROTOR_EDGE};
use crate::state::{
    AppState, CURVE_AXIS_MAX, CURVE_AXIS_MIN, FACTORY_FAN_CURVE, TEMP_WINDOW, eval_fan_curve,
};
use crate::theme::{
    AppTheme, FONT_CAPTION, FONT_CARD_TITLE, FONT_GAUGE_SM, FONT_GAUGE_VAL, FONT_MICRO,
    FONT_MONO_VAL, FONT_TEMP_XL,
};
use clevo_core::RgbColor;
use rune::tok::motion;
use rune::{
    Color, Drag, El, FillRule, LineCap, LoopSpec, Path, Phase, PointerEvent, Shape, Spring, Tx,
    canvas, canvas_with, col, el, icon, row, text,
};

fn srgb_u8_to_linear(v: u8) -> f32 {
    let s = f32::from(v) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts an 8-bit sRGB `RgbColor` into Rune's linear RGB `Color`.
pub fn rgb_to_linear_color(c: RgbColor, a: f32) -> Color {
    Color {
        r: srgb_u8_to_linear(c.r),
        g: srgb_u8_to_linear(c.g),
        b: srgb_u8_to_linear(c.b),
        a,
    }
}

fn circle_poly(cx: f32, cy: f32, r: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            [cx + a.cos() * r, cy + a.sin() * r]
        })
        .collect()
}

fn dot_poly(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    circle_poly(cx, cy, r, 14)
}

fn polar(cx: f32, cy: f32, r: f32, rad: f32) -> [f32; 2] {
    [cx + rad.cos() * r, cy + rad.sin() * r]
}

/// Smooth single-polygon annular ribbon with integrated semicircular round endcaps.
/// Avoids per-segment `LineCap::Round` beading and translucent joint double-blending.
fn arc_ribbon(
    cx: f32,
    cy: f32,
    r_mid: f32,
    thickness: f32,
    start_deg: f32,
    end_deg: f32,
    steps: usize,
) -> Vec<[f32; 2]> {
    let steps = steps.max(4);
    let cap_steps: usize = 8;
    let half = thickness * 0.5;
    let r_out = r_mid + half;
    let r_in = (r_mid - half).max(0.1);
    let start_rad = start_deg.to_radians();
    let end_rad = end_deg.to_radians();

    let mut pts = Vec::with_capacity((steps + 1) * 2 + cap_steps * 2);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let rad = start_rad + (end_rad - start_rad) * t;
        pts.push(polar(cx, cy, r_out, rad));
    }
    let end_center = polar(cx, cy, r_mid, end_rad);
    for j in 1..cap_steps {
        let a = end_rad + std::f32::consts::PI * (j as f32 / cap_steps as f32);
        pts.push(polar(end_center[0], end_center[1], half, a));
    }
    for i in (0..=steps).rev() {
        let t = i as f32 / steps as f32;
        let rad = start_rad + (end_rad - start_rad) * t;
        pts.push(polar(cx, cy, r_in, rad));
    }
    let start_center = polar(cx, cy, r_mid, start_rad);
    for j in 1..cap_steps {
        let a = start_rad + std::f32::consts::PI + std::f32::consts::PI * (j as f32 / cap_steps as f32);
        pts.push(polar(start_center[0], start_center[1], half, a));
    }
    pts
}

/// Seamless 360° closed annular ring path (outer + inner contour for `FillRule::EvenOdd`).
fn full_ring_path(cx: f32, cy: f32, r_mid: f32, thickness: f32, steps: usize) -> Path {
    let steps = steps.max(16);
    let half = thickness * 0.5;
    let r_out = r_mid + half;
    let r_in = (r_mid - half).max(0.1);
    let mut p = Path::new();
    for i in 0..steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let pt = polar(cx, cy, r_out, a);
        p = if i == 0 { p.move_to(pt) } else { p.line_to(pt) };
    }
    p = p.close();
    for i in 0..steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let pt = polar(cx, cy, r_in, a);
        p = if i == 0 { p.move_to(pt) } else { p.line_to(pt) };
    }
    p.close()
}

/// Computes gentle, anti-dizziness GPU rotation period (seconds/rev) from fan RPM / duty / turbo.
/// With 9 blades, keeping period in [2.20s, 7.50s] caps blade-pass frequency at ~1.2–4.1 Hz,
/// well below the 8–30 Hz stroboscopic flicker/vestibular discomfort zone while still conveying load.
pub fn turbine_spin_period(rpm: u32, duty_pct: u8, turbo: bool) -> Option<f64> {
    if !turbo && rpm == 0 && duty_pct == 0 {
        return None;
    }
    let load = if turbo {
        1.0_f64
    } else {
        let from_rpm = (f64::from(rpm) / 6200.0).clamp(0.0, 1.0);
        let from_duty = (f64::from(duty_pct) / 100.0).clamp(0.0, 1.0);
        from_rpm.max(from_duty)
    };
    let raw = (7.50 - 5.30 * load.powf(0.75)).clamp(2.20, 7.50);
    Some((raw * 10.0).round() / 10.0)
}

/// 270° Circular Thermal Arc Dial for CPU / GPU cockpit telemetry.
pub fn thermal_dial_gauge(
    label: &str,
    temp_opt: Option<u8>,
    status_text: &str,
    dial_size: f32,
    t: AppTheme,
) -> El {
    let (active_frac, arc_color, val_text) = match temp_opt {
        Some(temp) => {
            let frac = ((f32::from(temp) - 30.0) / 70.0).clamp(0.06, 1.0);
            let color = if temp >= 82 {
                t.danger
            } else if temp >= 68 {
                t.warning
            } else {
                t.mode_eco
            };
            (frac, color, format!("{temp}°"))
        }
        None => (0.0, t.text_muted, "--".to_string()),
    };

    let cx = 60.0_f32;
    let cy = 60.0_f32;
    let start_deg = 135.0_f32;
    let sweep_deg = 270.0_f32;

    let mut shape = Shape::new()
        .view_box(120.0, 120.0)
        // Soft circular instrument cavity
        .fill(circle_poly(cx, cy, 45.0, 40), t.gauge_inner_bg);

    // Subtle inner calibration ring & 5 scale ticks (30 / 48 / 65 / 82 / 100°C)
    shape = shape.fill(
        arc_ribbon(cx, cy, 41.5, 0.9, start_deg, start_deg + sweep_deg, 48),
        t.gauge_track,
    );
    for k in 0..=4 {
        let deg = start_deg + (k as f32 / 4.0) * sweep_deg;
        let rad = deg.to_radians();
        shape = shape.line(
            polar(cx, cy, 38.5, rad),
            polar(cx, cy, 42.0, rad),
            1.1,
            LineCap::Round,
            t.fan_shroud,
        );
    }

    // Smooth outer 270° track annular ribbon
    shape = shape.fill(
        arc_ribbon(cx, cy, 51.5, 6.8, start_deg, start_deg + sweep_deg, 56),
        t.gauge_track,
    );

    // Active heat-graded annular ribbon with soft outer halo & specular tip cap
    if active_frac > 0.01 {
        let end_deg = start_deg + sweep_deg * active_frac;
        let steps = ((56.0 * active_frac).ceil() as usize).max(12);
        let tip = polar(cx, cy, 51.5, end_deg.to_radians());
        shape = shape
            .fill(
                arc_ribbon(cx, cy, 51.5, 11.0, start_deg, end_deg, steps),
                arc_color.alpha(0.16),
            )
            .fill(
                arc_ribbon(cx, cy, 51.5, 6.8, start_deg, end_deg, steps),
                arc_color,
            )
            .fill(dot_poly(tip[0], tip[1], 2.4), Color::WHITE.alpha(0.88));
    }

    let val_font = if dial_size >= 122.0 {
        FONT_TEMP_XL
    } else {
        FONT_GAUGE_VAL
    };

    col()
        .center()
        .gap(2.0)
        .child(
            el().size(dial_size, dial_size)
                .child(canvas(shape).size(dial_size, dial_size))
                .child(
                    col()
                        .absolute(0.0, 0.0)
                        .size(dial_size, dial_size)
                        .center()
                        .gap(1.0)
                        .child(text(label).font(FONT_MICRO).color(t.text_muted))
                        .child(text(val_text).font(val_font).color(t.text))
                        .child(el().h(4.0)),
                )
                .child(
                    row()
                        .absolute(0.0, dial_size - 20.0)
                        .w(dial_size)
                        .h(18.0)
                        .center()
                        .gap(4.0)
                        .child(el().size(5.0, 5.0).radius(2.5).fill(arc_color))
                        .child(text(status_text).font(FONT_MICRO).color(t.text_muted)),
                ),
        )
}

/// Interactive, live-spinning 9-blade aerodynamic turbine fan gauge driven by GPU `LoopSpec::rotation`.
#[allow(clippy::too_many_arguments)]
pub fn turbine_fan_gauge(
    key: &'static str,
    rotor_key: &'static str,
    label: &'static str,
    rpm: u32,
    duty_pct: u8,
    turbo: bool,
    animated: bool,
    dial_size: f32,
    t: AppTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let effective_duty = if turbo { 100 } else { duty_pct.min(100) };
    let duty_frac = (f32::from(effective_duty) / 100.0).clamp(0.0, 1.0);
    let arc_tint = if turbo || effective_duty >= 80 {
        t.mode_perf
    } else if effective_duty >= 60 {
        t.warning
    } else if rpm == 0 && effective_duty == 0 {
        t.text_muted
    } else {
        t.accent
    };

    // Static outer shroud + 270° radial duty% arc (ViewBox 120×120)
    let cx = 60.0_f32;
    let cy = 60.0_f32;
    let start_deg = 135.0_f32;
    let sweep_deg = 270.0_f32;

    let mut shroud = Shape::new()
        .view_box(120.0, 120.0)
        // Recessed fan housing cavity
        .fill(circle_poly(cx, cy, 44.5, 48), t.gauge_inner_bg)
        // Subtle concentric airflow guide ring inside cavity
        .fill_path_with(
            &full_ring_path(cx, cy, 34.0, 0.8, 48),
            FillRule::EvenOdd,
            t.fan_shroud.alpha(if t.dark { 0.45 } else { 0.35 }),
        )
        // Machined outer metallic shroud lip
        .fill_path_with(
            &full_ring_path(cx, cy, 44.5, 1.4, 56),
            FillRule::EvenOdd,
            t.fan_shroud,
        );

    // 12 precision radial stator ticks around the shroud
    for k in 0..12 {
        let rad = (k as f32 * 30.0).to_radians();
        shroud = shroud.line(
            polar(cx, cy, 46.5, rad),
            polar(cx, cy, 48.6, rad),
            1.0,
            LineCap::Round,
            t.fan_shroud,
        );
    }

    // Smooth outer 270° duty% track annular ribbon
    shroud = shroud.fill(
        arc_ribbon(cx, cy, 54.0, 5.2, start_deg, start_deg + sweep_deg, 56),
        t.gauge_track,
    );

    if duty_frac > 0.01 {
        let end_deg = start_deg + sweep_deg * duty_frac;
        let steps = ((56.0 * duty_frac).ceil() as usize).max(12);
        let tip = polar(cx, cy, 54.0, end_deg.to_radians());
        shroud = shroud
            .fill(
                arc_ribbon(
                    cx,
                    cy,
                    54.0,
                    if turbo { 11.0 } else { 8.5 },
                    start_deg,
                    end_deg,
                    steps,
                ),
                arc_tint.alpha(if turbo { 0.24 } else { 0.16 }),
            )
            .fill(
                arc_ribbon(cx, cy, 54.0, 5.2, start_deg, end_deg, steps),
                arc_tint,
            )
            .fill(dot_poly(tip[0], tip[1], 2.2), Color::WHITE.alpha(0.90));
    }

    // GPU-spinning 9-blade monochrome icon leaves (`KIND_GLYPH` fast path)
    let rotor_size = dial_size * 0.72;
    let rotor_inset = (dial_size - rotor_size) * 0.5;
    let mut rotor_el = icon(&TURBINE_ROTOR, rotor_size)
        .key(rotor_key)
        .absolute(rotor_inset, rotor_inset)
        .color(t.blade_fill);
    let mut edge_el = icon(&TURBINE_ROTOR_EDGE, rotor_size)
        .key(format!("{rotor_key}-edge"))
        .absolute(rotor_inset, rotor_inset)
        .color(t.blade_edge);

    if animated && let Some(period) = turbine_spin_period(rpm, effective_duty, turbo) {
        rotor_el = rotor_el.looping(LoopSpec::rotation(period));
        edge_el = edge_el.looping(LoopSpec::rotation(period));
    }

    // Static machined center hub + bevel ring + live status core dot overlaid above spinning blades
    let rcx = 50.0_f32;
    let rcy = 50.0_f32;
    let hub_shape = Shape::new()
        .view_box(100.0, 100.0)
        .fill(circle_poly(rcx, rcy, 15.8, 36), t.hub_fill)
        .fill_path_with(
            &full_ring_path(rcx, rcy, 15.2, 1.15, 36),
            FillRule::EvenOdd,
            t.blade_edge,
        )
        .fill(circle_poly(rcx, rcy, 9.2, 24), t.blade_fill)
        .fill(dot_poly(rcx, rcy, 3.4), arc_tint);

    let rpm_display = if rpm > 0 {
        format!("{rpm} RPM")
    } else if turbo {
        "Turbo 满速".to_string()
    } else {
        "待机停转".to_string()
    };

    col()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(8.0)
        .gap(5.0)
        .center()
        .radius(16.0)
        .continuous_corners()
        .hover(t.hover_tint)
        .press_scale(0.96)
        .motion(Spring::from_omega_zeta(16.0, 0.60))
        .on_press_tx(on_press)
        .child(
            el().size(dial_size, dial_size)
                .child(canvas(shroud).size(dial_size, dial_size))
                .child(rotor_el)
                .child(edge_el)
                .child(
                    canvas(hub_shape)
                        .absolute(rotor_inset, rotor_inset)
                        .size(rotor_size, rotor_size),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(text(label).font(FONT_CAPTION).color(t.text_muted))
                .child(
                    row()
                        .px(6.0)
                        .py(1.5)
                        .radius(6.0)
                        .fill(arc_tint.alpha(if t.dark { 0.20 } else { 0.13 }))
                        .child(
                            text(format!("{effective_duty}%"))
                                .font(FONT_MICRO)
                                .color(arc_tint),
                        ),
                ),
        )
        .child(text(rpm_display).font(FONT_GAUGE_SM).color(t.text))
}

/// Compact 360° circular donut ring gauge for RAM and CPU load.
pub fn mini_ring_gauge(
    label: &str,
    detail: &str,
    pct_text: &str,
    ratio: f32,
    tint: Color,
    t: AppTheme,
) -> El {
    let frac = ratio.clamp(0.0, 1.0);
    let sz = 52.0_f32;
    let cx = 26.0_f32;
    let cy = 26.0_f32;
    let r = 20.0_f32;

    let mut shape = Shape::new().view_box(sz, sz).fill_path_with(
        &full_ring_path(cx, cy, r, 5.0, 48),
        FillRule::EvenOdd,
        t.gauge_track,
    );

    if frac > 0.01 {
        let sweep = 360.0 * frac;
        if sweep >= 332.0 {
            shape = shape
                .fill_path_with(
                    &full_ring_path(cx, cy, r, 8.0, 48),
                    FillRule::EvenOdd,
                    tint.alpha(0.16),
                )
                .fill_path_with(&full_ring_path(cx, cy, r, 5.0, 48), FillRule::EvenOdd, tint);
        } else {
            let steps = ((48.0 * frac).ceil() as usize).max(10);
            shape = shape
                .fill(
                    arc_ribbon(cx, cy, r, 8.0, -90.0, -90.0 + sweep, steps),
                    tint.alpha(0.16),
                )
                .fill(
                    arc_ribbon(cx, cy, r, 5.0, -90.0, -90.0 + sweep, steps),
                    tint,
                );
        }
    }

    row()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .center_y()
        .child(
            el().size(sz, sz)
                .child(canvas(shape).size(sz, sz))
                .child(
                    el().absolute(0.0, 0.0)
                        .size(sz, sz)
                        .center()
                        .child(text(pct_text).font(FONT_MICRO).color(t.text)),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(label).font(FONT_CAPTION).color(t.text_muted))
                .child(text(detail).font(FONT_MONO_VAL).color(t.text)),
        )
}

/// Graphical AC / Battery power cell visual indicator.
pub fn power_cell_indicator(on_battery: bool, battery_pct: Option<u8>, t: AppTheme) -> El {
    let pct = if on_battery {
        f32::from(battery_pct.unwrap_or(80).min(100)) / 100.0
    } else {
        1.0
    };
    let tint = if !on_battery {
        t.success
    } else if pct <= 0.25 {
        t.danger
    } else {
        t.warning
    };

    let body = Path::new()
        .move_to([3.0, 5.0])
        .line_to([31.0, 5.0])
        .line_to([31.0, 19.0])
        .line_to([3.0, 19.0])
        .close();
    let fill_w = (22.0 * pct).max(3.0);
    let fill_poly = vec![
        [6.0, 8.0],
        [6.0 + fill_w, 8.0],
        [6.0 + fill_w, 16.0],
        [6.0, 16.0],
    ];
    let mut shape = Shape::new()
        .view_box(38.0, 24.0)
        .fill(fill_poly, tint.alpha(if on_battery { 0.85 } else { 0.30 }))
        .stroke_path(&body, 1.8, LineCap::Round, tint)
        .line([34.5, 9.0], [34.5, 15.0], 2.4, LineCap::Round, tint);

    if !on_battery {
        let bolt = Path::new()
            .move_to([18.5, 7.2])
            .line_to([14.2, 12.2])
            .line_to([17.2, 12.2])
            .line_to([15.8, 16.8])
            .line_to([20.2, 11.6])
            .line_to([17.2, 11.6])
            .close();
        shape = shape.stroke_path(&bolt, 1.45, LineCap::Round, tint);
    }

    let (title, sub) = if on_battery {
        (
            "电池供电".to_string(),
            battery_pct
                .map(|p| format!("电量 {p}%"))
                .unwrap_or_else(|| "直流运行".to_string()),
        )
    } else {
        ("AC 电源".to_string(), "外接供电".to_string())
    };

    row()
        .gap(9.0)
        .center_y()
        .child(canvas(shape).size(38.0, 24.0))
        .child(
            col()
                .gap(2.0)
                .child(text(title).font(FONT_CAPTION).color(t.text_muted))
                .child(text(sub).font(FONT_MONO_VAL).color(t.text)),
        )
}

fn legend_chip(label: &str, dot_color: Color, t: AppTheme) -> El {
    row()
        .gap(5.0)
        .center_y()
        .child(el().size(7.0, 7.0).radius(3.5).fill(dot_color))
        .child(text(label).font(FONT_CAPTION).color(t.text_muted))
}

fn format_rel_age(secs: usize) -> String {
    if secs == 0 {
        "实时".to_string()
    } else if secs < 60 {
        format!("-{secs}s")
    } else {
        let m = secs / 60;
        let s = secs % 60;
        if s == 0 {
            format!("-{m}m")
        } else {
            format!("-{m}m {s:02}s")
        }
    }
}

/// Interactive CPU & GPU temperature trend plot with hover-inspect tooltip and horizontal
/// drag-to-pan (across 5-minute history) / drag-to-scrub inside the Left Hero Card of Overview.
pub fn temp_trend_section(s: &AppState, t: AppTheme) -> El {
    const PLOT_H: f32 = 136.0;
    const PAD_X: f32 = 7.0;
    const PAD_Y: f32 = 8.0;

    let (win, right_age) = s.visible_temp_window();
    let len = win.len();
    let denom = len.saturating_sub(1).max(1);
    let hover_slot = s.temp_hover_slot.filter(|&idx| idx < len);
    let has_gpu = win.iter().any(|sample| sample.gpu_c > 0);
    let win_owned = win.to_vec();
    let dot_slot = hover_slot.or_else(|| (right_age == 0 && len > 0).then_some(len - 1));
    let active_marker = hover_slot.is_some();

    let grid_major = if t.dark {
        Color::WHITE.alpha(0.09)
    } else {
        Color { r: 0.04, g: 0.08, b: 0.16, a: 0.08 }
    };
    let grid_minor = if t.dark {
        Color::WHITE.alpha(0.04)
    } else {
        Color { r: 0.04, g: 0.08, b: 0.16, a: 0.038 }
    };

    // Draw curves, vertical hover cursor hairline, and perfectly round CPU/GPU dots together in
    // true 1:1 `(cw, ch)` pixel space via `canvas_with` — zero aspect stretch, zero spring lag.
    let trend_canvas = canvas_with(move |[cw, ch], _| {
        let w = cw.max(1.0);
        let h = ch.max(1.0);
        let pw = (w - PAD_X * 2.0).max(1.0);
        let ph = (h - PAD_Y * 2.0).max(1.0);
        let map_x = |i: usize| -> f32 { PAD_X + (i as f32 / denom as f32) * pw };
        let map_y = |temp: u8| -> f32 {
            let ny = ((f32::from(temp) - 30.0) / 70.0).clamp(0.0, 1.0);
            PAD_Y + (1.0 - ny) * ph
        };

        let mut shape = Shape::new();
        for (idx, frac) in [0.0_f32, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
            let y = PAD_Y + frac * ph;
            let c = if idx % 2 == 0 { grid_major } else { grid_minor };
            shape = shape.line([PAD_X, y], [PAD_X + pw, y], 1.0, LineCap::Butt, c);
        }
        for frac in [0.25_f32, 0.5, 0.75] {
            let x = PAD_X + frac * pw;
            shape = shape.line([x, PAD_Y], [x, PAD_Y + ph], 1.0, LineCap::Butt, grid_minor);
        }

        let cpu_pts: Vec<[f32; 2]> = win_owned
            .iter()
            .enumerate()
            .map(|(i, sample)| [map_x(i), map_y(sample.cpu_c)])
            .collect();

        if cpu_pts.len() >= 2 {
            let mut area = cpu_pts.clone();
            area.push([PAD_X + pw, PAD_Y + ph]);
            area.push([PAD_X, PAD_Y + ph]);
            shape = shape
                .fill(area, t.warning.alpha(if t.dark { 0.10 } else { 0.075 }))
                .stroke(cpu_pts, 2.5, t.warning);
        }

        let gpu_pts: Vec<[f32; 2]> = win_owned
            .iter()
            .enumerate()
            .map(|(i, sample)| [map_x(i), map_y(sample.gpu_c.max(30))])
            .collect();

        if gpu_pts.len() >= 2 && has_gpu {
            let mut area = gpu_pts.clone();
            area.push([PAD_X + pw, PAD_Y + ph]);
            area.push([PAD_X, PAD_Y + ph]);
            shape = shape
                .fill(area, t.accent.alpha(if t.dark { 0.13 } else { 0.10 }))
                .stroke(gpu_pts, 2.3, t.accent);
        }

        if let Some(slot) = hover_slot {
            let x = map_x(slot);
            shape = shape.line(
                [x, PAD_Y],
                [x, PAD_Y + ph],
                1.3,
                LineCap::Butt,
                t.text_muted.alpha(if t.dark { 0.55 } else { 0.45 }),
            );
        }

        if let Some(slot) = dot_slot
            && let Some(sample) = win_owned.get(slot)
        {
            let x = map_x(slot);
            let (halo_r, core_r) = if active_marker {
                (7.0_f32, 3.2_f32)
            } else {
                (5.5_f32, 2.75_f32)
            };
            let halo_a = if active_marker { 0.30 } else { 0.24 };
            let cpu_y = map_y(sample.cpu_c);
            shape = shape
                .fill(dot_poly(x, cpu_y, halo_r), t.warning.alpha(halo_a))
                .fill(dot_poly(x, cpu_y, core_r), t.warning);
            if has_gpu && sample.gpu_c > 0 {
                let gpu_y = map_y(sample.gpu_c);
                shape = shape
                    .fill(dot_poly(x, gpu_y, halo_r), t.accent.alpha(halo_a))
                    .fill(dot_poly(x, gpu_y, core_r), t.accent);
            }
        }

        shape
    })
    .w_full()
    .h_full();

    let mut plot_box = el()
        .key("temp-trend-plot")
        .role("slider")
        .label("实时温度历史曲线")
        .focusable(true)
        .grow(1.0)
        .h(PLOT_H + PAD_Y * 2.0)
        .on_pointer_move_local(move |st: &mut AppState, p: PointerEvent, _tx| {
            if !st.temp_dragging {
                let plot_w = (p.w - PAD_X * 2.0).max(1.0);
                let frac = ((p.x - PAD_X) / plot_w).clamp(0.0, 1.0);
                st.set_temp_hover_frac(frac);
            }
        })
        .on_hover_change(|st: &mut AppState, hovered: bool, _tx| {
            if !hovered {
                st.clear_temp_hover();
            }
        })
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
            let plot_w = (d.w - PAD_X * 2.0).max(1.0);
            let frac = ((d.x - PAD_X) / plot_w).clamp(0.0, 1.0);
            match d.phase {
                Phase::Down => {
                    st.temp_dragging = true;
                    d.data = st.temp_pan_offset as f32;
                    st.set_temp_hover_frac(frac);
                    tx.animated();
                }
                Phase::Move => {
                    st.temp_dragging = true;
                    let max_off = st.max_temp_pan_offset();
                    if max_off > 0 {
                        let span_samples = TEMP_WINDOW.saturating_sub(1) as f32;
                        let delta = ((d.dx / plot_w) * span_samples).round() as isize;
                        let next_off =
                            (d.data.round() as isize + delta).clamp(0, max_off as isize) as usize;
                        st.set_temp_pan_offset(next_off);
                    }
                    st.set_temp_hover_frac(frac);
                }
                Phase::Up => {
                    if d.cancelled() {
                        st.set_temp_pan_offset(d.data.round().max(0.0) as usize);
                    }
                    st.temp_dragging = false;
                    tx.animated();
                }
            }
        })
        .child(trend_canvas);

    // Floating hover/scrub tooltip card smartly docked away from the cursor line so it never clips
    if let Some(slot) = hover_slot {
        let sample = win[slot];
        let nx = slot as f32 / denom as f32;
        let age_secs = right_age + (len.saturating_sub(1) - slot);
        let rel_label = format_rel_age(age_secs);
        let has_rpm = sample.cpu_rpm > 0 || sample.gpu_rpm > 0;

        let mut tip_card = col()
            .key("temp-trend-tooltip")
            .px(9.0)
            .py(5.0)
            .gap(2.0)
            .radius(9.0)
            .continuous_corners()
            .fill(t.surface_elevated)
            .border(1.0, t.accent.alpha(0.45))
            .shadow(
                0.0,
                5.0,
                Color::BLACK.alpha(if t.dark { 0.44 } else { 0.14 }),
            )
            .child(
                row()
                    .gap(7.0)
                    .center_y()
                    .child(text(rel_label).font(FONT_MICRO).color(t.accent))
                    .child(
                        row()
                            .gap(3.5)
                            .center_y()
                            .child(el().size(5.5, 5.5).radius(2.75).fill(t.warning))
                            .child(
                                text(format!("CPU {}°", sample.cpu_c))
                                    .font(FONT_MICRO)
                                    .color(t.text),
                            ),
                    )
                    .child(
                        row()
                            .gap(3.5)
                            .center_y()
                            .child(el().size(5.5, 5.5).radius(2.75).fill(t.accent))
                            .child(
                                text(if sample.gpu_c > 0 {
                                    format!("GPU {}°", sample.gpu_c)
                                } else {
                                    "GPU 休眠".to_string()
                                })
                                .font(FONT_MICRO)
                                .color(t.text),
                            ),
                    ),
            );
        if has_rpm {
            tip_card = tip_card.child(
                text(format!("风扇 {} / {} RPM", sample.cpu_rpm, sample.gpu_rpm))
                    .font(FONT_MICRO)
                    .color(t.text_muted),
            );
        }

        let place_left = nx > 0.52;
        plot_box = plot_box.child(
            row()
                .absolute(0.0, 4.0)
                .w_full()
                .px(8.0)
                .motion_snaps()
                .child(el().grow(if place_left { 0.0 } else { 1.0 }))
                .child(tip_card)
                .child(el().grow(if place_left { 1.0 } else { 0.0 })),
        );
    }

    let (peak_cpu, peak_gpu) = win.iter().fold((0u8, 0u8), |(mc, mg), sample| {
        (mc.max(sample.cpu_c), mg.max(sample.gpu_c))
    });

    let mut header_right = row()
        .gap(10.0)
        .center_y()
        .child(legend_chip(&format!("CPU 峰 {peak_cpu}°"), t.warning, t))
        .child(legend_chip(
            &if peak_gpu > 0 {
                format!("GPU 峰 {peak_gpu}°")
            } else {
                "GPU 休眠".to_string()
            },
            t.accent,
            t,
        ));
    if right_age > 0 {
        header_right = header_right.child(
            row()
                .key("temp-snap-live")
                .role("button")
                .label("回到实时温度曲线")
                .focusable(true)
                .h(20.0)
                .px(7.0)
                .radius(6.5)
                .center()
                .fill(t.accent_soft)
                .border(1.0, t.accent.alpha(0.48))
                .hover(t.hover_tint)
                .press_scale(0.94)
                .motion(motion::SNAPPY)
                .on_press(|st: &mut AppState| st.snap_temp_live())
                .child(text("回实时").font(FONT_MICRO).color(t.accent)),
        );
    }

    let tick_label = |age: usize| -> String {
        if age == 0 {
            "实时".to_string()
        } else {
            format!("-{age}s")
        }
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(176.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("实时温度曲线").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(header_right),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    col()
                        .h(PLOT_H + PAD_Y * 2.0)
                        .w(28.0)
                        .py(PAD_Y - 4.0)
                        .child(text("100°").font(FONT_MICRO).color(t.text_muted.alpha(0.76)))
                        .child(el().grow(1.0))
                        .child(text("65°").font(FONT_MICRO).color(t.text_muted.alpha(0.76)))
                        .child(el().grow(1.0))
                        .child(text("30°").font(FONT_MICRO).color(t.text_muted.alpha(0.76))),
                )
                .child(plot_box),
        )
        .child(
            row()
                .w_full()
                .child(el().w(34.0))
                .child(
                    row()
                        .grow(1.0)
                        .child(
                            text(tick_label(right_age + 60))
                                .font(FONT_MICRO)
                                .color(t.text_muted.alpha(0.66)),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(tick_label(right_age + 45))
                                .font(FONT_MICRO)
                                .color(t.text_muted.alpha(0.66)),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(tick_label(right_age + 30))
                                .font(FONT_MICRO)
                                .color(t.text_muted.alpha(0.66)),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(tick_label(right_age + 15))
                                .font(FONT_MICRO)
                                .color(t.text_muted.alpha(0.66)),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(tick_label(right_age))
                                .font(FONT_MICRO)
                                .color(if right_age == 0 {
                                    t.text_muted.alpha(0.84)
                                } else {
                                    t.accent
                                }),
                        ),
                ),
        )
}

/// Interactive, freely 2D-draggable 6-point EC fan curve editor (`30°C..=100°C` × `10%..=100%`)
/// integrated inside the Right Hero Card of Cooling. Every node moves smoothly in BOTH
/// temperature (X) and duty (Y), with full 2D crosshair + live tooltip tracking.
pub fn fan_offset_curve_section(s: &AppState, t: AppTheme) -> El {
    const PLOT_H: f32 = 180.0;
    const PAD_X: f32 = 12.0;
    const PAD_Y: f32 = 12.0;
    const HANDLE_HIT: f32 = 24.0;
    const VB_W: f32 = 1000.0;
    const AXIS_SPAN: f32 = CURVE_AXIS_MAX - CURVE_AXIS_MIN; // 70.0°C (30..=100)

    let curve = s.active_fan_curve();
    let dragging_idx = s.dragging_curve_idx;
    let peak_temp = s.peak_thermal_temp_c();
    let live_duty_f = eval_fan_curve(&curve, f32::from(peak_temp));
    let live_duty = live_duty_f.round() as u8;

    let temp_nx = |temp_c: f32| -> f32 { ((temp_c - CURVE_AXIS_MIN) / AXIS_SPAN).clamp(0.0, 1.0) };
    let map_pt = |temp_c: f32, duty: f32| -> [f32; 2] {
        let nx = temp_nx(temp_c);
        let ny = (duty / 100.0).clamp(0.0, 1.0);
        [nx * VB_W, (1.0 - ny) * PLOT_H]
    };

    let grid_major = if t.dark {
        Color::WHITE.alpha(0.09)
    } else {
        Color { r: 0.04, g: 0.08, b: 0.16, a: 0.08 }
    };
    let grid_minor = if t.dark {
        Color::WHITE.alpha(0.045)
    } else {
        Color { r: 0.04, g: 0.08, b: 0.16, a: 0.04 }
    };

    let mut shape = Shape::new().view_box(VB_W, PLOT_H);
    for (idx, frac) in [0.0_f32, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let y = frac * PLOT_H;
        let c = if idx % 2 == 0 { grid_major } else { grid_minor };
        shape = shape.line([0.0, y], [VB_W, y], 1.0, LineCap::Butt, c);
    }
    for grid_temp in [30.0_f32, 50.0, 70.0, 90.0, 100.0] {
        let x = temp_nx(grid_temp) * VB_W;
        shape = shape.line([x, 0.0], [x, PLOT_H], 1.0, LineCap::Butt, grid_minor);
    }

    // Full 2D crosshair (vertical temperature hairline + horizontal duty hairline) while dragging
    if let Some(di) = dragging_idx.filter(|&i| i < 6) {
        let (dt, dd) = curve[di];
        let pt = map_pt(f32::from(dt), f32::from(dd));
        let guide = t.accent.alpha(if t.dark { 0.52 } else { 0.44 });
        shape = shape
            .line([pt[0], 0.0], [pt[0], PLOT_H], 1.4, LineCap::Butt, guide)
            .line([0.0, pt[1]], [VB_W, pt[1]], 1.4, LineCap::Butt, guide);
    }

    // Dashed factory baseline curve (extended flat to 30°C & 100°C to match piecewise clamping)
    let mut factory_pts = Vec::with_capacity(8);
    factory_pts.push(map_pt(CURVE_AXIS_MIN, f32::from(FACTORY_FAN_CURVE[0].1)));
    for &(temp, duty) in &FACTORY_FAN_CURVE {
        factory_pts.push(map_pt(f32::from(temp), f32::from(duty)));
    }
    factory_pts.push(map_pt(CURVE_AXIS_MAX, f32::from(FACTORY_FAN_CURVE[5].1)));
    let factory_col = t.text_muted.alpha(if t.dark { 0.48 } else { 0.42 });
    for seg in factory_pts.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let seg_len = (dx * dx + dy * dy).sqrt();
        let dashes = ((seg_len / 34.0).round() as usize).clamp(2, 6);
        for d in 0..dashes {
            let t0 = d as f32 / dashes as f32;
            let t1 = ((d as f32 + 0.56) / dashes as f32).min(1.0);
            let p0 = [a[0] + dx * t0, a[1] + dy * t0];
            let p1 = [a[0] + dx * t1, a[1] + dy * t1];
            shape = shape.line(p0, p1, 1.5, LineCap::Round, factory_col);
        }
    }

    // Active draggable 2D curve + smooth translucent area fill across full 30°C..=100°C span
    let mut active_pts = Vec::with_capacity(8);
    active_pts.push(map_pt(CURVE_AXIS_MIN, f32::from(curve[0].1)));
    for &(temp, duty) in &curve {
        active_pts.push(map_pt(f32::from(temp), f32::from(duty)));
    }
    active_pts.push(map_pt(CURVE_AXIS_MAX, f32::from(curve[5].1)));
    let mut area_poly = active_pts.clone();
    area_poly.push([VB_W, PLOT_H]);
    area_poly.push([0.0, PLOT_H]);
    shape = shape
        .fill(area_poly, t.accent.alpha(if t.dark { 0.16 } else { 0.11 }))
        .stroke(active_pts, 2.8, t.accent);

    // Subtle vertical thermal guide line at current live peak temperature
    let live_nx = temp_nx(f32::from(peak_temp));
    let live_pt = map_pt(f32::from(peak_temp), live_duty_f);
    let thermal_color = if peak_temp >= 82 {
        t.danger
    } else if peak_temp >= 68 {
        t.warning
    } else {
        t.mode_eco
    };
    shape = shape.line(
        [live_pt[0], live_pt[1]],
        [live_pt[0], PLOT_H],
        1.1,
        LineCap::Butt,
        thermal_color.alpha(0.35),
    );

    // Unified 2D interactive plot surface: exact `d.w`/`d.h` coordinate tracking in both X (temp)
    // and Y (duty) whether dragging directly on any node handle or anywhere on the canvas.
    let mut plot_box = el()
        .key("fan-curve-editor")
        .role("slider")
        .label("EC 温控风扇曲线编辑器")
        .focusable(true)
        .grow(1.0)
        .h(PLOT_H + PAD_Y * 2.0)
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
            let plot_w = (d.w - PAD_X * 2.0).max(1.0);
            let plot_h = (d.h - PAD_Y * 2.0).max(1.0);
            let ptr_temp = (CURVE_AXIS_MIN
                + ((d.x - PAD_X) / plot_w).clamp(0.0, 1.0) * AXIS_SPAN)
                .round() as u8;
            let ptr_duty =
                ((1.0 - (d.y - PAD_Y) / plot_h).clamp(0.10, 1.0) * 100.0).round() as u8;
            match d.phase {
                Phase::Down => {
                    let cur = st.active_fan_curve();
                    let mut best_idx = 0usize;
                    let mut best_d2 = f32::INFINITY;
                    for (i, &(nt, nd)) in cur.iter().enumerate() {
                        let nx = PAD_X
                            + ((f32::from(nt) - CURVE_AXIS_MIN) / AXIS_SPAN).clamp(0.0, 1.0)
                                * plot_w;
                        let ny = PAD_Y + (1.0 - f32::from(nd) / 100.0) * plot_h;
                        let dx = d.x - nx;
                        let dy = d.y - ny;
                        let d2 = dx * dx + dy * dy;
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_idx = i;
                        }
                    }
                    d.data = best_idx as f32;
                    st.dragging_curve_idx = Some(best_idx);
                    // Clicking away from a handle snaps the nearest node directly to the pointer
                    if best_d2 > 14.0 * 14.0 {
                        st.set_curve_point(best_idx, ptr_temp, ptr_duty, false);
                    }
                    tx.animated();
                }
                Phase::Move => {
                    let idx = (d.data.round() as usize).min(5);
                    st.dragging_curve_idx = Some(idx);
                    st.set_curve_point(idx, ptr_temp, ptr_duty, false);
                }
                Phase::Up => {
                    let idx = (d.data.round() as usize).min(5);
                    if !d.cancelled() {
                        st.set_curve_point(idx, ptr_temp, ptr_duty, true);
                    }
                    st.dragging_curve_idx = None;
                    tx.animated();
                }
            }
        })
        .child(canvas(shape).pin(Some(PAD_X), Some(PAD_Y), Some(PAD_X), Some(PAD_Y)));

    // Crisp circular live thermal operating marker positioned on the curve
    let live_cy = PAD_Y + (1.0 - live_duty_f / 100.0) * PLOT_H;
    plot_box = plot_box.child(
        row()
            .absolute(0.0, live_cy - 6.0)
            .w_full()
            .h(12.0)
            .px(PAD_X - 6.0)
            .center_y()
            .child(el().grow(live_nx).min_w(0.0).h(1.0))
            .child(
                el().size(12.0, 12.0)
                    .radius(6.0)
                    .fill(thermal_color.alpha(0.26))
                    .center()
                    .child(el().size(6.0, 6.0).radius(3.0).fill(thermal_color)),
            )
            .child(el().grow(1.0 - live_nx).min_w(0.0).h(1.0)),
    );

    const PT_KEYS: [&str; 6] = [
        "curve-pt-0",
        "curve-pt-1",
        "curve-pt-2",
        "curve-pt-3",
        "curve-pt-4",
        "curve-pt-5",
    ];

    // 6 draggable 2D node handles positioned pixel-exact at each `(temp_c, duty)` vertex
    for (i, &(nt, nd)) in curve.iter().enumerate() {
        let nx = temp_nx(f32::from(nt));
        let cy = PAD_Y + (1.0 - f32::from(nd) / 100.0) * PLOT_H;
        let top = cy - HANDLE_HIT * 0.5;
        let is_drag = dragging_idx == Some(i);

        let knob_core = if is_drag {
            el().size(20.0, 20.0)
                .radius(10.0)
                .fill(t.accent.alpha(0.28))
                .center()
                .child(
                    el().size(14.0, 14.0)
                        .radius(7.0)
                        .fill(Color::WHITE)
                        .border(2.6, t.accent)
                        .shadow(0.0, 2.0, t.accent.alpha(0.38)),
                )
        } else {
            el().size(16.0, 16.0)
                .radius(8.0)
                .fill(t.accent.alpha(if t.dark { 0.22 } else { 0.15 }))
                .center()
                .child(
                    el().size(10.0, 10.0)
                        .radius(5.0)
                        .fill(if t.dark { t.surface_elevated } else { Color::WHITE })
                        .border(2.2, t.accent),
                )
        };

        let handle = el()
            .key(PT_KEYS[i])
            .size(HANDLE_HIT, HANDLE_HIT)
            .radius(HANDLE_HIT * 0.5)
            .center()
            .child(knob_core);

        plot_box = plot_box.child(
            row()
                .absolute(0.0, top)
                .w_full()
                .h(HANDLE_HIT)
                .center_y()
                .child(el().grow(nx).min_w(0.0).h(1.0))
                .child(handle)
                .child(el().grow(1.0 - nx).min_w(0.0).h(1.0)),
        );
    }

    // Floating live 2D pill tooltip while dragging any node (e.g. `63°C · 74%`)
    if let Some(di) = dragging_idx.filter(|&i| i < 6) {
        let (dt, dd) = curve[di];
        let nx = temp_nx(f32::from(dt));
        let cy = PAD_Y + (1.0 - f32::from(dd) / 100.0) * PLOT_H;
        let tip_y = if dd >= 80 {
            (cy + 16.0).min(PLOT_H + PAD_Y - 22.0)
        } else {
            (cy - 34.0).max(0.0)
        };
        let tip_pill = row()
            .key("fan-curve-tooltip")
            .h(22.0)
            .px(8.0)
            .radius(8.0)
            .center()
            .fill(t.surface_elevated)
            .border(1.0, t.accent.alpha(0.65))
            .shadow(0.0, 4.0, Color::BLACK.alpha(if t.dark { 0.42 } else { 0.14 }))
            .child(
                text(format!("{dt}°C · {dd}%"))
                    .font(FONT_MICRO)
                    .color(t.accent),
            );
        plot_box = plot_box.child(
            row()
                .absolute(0.0, tip_y)
                .w_full()
                .h(22.0)
                .center_y()
                .child(el().grow(nx).min_w(0.0).h(1.0))
                .child(tip_pill)
                .child(el().grow(1.0 - nx).min_w(0.0).h(1.0)),
        );
    }

    let show_reset = s.custom_curve_active || s.fan_offset > 0;
    let reset_pill = row()
        .key("fan-curve-reset")
        .role("button")
        .label("重置风扇曲线")
        .focusable(true)
        .h(22.0)
        .px(8.0)
        .radius(7.0)
        .center()
        .fill(t.surface_alt)
        .border(1.0, t.border)
        .hover(t.hover_tint)
        .press_scale(0.94)
        .motion(motion::SNAPPY)
        .on_press(|st: &mut AppState| st.reset_fan_curve())
        .child(text("重置").font(FONT_MICRO).color(t.text_muted));

    let mut header_right = row()
        .gap(8.0)
        .center_y()
        .child(legend_chip("出厂", t.text_muted.alpha(0.6), t))
        .child(legend_chip(
            if s.custom_curve_active {
                "自定义曲线"
            } else if s.fan_offset > 0 {
                "偏移加成"
            } else {
                "任意拖动节点"
            },
            t.accent,
            t,
        ))
        .child(
            text(if s.custom_curve_active {
                format!("{peak_temp}°→{live_duty}%")
            } else {
                format!("+{}%", s.fan_offset)
            })
            .font(FONT_MONO_VAL)
            .color(t.accent),
        );
    if show_reset {
        header_right = header_right.child(reset_pill);
    }

    // Proportional X-axis labels across 30°C..=100°C (`20 : 20 : 20 : 10` intervals)
    let x_axis = row()
        .grow(1.0)
        .px(2.0)
        .child(text("30°C").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
        .child(el().grow(20.0))
        .child(text("50°C").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
        .child(el().grow(20.0))
        .child(text("70°C").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
        .child(el().grow(20.0))
        .child(text("90°C").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
        .child(el().grow(10.0))
        .child(text("100°C").font(FONT_MICRO).color(t.text_muted.alpha(0.82)));

    col()
        .w_full()
        .grow(1.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("EC 温控转速曲线").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(header_right),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    col()
                        .h(PLOT_H + PAD_Y * 2.0)
                        .w(32.0)
                        .py(PAD_Y - 5.0)
                        .child(text("100%").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
                        .child(el().grow(1.0))
                        .child(text("50%").font(FONT_MICRO).color(t.text_muted.alpha(0.75)))
                        .child(el().grow(1.0))
                        .child(text("0%").font(FONT_MICRO).color(t.text_muted.alpha(0.75))),
                )
                .child(plot_box),
        )
        .child(row().w_full().child(el().w(36.0)).child(x_axis))
}

/// Full-width 5-row illuminated keycap deck for the Lighting hero card.
pub fn keyboard_preview_deck(
    powered: bool,
    brightness: u8,
    left: RgbColor,
    _mid: RgbColor,
    _right: RgbColor,
) -> El {
    let glow_a = if !powered || brightness == 0 {
        0.0
    } else {
        0.24 + (f32::from(brightness) / 4.0) * 0.60
    };
    let lit = powered && brightness > 0;

    let tray_bg = Color {
        r: 0.012,
        g: 0.015,
        b: 0.024,
        a: 1.0,
    };
    let keycap_fill = if lit {
        Color { r: 0.026, g: 0.032, b: 0.048, a: 1.0 }
    } else {
        Color { r: 0.032, g: 0.038, b: 0.054, a: 1.0 }
    };
    let keycap_rim = if lit {
        rgb_to_linear_color(left, (glow_a + 0.16).min(0.95))
    } else {
        Color::WHITE.alpha(0.08)
    };

    let key_row = |counts: &[f32], key_h: f32| {
        let mut r = row().w_full().gap(4.5);
        for &w_grow in counts {
            r = r.child(
                el().grow(w_grow)
                    .h(key_h)
                    .radius(3.0)
                    .fill(keycap_fill)
                    .border(1.0, keycap_rim),
            );
        }
        r
    };

    col()
        .w_full()
        .padding(9.0)
        .gap(4.0)
        .radius(13.0)
        .continuous_corners()
        .fill(tray_bg)
        .border(
            1.2,
            if lit {
                rgb_to_linear_color(left, (glow_a + 0.20).min(0.95))
            } else {
                Color::WHITE.alpha(0.10)
            },
        )
        .shadow(
            0.0,
            if lit { 10.0 } else { 4.0 },
            if lit {
                rgb_to_linear_color(left, glow_a * 0.45)
            } else {
                Color::BLACK.alpha(0.22)
            },
        )
        .motion(motion::SNAPPY)
        .child(key_row(&[1.0; 15], 7.0))
        .child(key_row(&[1.0; 14], 9.0))
        .child(key_row(
            &[1.4, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.6],
            9.0,
        ))
        .child(key_row(
            &[1.8, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.2],
            9.0,
        ))
        .child(key_row(&[1.2, 1.2, 1.2, 5.2, 1.2, 1.2, 1.2, 1.2], 9.0))
}
