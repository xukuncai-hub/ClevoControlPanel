use crate::icons::{
    brand_badge, icon_anti_dust, icon_balance, icon_battery, icon_bolt, icon_chip, icon_command,
    icon_devices, icon_fan, icon_keyboard, icon_leaf, icon_lock, icon_palette, icon_power,
    icon_quiet, icon_shield, icon_sliders, icon_sun, icon_touchpad, icon_tray, icon_wind,
};
use crate::state::{AppState, Tab};
use crate::theme::{
    ACCENTS, AppTheme, FONT_BODY, FONT_CAPTION, FONT_CARD_TITLE, FONT_MONO_VAL,
};
use crate::widgets::{arc_gauge, fan_offset_curve, keyboard_preview, temp_trend_chart};
use clevo_core::{FanMode, GpuMuxMode, PowerMode, RgbColor, RgbEffectMode};
use rune::tok::motion;
use rune::{
    Align, Color, ColorScheme, Curve, Cx, Drag, Easing, El, Phase, ScrollSpec, Spring, Transition,
    col, el, row, text,
};

pub fn root_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let glass = cx.window_backdrop().is_active();
    let t = AppTheme::build_glass(s.dark, s.accent_idx, glass, s.glass_transparency);
    cx.caption_color(t.text);

    let tab_key = match s.tab {
        Tab::Performance => "tab-performance",
        Tab::Cooling => "tab-cooling",
        Tab::Lighting => "tab-lighting",
        Tab::Devices => "tab-devices",
        Tab::Settings => "tab-settings",
    };

    let main_content = col()
        .key(tab_key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .motion_snaps()
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.15, Easing::EASE_OUT),
            Curve::tween(0.08, Easing::EASE_IN),
        )
        .child(match s.tab {
            Tab::Performance => performance_view(s, t),
            Tab::Cooling => cooling_view(s, t),
            Tab::Lighting => lighting_view(s, t),
            Tab::Devices => devices_view(s, t),
            Tab::Settings => settings_view(s, t),
        });

    col()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .motion(Spring::smooth(0.42, 0.0))
        .child(top_navbar(s, t))
        .child(
            row()
                .grow(1.0)
                .w_full()
                .min_h(0.0)
                .child(
                    col()
                        .key("main-pane")
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .padding(18.0)
                        .gap(12.0)
                        .child(main_content),
                )
                .child(telemetry_rail(s, t)),
        )
}

fn top_navbar(s: &AppState, t: AppTheme) -> El {
    let badge_color = if s.is_live_hardware {
        t.success
    } else {
        t.warning
    };
    let badge_label = s.diagnostics.transport.badge_label();

    const TAB_W: f32 = 66.0;
    const TAB_GAP: f32 = 4.0;
    const PAD: f32 = 4.0;
    const STEP: f32 = TAB_W + TAB_GAP;
    let track_w = PAD * 2.0 + TAB_W * 5.0 + TAB_GAP * 4.0;

    let active_idx = Tab::ALL.iter().position(|&tb| tb == s.tab).unwrap_or(0);
    let dragging = s.nav_drag_x.is_some();
    let base_slider_x = s
        .nav_drag_x
        .unwrap_or_else(|| PAD + active_idx as f32 * STEP);
    let slider_x = if dragging {
        base_slider_x - 4.0
    } else {
        base_slider_x
    };
    let slider_y = if dragging { 2.0 } else { 3.0 };
    let slider_w = if dragging { TAB_W + 8.0 } else { TAB_W };
    let slider_h = if dragging { 32.0 } else { 30.0 };

    let (slider_top, slider_bot) = if t.dark {
        (
            t.accent.alpha(if dragging { 0.38 } else { 0.26 }),
            t.accent.alpha(if dragging { 0.16 } else { 0.09 }),
        )
    } else {
        (
            Color::WHITE.alpha(if dragging { 0.94 } else { 0.86 }),
            t.accent.alpha(if dragging { 0.22 } else { 0.12 }),
        )
    };
    let slider_spring = if dragging {
        Spring::from_motion(0.06, 0.0)
    } else {
        Spring::from_motion(0.40, 0.22)
    };

    let slider = el()
        .key("nav-slider")
        .absolute(slider_x, slider_y)
        .size(slider_w, slider_h)
        .radius(if dragging { 11.0 } else { 9.5 })
        .backdrop_blur(14.0)
        .gradient(slider_top, slider_bot)
        .border(
            1.0,
            if dragging {
                t.accent.alpha(0.85)
            } else if t.dark {
                t.accent.alpha(0.45)
            } else {
                t.specular_border
            },
        )
        .shadow(
            0.0,
            if dragging { 16.0 } else { 8.0 },
            t.accent.alpha(if dragging { 0.44 } else { 0.22 }),
        )
        .motion(slider_spring)
        .child(
            el().absolute(9.0, 1.0)
                .size(slider_w - 18.0, 1.5)
                .radius(1.0)
                .fill(Color::WHITE.alpha(if dragging { 0.85 } else { 0.65 })),
        )
        .child(
            el().absolute(12.0, slider_h - 2.5)
                .size(slider_w - 24.0, 1.0)
                .radius(1.0)
                .fill(t.accent.alpha(if dragging { 0.45 } else { 0.22 })),
        );

    let mut labels_row = row()
        .w_full()
        .h_full()
        .padding(PAD)
        .gap(TAB_GAP)
        .align_y(Align::Center);

    for (tab_idx, tab) in Tab::ALL.into_iter().enumerate() {
        let active = s.tab == tab;
        let fg = if active { t.accent } else { t.text_muted };
        let short_label = match tab {
            Tab::Performance => "性能",
            Tab::Cooling => "散热",
            Tab::Lighting => "灯效",
            Tab::Devices => "设备",
            Tab::Settings => "设置",
        };
        let ic = match tab {
            Tab::Performance => icon_bolt(fg, 14.5),
            Tab::Cooling => icon_fan(fg, 14.5),
            Tab::Lighting => icon_keyboard(fg, 14.5),
            Tab::Devices => icon_devices(fg, 14.5),
            Tab::Settings => icon_sliders(fg, 14.5),
        };
        labels_row = labels_row.child(
            row()
                .key(tab.key())
                .role("button")
                .label(tab.label())
                .focusable(true)
                .w(TAB_W)
                .h(30.0)
                .gap(5.0)
                .center()
                .radius(9.0)
                .hover(t.hover_tint)
                .motion(Spring::smooth(0.24, 0.0))
                .on_press(move |st: &mut AppState| {
                    st.tab = tab;
                    st.nav_drag_x = None;
                })
                .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
                    let max_x = PAD + 4.0 * STEP;
                    let base_x = PAD + tab_idx as f32 * STEP;
                    match d.phase {
                        Phase::Down => {}
                        Phase::Move => {
                            if d.dx.abs() > 3.0 {
                                let sx = (base_x + d.dx).clamp(PAD, max_x);
                                st.nav_drag_x = Some(sx);
                                let idx = ((sx - PAD + STEP * 0.5) / STEP)
                                    .floor()
                                    .clamp(0.0, 4.0) as usize;
                                st.tab = Tab::ALL[idx];
                            }
                        }
                        Phase::Up => {
                            if !d.cancelled() && let Some(sx) = st.nav_drag_x {
                                let idx = ((sx - PAD + STEP * 0.5) / STEP)
                                    .floor()
                                    .clamp(0.0, 4.0) as usize;
                                st.tab = Tab::ALL[idx];
                            }
                            st.nav_drag_x = None;
                            tx.animated();
                        }
                    }
                })
                .child(ic)
                .child(
                    text(short_label)
                        .font(if active { FONT_CARD_TITLE } else { FONT_BODY })
                        .color(if active { t.accent } else { t.text_muted }),
                ),
        );
    }

    let pills = el()
        .key("nav-track")
        .size(track_w, 36.0)
        .radius(13.0)
        .backdrop_blur(16.0)
        .gradient(t.surface, t.surface_alt)
        .border(1.0, t.specular_border)
        .shadow(
            0.0,
            4.0,
            Color::BLACK.alpha(if t.dark { 0.28 } else { 0.06 }),
        )
        .motion(Spring::smooth(0.42, 0.0))
        .child(slider)
        .child(labels_row);

    let left_brand = row()
        .gap(8.0)
        .align_y(Align::Center)
        .child(brand_badge(20.0))
        .child(
            row()
                .h(24.0)
                .padding(5.0)
                .gap(5.0)
                .radius(8.0)
                .backdrop_blur(10.0)
                .fill(t.surface_alt)
                .border(1.0, t.specular_border)
                .align_y(Align::Center)
                .child(el().size(6.0, 6.0).radius(3.0).fill(badge_color))
                .child(text(badge_label).font(FONT_CAPTION).color(t.text_muted)),
        );

    let bar = row()
        .w_full()
        .h(48.0)
        .padding(6.0)
        .align_y(Align::Center)
        .backdrop_blur(18.0)
        .gradient(t.glass_top, t.surface)
        .border(1.0, t.border)
        .motion(Spring::smooth(0.42, 0.0))
        .window_drag()
        .child(el().w(8.0))
        .child(left_brand)
        .child(el().grow(1.0).h_full().window_drag())
        .child(pills)
        .child(el().grow(1.0).h_full().window_drag());

    // Reserve space for Windows 11 native caption buttons (- [] x)
    bar.child(el().w(136.0).h_full().window_drag())
}

