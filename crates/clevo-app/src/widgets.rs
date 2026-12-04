use crate::theme::{AppTheme, FONT_CAPTION, FONT_CARD_TITLE, FONT_MONO_VAL};
use clevo_core::RgbColor;
use rune::tok::motion;
use rune::{Align, Color, El, LineCap, Shape, canvas, col, el, row, text};

/// Draws a 240-degree arc gauge with subtle outer track and centered mono readout.
pub fn arc_gauge(label: &str, value_text: &str, ratio: f32, tint: Color, t: AppTheme) -> El {
    let r = ratio.clamp(0.0, 1.0);
    let w = 100.0_f32;
    let h = 88.0_f32;
    let cx = w * 0.5;
    let cy = 48.0_f32;
    let radius = 35.0_f32;
    let start_deg = 150.0_f32;
    let sweep_deg = 240.0_f32;

    let arc_points = |frac: f32| -> Vec<[f32; 2]> {
        let steps = 32;
        let max_i = ((steps as f32) * frac).round().max(1.0) as usize;
        (0..=max_i)
            .map(|i| {
                let deg = start_deg + sweep_deg * (i as f32 / steps as f32);
                let rad = deg.to_radians();
                [cx + rad.cos() * radius, cy + rad.sin() * radius]
            })
            .collect()
    };

    let bg_pts = arc_points(1.0);
    let mut shape = Shape::new()
        .stroke(bg_pts, 7.5, t.surface_alt)
        .view_box(w, h);
    if r > 0.01 {
        let fg_pts = arc_points(r);
        shape = shape
            .stroke(fg_pts.clone(), 11.0, tint.alpha(0.18))
            .stroke(fg_pts, 7.5, tint);
    }

    el().size(w, h)
        .child(canvas(shape).size(w, h))
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .center()
                .padding(6.0)
                .gap(1.0)
                .child(text(value_text).font(FONT_CARD_TITLE).color(t.text))
                .child(text(label).font(FONT_CAPTION).color(t.text_muted)),
        )
}

/// Visualizes the EC factory fan curve vs the current fan offset curve with shaded area.
pub fn fan_offset_curve(offset_percent: u8, t: AppTheme) -> El {
    let w = 460.0_f32;
    let h = 156.0_f32;
    let pad_l = 28.0_f32;
    let pad_r = 14.0_f32;
    let pad_t = 12.0_f32;
    let pad_b = 18.0_f32;
    let pw = w - pad_l - pad_r;
    let ph = h - pad_t - pad_b;

    let base_pts: [(f32, f32); 6] = [
        (40.0, 20.0),
        (50.0, 30.0),
        (60.0, 45.0),
        (70.0, 62.0),
        (80.0, 80.0),
        (90.0, 95.0),
    ];

    let map_pt = |temp: f32, duty: f32| -> [f32; 2] {
        let nx = ((temp - 40.0) / 50.0).clamp(0.0, 1.0);
        let ny = (duty / 100.0).clamp(0.0, 1.0);
        [pad_l + nx * pw, pad_t + (1.0 - ny) * ph]
    };

    let mut shape = Shape::new().view_box(w, h);
    for frac in [0.0_f32, 0.5, 1.0] {
        let y = pad_t + frac * ph;
        shape = shape.line([pad_l, y], [w - pad_r, y], 1.0, LineCap::Butt, t.border);
    }

    let factory_line: Vec<[f32; 2]> = base_pts
        .iter()
        .map(|&(temp, duty)| map_pt(temp, duty))
        .collect();

    let offset = f32::from(offset_percent);
    let boosted_line: Vec<[f32; 2]> = base_pts
        .iter()
        .map(|&(temp, duty)| {
            let boosted = (duty + (100.0 - duty) * (offset / 100.0)).min(100.0);
            map_pt(temp, boosted)
        })
        .collect();

    let mut area_poly = boosted_line.clone();
    area_poly.push([pad_l + pw, pad_t + ph]);
    area_poly.push([pad_l, pad_t + ph]);

    shape = shape
        .fill(area_poly, t.accent.alpha(0.12))
        .stroke(factory_line, 2.0, t.text_muted.alpha(0.50))
        .stroke(boosted_line, 3.0, t.accent);

    col()
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .radius(14.0)
        .fill(t.surface_elevated)
        .border(1.0, t.border)
        .child(
            row()
                .w_full()
                .align_y(Align::Center)
                .child(text("风扇转速曲线示意").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(12.0)
                        .align_y(Align::Center)
                        .child(legend_chip("出厂曲线", t.text_muted.alpha(0.6), t))
                        .child(legend_chip(
                            if offset_percent == 0 {
                                "当前（0% 跟随）"
                            } else {
                                "当前加成"
                            },
                            t.accent,
                            t,
                        ))
                        .child(
                            text(format!("+{offset_percent}%"))
                                .font(FONT_MONO_VAL)
                                .color(t.accent),
                        ),
                ),
        )
        .child(canvas(shape).w_full().h(h))
        .child(
            row()
                .w_full()
                .child(text("40°C").font(FONT_CAPTION).color(t.text_muted))
                .child(el().grow(1.0))
                .child(text("65°C").font(FONT_CAPTION).color(t.text_muted))
                .child(el().grow(1.0))
                .child(text("90°C").font(FONT_CAPTION).color(t.text_muted)),
        )
}

