use rune::{Color, El, Icon, LineCap, Path, Shape, canvas};

/// Monochrome 9-blade swept aerodynamic impeller rotor (`viewBox="0 0 100 100"`),
/// rendered via `rune::icon(&TURBINE_ROTOR, size)` for Rune's zero-CPU GPU `LoopSpec::rotation` path.
pub static TURBINE_ROTOR: Icon = Icon {
    name: "clevo-turbine-rotor",
    view: 100.0,
    body: r#"<path fill="currentColor" d="M63.86 51.95 Q79.23 60.34 87.60 76.84 Q91.12 71.93 92.30 65.92 Q79.35 52.95 63.86 48.05 Z M59.36 60.41 Q65.74 76.71 61.55 94.73 Q67.40 93.23 72.17 89.39 Q70.59 71.12 61.88 57.41 Z M50.48 63.99 Q44.89 80.58 30.09 91.69 Q35.54 94.30 41.66 94.42 Q52.20 79.42 54.33 63.31 Z M41.38 61.03 Q26.43 70.14 7.95 69.14 Q10.45 74.64 15.06 78.67 Q32.77 73.95 44.76 62.98 Z M36.30 52.91 Q19.00 50.28 5.49 37.64 Q3.86 43.45 4.80 49.51 Q21.41 57.27 37.64 56.58 Z M37.64 43.42 Q26.07 30.29 23.85 11.91 Q18.86 15.33 15.69 20.57 Q23.42 37.19 36.30 47.09 Z M44.76 37.02 Q44.34 19.52 54.45 4.01 Q48.43 3.43 42.64 5.40 Q37.87 23.11 41.38 38.97 Z M54.33 36.69 Q65.26 23.01 82.97 17.63 Q78.74 13.32 73.03 11.11 Q58.00 21.60 50.48 36.01 Z M61.88 42.59 Q79.03 39.13 96.06 46.39 Q95.59 40.37 92.64 35.01 Q74.38 33.39 59.36 39.59 Z"/><circle cx="50" cy="50" r="14.5" fill="currentColor"/>"#,
};

/// Monochrome specular leading-edge highlight matching `TURBINE_ROTOR` in GPU rotation lockstep.
pub static TURBINE_ROTOR_EDGE: Icon = Icon {
    name: "clevo-turbine-rotor-edge",
    view: 100.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" d="M63.86 51.95 Q79.23 60.34 87.60 76.84 M59.36 60.41 Q65.74 76.71 61.55 94.73 M50.48 63.99 Q44.89 80.58 30.09 91.69 M41.38 61.03 Q26.43 70.14 7.95 69.14 M36.30 52.91 Q19.00 50.28 5.49 37.64 M37.64 43.42 Q26.07 30.29 23.85 11.91 M44.76 37.02 Q44.34 19.52 54.45 4.01 M54.33 36.69 Q65.26 23.01 82.97 17.63 M61.88 42.59 Q79.03 39.13 96.06 46.39"/>"#,
};

fn icon_canvas(shape: Shape, size: f32) -> El {
    canvas(shape.view_box(24.0, 24.0)).size(size, size)
}

/// Brand blue ring-C badge for the integrated top bar.
pub fn brand_badge(size: f32) -> El {
    let mut pts = Vec::with_capacity(28);
    for i in 0..=26 {
        let deg = 38.0 + (284.0 * i as f32 / 26.0);
        let rad = deg.to_radians();
        pts.push([12.0 + rad.cos() * 6.5, 12.0 + rad.sin() * 6.5]);
    }
    let bg_pts: Vec<[f32; 2]> = (0..32)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 32.0;
            [12.0 + a.cos() * 11.0, 12.0 + a.sin() * 11.0]
        })
        .collect();
    let shape = Shape::new()
        .fill(
            bg_pts,
            Color {
                r: 0.014,
                g: 0.13,
                b: 0.76,
                a: 1.0,
            },
        )
        .stroke(
            pts,
            2.8,
            Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
        );
    icon_canvas(shape, size)
}