fn performance_view(s: &AppState, t: AppTheme) -> El {
    let make_card = |mode: PowerMode| {
        let active = s.power_mode == mode;
        let desc = match mode {
            PowerMode::Quiet => "低噪音办公与续航优先",
            PowerMode::PowerSaving => "限制功耗延长电池时间",
            PowerMode::Performance => "释放最高 CPU/GPU 功耗",
            PowerMode::Entertainment => "日常均衡性能与散热",
        };
        let ic_color = if active { t.accent } else { t.text_muted };
        let ic = match mode {
            PowerMode::Quiet => icon_quiet(ic_color, 18.0),
            PowerMode::PowerSaving => icon_leaf(ic_color, 18.0),
            PowerMode::Performance => icon_bolt(ic_color, 18.0),
            PowerMode::Entertainment => icon_balance(ic_color, 18.0),
        };

        col()
            .key(match mode {
                PowerMode::Quiet => "power-quiet",
                PowerMode::PowerSaving => "power-saving",
                PowerMode::Performance => "power-performance",
                PowerMode::Entertainment => "power-entertainment",
            })
            .role("button")
            .label(mode.label())
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(14.0)
            .gradient(
                if active {
                    t.accent.alpha(if t.dark { 0.28 } else { 0.20 })
                } else {
                    t.glass_top
                },
                if active {
                    t.accent.alpha(if t.dark { 0.12 } else { 0.08 })
                } else {
                    t.glass_bottom
                },
            )
            .border(
                if active { 1.5 } else { 1.0 },
                if active { t.accent.alpha(0.75) } else { t.specular_border },
            )
            .shadow(
                0.0,
                if active { 10.0 } else { 4.0 },
                if active {
                    t.accent.alpha(0.24)
                } else {
                    Color::BLACK.alpha(if t.dark { 0.22 } else { 0.05 })
                },
            )
            .hover(t.hover_tint)
            .press_scale(0.975)
            .motion(Spring::smooth(0.30, 0.0))
            .on_press(move |st: &mut AppState| st.set_power_mode(mode))
            .child(
                row()
                    .w_full()
                    .align_y(Align::Center)
                    .gap(8.0)
                    .child(
                        el().size(30.0, 30.0)
                            .radius(8.0)
                            .fill(if active {
                                t.accent.alpha(0.16)
                            } else {
                                t.surface_alt
                            })
                            .center()
                            .child(ic),
                    )
                    .child(
                        text(mode.label())
                            .font(FONT_CARD_TITLE)
                            .color(if active { t.accent } else { t.text }),
                    ),
            )
            .child(text(desc).font(FONT_CAPTION).color(t.text_muted))
    };

    let row1 = row()
        .w_full()
        .gap(10.0)
        .child(make_card(PowerMode::Quiet))
        .child(make_card(PowerMode::PowerSaving));
    let row2 = row()
        .w_full()
        .gap(10.0)
        .child(make_card(PowerMode::Entertainment))
        .child(make_card(PowerMode::Performance));

    col()
        .w_full()
        .gap(12.0)
        .child(row1)
        .child(row2)
        .child(temp_trend_chart(&s.temp_history, t))
}

fn cooling_view(s: &AppState, t: AppTheme) -> El {
    let mut mode_row = row().w_full().gap(10.0);
    for mode in FanMode::UI_MODES {
        let active = s.fan_mode == mode;
        let ic_color = if active { t.accent } else { t.text_muted };
        let ic = match mode {
            FanMode::Auto => icon_balance(ic_color, 18.0),
            FanMode::Maximum => icon_fan(ic_color, 18.0),
            FanMode::Silent => icon_wind(ic_color, 18.0),
            FanMode::Noiseless => icon_quiet(ic_color, 18.0),
            _ => icon_fan(ic_color, 18.0),
        };
        let btn = col()
            .key(match mode {
                FanMode::Auto => "fan-auto",
                FanMode::Maximum => "fan-max",
                FanMode::Silent => "fan-silent",
                FanMode::Noiseless => "fan-noiseless",
                _ => "fan-other",
            })
            .role("button")
            .label(mode.label())
            .focusable(true)
            .grow(1.0)
            .padding(11.0)
            .gap(6.0)
            .center()
            .radius(13.0)
            .fill(if active {
                t.accent_soft
            } else {
                t.surface_elevated
            })
            .border(
                if active { 1.5 } else { 1.0 },
                if active { t.accent } else { t.border },
            )
            .hover(t.hover_tint)
            .press_scale(0.975)
            .motion(motion::SNAPPY)
            .on_press(move |st: &mut AppState| st.set_fan_mode(mode))
            .child(icon_badge(ic, active, t))
            .child(
                text(mode.label())
                    .font(FONT_CARD_TITLE)
                    .color(if active { t.accent } else { t.text }),
            );
        mode_row = mode_row.child(btn);
    }

    let turbo_card = icon_setting_card(
        icon_fan(if s.turbo_fan { t.accent } else { t.text_muted }, 16.0),
        s.turbo_fan,
        "Turbo 强冷",
        "高负载快速降温与风扇除尘",
        row()
            .gap(8.0)
            .align_y(Align::Center)
            .child(
                row()
                    .key("fan-anti-dust")
                    .role("button")
                    .label("风扇除尘")
                    .focusable(true)
                    .padding(7.0)
                    .gap(5.0)
                    .align_y(Align::Center)
                    .radius(8.0)
                    .fill(t.surface_alt)
                    .border(1.0, t.border)
                    .motion(motion::SNAPPY)
                    .on_press(|st: &mut AppState| st.trigger_anti_dust())
                    .child(icon_anti_dust(t.text_muted, 14.0))
                    .child(text("除尘").font(FONT_CAPTION).color(t.text)),
            )
            .child(switch_control(
                "turbo-switch",
                "Turbo 强冷",
                s.turbo_fan,
                t,
                |st: &mut AppState| st.toggle_turbo(),
            )),
        t,
    );

    let offset_card = icon_setting_card(
        icon_sliders(t.accent, 16.0),
        s.fan_offset > 0,
        &format!("转速偏移 {}%", s.fan_offset),
        "10% 步进叠加 EC 温控曲线",
        row()
            .gap(6.0)
            .child(pill_button("offset-dec", "-10%", false, t, |st| {
                st.step_fan_offset(-10)
            }))
            .child(pill_button("offset-zero", "0%", false, t, |st| {
                st.step_fan_offset(-100)
            }))
            .child(pill_button("offset-inc", "+10%", false, t, |st| {
                st.step_fan_offset(10)
            })),
        t,
    );

    let emergency_card = icon_setting_card(
        icon_shield(
            if s.emergency_cooling_enabled {
                t.accent
            } else {
                t.text_muted
            },
            16.0,
        ),
        s.emergency_cooling_enabled,
        "高温应急熔断",
        "CPU ≥ 94°C 或 GPU ≥ 86°C 自动强冷",
        switch_control(
            "emergency-cooling-switch",
            "高温应急强冷",
            s.emergency_cooling_enabled,
            t,
            |st: &mut AppState| st.toggle_emergency_cooling(),
        ),
        t,
    );

    col()
        .w_full()
        .gap(10.0)
        .child(mode_row)
        .child(turbo_card)
        .child(offset_card)
        .child(fan_offset_curve(s.fan_offset, t))
        .child(emergency_card)
}