fn legend_chip(label: &str, dot_color: Color, t: AppTheme) -> El {
    row()
        .gap(5.0)
        .align_y(Align::Center)
        .child(el().size(10.0, 3.0).radius(1.5).fill(dot_color))
        .child(text(label).font(FONT_CAPTION).color(t.text_muted))
}

/// Real-time CPU & GPU temperature trend chart for the Performance dashboard.
pub fn temp_trend_chart(history: &[(u8, u8)], t: AppTheme) -> El {
    let w = 480.0_f32;
    let h = 178.0_f32;
    let pad_l = 12.0_f32;
    let pad_r = 12.0_f32;
    let pad_t = 10.0_f32;
    let pad_b = 12.0_f32;
    let pw = w - pad_l - pad_r;
    let ph = h - pad_t - pad_b;

    let mut shape = Shape::new().view_box(w, h);
    for frac in [0.0_f32, 0.5, 1.0] {
        let y = pad_t + frac * ph;
        shape = shape.line([pad_l, y], [w - pad_r, y], 1.0, LineCap::Butt, t.border);
    }

    let n = history.len().max(2);
    let map_y = |temp: u8| -> f32 {
        let ny = ((f32::from(temp) - 30.0) / 70.0).clamp(0.0, 1.0);
        pad_t + (1.0 - ny) * ph
    };

    let cpu_pts: Vec<[f32; 2]> = history
        .iter()
        .enumerate()
        .map(|(i, &(cpu, _))| {
            let x = pad_l + (i as f32 / (n - 1) as f32) * pw;
            [x, map_y(cpu)]
        })
        .collect();

    if cpu_pts.len() >= 2 {
        let mut area = cpu_pts.clone();
        area.push([pad_l + pw, pad_t + ph]);
        area.push([pad_l, pad_t + ph]);
        shape = shape
            .fill(area, t.warning.alpha(0.11))
            .stroke(cpu_pts, 2.2, t.warning);
    }

    let gpu_pts: Vec<[f32; 2]> = history
        .iter()
        .enumerate()
        .map(|(i, &(_, gpu))| {
            let x = pad_l + (i as f32 / (n - 1) as f32) * pw;
            [x, map_y(gpu.max(30))]
        })
        .collect();

    if gpu_pts.len() >= 2 && history.iter().any(|&(_, g)| g > 0) {
        shape = shape.stroke(gpu_pts, 2.0, t.accent);
    }

    let latest = history.last().copied().unwrap_or((0, 0));

    col()
        .w_full()
        .gap(8.0)
        .padding(14.0)
        .radius(14.0)
        .fill(t.surface_elevated)
        .border(1.0, t.border)
        .child(
            row()
                .w_full()
                .align_y(Align::Center)
                .child(text("实时温度趋势").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(12.0)
                        .align_y(Align::Center)
                        .child(legend_chip(&format!("CPU {}°C", latest.0), t.warning, t))
                        .child(legend_chip(
                            &if latest.1 > 0 {
                                format!("GPU {}°C", latest.1)
                            } else {
                                "GPU 休眠".to_string()
                            },
                            t.accent,
                            t,
                        )),
                ),
        )
        .child(canvas(shape).w_full().h(h))
}

/// Single-zone full-keyboard lighting live preview with keycap silhouette rows.
pub fn keyboard_preview(
    powered: bool,
    brightness: u8,
    left: RgbColor,
    _mid: RgbColor,
    _right: RgbColor,
    t: AppTheme,
) -> El {
    let alpha = if !powered || brightness == 0 {
        0.10
    } else {
        0.28 + (f32::from(brightness) / 4.0) * 0.72
    };
    let to_color = |c: RgbColor, a: f32| Color {
        r: f32::from(c.r) / 255.0,
        g: f32::from(c.g) / 255.0,
        b: f32::from(c.b) / 255.0,
        a,
    };

    let base = to_color(left, alpha);
    let keycap_fill = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: if powered && brightness > 0 { 0.28 } else { 0.14 },
    };

    let key_row = |counts: &[f32]| {
        let mut r = row().w_full().gap(4.0);
        for &w_grow in counts {
            r = r.child(
                el().grow(w_grow)
                    .h(8.0)
                    .radius(2.5)
                    .fill(keycap_fill),
            );
        }
        r
    };

    let kb_deck = col()
        .w_full()
        .padding(10.0)
        .gap(5.0)
        .radius(10.0)
        .fill(base)
        .border(1.0, to_color(left, (alpha + 0.15).min(1.0)))
        .motion(motion::SNAPPY)
        .child(key_row(&[1.0; 14]))
        .child(key_row(&[1.4, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.6]))
        .child(key_row(&[1.8, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.2]))
        .child(key_row(&[1.2, 1.2, 1.2, 5.2, 1.2, 1.2, 1.2, 1.2]));

    col()
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .radius(14.0)
        .fill(t.surface_elevated)
        .border(1.0, t.border)
        .child(
            row()
                .w_full()
                .align_y(Align::Center)
                .child(text("键盘背光实时预览").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    text(if powered {
                        format!("亮度 {brightness}/4")
                    } else {
                        "已关闭".to_string()
                    })
                    .font(FONT_MONO_VAL)
                    .color(t.accent),
                ),
        )
        .child(kb_deck)
}