/// Lightning / gauge icon for Performance tab & mode.
pub fn icon_bolt(color: Color, size: f32) -> El {
    let p = Path::new()
        .move_to([13.5, 3.0])
        .line_to([6.0, 13.5])
        .line_to([11.5, 13.5])
        .line_to([10.5, 21.0])
        .line_to([18.0, 10.5])
        .line_to([12.5, 10.5])
        .close();
    icon_canvas(Shape::new().stroke_path(&p, 1.9, LineCap::Round, color), size)
}

/// Fan / wind blades icon for Cooling tab & Maximum mode.
pub fn icon_fan(color: Color, size: f32) -> El {
    let mut s = Shape::new();
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2;
        let p = Path::new()
            .move_to([12.0, 12.0])
            .quad_to(
                [12.0 + (a + 0.55).cos() * 8.5, 12.0 + (a + 0.55).sin() * 8.5],
                [12.0 + a.cos() * 9.0, 12.0 + a.sin() * 9.0],
            );
        s = s.stroke_path(&p, 2.0, LineCap::Round, color);
    }
    let hub: Vec<[f32; 2]> = (0..12)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            [12.0 + a.cos() * 2.2, 12.0 + a.sin() * 2.2]
        })
        .collect();
    icon_canvas(s.fill(hub, color), size)
}