fn lighting_view(s: &AppState, t: AppTheme) -> El {
    let power_row = icon_setting_card(
        icon_keyboard(if s.kb.is_powered { t.accent } else { t.text_muted }, 16.0),
        s.kb.is_powered,
        "键盘背光",
        if s.capabilities.supports_rgb_keyboard {
            "整区 RGB 与动态光效"
        } else {
            "单色背光"
        },
        switch_control(
            "kb-power-switch",
            "键盘背光",
            s.kb.is_powered,
            t,
            |st: &mut AppState| st.set_kb_power(!st.kb.is_powered),
        ),
        t,
    );

    let mut brightness_row = row().gap(6.0);
    for lvl in 0..=4u8 {
        let active = s.kb.brightness == lvl;
        let label = match lvl {
            0 => "关",
            1 => "25%",
            2 => "50%",
            3 => "75%",
            _ => "100%",
        };
        brightness_row = brightness_row.child(pill_button(
            match lvl {
                0 => "bright-0",
                1 => "bright-1",
                2 => "bright-2",
                3 => "bright-3",
                _ => "bright-4",
            },
            label,
            active,
            t,
            move |st| st.set_kb_brightness(lvl),
        ));
    }

    let brightness_card = icon_setting_card(
        icon_sun(t.accent, 16.0),
        s.kb.brightness > 0,
        "背光亮度",
        "四档亮度",
        brightness_row,
        t,
    );

    let mut content = col()
        .w_full()
        .gap(10.0)
        .child(keyboard_preview(
            s.kb.is_powered,
            s.kb.brightness,
            s.live_left,
            s.live_mid,
            s.live_right,
            t,
        ))
        .child(power_row)
        .child(brightness_card);

    if s.capabilities.supports_rgb_keyboard {
        let mut effects = row().gap(6.0);
        for mode in RgbEffectMode::UI_MODES {
            let active = s.kb.mode == mode;
            effects = effects.child(pill_button(
                match mode {
                    RgbEffectMode::Static => "fx-static",
                    RgbEffectMode::Breath => "fx-breath",
                    RgbEffectMode::Cycle => "fx-cycle",
                    RgbEffectMode::Wave => "fx-wave",
                    RgbEffectMode::Flash => "fx-flash",
                    _ => "fx-other",
                },
                mode.label(),
                active,
                t,
                move |st| st.set_kb_effect(mode),
            ));
        }

        let preset_rows: [[(&str, RgbColor); 8]; 2] = [
            [
                ("color-red", RgbColor::new(255, 24, 24)),
                ("color-coral", RgbColor::new(255, 72, 48)),
                ("color-orange", RgbColor::new(255, 128, 0)),
                ("color-amber", RgbColor::AMBER),
                ("color-yellow", RgbColor::new(255, 235, 30)),
                ("color-lime", RgbColor::new(140, 255, 40)),
                ("color-green", RgbColor::GREEN),
                ("color-mint", RgbColor::new(0, 255, 175)),
            ],
            [
                ("color-cyan", RgbColor::CYAN),
                ("color-sky", RgbColor::new(40, 160, 255)),
                ("color-blue", RgbColor::BLUE),
                ("color-indigo", RgbColor::new(96, 56, 255)),
                ("color-purple", RgbColor::PURPLE),
                ("color-magenta", RgbColor::new(255, 48, 192)),
                ("color-pink", RgbColor::new(255, 110, 170)),
                ("color-white", RgbColor::WHITE),
            ],
        ];
        let mut color_grid = col().gap(7.0);
        for row_items in preset_rows {
            let mut color_row = row().gap(8.0).align_y(Align::Center);
            for (key, c) in row_items {
                let selected = s.kb.left_color == c;
                let swatch = Color {
                    r: f32::from(c.r) / 255.0,
                    g: f32::from(c.g) / 255.0,
                    b: f32::from(c.b) / 255.0,
                    a: 1.0,
                };
                color_row = color_row.child(
                    el().key(key)
                        .role("button")
                        .label(key)
                        .focusable(true)
                        .size(
                            if selected { 24.0 } else { 20.0 },
                            if selected { 24.0 } else { 20.0 },
                        )
                        .radius(12.0)
                        .fill(swatch)
                        .border(
                            if selected { 2.5 } else { 1.0 },
                            if selected { t.text } else { t.border },
                        )
                        .motion(motion::SNAPPY)
                        .on_press(move |st: &mut AppState| st.set_kb_color(c)),
                );
            }
            color_grid = color_grid.child(color_row);
        }

        let cur = s.kb.left_color;
        let cur_hex = format!("#{:02X}{:02X}{:02X}", cur.r, cur.g, cur.b);
        let cur_swatch = Color {
            r: f32::from(cur.r) / 255.0,
            g: f32::from(cur.g) / 255.0,
            b: f32::from(cur.b) / 255.0,
            a: 1.0,
        };

        let make_rgb_slider = |key: &'static str,
                               ch_label: &'static str,
                               val: u8,
                               tint: Color,
                               channel: u8| {
            const SLIDER_W: f32 = 160.0;
            const KNOB_SZ: f32 = 14.0;
            let ratio = (f32::from(val) / 255.0).clamp(0.0, 1.0);
            let knob_x = ratio * (SLIDER_W - KNOB_SZ);
            row()
                .w_full()
                .gap(8.0)
                .align_y(Align::Center)
                .child(
                    text(ch_label)
                        .font(FONT_MONO_VAL)
                        .color(tint),
                )
                .child(
                    el().key(key)
                        .size(SLIDER_W, 18.0)
                        .on_drag(move |st: &mut AppState, d: &mut Drag, _tx| {
                            let span = (d.w - KNOB_SZ).max(1.0);
                            let apply = |st: &mut AppState, ratio: f32| {
                                let v = (ratio.clamp(0.0, 1.0) * 255.0).round() as u8;
                                let mut next = st.kb.left_color;
                                match channel {
                                    0 => next.r = v,
                                    1 => next.g = v,
                                    _ => next.b = v,
                                }
                                st.set_kb_color(next);
                            };
                            match d.phase {
                                Phase::Down => {
                                    let cur_c = st.kb.left_color;
                                    let cur_v = match channel {
                                        0 => cur_c.r,
                                        1 => cur_c.g,
                                        _ => cur_c.b,
                                    };
                                    d.data = f32::from(cur_v) / 255.0;
                                }
                                Phase::Move => {
                                    apply(st, d.data + d.dx / span);
                                }
                                Phase::Up => {
                                    if d.cancelled() {
                                        apply(st, d.data);
                                    } else {
                                        apply(st, d.data + d.dx / span);
                                    }
                                }
                            }
                        })
                        .child(
                            el().absolute(0.0, 6.0)
                                .size(SLIDER_W, 6.0)
                                .radius(3.0)
                                .fill(t.surface_alt)
                                .border(1.0, t.border),
                        )
                        .child(
                            el().absolute(0.0, 6.0)
                                .size((knob_x + KNOB_SZ * 0.5).max(6.0), 6.0)
                                .radius(3.0)
                                .fill(tint),
                        )
                        .child(
                            el().absolute(knob_x, 2.0)
                                .size(KNOB_SZ, KNOB_SZ)
                                .radius(KNOB_SZ * 0.5)
                                .fill(Color::WHITE)
                                .border(1.5, tint),
                        ),
                )
                .child(
                    el().w(28.0)
                        .child(text(format!("{val}")).font(FONT_MONO_VAL).color(t.text_muted)),
                )
        };

        let make_step_btn = |key: &'static str, sym: &'static str, delta: i8| {
            el().key(key)
                .role("button")
                .label(sym)
                .focusable(true)
                .size(26.0, 26.0)
                .radius(7.0)
                .center()
                .hover(t.hover_tint)
                .motion(motion::SNAPPY)
                .on_press(move |st: &mut AppState| st.step_kb_speed(delta))
                .child(text(sym).font(FONT_CARD_TITLE).color(t.text_muted))
        };

        let speed_stepper = col()
            .gap(3.0)
            .center()
            .child(text("速率").font(FONT_CAPTION).color(t.text_muted))
            .child(
                row()
                    .h(28.0)
                    .padding(1.0)
                    .radius(9.0)
                    .fill(t.surface_alt)
                    .border(1.0, t.border)
                    .align_y(Align::Center)
                    .child(make_step_btn("fx-speed-dec", "-", -1))
                    .child(el().size(1.0, 14.0).fill(t.border))
                    .child(
                        el().w(26.0)
                            .h(26.0)
                            .center()
                            .child(text(format!("{}", s.kb.speed)).font(FONT_MONO_VAL).color(t.text)),
                    )
                    .child(el().size(1.0, 14.0).fill(t.border))
                    .child(make_step_btn("fx-speed-inc", "+", 1)),
            );

        let color_card = glass_card(t)
            .padding(14.0)
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .gap(10.0)
                    .align_y(Align::Center)
                    .child(
                        el().size(34.0, 34.0)
                            .radius(10.0)
                            .fill(t.accent_soft)
                            .border(1.0, t.accent.alpha(0.35))
                            .center()
                            .child(icon_palette(t.accent, 16.0)),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(text("色彩与速率").font(FONT_CARD_TITLE).color(t.text))
                            .child(text("16 色预设 + 自定义 RGB").font(FONT_CAPTION).color(t.text_muted)),
                    )
                    .child(color_grid)
                    .child(speed_stepper),
            )
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                row()
                    .w_full()
                    .gap(14.0)
                    .align_y(Align::Center)
                    .child(
                        row()
                            .gap(8.0)
                            .align_y(Align::Center)
                            .child(
                                el().size(22.0, 22.0)
                                    .radius(6.0)
                                    .fill(cur_swatch)
                                    .border(1.0, t.border),
                            )
                            .child(text(cur_hex).font(FONT_MONO_VAL).color(t.text)),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .gap(4.0)
                            .child(make_rgb_slider(
                                "kb-rgb-r",
                                "R",
                                cur.r,
                                Color { r: 0.94, g: 0.30, b: 0.30, a: 1.0 },
                                0,
                            ))
                            .child(make_rgb_slider(
                                "kb-rgb-g",
                                "G",
                                cur.g,
                                Color { r: 0.18, g: 0.80, b: 0.44, a: 1.0 },
                                1,
                            ))
                            .child(make_rgb_slider(
                                "kb-rgb-b",
                                "B",
                                cur.b,
                                Color { r: 0.24, g: 0.56, b: 0.96, a: 1.0 },
                                2,
                            )),
                    ),
            );

        content = content
            .child(icon_setting_card(
                icon_bolt(t.accent, 16.0),
                s.kb.mode != RgbEffectMode::Static,
                "灯效模式",
                "静态 / 动态",
                effects,
                t,
            ))
            .child(color_card);
    }

    let mut sleep_row = row().gap(6.0);
    for (key, label, secs) in [
        ("kb-sleep-0", "常亮", 0),
        ("kb-sleep-30", "30s", 30),
        ("kb-sleep-60", "1m", 60),
        ("kb-sleep-180", "3m", 180),
        ("kb-sleep-300", "5m", 300),
    ] {
        sleep_row = sleep_row.child(pill_button(
            key,
            label,
            s.kb.sleep_timeout_seconds == secs,
            t,
            move |st| st.set_kb_sleep_timeout(secs),
        ));
    }
    content = content.child(icon_setting_card(
        icon_quiet(
            if s.kb.sleep_timeout_seconds > 0 {
                t.accent
            } else {
                t.text_muted
            },
            16.0,
        ),
        s.kb.sleep_timeout_seconds > 0,
        "背光自动休眠",
        "无操作自动熄灭",
        sleep_row,
        t,
    ));

    content
}

fn devices_view(s: &AppState, t: AppTheme) -> El {
    let mut device_card = glass_card(t).padding(10.0).gap(7.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(
                    icon_touchpad(
                        if s.touchpad_enabled {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.touchpad_enabled,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("精确触控板").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(if s.touchpad_enabled { "已启用" } else { "已禁用" })
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(switch_control(
                    "touchpad-switch",
                    "精确触控板",
                    s.touchpad_enabled,
                    t,
                    |st: &mut AppState| st.toggle_touchpad(),
                )),
        );

    if s.kb_hw.fn_lock_supported || s.kb_hw.win_disable_supported || s.kb_hw.win_fn_swap_supported
    {
        let mut hw_keys = row().gap(6.0);
        if s.kb_hw.fn_lock_supported {
            hw_keys = hw_keys.child(pill_button(
                "kb-fn-lock",
                "Fn 锁定",
                s.kb_hw.fn_lock,
                t,
                |st| st.toggle_fn_lock(),
            ));
        }
        if s.kb_hw.win_disable_supported {
            hw_keys = hw_keys.child(pill_button(
                "kb-win-disable",
                "禁用 Win 键",
                s.kb_hw.win_disabled,
                t,
                |st| st.toggle_win_disable(),
            ));
        }
        if s.kb_hw.win_fn_swap_supported {
            hw_keys = hw_keys.child(pill_button(
                "kb-win-fn-swap",
                "Win / Fn 互换",
                s.kb_hw.win_fn_swapped,
                t,
                |st| st.toggle_win_fn_swap(),
            ));
        }
        let any_kb_hw = s.kb_hw.fn_lock || s.kb_hw.win_disabled || s.kb_hw.win_fn_swapped;
        device_card = device_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .align_y(Align::Center)
                    .child(icon_badge(
                        icon_lock(if any_kb_hw { t.accent } else { t.text_muted }, 16.0),
                        any_kb_hw,
                        t,
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(text("键盘硬件开关").font(FONT_CARD_TITLE).color(t.text))
                            .child(text("EC 快捷键锁").font(FONT_CAPTION).color(t.text_muted)),
                    )
                    .child(hw_keys),
            );
    }

    if s.battery_limit.supported {
        let mut bat_presets = row().gap(5.0).align_y(Align::Center);
        if s.battery_limit.enabled {
            bat_presets = bat_presets
                .child(pill_button("bat-start-dec", "起充-", false, t, |st| {
                    st.adjust_battery_start_pct(-10);
                }))
                .child(pill_button("bat-start-inc", "起充+", false, t, |st| {
                    st.adjust_battery_start_pct(10);
                }));
        }
        bat_presets = bat_presets
            .child(pill_button(
                "bat-limit-off",
                "100%",
                !s.battery_limit.enabled,
                t,
                |st| st.set_battery_limit_preset(false, 95, 100),
            ))
            .child(pill_button(
                "bat-limit-80",
                "80%",
                s.battery_limit.enabled && s.battery_limit.stop_pct == 80,
                t,
                |st| st.set_battery_limit_preset(true, 60, 80),
            ))
            .child(pill_button(
                "bat-limit-90",
                "90%",
                s.battery_limit.enabled && s.battery_limit.stop_pct == 90,
                t,
                |st| st.set_battery_limit_preset(true, 70, 90),
            ));
        device_card = device_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .align_y(Align::Center)
                    .child(icon_badge(
                        icon_battery(
                            if s.battery_limit.enabled {
                                t.accent
                            } else {
                                t.text_muted
                            },
                            16.0,
                        ),
                        s.battery_limit.enabled,
                        t,
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(text("电池养护").font(FONT_CARD_TITLE).color(t.text))
                            .child(
                                text(if s.battery_limit.enabled {
                                    format!(
                                        "低于 {}% 起充 · 充至 {}% 停止",
                                        s.battery_limit.start_pct, s.battery_limit.stop_pct
                                    )
                                } else {
                                    "允许充满 100%".to_string()
                                })
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                            ),
                    )
                    .child(bat_presets),
            );
    }

    if s.gpu_mux.supported_mask != 0 {
        let mut mux_row = row().gap(6.0);
        for (bit, key, mode) in [
            (0, "mux-igpu", GpuMuxMode::IntegratedOnly),
            (1, "mux-dgpu", GpuMuxMode::DiscreteOnly),
            (2, "mux-hybrid", GpuMuxMode::MsHybrid),
            (3, "mux-dynamic", GpuMuxMode::Dynamic),
        ] {
            if (s.gpu_mux.supported_mask >> bit) & 1 != 0 {
                mux_row = mux_row.child(pill_button(
                    key,
                    mode.label(),
                    s.gpu_mux.current == Some(mode),
                    t,
                    move |st| st.set_gpu_mux(mode),
                ));
            }
        }
        device_card = device_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .align_y(Align::Center)
                    .child(icon_badge(icon_chip(t.accent, 16.0), true, t))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(text("显卡输出 (MUX)").font(FONT_CARD_TITLE).color(t.text))
                            .child(text("切换后重启生效").font(FONT_CAPTION).color(t.text_muted)),
                    )
                    .child(mux_row),
            );
    }

    // Display Refresh Rate row
    let mut hz_row = row().gap(5.0);
    for (idx, &hz) in s.available_refresh_rates.iter().take(4).enumerate() {
        let key: &'static str = match idx {
            0 => "hz-opt-0",
            1 => "hz-opt-1",
            2 => "hz-opt-2",
            _ => "hz-opt-3",
        };
        hz_row = hz_row.child(pill_button(
            key,
            &format!("{hz}Hz"),
            s.refresh_hz == hz,
            t,
            move |st| st.set_display_refresh_rate(hz),
        ));
    }
    device_card = device_card
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(icon_devices(t.accent, 16.0), true, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("屏幕刷新率").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(format!("当前 {} Hz", s.refresh_hz))
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(hz_row),
        );

    // Blue Light Filter row
    let bl_row = row()
        .gap(5.0)
        .child(pill_button(
            "bl-off",
            "关闭",
            s.blue_light_level == 0,
            t,
            |st| st.set_blue_light(0),
        ))
        .child(pill_button(
            "bl-low",
            "轻度",
            s.blue_light_level == 1,
            t,
            |st| st.set_blue_light(1),
        ))
        .child(pill_button(
            "bl-mid",
            "中度",
            s.blue_light_level == 2,
            t,
            |st| st.set_blue_light(2),
        ))
        .child(pill_button(
            "bl-high",
            "高度",
            s.blue_light_level == 3,
            t,
            |st| st.set_blue_light(3),
        ));
    device_card = device_card
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(
                    icon_sun(
                        if s.blue_light_level > 0 {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.blue_light_level > 0,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("护眼蓝光滤镜").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(if s.blue_light_level > 0 {
                                "已减弱屏幕蓝光"
                            } else {
                                "标准色温"
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(bl_row),
        );

    let cap_card = glass_card(t).padding(10.0).gap(8.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .align_y(Align::Center)
                .child(text("硬件能力矩阵").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(6.0)
                        .align_y(Align::Center)
                        .child(
                            row()
                                .padding(4.0)
                                .radius(6.0)
                                .fill(t.surface_alt)
                                .border(1.0, t.border)
                                .child(
                                    text(s.diagnostics.machine_label())
                                        .font(FONT_CAPTION)
                                        .color(t.text_muted),
                                ),
                        )
                        .child(
                            row()
                                .padding(4.0)
                                .radius(6.0)
                                .fill(t.surface_alt)
                                .border(1.0, t.border)
                                .child(
                                    text(format!("KB 0x{:02X}", s.capabilities.keyboard_type))
                                        .font(FONT_MONO_VAL)
                                        .color(t.text_muted),
                                ),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(cap_chip(
                    icon_sun(
                        if s.capabilities.has_keyboard_backlight {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        13.0,
                    ),
                    "背光",
                    s.capabilities.has_keyboard_backlight,
                    t,
                ))
                .child(cap_chip(
                    icon_palette(
                        if s.capabilities.supports_rgb_keyboard {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        13.0,
                    ),
                    "RGB",
                    s.capabilities.supports_rgb_keyboard,
                    t,
                ))
                .child(cap_chip(
                    icon_fan(
                        if s.capabilities.supports_fan_control {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        13.0,
                    ),
                    "风扇",
                    s.capabilities.supports_fan_control,
                    t,
                ))
                .child(cap_chip(
                    icon_sliders(
                        if s.capabilities.supports_fan_offset {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        13.0,
                    ),
                    "偏移",
                    s.capabilities.supports_fan_offset,
                    t,
                )),
        )
        .child(
            row()
                .w_full()
                .padding(7.0)
                .gap(8.0)
                .radius(9.0)
                .fill(t.surface_alt)
                .border(1.0, t.border)
                .align_y(Align::Center)
                .child(el().size(6.0, 6.0).radius(3.0).fill(if s.is_live_hardware {
                    t.success
                } else {
                    t.warning
                }))
                .child(
                    text(s.diagnostics.summary())
                        .font(FONT_CAPTION)
                        .color(if s.is_live_hardware {
                            t.text_muted
                        } else {
                            t.warning
                        }),
                )
                .child(el().grow(1.0))
                .child(
                    text(s.diagnostics.transport.badge_label())
                        .font(FONT_MONO_VAL)
                        .color(if s.is_live_hardware {
                            t.accent
                        } else {
                            t.warning
                        }),
                ),
        );

    col()
        .w_full()
        .gap(10.0)
        .child(device_card)
        .child(cap_card)
}

fn settings_view(s: &AppState, t: AppTheme) -> El {
    let mut accent_row = row().gap(8.0).align_y(Align::Center);
    for (idx, pal) in ACCENTS.iter().enumerate() {
        let selected = s.accent_idx == idx;
        let swatch = if s.dark { pal.dark } else { pal.light };
        accent_row = accent_row.child(
            el().key(match idx {
                0 => "accent-0",
                1 => "accent-1",
                2 => "accent-2",
                3 => "accent-3",
                4 => "accent-4",
                _ => "accent-5",
            })
            .role("button")
            .label(pal.name)
            .focusable(true)
            .size(
                if selected { 26.0 } else { 22.0 },
                if selected { 26.0 } else { 22.0 },
            )
            .radius(13.0)
            .fill(swatch)
            .border(
                if selected { 2.5 } else { 1.0 },
                if selected { t.text } else { t.border },
            )
            .motion(motion::SNAPPY)
            .on_press(move |st: &mut AppState| {
                st.accent_idx = idx;
                st.persist_config();
            }),
        );
    }

    let appearance_card = glass_card(t).padding(10.0).gap(8.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(icon_palette(t.accent, 16.0), true, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("外观与强调色").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(ACCENTS[s.accent_idx.min(ACCENTS.len() - 1)].name)
                                .font(FONT_CAPTION)
                                .color(t.accent),
                        ),
                )
                .child(accent_row),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child({
            const TH_PAD: f32 = 3.0;
            const TH_W: f32 = 67.0;
            const TH_GAP: f32 = 4.0;
            const TH_STEP: f32 = TH_W + TH_GAP;
            const TH_TRACK_W: f32 = TH_PAD * 2.0 + TH_W * 2.0 + TH_GAP;

            let th_dragging = s.theme_drag_x.is_some();
            let base_x = s.theme_drag_x.unwrap_or_else(|| {
                TH_PAD + if s.dark { TH_STEP } else { 0.0 }
            });
            let sl_x = if th_dragging { base_x - 3.0 } else { base_x };
            let sl_y = if th_dragging { 2.0 } else { 3.0 };
            let sl_w = if th_dragging { TH_W + 6.0 } else { TH_W };
            let sl_h = if th_dragging { 28.0 } else { 26.0 };

            let sun_tint = Color { r: 0.96, g: 0.62, b: 0.12, a: 1.0 };
            let moon_tint = Color { r: 0.46, g: 0.62, b: 1.0, a: 1.0 };
            let active_tint = if s.dark { moon_tint } else { sun_tint };

            let (sl_top, sl_bot) = if s.dark {
                (
                    moon_tint.alpha(if th_dragging { 0.40 } else { 0.28 }),
                    moon_tint.alpha(if th_dragging { 0.18 } else { 0.11 }),
                )
            } else {
                (
                    Color::WHITE.alpha(if th_dragging { 0.96 } else { 0.90 }),
                    sun_tint.alpha(if th_dragging { 0.26 } else { 0.16 }),
                )
            };

            let th_slider = el()
                .key("theme-slider")
                .absolute(sl_x, sl_y)
                .size(sl_w, sl_h)
                .radius(if th_dragging { 10.0 } else { 9.0 })
                .backdrop_blur(12.0)
                .gradient(sl_top, sl_bot)
                .border(
                    1.0,
                    if th_dragging {
                        active_tint.alpha(0.85)
                    } else if s.dark {
                        moon_tint.alpha(0.48)
                    } else {
                        t.specular_border
                    },
                )
                .shadow(
                    0.0,
                    if th_dragging { 12.0 } else { 6.0 },
                    active_tint.alpha(if th_dragging { 0.42 } else { 0.24 }),
                )
                .motion(if th_dragging {
                    Spring::from_motion(0.06, 0.0)
                } else {
                    Spring::from_motion(0.42, 0.20)
                })
                .child(
                    el().absolute(8.0, 1.0)
                        .size(sl_w - 16.0, 1.5)
                        .radius(1.0)
                        .fill(Color::WHITE.alpha(if s.dark { 0.45 } else { 0.85 })),
                );

            let make_th_btn = |is_dark_target: bool, key: &'static str, lbl: &'static str| {
                let idx = if is_dark_target { 1 } else { 0 };
                let selected = s.dark == is_dark_target;
                let fg = if selected { active_tint } else { t.text_muted };
                let ic = if is_dark_target {
                    icon_quiet(fg, 13.5)
                } else {
                    icon_sun(fg, 13.5)
                };
                row()
                    .key(key)
                    .role("button")
                    .label(lbl)
                    .focusable(true)
                    .w(TH_W)
                    .h(26.0)
                    .gap(4.0)
                    .center()
                    .radius(9.0)
                    .hover(t.hover_tint)
                    .motion(Spring::smooth(0.32, 0.0))
                    .on_press_tx(move |st: &mut AppState, tx| {
                        st.dark = is_dark_target;
                        st.theme_drag_x = None;
                        st.persist_config();
                        tx.set_color_scheme(if is_dark_target {
                            ColorScheme::Dark
                        } else {
                            ColorScheme::Light
                        });
                        tx.animated();
                    })
                    .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
                        let max_x = TH_PAD + TH_STEP;
                        let origin_x = TH_PAD + idx as f32 * TH_STEP;
                        match d.phase {
                            Phase::Down => {}
                            Phase::Move => {
                                if d.dx.abs() > 3.0 {
                                    let sx = (origin_x + d.dx).clamp(TH_PAD, max_x);
                                    st.theme_drag_x = Some(sx);
                                    let target_dark = sx >= TH_PAD + TH_STEP * 0.5;
                                    if st.dark != target_dark {
                                        st.dark = target_dark;
                                        tx.set_color_scheme(if target_dark {
                                            ColorScheme::Dark
                                        } else {
                                            ColorScheme::Light
                                        });
                                        tx.animated();
                                    }
                                }
                            }
                            Phase::Up => {
                                if !d.cancelled() && let Some(sx) = st.theme_drag_x {
                                    let target_dark = sx >= TH_PAD + TH_STEP * 0.5;
                                    st.dark = target_dark;
                                    st.persist_config();
                                    tx.set_color_scheme(if target_dark {
                                        ColorScheme::Dark
                                    } else {
                                        ColorScheme::Light
                                    });
                                }
                                st.theme_drag_x = None;
                                tx.animated();
                            }
                        }
                    })
                    .child(ic)
                    .child(
                        text(lbl)
                            .font(if selected { FONT_CARD_TITLE } else { FONT_BODY })
                            .color(if selected { t.text } else { t.text_muted }),
                    )
            };

            let th_track = el()
                .key("theme-slider-track")
                .size(TH_TRACK_W, 32.0)
                .radius(12.0)
                .backdrop_blur(12.0)
                .fill(t.surface_alt)
                .border(1.0, t.specular_border)
                .motion(Spring::smooth(0.42, 0.0))
                .child(th_slider)
                .child(
                    row()
                        .w_full()
                        .h_full()
                        .padding(TH_PAD)
                        .gap(TH_GAP)
                        .align_y(Align::Center)
                        .child(make_th_btn(false, "theme-light", "浅色"))
                        .child(make_th_btn(true, "theme-dark", "深色")),
                );

            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(
                    if s.dark {
                        icon_quiet(moon_tint, 15.0)
                    } else {
                        icon_sun(sun_tint, 15.0)
                    },
                    true,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("主题模式").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(if s.dark {
                                "深色曜石 · 滑动或点击切换"
                            } else {
                                "浅色通透 · 滑动或点击切换"
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(th_track)
        })
        .child(el().w_full().h(1.0).fill(t.border))
        .child({
            const SLIDER_W: f32 = 160.0;
            const KNOB_SZ: f32 = 16.0;
            let ratio = (s.glass_transparency / 0.90).clamp(0.0, 1.0);
            let knob_x = ratio * (SLIDER_W - KNOB_SZ);
            let pct_label = format!("{:.0}%", s.glass_transparency * 100.0);

            row()
                .w_full()
                .gap(10.0)
                .align_y(Align::Center)
                .child(text("背景通透度").font(FONT_BODY).color(t.text))
                .child(text(pct_label).font(FONT_MONO_VAL).color(t.accent))
                .child(el().grow(1.0))
                .child(pill_button("glass-dec", "-", false, t, |st| {
                    st.set_glass_transparency(st.glass_transparency - 0.10, true);
                }))
                .child(
                    el().key("glass-slider")
                        .size(SLIDER_W, 22.0)
                        .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
                            let span = (d.w - KNOB_SZ).max(1.0);
                            match d.phase {
                                Phase::Down => {
                                    d.data = st.glass_transparency;
                                }
                                Phase::Move => {
                                    let next = d.data + (d.dx / span) * 0.90;
                                    st.set_glass_transparency(next, false);
                                }
                                Phase::Up => {
                                    if d.cancelled() {
                                        st.set_glass_transparency(d.data, false);
                                    } else {
                                        let next = d.data + (d.dx / span) * 0.90;
                                        st.set_glass_transparency(next, true);
                                    }
                                    tx.animated();
                                }
                            }
                        })
                        .child(
                            el().absolute(0.0, 8.0)
                                .size(SLIDER_W, 6.0)
                                .radius(3.0)
                                .fill(t.surface_alt)
                                .border(1.0, t.border)
                                .child(
                                    el().size((knob_x + KNOB_SZ * 0.5).clamp(4.0, SLIDER_W), 6.0)
                                        .radius(3.0)
                                        .fill(t.accent.alpha(0.75)),
                                ),
                        )
                        .child(
                            el().absolute(knob_x, 3.0)
                                .size(KNOB_SZ, KNOB_SZ)
                                .radius(KNOB_SZ * 0.5)
                                .fill(Color::WHITE)
                                .border(1.0, t.accent.alpha(0.85))
                                .shadow(0.0, 2.0, t.accent.alpha(0.35)),
                        ),
                )
                .child(pill_button("glass-inc", "+", false, t, |st| {
                    st.set_glass_transparency(st.glass_transparency + 0.10, true);
                }))
        });

    let bg_card = glass_card(t).padding(10.0).gap(8.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(
                    icon_tray(
                        if s.minimize_to_tray {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.minimize_to_tray,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("最小化到托盘").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("关闭窗口时驻留后台")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .align_y(Align::Center)
                        .child(
                            row()
                                .key("quit-app-btn")
                                .role("button")
                                .label("退出程序")
                                .focusable(true)
                                .padding(7.0)
                                .gap(4.0)
                                .align_y(Align::Center)
                                .radius(8.0)
                                .fill(t.danger.alpha(0.12))
                                .border(1.0, t.danger.alpha(0.35))
                                .motion(motion::SNAPPY)
                                .on_press_tx(|_: &mut AppState, tx| tx.quit())
                                .child(icon_power(t.danger, 14.0))
                                .child(text("退出").font(FONT_CAPTION).color(t.danger)),
                        )
                        .child(switch_control(
                            "tray-close-switch",
                            "最小化到托盘",
                            s.minimize_to_tray,
                            t,
                            |st: &mut AppState| {
                                st.minimize_to_tray = !st.minimize_to_tray;
                                st.persist_config();
                            },
                        )),
                ),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .align_y(Align::Center)
                .child(icon_badge(
                    icon_bolt(
                        if s.auto_start {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.auto_start,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("开机自动启动").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("登录时静默驻留托盘")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(switch_control(
                    "autostart-switch",
                    "开机自动启动",
                    s.auto_start,
                    t,
                    |st: &mut AppState| st.toggle_auto_start(),
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .align_y(Align::Center)
                        .child(icon_badge(icon_command(t.accent, 16.0), true, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(text("全局唤起快捷键").font(FONT_CARD_TITLE).color(t.text))
                                .child(
                                    text(if s.recording_hotkey {
                                        "按下任意新键或组合键（再点一次取消）"
                                    } else if !s.hotkey_registered {
                                        "热键已被占用，请更换"
                                    } else {
                                        "切换显示/隐藏；退出后也可拉起"
                                    })
                                    .font(FONT_CAPTION)
                                    .color(if s.recording_hotkey {
                                        t.accent
                                    } else if !s.hotkey_registered {
                                        t.danger
                                    } else {
                                        t.text_muted
                                    }),
                                ),
                        )
                        .child(pill_button(
                            "hotkey-record-btn",
                            &if s.recording_hotkey {
                                "等待按键...".to_string()
                            } else {
                                s.hotkey.display_label()
                            },
                            s.recording_hotkey,
                            t,
                            |st| {
                                if st.recording_hotkey {
                                    st.cancel_hotkey_recording();
                                } else {
                                    st.start_hotkey_recording();
                                }
                            },
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .align_y(Align::Center)
                        .child(text("预设").font(FONT_CAPTION).color(t.text_muted))
                        .child(pill_button(
                            "hotkey-preset-cq",
                            "Ctrl+Q",
                            !s.recording_hotkey
                                && s.hotkey == crate::hotkey::HotkeyBinding::ctrl_q(),
                            t,
                            |st| {
                                st.apply_recorded_hotkey(
                                    crate::hotkey::HotkeyBinding::ctrl_q(),
                                )
                            },
                        ))
                        .child(pill_button(
                            "hotkey-preset-cac",
                            "Ctrl+Alt+C",
                            !s.recording_hotkey
                                && s.hotkey == crate::hotkey::HotkeyBinding::ctrl_alt_c(),
                            t,
                            |st| {
                                st.apply_recorded_hotkey(
                                    crate::hotkey::HotkeyBinding::ctrl_alt_c(),
                                )
                            },
                        ))
                        .child(pill_button(
                            "hotkey-preset-f12",
                            "F12",
                            !s.recording_hotkey
                                && s.hotkey == crate::hotkey::HotkeyBinding::f12(),
                            t,
                            |st| {
                                st.apply_recorded_hotkey(crate::hotkey::HotkeyBinding::f12())
                            },
                        )),
                ),
        );

    let oem_card = icon_setting_card(
        icon_sliders(if s.oem_running { t.warning } else { t.accent }, 16.0),
        s.oem_installed && !s.oem_running,
        "原厂服务 (CCDCHUService)",
        if !s.oem_installed {
            "未安装"
        } else if s.oem_running {
            "运行中（建议挂起）"
        } else {
            "已挂起（本应用独占 EC）"
        },
        pill_button(
            "oem-toggle",
            if s.oem_running { "挂起" } else { "恢复" },
            s.oem_running,
            t,
            |st| st.toggle_oem_service(),
        ),
        t,
    );

    col()
        .w_full()
        .gap(10.0)
        .child(appearance_card)
        .child(bg_card)
        .child(oem_card)
}

fn telemetry_rail(s: &AppState, t: AppTheme) -> El {
    let cpu_tint = if s.telemetry.cpu_temp_c >= 88 {
        t.danger
    } else if s.telemetry.cpu_temp_c >= 75 {
        t.warning
    } else {
        t.accent
    };
    let gpu_text = if s.telemetry.is_gpu_active {
        format!("{}°C", s.telemetry.gpu_temp_c)
    } else {
        "休眠".to_string()
    };
    let gpu_ratio = if s.telemetry.is_gpu_active {
        f32::from(s.telemetry.gpu_temp_c) / 100.0
    } else {
        0.0
    };

    col()
        .w(256.0)
        .h_full()
        .padding(16.0)
        .gap(10.0)
        .backdrop_blur(18.0)
        .gradient(t.glass_top, t.surface)
        .border(1.0, t.border)
        .motion(Spring::smooth(0.42, 0.0))
        .child(
            row()
                .w_full()
                .align_y(Align::Center)
                .child(text("实时硬件遥测").font(FONT_CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    text(s.power_mode.label())
                        .font(FONT_CAPTION)
                        .color(t.accent),
                ),
        )
        .child(
            row()
                .w_full()
                .child(arc_gauge(
                    "CPU",
                    &format!("{}°C", s.telemetry.cpu_temp_c),
                    f32::from(s.telemetry.cpu_temp_c) / 100.0,
                    cpu_tint,
                    t,
                ))
                .child(el().grow(1.0))
                .child(arc_gauge("GPU", &gpu_text, gpu_ratio, t.accent, t)),
        )
        .child(metric_bar(
            "CPU 风扇",
            &format!(
                "{} RPM · {}%",
                s.telemetry.fan1_rpm, s.telemetry.fan1_duty_percent
            ),
            f32::from(s.telemetry.fan1_duty_percent) / 100.0,
            t,
        ))
        .child(metric_bar(
            "GPU 风扇",
            &format!(
                "{} RPM · {}%",
                s.telemetry.fan2_rpm, s.telemetry.fan2_duty_percent
            ),
            f32::from(s.telemetry.fan2_duty_percent) / 100.0,
            t,
        ))
        .child(metric_bar(
            "CPU 利用率",
            &format!("{:.0}%", s.cpu_load),
            (s.cpu_load / 100.0) as f32,
            t,
        ))
        .child(metric_bar(
            "内存占用",
            &format!("{:.1} / {:.0} GB", s.ram_used_gb, s.ram_total_gb),
            (s.ram_percent / 100.0) as f32,
            t,
        ))
        .child(el().grow(1.0))
        .children(s.status_message.as_ref().map(|msg| {
            row()
                .key("status-toast")
                .w_full()
                .min_w(0.0)
                .padding(9.0)
                .radius(11.0)
                .backdrop_blur(12.0)
                .gradient(t.glass_top, t.accent_soft)
                .border(1.0, t.accent.alpha(0.38))
                .shadow(0.0, 6.0, t.accent.alpha(0.16))
                .transition(
                    Transition::offset(0.0, 8.0)
                        .combined(Transition::opacity()),
                )
                .transition_motion(
                    Spring::smooth(0.28, 0.0),
                    Curve::tween(0.14, Easing::EASE_OUT),
                )
                .child(
                    text(msg.clone())
                        .wrap()
                        .font(FONT_CAPTION)
                        .color(t.accent),
                )
        }))
        .child(
            row()
                .w_full()
                .padding(10.0)
                .radius(11.0)
                .fill(t.surface_alt)
                .border(1.0, t.border)
                .align_y(Align::Center)
                .child(text("供电").font(FONT_CAPTION).color(t.text_muted))
                .child(el().grow(1.0))
                .child(
                    text(if s.on_battery {
                        format!(
                            "电池{}",
                            s.battery_percent
                                .map(|p| format!(" {p}%"))
                                .unwrap_or_default()
                        )
                    } else {
                        "AC 电源已连接".to_string()
                    })
                    .font(FONT_MONO_VAL)
                    .color(t.text),
                ),
        )
}

fn glass_card(t: AppTheme) -> El {
    col()
        .w_full()
        .radius(14.0)
        .gradient(t.glass_top, t.glass_bottom)
        .border(1.0, t.specular_border)
        .shadow(
            0.0,
            4.0,
            Color::BLACK.alpha(if t.dark { 0.22 } else { 0.05 }),
        )
        .motion(Spring::smooth(0.42, 0.0))
}

fn icon_badge(icon: El, active: bool, t: AppTheme) -> El {
    el().size(32.0, 32.0)
        .radius(9.0)
        .fill(if active {
            t.accent.alpha(0.15)
        } else {
            t.surface_alt
        })
        .center()
        .child(icon)
}

fn icon_setting_card(
    icon: El,
    active: bool,
    title: &str,
    subtitle: &str,
    trailing: El,
    t: AppTheme,
) -> El {
    row()
        .w_full()
        .padding(11.0)
        .gap(12.0)
        .radius(14.0)
        .gradient(t.glass_top, t.glass_bottom)
        .border(1.0, t.specular_border)
        .shadow(
            0.0,
            4.0,
            Color::BLACK.alpha(if t.dark { 0.22 } else { 0.05 }),
        )
        .motion(Spring::smooth(0.42, 0.0))
        .align_y(Align::Center)
        .child(icon_badge(icon, active, t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(text(title).font(FONT_CARD_TITLE).color(t.text))
                .child(text(subtitle).font(FONT_CAPTION).color(t.text_muted)),
        )
        .child(trailing)
}

fn cap_chip(icon: El, label: &str, supported: bool, t: AppTheme) -> El {
    row()
        .grow(1.0)
        .padding(8.0)
        .gap(6.0)
        .radius(9.0)
        .align_y(Align::Center)
        .fill(if supported {
            t.accent_soft
        } else {
            t.surface_alt
        })
        .border(
            1.0,
            if supported {
                t.accent.alpha(0.35)
            } else {
                t.border
            },
        )
        .child(icon)
        .child(
            text(label)
                .font(FONT_CAPTION)
                .color(if supported { t.accent } else { t.text_muted }),
        )
}

fn metric_bar(label: &str, value: &str, ratio: f32, t: AppTheme) -> El {
    let frac = ratio.clamp(0.0, 1.0);
    col()
        .w_full()
        .gap(5.0)
        .padding(10.0)
        .radius(11.0)
        .fill(t.surface_alt)
        .border(1.0, t.border)
        .child(
            row()
                .w_full()
                .align_y(Align::Center)
                .child(text(label).font(FONT_CAPTION).color(t.text_muted))
                .child(el().grow(1.0))
                .child(text(value).font(FONT_MONO_VAL).color(t.text)),
        )
        .child(
            el().w_full()
                .h(5.0)
                .radius(2.5)
                .fill(t.border)
                .child(
                    el().w_frac(frac)
                        .h_full()
                        .radius(2.5)
                        .fill(t.accent)
                        .motion(motion::CALM),
                ),
        )
}

fn pill_button(
    key: &'static str,
    label: &str,
    active: bool,
    t: AppTheme,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .padding(7.0)
        .radius(9.0)
        .fill(if active { t.accent_soft } else { t.surface_alt })
        .border(1.0, if active { t.accent } else { t.specular_border })
        .hover(t.hover_tint)
        .press_scale(0.95)
        .motion(Spring::from_motion(0.28, 0.14))
        .on_press(on_press)
        .child(
            text(label)
                .font(FONT_CAPTION)
                .color(if active { t.accent } else { t.text }),
        )
}

fn switch_control(
    key: &'static str,
    label: &'static str,
    checked: bool,
    t: AppTheme,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let knob = el()
        .size(18.0, 18.0)
        .radius(9.0)
        .fill(Color::WHITE)
        .shadow(0.0, 2.0, Color::BLACK.alpha(0.22))
        .motion(Spring::from_motion(0.28, 0.18))
        .absolute(if checked { 20.0 } else { 2.0 }, 2.0);
    el().key(key)
        .role("switch")
        .label(label)
        .checked(checked)
        .focusable(true)
        .size(40.0, 22.0)
        .radius(11.0)
        .fill(if checked { t.accent } else { t.surface_alt })
        .border(1.0, if checked { t.accent } else { t.border_strong })
        .hover(t.hover_tint)
        .press_scale(0.94)
        .motion(Spring::from_motion(0.28, 0.15))
        .on_press(on_press)
        .child(knob)
}