/// Keyboard icon for Lighting tab.
pub fn icon_keyboard(color: Color, size: f32) -> El {
    let frame = Path::new()
        .move_to([3.5, 7.0])
        .line_to([20.5, 7.0])
        .line_to([20.5, 17.5])
        .line_to([3.5, 17.5])
        .close();
    let s = Shape::new()
        .stroke_path(&frame, 1.8, LineCap::Round, color)
        .line([6.5, 10.5], [8.5, 10.5], 1.8, LineCap::Round, color)
        .line([11.0, 10.5], [13.0, 10.5], 1.8, LineCap::Round, color)
        .line([15.5, 10.5], [17.5, 10.5], 1.8, LineCap::Round, color)
        .line([8.0, 14.0], [16.0, 14.0], 1.8, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Laptop / hardware device icon for Devices tab.
pub fn icon_devices(color: Color, size: f32) -> El {
    let screen = Path::new()
        .move_to([5.0, 5.5])
        .line_to([19.0, 5.5])
        .line_to([19.0, 15.5])
        .line_to([5.0, 15.5])
        .close();
    let base = Path::new().move_to([3.0, 18.5]).line_to([21.0, 18.5]);
    let s = Shape::new()
        .stroke_path(&screen, 1.8, LineCap::Round, color)
        .stroke_path(&base, 2.0, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Sliders icon for Settings tab.
pub fn icon_sliders(color: Color, size: f32) -> El {
    let s = Shape::new()
        .line([4.0, 6.0], [20.0, 6.0], 1.8, LineCap::Round, color)
        .line([4.0, 12.0], [20.0, 12.0], 1.8, LineCap::Round, color)
        .line([4.0, 18.0], [20.0, 18.0], 1.8, LineCap::Round, color)
        .line([8.5, 4.2], [8.5, 7.8], 2.2, LineCap::Round, color)
        .line([15.5, 10.2], [15.5, 13.8], 2.2, LineCap::Round, color)
        .line([10.5, 16.2], [10.5, 19.8], 2.2, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Crescent moon icon for Quiet mode / Dark theme / Sleep timer.
pub fn icon_quiet(color: Color, size: f32) -> El {
    let p = Path::new()
        .move_to([16.5, 14.5])
        .quad_to([10.0, 15.5], [9.5, 9.0])
        .quad_to([9.2, 6.2], [11.5, 4.5])
        .quad_to([5.5, 5.5], [5.5, 12.0])
        .quad_to([5.5, 18.5], [12.5, 18.5])
        .quad_to([16.5, 18.5], [18.5, 15.5])
        .close();
    icon_canvas(Shape::new().stroke_path(&p, 1.8, LineCap::Round, color), size)
}

/// Leaf / eco icon for Power Saving mode.
pub fn icon_leaf(color: Color, size: f32) -> El {
    let p = Path::new()
        .move_to([6.0, 18.0])
        .quad_to([6.0, 6.5], [18.5, 5.5])
        .quad_to([17.5, 18.0], [6.0, 18.0])
        .close();
    let s = Shape::new()
        .stroke_path(&p, 1.8, LineCap::Round, color)
        .line([5.0, 19.0], [13.5, 10.5], 1.6, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Balanced cockpit gauge icon for Entertainment mode & Overview tab.
pub fn icon_gauge(color: Color, size: f32) -> El {
    let mut arc = Vec::with_capacity(20);
    for i in 0..=18 {
        let deg = 140.0 + (260.0 * i as f32 / 18.0);
        let rad = deg.to_radians();
        arc.push([12.0 + rad.cos() * 8.0, 13.0 + rad.sin() * 8.0]);
    }
    let hub: Vec<[f32; 2]> = (0..10)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 10.0;
            [12.0 + a.cos() * 1.7, 13.5 + a.sin() * 1.7]
        })
        .collect();
    let s = Shape::new()
        .stroke(arc, 1.85, color)
        .line([12.0, 13.5], [16.2, 9.2], 1.85, LineCap::Round, color)
        .fill(hub, color);
    icon_canvas(s, size)
}

/// Gentle wind waves for Silent fan mode.
pub fn icon_wind(color: Color, size: f32) -> El {
    let p1 = Path::new()
        .move_to([4.0, 9.0])
        .line_to([15.5, 9.0])
        .quad_to([19.0, 9.0], [18.5, 6.2]);
    let p2 = Path::new()
        .move_to([4.0, 13.0])
        .line_to([18.0, 13.0])
        .quad_to([20.5, 13.0], [20.0, 15.8]);
    let s = Shape::new()
        .stroke_path(&p1, 1.8, LineCap::Round, color)
        .stroke_path(&p2, 1.8, LineCap::Round, color)
        .line([4.0, 17.0], [12.5, 17.0], 1.8, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Sun icon for Light theme & Keyboard brightness.
pub fn icon_sun(color: Color, size: f32) -> El {
    let ring: Vec<[f32; 2]> = (0..18)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 17.0;
            [12.0 + a.cos() * 4.2, 12.0 + a.sin() * 4.2]
        })
        .collect();
    let mut s = Shape::new().stroke(ring, 1.8, color);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        s = s.line(
            [12.0 + a.cos() * 7.0, 12.0 + a.sin() * 7.0],
            [12.0 + a.cos() * 9.2, 12.0 + a.sin() * 9.2],
            1.8,
            LineCap::Round,
            color,
        );
    }
    icon_canvas(s, size)
}

/// Anti-dust circular reverse sweep icon.
pub fn icon_anti_dust(color: Color, size: f32) -> El {
    let mut arc = Vec::with_capacity(20);
    for i in 0..=18 {
        let deg = -30.0 + (290.0 * i as f32 / 18.0);
        let rad = deg.to_radians();
        arc.push([12.0 + rad.cos() * 7.5, 12.0 + rad.sin() * 7.5]);
    }
    let s = Shape::new()
        .stroke(arc, 1.9, color)
        .line([17.5, 5.0], [18.5, 8.8], 1.9, LineCap::Round, color)
        .line([14.8, 8.5], [18.5, 8.8], 1.9, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Touchpad icon (rectangle with lower button divider).
pub fn icon_touchpad(color: Color, size: f32) -> El {
    let outer = Path::new()
        .move_to([3.5, 5.5])
        .line_to([20.5, 5.5])
        .line_to([20.5, 18.5])
        .line_to([3.5, 18.5])
        .close();
    let s = Shape::new()
        .stroke_path(&outer, 1.8, LineCap::Round, color)
        .line([3.5, 14.0], [20.5, 14.0], 1.5, LineCap::Round, color)
        .line([12.0, 14.0], [12.0, 18.5], 1.5, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Battery conservation icon (battery outline + inner bar).
pub fn icon_battery(color: Color, size: f32) -> El {
    let body = Path::new()
        .move_to([3.5, 7.5])
        .line_to([18.5, 7.5])
        .line_to([18.5, 16.5])
        .line_to([3.5, 16.5])
        .close();
    let s = Shape::new()
        .stroke_path(&body, 1.8, LineCap::Round, color)
        .line([20.5, 10.2], [20.5, 13.8], 2.2, LineCap::Round, color)
        .line([6.5, 12.0], [14.0, 12.0], 2.6, LineCap::Round, color);
    icon_canvas(s, size)
}

/// GPU / Chip icon for MUX switch.
pub fn icon_chip(color: Color, size: f32) -> El {
    let box_p = Path::new()
        .move_to([6.5, 6.5])
        .line_to([17.5, 6.5])
        .line_to([17.5, 17.5])
        .line_to([6.5, 17.5])
        .close();
    let inner = Path::new()
        .move_to([10.0, 10.0])
        .line_to([14.0, 10.0])
        .line_to([14.0, 14.0])
        .line_to([10.0, 14.0])
        .close();
    let s = Shape::new()
        .stroke_path(&box_p, 1.8, LineCap::Round, color)
        .stroke_path(&inner, 1.6, LineCap::Round, color)
        .line([9.5, 3.8], [9.5, 6.5], 1.6, LineCap::Round, color)
        .line([14.5, 3.8], [14.5, 6.5], 1.6, LineCap::Round, color)
        .line([9.5, 17.5], [9.5, 20.2], 1.6, LineCap::Round, color)
        .line([14.5, 17.5], [14.5, 20.2], 1.6, LineCap::Round, color)
        .line([3.8, 9.5], [6.5, 9.5], 1.6, LineCap::Round, color)
        .line([3.8, 14.5], [6.5, 14.5], 1.6, LineCap::Round, color)
        .line([17.5, 9.5], [20.2, 9.5], 1.6, LineCap::Round, color)
        .line([17.5, 14.5], [20.2, 14.5], 1.6, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Padlock icon for Fn Lock / Win Disable.
pub fn icon_lock(color: Color, size: f32) -> El {
    let body = Path::new()
        .move_to([5.5, 11.0])
        .line_to([18.5, 11.0])
        .line_to([18.5, 19.5])
        .line_to([5.5, 19.5])
        .close();
    let shackle = Path::new()
        .move_to([8.5, 11.0])
        .line_to([8.5, 8.0])
        .quad_to([12.0, 4.5], [15.5, 8.0])
        .line_to([15.5, 11.0]);
    let s = Shape::new()
        .stroke_path(&body, 1.8, LineCap::Round, color)
        .stroke_path(&shackle, 1.8, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Power / Quit icon.
pub fn icon_power(color: Color, size: f32) -> El {
    let mut arc = Vec::with_capacity(20);
    for i in 0..=18 {
        let deg = -55.0 + (290.0 * i as f32 / 18.0);
        let rad = deg.to_radians();
        arc.push([12.0 + rad.cos() * 7.2, 12.5 + rad.sin() * 7.2]);
    }
    let s = Shape::new()
        .stroke(arc, 1.9, color)
        .line([12.0, 4.0], [12.0, 11.5], 2.0, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Hotkey / Command badge icon.
pub fn icon_command(color: Color, size: f32) -> El {
    let frame = Path::new()
        .move_to([8.5, 8.5])
        .line_to([15.5, 8.5])
        .line_to([15.5, 15.5])
        .line_to([8.5, 15.5])
        .close();
    let tl = Path::new()
        .move_to([8.5, 8.5])
        .line_to([5.5, 8.5])
        .line_to([5.5, 5.5])
        .line_to([8.5, 5.5])
        .close();
    let tr = Path::new()
        .move_to([15.5, 8.5])
        .line_to([18.5, 8.5])
        .line_to([18.5, 5.5])
        .line_to([15.5, 5.5])
        .close();
    let bl = Path::new()
        .move_to([8.5, 15.5])
        .line_to([5.5, 15.5])
        .line_to([5.5, 18.5])
        .line_to([8.5, 18.5])
        .close();
    let br = Path::new()
        .move_to([15.5, 15.5])
        .line_to([18.5, 15.5])
        .line_to([18.5, 18.5])
        .line_to([15.5, 18.5])
        .close();
    let s = Shape::new()
        .stroke_path(&frame, 1.6, LineCap::Round, color)
        .stroke_path(&tl, 1.6, LineCap::Round, color)
        .stroke_path(&tr, 1.6, LineCap::Round, color)
        .stroke_path(&bl, 1.6, LineCap::Round, color)
        .stroke_path(&br, 1.6, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Shield icon for Emergency Thermal Protection.
pub fn icon_shield(color: Color, size: f32) -> El {
    let p = Path::new()
        .move_to([12.0, 3.8])
        .line_to([19.0, 6.5])
        .line_to([19.0, 12.0])
        .quad_to([18.5, 17.5], [12.0, 20.5])
        .quad_to([5.5, 17.5], [5.0, 12.0])
        .line_to([5.0, 6.5])
        .close();
    icon_canvas(Shape::new().stroke_path(&p, 1.8, LineCap::Round, color), size)
}

/// Sparkle / lighting star icon for Lighting tab & RGB effects.
pub fn icon_sparkle(color: Color, size: f32) -> El {
    let main_star = Path::new()
        .move_to([12.0, 3.0])
        .quad_to([12.4, 11.6], [21.0, 12.0])
        .quad_to([12.4, 12.4], [12.0, 21.0])
        .quad_to([11.6, 12.4], [3.0, 12.0])
        .quad_to([11.6, 11.6], [12.0, 3.0])
        .close();
    let s = Shape::new()
        .stroke_path(&main_star, 1.75, LineCap::Round, color)
        .line([18.5, 4.2], [18.5, 7.2], 1.5, LineCap::Round, color)
        .line([17.0, 5.7], [20.0, 5.7], 1.5, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Info / About circle icon for Settings environment card.
pub fn icon_info(color: Color, size: f32) -> El {
    let ring: Vec<[f32; 2]> = (0..26)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 25.0;
            [12.0 + a.cos() * 8.5, 12.0 + a.sin() * 8.5]
        })
        .collect();
    let dot: Vec<[f32; 2]> = (0..10)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 10.0;
            [12.0 + a.cos() * 1.15, 8.2 + a.sin() * 1.15]
        })
        .collect();
    let s = Shape::new()
        .stroke(ring, 1.75, color)
        .fill(dot, color)
        .line([12.0, 11.2], [12.0, 16.4], 1.85, LineCap::Round, color);
    icon_canvas(s, size)
}

/// Palette icon for Appearance / RGB colors.
pub fn icon_palette(color: Color, size: f32) -> El {
    let outline = Path::new()
        .move_to([12.0, 3.5])
        .quad_to([20.2, 3.5], [20.2, 11.2])
        .quad_to([20.2, 15.2], [16.5, 15.2])
        .line_to([15.2, 15.2])
        .quad_to([13.6, 15.2], [13.8, 17.2])
        .quad_to([14.1, 20.5], [11.2, 20.5])
        .quad_to([3.8, 20.5], [3.8, 12.0])
        .quad_to([3.8, 3.5], [12.0, 3.5])
        .close();
    let dot = |cx: f32, cy: f32| -> Vec<[f32; 2]> {
        (0..10)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 10.0;
                [cx + a.cos() * 1.25, cy + a.sin() * 1.25]
            })
            .collect()
    };
    let s = Shape::new()
        .stroke_path(&outline, 1.75, LineCap::Round, color)
        .fill(dot(8.4, 9.2), color)
        .fill(dot(12.2, 7.2), color)
        .fill(dot(16.0, 9.4), color)
        .fill(dot(8.2, 13.6), color);
    icon_canvas(s, size)
}

/// Tray / Window minimize icon.
pub fn icon_tray(color: Color, size: f32) -> El {
    let box_p = Path::new()
        .move_to([4.0, 5.0])
        .line_to([20.0, 5.0])
        .line_to([20.0, 19.0])
        .line_to([4.0, 19.0])
        .close();
    let s = Shape::new()
        .stroke_path(&box_p, 1.8, LineCap::Round, color)
        .line([4.0, 14.0], [20.0, 14.0], 1.6, LineCap::Round, color)
        .line([12.0, 8.0], [12.0, 12.0], 1.8, LineCap::Round, color)
        .line([9.8, 10.2], [12.0, 12.2], 1.8, LineCap::Round, color)
        .line([14.2, 10.2], [12.0, 12.2], 1.8, LineCap::Round, color);
    icon_canvas(s, size)
}
