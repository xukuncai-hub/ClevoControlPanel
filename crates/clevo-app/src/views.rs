use crate::icons::{
    brand_badge, icon_anti_dust, icon_battery, icon_bolt, icon_chip, icon_command, icon_devices,
    icon_fan, icon_gauge, icon_info, icon_keyboard, icon_leaf, icon_lock, icon_palette, icon_power,
    icon_quiet, icon_shield, icon_sliders, icon_sparkle, icon_sun, icon_touchpad, icon_tray,
    icon_wind,
};
use crate::state::{AppState, Tab};
use crate::theme::{
    ACCENTS, AppTheme, FONT_BODY, FONT_CAPTION, FONT_CARD_TITLE, FONT_MICRO, FONT_MODE_TITLE,
    FONT_MONO_VAL,
};
use crate::widgets::{
    fan_offset_curve_section, keyboard_preview_deck, mini_ring_gauge, power_cell_indicator,
    rgb_to_linear_color, temp_trend_section, thermal_dial_gauge, turbine_fan_gauge,
};
use clevo_core::{FanMode, GpuMuxMode, PowerMode, RgbColor, RgbEffectMode};
use rune::tok::motion;
use rune::{
    Color, ColorScheme, Curve, Cx, Drag, Easing, El, Phase, ScrollSpec, Spring, Transition, col,
    effect, el, row, text,
};

// Exact spring physics ported from `bilalgursen/liquid-glass` (`engine.ts` / `physics.ts`).
#[inline]
fn spring_drag() -> Spring {
    Spring::from_omega_zeta(40.0, 0.999)
}
#[inline]
fn spring_slide() -> Spring {
    Spring::from_omega_zeta(14.0, 0.75)
}
#[inline]
fn spring_press() -> Spring {
    Spring::from_omega_zeta(16.0, 0.60)
}
#[inline]
fn spring_switch() -> Spring {
    Spring::from_omega_zeta(15.0, 0.70)
}
#[inline]
fn spring_slider() -> Spring {
    Spring::from_omega_zeta(30.0, 1.0)
}

fn thermal_tints(s: &AppState, t: AppTheme) -> (Color, Color, &'static str, &'static str) {
    let cpu_tint = if s.telemetry.cpu_temp_c >= 82 {
        t.danger
    } else if s.telemetry.cpu_temp_c >= 68 {
        t.warning
    } else {
        t.mode_eco
    };
    let gpu_tint = if !s.telemetry.is_gpu_active {
        t.text_muted
    } else if s.telemetry.gpu_temp_c >= 82 {
        t.danger
    } else if s.telemetry.gpu_temp_c >= 68 {
        t.warning
    } else {
        t.mode_eco
    };
    let cpu_status = if s.telemetry.cpu_temp_c >= 82 {
        "高温负载"
    } else if s.telemetry.cpu_temp_c >= 68 {
        "温度偏高"
    } else {
        "温控正常"
    };
    let gpu_status = if !s.telemetry.is_gpu_active {
        "节能休眠"
    } else if s.telemetry.gpu_temp_c >= 82 {
        "高温负载"
    } else if s.telemetry.gpu_temp_c >= 68 {
        "负载升温"
    } else {
        "独显活跃"
    };
    (cpu_tint, gpu_tint, cpu_status, gpu_status)
}

fn power_mode_color(mode: PowerMode, t: AppTheme) -> Color {
    match mode {
        PowerMode::Quiet => t.mode_quiet,
        PowerMode::PowerSaving => t.mode_eco,
        PowerMode::Entertainment => t.mode_balance,
        PowerMode::Performance => t.mode_perf,
    }
}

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
        .scroll_margin(88.0)
        .motion_snaps()
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.14, Easing::EASE_OUT),
            Curve::tween(0.10, Easing::EASE_IN),
        )
        .child(
            col()
                .w_full()
                .px(24.0)
                .pt(10.0)
                .pb(86.0)
                .gap(16.0)
                .child(match s.tab {
                    Tab::Performance => performance_view(s, t),
                    Tab::Cooling => cooling_view(s, t),
                    Tab::Lighting => lighting_view(s, t),
                    Tab::Devices => devices_view(s, t),
                    Tab::Settings => settings_view(s, t),
                }),
        );

    col()
        .key("root")
        .w_full()
        .h_full()
        .gradient(t.bg, t.bg_bottom)
        .motion(Spring::smooth(0.42, 0.0))
        .child(top_navbar(s, t))
        .child(
            col()
                .key("main-pane")
                .grow(1.0)
                .w_full()
                .min_w(0.0)
                .min_h(0.0)
                .child(main_content)
                .children(s.status_message.as_ref().map(|msg| {
                    row()
                        .key("status-toast-layer")
                        .pin(Some(0.0), None, Some(0.0), Some(78.0))
                        .center()
                        .child(
                            row()
                                .key("status-toast")
                                .max_w(480.0)
                                .px(14.0)
                                .py(8.0)
                                .gap(8.0)
                                .center_y()
                                .radius(14.0)
                                .continuous_corners()
                                .gradient(t.glass_top, t.glass_bottom)
                                .border(1.0, t.accent.alpha(0.42))
                                .shadow(
                                    0.0,
                                    10.0,
                                    Color::BLACK.alpha(if t.dark { 0.36 } else { 0.10 }),
                                )
                                .transition(
                                    Transition::offset(0.0, 8.0)
                                        .combined(Transition::opacity()),
                                )
                                .transition_motion(
                                    Spring::smooth(0.26, 0.0),
                                    Curve::tween(0.14, Easing::EASE_OUT),
                                )
                                .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
                                .child(
                                    text(msg.clone())
                                        .wrap()
                                        .font(FONT_CAPTION)
                                        .color(t.text),
                                ),
                        )
                }))
                .child(
                    row()
                        .key("floating-dock-layer")
                        .pin(Some(0.0), None, Some(0.0), Some(14.0))
                        .center()
                        .child(floating_nav_capsule(s, t)),
                ),
        )
}

fn top_navbar(s: &AppState, t: AppTheme) -> El {
    let badge_color = if s.is_live_hardware {
        t.success
    } else {
        t.warning
    };
    let badge_label = s.diagnostics.transport.badge_label();
    let (cpu_tint, gpu_tint, _, _) = thermal_tints(s, t);
    let gpu_short = if s.telemetry.is_gpu_active {
        format!("GPU {}°", s.telemetry.gpu_temp_c)
    } else {
        "GPU 休眠".to_string()
    };
    let mode_tint = power_mode_color(s.power_mode, t);

    let left_brand = row()
        .gap(8.0)
        .center_y()
        .child(brand_badge(20.0))
        .child(text("Clevo Control").font(FONT_CARD_TITLE).color(t.text))
        .child(
            row()
                .h(22.0)
                .px(8.0)
                .gap(5.0)
                .radius(11.0)
                .fill(t.surface_elevated)
                .border(1.0, t.border)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(badge_color))
                .child(text(badge_label).font(FONT_CAPTION).color(t.text_muted)),
        );

    let on_overview = s.tab == Tab::Performance;
    let mini_telemetry_pill = row()
        .key("topbar-telemetry-pill")
        .role("button")
        .label("实时硬件概览")
        .focusable(true)
        .no_window_drag()
        .h(26.0)
        .px(11.0)
        .gap(8.0)
        .radius(13.0)
        .fill(t.surface_elevated)
        .border(
            1.0,
            if on_overview {
                t.accent.alpha(0.36)
            } else {
                t.border
            },
        )
        .hover(t.hover_tint)
        .press_scale(0.96)
        .motion(spring_press())
        .center_y()
        .on_press_tx(|st: &mut AppState, tx| {
            st.select_tab(Tab::Performance);
            st.nav_drag_x = None;
            tx.animated();
        })
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(cpu_tint))
                .child(
                    text(format!("CPU {}°", s.telemetry.cpu_temp_c))
                        .font(FONT_MONO_VAL)
                        .color(t.text),
                ),
        )
        .child(el().size(1.0, 11.0).fill(t.border))
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(gpu_tint))
                .child(text(gpu_short).font(FONT_MONO_VAL).color(t.text)),
        )
        .child(el().size(1.0, 11.0).fill(t.border))
        .child(
            text(s.power_mode.label())
                .font(FONT_MICRO)
                .color(mode_tint),
        );

    row()
        .w_full()
        .h(44.0)
        .px(18.0)
        .center_y()
        .motion(Spring::smooth(0.42, 0.0))
        .window_drag()
        .child(el().w(6.0))
        .child(left_brand)
        .child(el().grow(1.0).h_full().window_drag())
        .child(mini_telemetry_pill)
        .child(el().w(12.0).h_full().window_drag())
        // Reserve space for Windows 11 native caption buttons (- [] x)
        .child(el().w(136.0).h_full().window_drag())
}

fn floating_nav_capsule(s: &AppState, t: AppTheme) -> El {
    const TAB_W: f32 = 68.0;
    const TAB_GAP: f32 = 4.0;
    const PAD: f32 = 5.0;
    const TRACK_H: f32 = 54.0;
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
    let slider_y = if dragging { 0.0 } else { 5.0 };
    let slider_w = if dragging { TAB_W + 8.0 } else { TAB_W };
    let slider_h = if dragging { 54.0 } else { 44.0 };
    let nav_progress = ((base_slider_x - PAD) / (4.0 * STEP)).clamp(0.0, 1.0);

    let nav_shell = effect(crate::glass_fx::MARK_NAV_SHELL)
        .key("nav-shell")
        .paint_order(0)
        .effect_backdrop(true)
        .effect_bleed(22.0)
        .effect_data([0.0, nav_progress, 0.0, 0.0])
        .absolute(0.0, 0.0)
        .size(track_w, TRACK_H)
        .radius(TRACK_H * 0.5);

    let slider = effect(crate::glass_fx::MARK_NAV_LENS)
        .key("nav-slider")
        .paint_order(if dragging { 3 } else { 1 })
        .effect_backdrop(true)
        .effect_bleed(26.0)
        .effect_data([if dragging { 1.0 } else { 0.0 }, nav_progress, 0.0, 0.0])
        .absolute(slider_x, slider_y)
        .size(slider_w, slider_h)
        .radius(slider_h * 0.5)
        .animated_changes()
        .motion(if dragging {
            spring_drag()
        } else {
            spring_slide()
        });

    let mut labels_row = row()
        .key("nav-labels")
        .paint_order(2)
        .w_full()
        .h_full()
        .padding(PAD)
        .gap(TAB_GAP)
        .center_y();

    for (tab_idx, tab) in Tab::ALL.into_iter().enumerate() {
        let active = s.tab == tab;
        let fg = if active { t.accent } else { t.text_muted };
        let (short_label, icon) = match tab {
            Tab::Performance => ("概览", icon_gauge(fg, 17.0)),
            Tab::Cooling => ("散热", icon_fan(fg, 17.0)),
            Tab::Lighting => ("灯效", icon_sparkle(fg, 17.0)),
            Tab::Devices => ("设备", icon_devices(fg, 17.0)),
            Tab::Settings => ("设置", icon_sliders(fg, 17.0)),
        };
        labels_row = labels_row.child(
            col()
                .key(tab.key())
                .role("button")
                .label(tab.label())
                .focusable(true)
                .w(TAB_W)
                .h(44.0)
                .gap(2.0)
                .center()
                .radius(22.0)
                .hover(t.hover_tint)
                .press_scale(0.95)
                .motion(spring_press())
                .on_press_tx(move |st: &mut AppState, tx| {
                    st.select_tab(tab);
                    st.nav_drag_x = None;
                    tx.animated();
                })
                .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
                    let max_x = PAD + 4.0 * STEP;
                    let base_x = PAD + tab_idx as f32 * STEP;
                    match d.phase {
                        Phase::Down => {}
                        Phase::Move => {
                            if d.dx.abs() > 5.0 {
                                let sx = (base_x + d.dx).clamp(PAD - 4.0, max_x + 4.0);
                                st.nav_drag_x = Some(sx);
                                let idx = ((sx - PAD + STEP * 0.5) / STEP)
                                    .floor()
                                    .clamp(0.0, 4.0) as usize;
                                let next_tab = Tab::ALL[idx];
                                if st.tab != next_tab {
                                    st.tab = next_tab;
                                }
                            }
                        }
                        Phase::Up => {
                            if !d.cancelled()
                                && let Some(sx) = st.nav_drag_x
                            {
                                let idx = ((sx - PAD + STEP * 0.5) / STEP)
                                    .floor()
                                    .clamp(0.0, 4.0) as usize;
                                st.select_tab(Tab::ALL[idx]);
                            }
                            st.nav_drag_x = None;
                            tx.animated();
                        }
                    }
                })
                .child(
                    el().scale(if active { 1.06 } else { 1.0 })
                        .motion(spring_press())
                        .child(icon),
                )
                .child(
                    text(short_label)
                        .font(FONT_MICRO)
                        .color(if active { t.text } else { t.text_muted }),
                ),
        );
    }

    el().key("nav-track")
        .size(track_w, TRACK_H)
        .radius(TRACK_H * 0.5)
        .continuous_corners()
        .border_gradient(
            1.0,
            Color::WHITE.alpha(if t.dark { 0.14 } else { 0.55 }),
            Color::WHITE.alpha(if t.dark { 0.04 } else { 0.22 }),
        )
        .shadow(
            0.0,
            14.0,
            Color::BLACK.alpha(if t.dark { 0.48 } else { 0.10 }),
        )
        .motion(Spring::smooth(0.42, 0.0))
        .child(nav_shell)
        .child(slider)
        .child(labels_row)
}

#[derive(Clone, Copy)]
struct ModeSlot<M: Copy> {
    mode: M,
    key: &'static str,
    label: &'static str,
    tint_id: f32,
    tint_color: Color,
    icon_fn: fn(Color, f32) -> El,
}

/// Sleek 44px full-pill (`radius = 22.0`) Liquid Glass segmented bar with smooth drag-to-slide
/// and crystal-droplet lens swell over passing labels (`MARK_MODE_LENS`).
#[allow(clippy::too_many_arguments)]
fn segmented_mode_bar<M: Copy + PartialEq + 'static>(
    bar_key: &'static str,
    layer_key: &'static str,
    spacer_key: &'static str,
    lens_key: &'static str,
    modes: [ModeSlot<M>; 4],
    current: M,
    drag_frac: Option<f32>,
    t: AppTheme,
    get_drag: fn(&AppState) -> Option<f32>,
    set_drag: fn(&mut AppState, Option<f32>),
    set_mode: fn(&mut AppState, M),
    get_mode: fn(&AppState) -> M,
) -> El {
    const BAR_W: f32 = 368.0;
    const BAR_H: f32 = 44.0;

    let active_idx = modes
        .iter()
        .position(|slot| slot.mode == current)
        .unwrap_or(0);
    let dragging = drag_frac.is_some();
    let offset_frac = drag_frac.unwrap_or_else(|| active_idx as f32 * 0.25);
    let progress = (offset_frac / 0.75).clamp(0.0, 1.0);
    let live_idx = ((offset_frac + 0.125) / 0.25).floor().clamp(0.0, 3.0) as usize;
    let active_tint_id = modes[live_idx].tint_id;

    let lens_w_frac = if dragging { 0.27 } else { 0.25 };
    let spacer_frac = if dragging {
        (offset_frac - 0.01).clamp(0.0, 1.0 - lens_w_frac)
    } else {
        offset_frac
    };

    let mode_lens_layer = row()
        .key(layer_key)
        .paint_order(if dragging { 3 } else { 1 })
        .absolute(0.0, if dragging { -1.0 } else { 4.0 })
        .w_full()
        .h(if dragging { 46.0 } else { 36.0 })
        .px(4.0)
        .animated_changes()
        .motion(if dragging {
            spring_press()
        } else {
            spring_slide()
        })
        .child(
            el().key(spacer_key)
                .w_frac(spacer_frac)
                .h_full()
                .animated_changes()
                .motion(if dragging {
                    spring_drag()
                } else {
                    spring_slide()
                }),
        )
        .child(
            el().w_frac(lens_w_frac).h_full().child(
                effect(crate::glass_fx::MARK_MODE_LENS)
                    .key(lens_key)
                    .effect_backdrop(true)
                    .effect_bleed(22.0)
                    .effect_data([
                        if dragging { 1.0 } else { 0.0 },
                        progress,
                        active_tint_id,
                        0.0,
                    ])
                    .w_full()
                    .h_full()
                    .radius(if dragging { 23.0 } else { 18.0 })
                    .animated_changes()
                    .motion(if dragging {
                        spring_press()
                    } else {
                        spring_slide()
                    }),
            ),
        );

    let mut buttons_row = row()
        .paint_order(2)
        .w_full()
        .h_full()
        .padding(4.0)
        .center_y();

    for (btn_idx, slot) in modes.into_iter().enumerate() {
        let active = current == slot.mode;
        let icon_color = if active {
            slot.tint_color
        } else {
            t.text_muted
        };
        let icon_el = (slot.icon_fn)(icon_color, 14.5);

        buttons_row = buttons_row.child(
            row()
                .key(slot.key)
                .role("button")
                .label(slot.label)
                .focusable(true)
                .w_frac(0.25)
                .h_full()
                .gap(6.0)
                .center()
                .radius(18.0)
                .hover(t.hover_tint)
                .press_scale(0.96)
                .motion(spring_press())
                .on_press_tx(move |st: &mut AppState, tx| {
                    set_drag(st, None);
                    set_mode(st, slot.mode);
                    tx.animated();
                })
                .on_drag(move |st: &mut AppState, d: &mut Drag, tx| match d.phase {
                    Phase::Down => {}
                    Phase::Move => {
                        if d.dx.abs() > 4.0 {
                            let slot_w = d.w.max(1.0);
                            let frac = (btn_idx as f32 * 0.25 + (d.dx / slot_w) * 0.25)
                                .clamp(0.0, 0.75);
                            set_drag(st, Some(frac));
                            let idx = ((frac + 0.125) / 0.25).floor().clamp(0.0, 3.0) as usize;
                            let target = modes[idx].mode;
                            if get_mode(st) != target {
                                set_mode(st, target);
                            }
                        }
                    }
                    Phase::Up => {
                        if !d.cancelled()
                            && let Some(frac) = get_drag(st)
                        {
                            let idx = ((frac + 0.125) / 0.25).floor().clamp(0.0, 3.0) as usize;
                            let target = modes[idx].mode;
                            if get_mode(st) != target {
                                set_mode(st, target);
                            }
                        }
                        set_drag(st, None);
                        tx.animated();
                    }
                })
                .child(
                    el().scale(if active { 1.07 } else { 1.0 })
                        .motion(spring_press())
                        .child(icon_el),
                )
                .child(
                    text(slot.label)
                        .font(if active { FONT_CARD_TITLE } else { FONT_BODY })
                        .color(if active { t.text } else { t.text_muted }),
                ),
        );
    }

    el().key(bar_key)
        .size(BAR_W, BAR_H)
        .radius(BAR_H * 0.5)
        .fill(t.surface_alt)
        .border(1.0, t.border)
        .motion(Spring::smooth(0.42, 0.0))
        .child(mode_lens_layer)
        .child(buttons_row)
}

/// Wave 4 "概览" hardware cockpit: sleek 44px full-pill power switcher + two spacious, unified
/// side-by-side hero cards (Thermal Dials + Live Trend on left; Live-Spinning Dual Turbines +
/// Circular Load Rings + Graphical Power Cell on right), finishing cleanly above the bottom dock.
fn performance_view(s: &AppState, t: AppTheme) -> El {
    let modes = [
        ModeSlot {
            mode: PowerMode::Quiet,
            key: "power-quiet",
            label: PowerMode::Quiet.label(),
            tint_id: 0.0,
            tint_color: t.mode_quiet,
            icon_fn: icon_quiet,
        },
        ModeSlot {
            mode: PowerMode::PowerSaving,
            key: "power-saving",
            label: PowerMode::PowerSaving.label(),
            tint_id: 1.0,
            tint_color: t.mode_eco,
            icon_fn: icon_leaf,
        },
        ModeSlot {
            mode: PowerMode::Entertainment,
            key: "power-entertainment",
            label: PowerMode::Entertainment.label(),
            tint_id: 2.0,
            tint_color: t.mode_balance,
            icon_fn: icon_gauge,
        },
        ModeSlot {
            mode: PowerMode::Performance,
            key: "power-performance",
            label: PowerMode::Performance.label(),
            tint_id: 3.0,
            tint_color: t.mode_perf,
            icon_fn: icon_bolt,
        },
    ];

    let mode_bar = segmented_mode_bar(
        "power-mode-bar",
        "mode-lens-layer",
        "mode-lens-spacer",
        "mode-lens",
        modes,
        s.power_mode,
        s.power_drag_frac,
        t,
        |st| st.power_drag_frac,
        |st, v| st.power_drag_frac = v,
        |st, m| st.set_power_mode(m),
        |st| st.power_mode,
    );

    let turbo_quick_pill = row()
        .key("perf-turbo-pill")
        .role("button")
        .label("一键 Turbo 强冷")
        .focusable(true)
        .h(36.0)
        .px(14.0)
        .gap(7.0)
        .center_y()
        .radius(18.0)
        .gradient(
            if s.turbo_fan {
                t.mode_perf.alpha(if t.dark { 0.28 } else { 0.16 })
            } else {
                t.glass_top
            },
            if s.turbo_fan {
                t.mode_perf.alpha(if t.dark { 0.14 } else { 0.08 })
            } else {
                t.glass_bottom
            },
        )
        .border(
            1.0,
            if s.turbo_fan {
                t.mode_perf.alpha(0.65)
            } else {
                t.border
            },
        )
        .hover(t.hover_tint)
        .press_scale(0.95)
        .motion(spring_press())
        .on_press_tx(|st: &mut AppState, tx| {
            st.toggle_turbo();
            tx.animated();
        })
        .child(icon_fan(
            if s.turbo_fan {
                t.mode_perf
            } else {
                t.text_muted
            },
            14.5,
        ))
        .child(
            text(if s.turbo_fan {
                "Turbo 运行中"
            } else {
                "Turbo 强冷"
            })
            .font(if s.turbo_fan {
                FONT_MONO_VAL
            } else {
                FONT_CAPTION
            })
            .color(if s.turbo_fan { t.mode_perf } else { t.text }),
        );

    let header_bar = el()
        .w_full()
        .h(44.0)
        .child(row().w_full().h_full().center().child(mode_bar))
        .child(
            row()
                .pin(None, Some(0.0), Some(0.0), Some(0.0))
                .center_y()
                .child(turbo_quick_pill),
        );

    let (_, _, cpu_status, gpu_status) = thermal_tints(s, t);
    let gpu_temp_opt = s.telemetry.is_gpu_active.then_some(s.telemetry.gpu_temp_c);

    // Left Hero Card: 270° CPU & GPU Thermal Dials + Real-Time Temperature Trend
    let left_hero = glass_card(t)
        .grow(50.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(13.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("温控仪表与趋势").font(FONT_MODE_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(if s.emergency_active {
                            t.danger
                        } else if s.emergency_cooling_enabled {
                            t.success
                        } else {
                            t.text_muted
                        }))
                        .child(
                            text(if s.emergency_active {
                                "应急强冷触发"
                            } else if s.emergency_cooling_enabled {
                                "高温保护监控中"
                            } else {
                                "高温保护关闭"
                            })
                            .font(FONT_CAPTION)
                            .color(if s.emergency_active {
                                t.danger
                            } else {
                                t.text_muted
                            }),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .center_y()
                .child(thermal_dial_gauge(
                    "CPU",
                    Some(s.telemetry.cpu_temp_c),
                    cpu_status,
                    124.0,
                    t,
                ))
                .child(thermal_dial_gauge(
                    "GPU",
                    gpu_temp_opt,
                    gpu_status,
                    124.0,
                    t,
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(temp_trend_section(s, t));

    // Right Hero Card: Live-Spinning Dual Turbines + Circular RAM/CPU Rings + Graphical Power Cell
    let cpu_load_tint = if s.cpu_load >= 80.0 {
        t.warning
    } else {
        t.mode_balance
    };
    let cooling_policy = if s.turbo_fan {
        "Turbo 满速".to_string()
    } else if s.fan_offset > 0 {
        format!("{} +{}%", s.fan_mode.label(), s.fan_offset)
    } else {
        format!("{}温控", s.fan_mode.label())
    };

    let right_hero = glass_card(t)
        .grow(50.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(13.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("双涡轮散热与系统").font(FONT_MODE_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    text("点击涡轮调速 ›")
                        .font(FONT_CAPTION)
                        .color(t.text_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(turbine_fan_gauge(
                    "turbine-cpu",
                    "turbine-rotor-cpu",
                    "CPU 风扇",
                    s.telemetry.fan1_rpm,
                    s.telemetry.fan1_duty_percent,
                    s.turbo_fan,
                    s.fan_animation,
                    120.0,
                    t,
                    |st, tx| {
                        st.select_tab(Tab::Cooling);
                        tx.animated();
                    },
                ))
                .child(turbine_fan_gauge(
                    "turbine-gpu",
                    "turbine-rotor-gpu",
                    "GPU 风扇",
                    s.telemetry.fan2_rpm,
                    s.telemetry.fan2_duty_percent,
                    s.turbo_fan,
                    s.fan_animation,
                    120.0,
                    t,
                    |st, tx| {
                        st.select_tab(Tab::Cooling);
                        tx.animated();
                    },
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(mini_ring_gauge(
                    "内存占用",
                    &format!("{:.1} / {:.0} GB", s.ram_used_gb, s.ram_total_gb),
                    &format!("{:.0}%", s.ram_percent),
                    (s.ram_percent / 100.0) as f32,
                    t.accent,
                    t,
                ))
                .child(el().size(1.0, 34.0).fill(t.border))
                .child(mini_ring_gauge(
                    "CPU 负载",
                    &format!("{}策略", s.power_mode.label()),
                    &format!("{:.0}%", s.cpu_load),
                    (s.cpu_load / 100.0) as f32,
                    cpu_load_tint,
                    t,
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .center_y()
                .child(power_cell_indicator(s.on_battery, s.battery_percent, t))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("散热策略").font(FONT_CAPTION).color(t.text_muted))
                                .child(
                                    text(cooling_policy).font(FONT_MONO_VAL).color(
                                        if s.turbo_fan { t.mode_perf } else { t.text },
                                    ),
                                ),
                        )
                        .child(el().size(1.0, 24.0).fill(t.border))
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("刷新率").font(FONT_CAPTION).color(t.text_muted))
                                .child(
                                    text(format!("{} Hz", s.refresh_hz))
                                        .font(FONT_MONO_VAL)
                                        .color(t.text),
                                ),
                        ),
                ),
        );

    col()
        .w_full()
        .gap(16.0)
        .child(header_bar)
        .child(
            row()
                .w_full()
                .h(432.0)
                .gap(16.0)
                .child(left_hero)
                .child(right_hero),
        )
}

/// Wave 4 "散热" turbine bay: sleek 44px full-pill fan switcher + two calm unified hero cards
/// (interactive live-spinning dual turbines + Turbo & thermal cutoff on left; offset slider +
/// EC thermal curve on right), finishing cleanly above the bottom dock.
fn cooling_view(s: &AppState, t: AppTheme) -> El {
    let fan_modes = [
        ModeSlot {
            mode: FanMode::Auto,
            key: "fan-auto",
            label: FanMode::Auto.label(),
            tint_id: 1.0,
            tint_color: t.mode_eco,
            icon_fn: icon_sparkle,
        },
        ModeSlot {
            mode: FanMode::Maximum,
            key: "fan-max",
            label: FanMode::Maximum.label(),
            tint_id: 3.0,
            tint_color: t.mode_perf,
            icon_fn: icon_fan,
        },
        ModeSlot {
            mode: FanMode::Silent,
            key: "fan-silent",
            label: FanMode::Silent.label(),
            tint_id: 0.0,
            tint_color: t.mode_quiet,
            icon_fn: icon_wind,
        },
        ModeSlot {
            mode: FanMode::Noiseless,
            key: "fan-noiseless",
            label: FanMode::Noiseless.label(),
            tint_id: 0.0,
            tint_color: t.mode_quiet,
            icon_fn: icon_quiet,
        },
    ];

    let mode_bar = segmented_mode_bar(
        "fan-mode-bar",
        "fan-lens-layer",
        "fan-lens-spacer",
        "fan-lens",
        fan_modes,
        s.fan_mode,
        s.fan_drag_frac,
        t,
        |st| st.fan_drag_frac,
        |st, v| st.fan_drag_frac = v,
        |st, m| st.set_fan_mode(m),
        |st| st.fan_mode,
    );

    let anti_dust_btn = row()
        .key("fan-anti-dust")
        .role("button")
        .label("风扇除尘")
        .focusable(true)
        .h(36.0)
        .px(14.0)
        .gap(6.0)
        .center_y()
        .radius(18.0)
        .gradient(t.glass_top, t.glass_bottom)
        .border(1.0, t.border)
        .hover(t.hover_tint)
        .press_scale(0.95)
        .motion(spring_press())
        .on_press(|st: &mut AppState| st.trigger_anti_dust())
        .child(icon_anti_dust(t.text_muted, 14.5))
        .child(text("风扇除尘").font(FONT_CAPTION).color(t.text));

    let header_bar = el()
        .w_full()
        .h(44.0)
        .child(row().w_full().h_full().center().child(mode_bar))
        .child(
            row()
                .pin(None, Some(0.0), Some(0.0), Some(0.0))
                .center_y()
                .child(anti_dust_btn),
        );

    let left_hero = glass_card(t)
        .grow(48.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("双涡轮与强冷控制").font(FONT_MODE_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(fan_anim_segmented(
                    "cooling-fan-anim-track",
                    "cooling-fan-anim-dynamic",
                    "cooling-fan-anim-static",
                    38.0,
                    20.0,
                    2.0,
                    2.0,
                    24.0,
                    9.0,
                    7.0,
                    FONT_MICRO,
                    FONT_MICRO,
                    s,
                    t,
                ))
                .child(
                    text(if s.turbo_fan {
                        "点击退强冷"
                    } else {
                        "点击强冷"
                    })
                    .font(FONT_CAPTION)
                    .color(if s.turbo_fan {
                        t.mode_perf
                    } else {
                        t.text_muted
                    }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(turbine_fan_gauge(
                    "cooling-fan-cpu",
                    "cooling-rotor-cpu",
                    "CPU 风扇",
                    s.telemetry.fan1_rpm,
                    s.telemetry.fan1_duty_percent,
                    s.turbo_fan,
                    s.fan_animation,
                    124.0,
                    t,
                    |st, tx| {
                        st.toggle_turbo();
                        tx.animated();
                    },
                ))
                .child(turbine_fan_gauge(
                    "cooling-fan-gpu",
                    "cooling-rotor-gpu",
                    "GPU 风扇",
                    s.telemetry.fan2_rpm,
                    s.telemetry.fan2_duty_percent,
                    s.turbo_fan,
                    s.fan_animation,
                    124.0,
                    t,
                    |st, tx| {
                        st.toggle_turbo();
                        tx.animated();
                    },
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_fan(
                        if s.turbo_fan {
                            t.mode_perf
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.turbo_fan,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("Turbo 强冷").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("高负载瞬时满速降温")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(switch_control(
                    "turbo-switch",
                    "Turbo 强冷",
                    s.turbo_fan,
                    s,
                    t,
                    |st, on| st.set_turbo_fan(on),
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_shield(
                        if s.emergency_cooling_enabled {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.emergency_cooling_enabled,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("高温应急熔断").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(if s.emergency_active {
                                "应急强冷触发中"
                            } else {
                                "CPU ≥ 94°C 或 GPU ≥ 86°C 自动介入"
                            })
                            .font(FONT_CAPTION)
                            .color(if s.emergency_active {
                                t.danger
                            } else {
                                t.text_muted
                            }),
                        ),
                )
                .child(switch_control(
                    "emergency-cooling-switch",
                    "高温应急强冷",
                    s.emergency_cooling_enabled,
                    s,
                    t,
                    |st, on| st.set_emergency_cooling(on),
                )),
        );

    let right_hero = glass_card(t)
        .grow(52.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(if s.custom_curve_active {
                                format!("自定义曲线 · 偏移 +{}%", s.fan_offset)
                            } else {
                                format!("转速偏移 +{}%", s.fan_offset)
                            })
                            .font(FONT_MODE_TITLE)
                            .color(t.text),
                        )
                        .child(
                            text(if s.custom_curve_active {
                                "拖动曲线节点自由塑形，或用滑块切回全局偏移"
                            } else {
                                "拖动滑块全局加减，或直接拖动下方曲线节点"
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .child(pill_button("offset-dec", "-10%", false, t, |st| {
                            st.step_fan_offset(-10)
                        }))
                        .child(pill_button(
                            "offset-zero",
                            "0%",
                            s.fan_offset == 0,
                            t,
                            |st| st.step_fan_offset(-100),
                        ))
                        .child(pill_button("offset-inc", "+10%", false, t, |st| {
                            st.step_fan_offset(10)
                        })),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(text("0%").font(FONT_MICRO).color(t.text_muted))
                .child(glass_slider(
                    "fan-offset-slider",
                    "风扇转速偏移",
                    f32::from(s.fan_offset) / 100.0,
                    t.accent,
                    s,
                    t,
                    |st, r, commit| {
                        let pct = (r.clamp(0.0, 1.0) * 100.0).round() as u8;
                        st.preview_fan_offset(pct, commit);
                    },
                ))
                .child(text("100%").font(FONT_MICRO).color(t.text_muted)),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(fan_offset_curve_section(s, t));

    col()
        .w_full()
        .gap(16.0)
        .child(header_bar)
        .child(
            row()
                .w_full()
                .h(432.0)
                .gap(16.0)
                .child(left_hero)
                .child(right_hero),
        )
}

fn lighting_view(s: &AppState, t: AppTheme) -> El {
    let preview_stage = glass_card(t)
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_keyboard(if s.kb.is_powered { t.accent } else { t.text_muted }, 16.0),
                    s.kb.is_powered,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("键盘背光实时预览").font(FONT_MODE_TITLE).color(t.text))
                        .child(
                            text(if !s.kb.is_powered {
                                "背光已关闭".to_string()
                            } else if s.capabilities.supports_rgb_keyboard {
                                format!("整区 RGB · 当前亮度 {}%", s.kb.brightness * 25)
                            } else {
                                format!("单色背光 · 当前亮度 {}%", s.kb.brightness * 25)
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(switch_control(
                    "kb-power-switch",
                    "键盘背光",
                    s.kb.is_powered,
                    s,
                    t,
                    |st, on| st.set_kb_power(on),
                )),
        )
        .child(keyboard_preview_deck(
            s.kb.is_powered,
            s.kb.brightness,
            s.live_left,
            s.live_mid,
            s.live_right,
        ));

    let mut brightness_row = row().w_full().gap(6.0);
    for lvl in 0..=4u8 {
        let active = s.kb.brightness == lvl;
        let label = match lvl {
            0 => "关",
            1 => "25%",
            2 => "50%",
            3 => "75%",
            _ => "100%",
        };
        brightness_row = brightness_row.child(
            pill_button(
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
            )
            .grow(1.0),
        );
    }

    let brightness_section = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_sun(t.accent, 16.0),
                    s.kb.brightness > 0,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("背光亮度").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(format!("四档调光 · 当前 {}%", s.kb.brightness * 25))
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                ),
        )
        .child(brightness_row)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(text("暗").font(FONT_MICRO).color(t.text_muted))
                .child(glass_slider(
                    "kb-bright-slider",
                    "键盘背光亮度",
                    f32::from(s.kb.brightness) / 4.0,
                    t.accent,
                    s,
                    t,
                    |st, r, _| {
                        let lvl = (r.clamp(0.0, 1.0) * 4.0).round() as u8;
                        st.set_kb_brightness(lvl);
                    },
                ))
                .child(text("亮").font(FONT_MICRO).color(t.text_muted)),
        );

    let mut sleep_row = row().w_full().gap(6.0);
    for (key, label, secs) in [
        ("kb-sleep-0", "常亮", 0),
        ("kb-sleep-30", "30s", 30),
        ("kb-sleep-60", "1m", 60),
        ("kb-sleep-180", "3m", 180),
        ("kb-sleep-300", "5m", 300),
    ] {
        sleep_row = sleep_row.child(
            pill_button(
                key,
                label,
                s.kb.sleep_timeout_seconds == secs,
                t,
                move |st| st.set_kb_sleep_timeout(secs),
            )
            .grow(1.0),
        );
    }

    let sleep_section = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_quiet(
                        if s.kb.sleep_timeout_seconds > 0 {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.kb.sleep_timeout_seconds > 0,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("背光自动休眠").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("无键盘操作自动熄灭")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                ),
        )
        .child(sleep_row);

    if !s.capabilities.supports_rgb_keyboard {
        return col()
            .w_full()
            .gap(16.0)
            .child(preview_stage)
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .child(
                        glass_card(t)
                            .grow(1.0)
                            .min_w(0.0)
                            .padding(18.0)
                            .child(brightness_section),
                    )
                    .child(
                        glass_card(t)
                            .grow(1.0)
                            .min_w(0.0)
                            .padding(18.0)
                            .child(sleep_section),
                    ),
            );
    }

    let mut effects_row = row().w_full().gap(6.0);
    for mode in RgbEffectMode::UI_MODES {
        let active = s.kb.mode == mode;
        effects_row = effects_row.child(
            pill_button(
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
            )
            .grow(1.0),
        );
    }

    let effects_section = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_sparkle(t.accent, 16.0),
                    s.kb.mode != RgbEffectMode::Static,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("灯效模式").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("静态常亮 / 动态流光")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                ),
        )
        .child(effects_row);

    let left_unified_card = glass_card(t)
        .grow(46.0)
        .min_w(0.0)
        .px(18.0)
        .py(14.0)
        .gap(11.0)
        .child(brightness_section)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(effects_section)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(sleep_section);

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
    let mut color_grid = col().w_full().gap(10.0);
    for row_items in preset_rows {
        let mut color_row = row().w_full().justify_between().center_y();
        for (key, c) in row_items {
            let selected = s.kb.left_color == c;
            let swatch = rgb_to_linear_color(c, 1.0);
            color_row = color_row.child(
                el().key(key)
                    .role("button")
                    .label(key)
                    .focusable(true)
                    .size(
                        if selected { 28.0 } else { 24.0 },
                        if selected { 28.0 } else { 24.0 },
                    )
                    .radius(14.0)
                    .fill(swatch)
                    .border(
                        if selected { 2.5 } else { 1.0 },
                        if selected { t.text } else { t.border },
                    )
                    .press_scale(0.90)
                    .motion(spring_press())
                    .on_press(move |st: &mut AppState| st.set_kb_color(c)),
            );
        }
        color_grid = color_grid.child(color_row);
    }

    let cur = s.kb.left_color;
    let cur_hex = format!("#{:02X}{:02X}{:02X}", cur.r, cur.g, cur.b);
    let cur_swatch = rgb_to_linear_color(cur, 1.0);

    let make_rgb_slider = |key: &'static str,
                           ch_label: &'static str,
                           a11y_label: &'static str,
                           val: u8,
                           tint: Color,
                           channel: u8| {
        let ratio = (f32::from(val) / 255.0).clamp(0.0, 1.0);
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(
                el().w(14.0)
                    .child(text(ch_label).font(FONT_MONO_VAL).color(tint)),
            )
            .child(glass_slider(
                key,
                a11y_label,
                ratio,
                tint,
                s,
                t,
                move |st, r, commit| {
                    let v = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let mut next = st.kb.left_color;
                    match channel {
                        0 => next.r = v,
                        1 => next.g = v,
                        _ => next.b = v,
                    }
                    st.preview_kb_color(next, commit);
                },
            ))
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
            .press_scale(0.92)
            .motion(motion::SNAPPY)
            .on_press(move |st: &mut AppState| st.step_kb_speed(delta))
            .child(text(sym).font(FONT_CARD_TITLE).color(t.text_muted))
    };

    let speed_stepper = row()
        .h(28.0)
        .padding(1.0)
        .radius(9.0)
        .fill(t.surface_alt)
        .border(1.0, t.border)
        .center_y()
        .child(make_step_btn("fx-speed-dec", "-", -1))
        .child(el().size(1.0, 14.0).fill(t.border))
        .child(
            el().w(26.0)
                .h(26.0)
                .center()
                .child(text(format!("{}", s.kb.speed)).font(FONT_MONO_VAL).color(t.text)),
        )
        .child(el().size(1.0, 14.0).fill(t.border))
        .child(make_step_btn("fx-speed-inc", "+", 1));

    let right_unified_card = glass_card(t)
        .grow(54.0)
        .min_w(0.0)
        .px(18.0)
        .py(14.0)
        .gap(11.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(icon_palette(t.accent, 16.0), true, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("预设色彩与 RGB").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("16 色精选与三通道精细调色")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(
                    row()
                        .px(8.0)
                        .py(4.0)
                        .gap(6.0)
                        .radius(9.0)
                        .fill(t.surface_alt)
                        .border(1.0, t.border)
                        .center_y()
                        .child(
                            el().size(14.0, 14.0)
                                .radius(4.0)
                                .fill(cur_swatch)
                                .border(1.0, t.border),
                        )
                        .child(text(cur_hex).font(FONT_MONO_VAL).color(t.text)),
                ),
        )
        .child(color_grid)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(text("动效速率").font(FONT_CARD_TITLE).color(t.text))
                        .child(el().grow(1.0))
                        .child(speed_stepper),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(text("慢").font(FONT_MICRO).color(t.text_muted))
                        .child(glass_slider(
                            "kb-speed-slider",
                            "灯效速率",
                            f32::from(s.kb.speed.saturating_sub(1)) / 9.0,
                            t.accent,
                            s,
                            t,
                            |st, r, _| {
                                let spd = 1 + (r.clamp(0.0, 1.0) * 9.0).round() as u8;
                                st.set_kb_speed(spd);
                            },
                        ))
                        .child(text("快").font(FONT_MICRO).color(t.text_muted)),
                ),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(3.0)
                .child(text("自定义 RGB 通道").font(FONT_CAPTION).color(t.text_muted))
                .child(make_rgb_slider(
                    "kb-rgb-r",
                    "R",
                    "红色通道",
                    cur.r,
                    rgb_to_linear_color(RgbColor::new(238, 68, 68), 1.0),
                    0,
                ))
                .child(make_rgb_slider(
                    "kb-rgb-g",
                    "G",
                    "绿色通道",
                    cur.g,
                    rgb_to_linear_color(RgbColor::new(34, 197, 94), 1.0),
                    1,
                ))
                .child(make_rgb_slider(
                    "kb-rgb-b",
                    "B",
                    "蓝色通道",
                    cur.b,
                    rgb_to_linear_color(RgbColor::new(45, 136, 255), 1.0),
                    2,
                )),
        );

    col()
        .w_full()
        .gap(13.0)
        .child(preview_stage)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(left_unified_card)
                .child(right_unified_card),
        )
}

/// Wave 4 "设备" tab: two calm, unified side-by-side hero cards (no nested card clutter, no
/// bottom peeking banner behind the floating dock).
fn devices_view(s: &AppState, t: AppTheme) -> El {
    let mut left_card = glass_card(t)
        .grow(52.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(13.0)
        .child(text("输入 · 电池 · 显卡").font(FONT_MODE_TITLE).color(t.text))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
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
                    s,
                    t,
                    |st, on| st.set_touchpad_enabled(on),
                )),
        );

    if s.kb_hw.fn_lock_supported || s.kb_hw.win_disable_supported || s.kb_hw.win_fn_swap_supported
    {
        let mut hw_keys = row().w_full().gap(6.0);
        if s.kb_hw.fn_lock_supported {
            hw_keys = hw_keys.child(
                pill_button("kb-fn-lock", "Fn 锁定", s.kb_hw.fn_lock, t, |st| {
                    st.toggle_fn_lock()
                })
                .grow(1.0),
            );
        }
        if s.kb_hw.win_disable_supported {
            hw_keys = hw_keys.child(
                pill_button(
                    "kb-win-disable",
                    "禁用 Win 键",
                    s.kb_hw.win_disabled,
                    t,
                    |st| st.toggle_win_disable(),
                )
                .grow(1.0),
            );
        }
        if s.kb_hw.win_fn_swap_supported {
            hw_keys = hw_keys.child(
                pill_button(
                    "kb-win-fn-swap",
                    "Win / Fn 互换",
                    s.kb_hw.win_fn_swapped,
                    t,
                    |st| st.toggle_win_fn_swap(),
                )
                .grow(1.0),
            );
        }
        let any_kb_hw = s.kb_hw.fn_lock || s.kb_hw.win_disabled || s.kb_hw.win_fn_swapped;
        left_card = left_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                col()
                    .w_full()
                    .gap(9.0)
                    .child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .center_y()
                            .child(icon_badge(
                                icon_lock(
                                    if any_kb_hw { t.accent } else { t.text_muted },
                                    16.0,
                                ),
                                any_kb_hw,
                                t,
                            ))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(1.0)
                                    .child(text("键盘硬件开关").font(FONT_CARD_TITLE).color(t.text))
                                    .child(
                                        text("EC 快捷键锁与键位切换")
                                            .font(FONT_CAPTION)
                                            .color(t.text_muted),
                                    ),
                            ),
                    )
                    .child(hw_keys),
            );
    }

    if s.battery_limit.supported {
        let mut bat_presets = row().w_full().gap(6.0).center_y();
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
            .child(
                pill_button(
                    "bat-limit-off",
                    "100%",
                    !s.battery_limit.enabled,
                    t,
                    |st| st.set_battery_limit_preset(false, 95, 100),
                )
                .grow(1.0),
            )
            .child(
                pill_button(
                    "bat-limit-80",
                    "80%",
                    s.battery_limit.enabled && s.battery_limit.stop_pct == 80,
                    t,
                    |st| st.set_battery_limit_preset(true, 60, 80),
                )
                .grow(1.0),
            )
            .child(
                pill_button(
                    "bat-limit-90",
                    "90%",
                    s.battery_limit.enabled && s.battery_limit.stop_pct == 90,
                    t,
                    |st| st.set_battery_limit_preset(true, 70, 90),
                )
                .grow(1.0),
            );
        left_card = left_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                col()
                    .w_full()
                    .gap(9.0)
                    .child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .center_y()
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
                                                s.battery_limit.start_pct,
                                                s.battery_limit.stop_pct
                                            )
                                        } else {
                                            "允许充满 100%".to_string()
                                        })
                                        .font(FONT_CAPTION)
                                        .color(t.text_muted),
                                    ),
                            ),
                    )
                    .child(bat_presets),
            );
    }

    if s.gpu_mux.supported_mask != 0 {
        let mut mux_row = row().w_full().gap(6.0);
        for (bit, key, mode) in [
            (0, "mux-igpu", GpuMuxMode::IntegratedOnly),
            (1, "mux-dgpu", GpuMuxMode::DiscreteOnly),
            (2, "mux-hybrid", GpuMuxMode::MsHybrid),
            (3, "mux-dynamic", GpuMuxMode::Dynamic),
        ] {
            if (s.gpu_mux.supported_mask >> bit) & 1 != 0 {
                mux_row = mux_row.child(
                    pill_button(
                        key,
                        mode.label(),
                        s.gpu_mux.current == Some(mode),
                        t,
                        move |st| st.set_gpu_mux(mode),
                    )
                    .grow(1.0),
                );
            }
        }
        left_card = left_card
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                col()
                    .w_full()
                    .gap(9.0)
                    .child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .center_y()
                            .child(icon_badge(icon_chip(t.accent, 16.0), true, t))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(1.0)
                                    .child(
                                        text("显卡输出 (MUX)")
                                            .font(FONT_CARD_TITLE)
                                            .color(t.text),
                                    )
                                    .child(
                                        text("切换后重启生效")
                                            .font(FONT_CAPTION)
                                            .color(t.text_muted),
                                    ),
                            ),
                    )
                    .child(mux_row),
            );
    }

    let mut hz_row = row().gap(6.0);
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

    let bl_row = row()
        .w_full()
        .gap(6.0)
        .child(
            pill_button("bl-off", "关闭", s.blue_light_level == 0, t, |st| {
                st.set_blue_light(0)
            })
            .grow(1.0),
        )
        .child(
            pill_button("bl-low", "轻度", s.blue_light_level == 1, t, |st| {
                st.set_blue_light(1)
            })
            .grow(1.0),
        )
        .child(
            pill_button("bl-mid", "中度", s.blue_light_level == 2, t, |st| {
                st.set_blue_light(2)
            })
            .grow(1.0),
        )
        .child(
            pill_button("bl-high", "高度", s.blue_light_level == 3, t, |st| {
                st.set_blue_light(3)
            })
            .grow(1.0),
        );

    let right_card = glass_card(t)
        .grow(48.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(13.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("显示与硬件能力").font(FONT_MODE_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    text(format!(
                        "{} · KB 0x{:02X}",
                        s.diagnostics.machine_label(),
                        s.capabilities.keyboard_type
                    ))
                    .font(FONT_MICRO)
                    .color(t.text_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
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
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(9.0)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .center_y()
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
                        ),
                )
                .child(bl_row),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("硬件能力矩阵").font(FONT_CARD_TITLE).color(t.text))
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
                            "键盘背光",
                            s.capabilities.has_keyboard_backlight,
                            t,
                        ))
                        .child(cap_chip(
                            icon_sparkle(
                                if s.capabilities.supports_rgb_keyboard {
                                    t.accent
                                } else {
                                    t.text_muted
                                },
                                13.0,
                            ),
                            "RGB 光效",
                            s.capabilities.supports_rgb_keyboard,
                            t,
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(cap_chip(
                            icon_fan(
                                if s.capabilities.supports_fan_control {
                                    t.accent
                                } else {
                                    t.text_muted
                                },
                                13.0,
                            ),
                            "风扇控制",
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
                            "转速偏移",
                            s.capabilities.supports_fan_offset,
                            t,
                        )),
                ),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(if s.is_live_hardware {
                    t.success
                } else {
                    t.warning
                }))
                .child(
                    text(s.diagnostics.summary())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap()
                        .font(FONT_CAPTION)
                        .color(if s.is_live_hardware {
                            t.text_muted
                        } else {
                            t.warning
                        }),
                )
                .child(
                    text(s.diagnostics.transport.badge_label())
                        .font(FONT_MONO_VAL)
                        .color(if s.is_live_hardware {
                            t.accent
                        } else {
                            t.warning
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .center_y()
                .child(power_cell_indicator(s.on_battery, s.battery_percent, t))
                .child(el().grow(1.0))
                .child(
                    col()
                        .gap(2.0)
                        .child(text("充电上限").font(FONT_CAPTION).color(t.text_muted))
                        .child(
                            text(if s.battery_limit.enabled {
                                format!(
                                    "{}% ~ {}%",
                                    s.battery_limit.start_pct, s.battery_limit.stop_pct
                                )
                            } else {
                                "100% 充满".to_string()
                            })
                            .font(FONT_MONO_VAL)
                            .color(t.text),
                        ),
                ),
        );

    row()
        .w_full()
        .h(492.0)
        .gap(16.0)
        .child(left_card)
        .child(right_card)
}

/// Wave 4 "设置" tab: two calm, unified side-by-side hero cards with open typography and
/// zero nested boxes or peeking cards behind the floating dock.
fn settings_view(s: &AppState, t: AppTheme) -> El {
    let mut accent_row = row().gap(7.0).center_y();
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
            .press_scale(0.90)
            .motion(spring_press())
            .on_press(move |st: &mut AppState| {
                st.accent_idx = idx;
                st.persist_config();
            }),
        );
    }

    let theme_row = {
        const TH_PAD: f32 = 3.0;
        const TH_W: f32 = 66.0;
        const TH_GAP: f32 = 4.0;
        const TH_STEP: f32 = TH_W + TH_GAP;
        const TH_TRACK_W: f32 = TH_PAD * 2.0 + TH_W * 2.0 + TH_GAP;

        let th_dragging = s.theme_drag_x.is_some();
        let base_x = s
            .theme_drag_x
            .unwrap_or_else(|| TH_PAD + if s.dark { TH_STEP } else { 0.0 });
        let sl_x = if th_dragging { base_x - 4.0 } else { base_x };
        let sl_y = if th_dragging { -1.0 } else { 3.0 };
        let sl_w = if th_dragging { TH_W + 8.0 } else { TH_W };
        let sl_h = if th_dragging { 34.0 } else { 26.0 };
        let th_progress = ((base_x - TH_PAD) / TH_STEP).clamp(0.0, 1.0);

        let sun_tint = rgb_to_linear_color(RgbColor::new(235, 146, 18), 1.0);
        let moon_tint = rgb_to_linear_color(RgbColor::new(98, 142, 255), 1.0);
        let active_tint = if s.dark { moon_tint } else { sun_tint };

        let th_slider = effect(crate::glass_fx::MARK_THEME_LENS)
            .key("theme-slider")
            .paint_order(if th_dragging { 3 } else { 1 })
            .effect_backdrop(true)
            .effect_bleed(16.0)
            .effect_data([if th_dragging { 1.0 } else { 0.0 }, th_progress, 0.0, 0.0])
            .absolute(sl_x, sl_y)
            .size(sl_w, sl_h)
            .radius(if th_dragging { 12.0 } else { 9.0 })
            .animated_changes()
            .motion(if th_dragging {
                spring_drag()
            } else {
                spring_slide()
            });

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
                .motion(spring_press())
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
                            if !d.cancelled()
                                && let Some(sx) = st.theme_drag_x
                            {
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
                .child(
                    el().scale(if selected { 1.08 } else { 1.0 })
                        .motion(spring_press())
                        .child(ic),
                )
                .child(
                    text(lbl)
                        .font(if selected { FONT_CARD_TITLE } else { FONT_BODY })
                        .color(if selected { t.text } else { t.text_muted }),
                )
        };

        let th_btns = row()
            .paint_order(2)
            .w_full()
            .h_full()
            .padding(TH_PAD)
            .gap(TH_GAP)
            .center_y()
            .child(make_th_btn(false, "theme-light", "浅色"))
            .child(make_th_btn(true, "theme-dark", "深色"));

        let th_track = el()
            .key("theme-slider-track")
            .size(TH_TRACK_W, 32.0)
            .radius(12.0)
            .continuous_corners()
            .fill(t.surface_alt)
            .border(1.0, t.border)
            .motion(Spring::smooth(0.42, 0.0))
            .child(th_slider)
            .child(th_btns);

        row()
            .w_full()
            .gap(10.0)
            .center_y()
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
                            "深色曜石 · 滑动切换"
                        } else {
                            "浅色经典 · 滑动切换"
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_muted),
                    ),
            )
            .child(th_track)
    };

    let kv_row = |label: &str, value: &str| {
        row()
            .w_full()
            .py(3.0)
            .center_y()
            .child(text(label).font(FONT_CAPTION).color(t.text_muted))
            .child(el().grow(1.0))
            .child(text(value).font(FONT_MONO_VAL).color(t.text))
    };

    let left_card = glass_card(t)
        .grow(46.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("外观与运行环境").font(FONT_MODE_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(
                    row()
                        .px(8.0)
                        .py(3.0)
                        .radius(8.0)
                        .fill(t.accent_soft)
                        .border(1.0, t.accent.alpha(0.30))
                        .child(
                            text(s.diagnostics.transport.badge_label())
                                .font(FONT_MONO_VAL)
                                .color(t.accent),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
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
        .child(theme_row)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(icon_badge(
                    icon_fan(
                        if s.fan_animation {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        15.0,
                    ),
                    s.fan_animation,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("风扇图标动效").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text(if s.fan_animation {
                                "动态 · 柔和低频旋转"
                            } else {
                                "静态 · 静止不晕眼"
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(fan_anim_segmented(
                    "settings-fan-anim-track",
                    "settings-fan-anim-dynamic",
                    "settings-fan-anim-static",
                    54.0,
                    26.0,
                    3.0,
                    4.0,
                    32.0,
                    12.0,
                    9.0,
                    FONT_CARD_TITLE,
                    FONT_BODY,
                    s,
                    t,
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(icon_badge(icon_info(t.accent, 16.0), true, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(text("关于本机").font(FONT_CARD_TITLE).color(t.text))
                                .child(
                                    text("Clevo Control Panel · Rust / Rune")
                                        .font(FONT_CAPTION)
                                        .color(t.text_muted),
                                ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(kv_row("机型平台", &s.diagnostics.machine_label()))
                        .child(el().w_full().h(1.0).fill(t.border.alpha(0.60)))
                        .child(kv_row(
                            "驱动状态",
                            if s.is_live_hardware {
                                "EC 硬件直连"
                            } else {
                                "本地模拟演示"
                            },
                        ))
                        .child(el().w_full().h(1.0).fill(t.border.alpha(0.60)))
                        .child(kv_row(
                            "硬件唤起",
                            &format!("Fn+Esc / {}", s.hotkey.display_label()),
                        )),
                ),
        );

    let right_card = glass_card(t)
        .grow(54.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .child(text("系统行为与服务").font(FONT_MODE_TITLE).color(t.text))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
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
                        .center_y()
                        .child(
                            row()
                                .key("quit-app-btn")
                                .role("button")
                                .label("退出程序")
                                .focusable(true)
                                .px(10.0)
                                .py(5.5)
                                .gap(5.0)
                                .center_y()
                                .radius(9.0)
                                .continuous_corners()
                                .fill(t.danger.alpha(0.12))
                                .border(1.0, t.danger.alpha(0.35))
                                .hover(t.danger.alpha(0.18))
                                .press_scale(0.95)
                                .motion(spring_press())
                                .on_press_tx(|_: &mut AppState, tx| tx.quit())
                                .child(icon_power(t.danger, 14.0))
                                .child(text("退出").font(FONT_CAPTION).color(t.danger)),
                        )
                        .child(switch_control(
                            "tray-close-switch",
                            "最小化到托盘",
                            s.minimize_to_tray,
                            s,
                            t,
                            |st, on| st.set_minimize_to_tray(on),
                        )),
                ),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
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
                    s,
                    t,
                    |st, on| st.set_auto_start(on),
                )),
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .center_y()
                        .child(icon_badge(icon_command(t.accent, 16.0), true, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(text("全局唤起快捷键").font(FONT_CARD_TITLE).color(t.text))
                                .child(
                                    text(if s.recording_hotkey {
                                        "按下新组合键（再点取消）"
                                    } else if !s.hotkey_registered {
                                        "热键已被占用，请更换"
                                    } else {
                                        "切换显示/隐藏；退出也可拉起"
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
                        .pl(44.0)
                        .gap(8.0)
                        .center_y()
                        .child(text("快速预设").font(FONT_CAPTION).color(t.text_muted))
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
        )
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_sliders(if s.oem_running { t.warning } else { t.accent }, 16.0),
                    s.oem_installed && !s.oem_running,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("原厂服务 (CCDCHUService)")
                                .font(FONT_CARD_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text(if !s.oem_installed {
                                "未安装"
                            } else if s.oem_running {
                                "运行中（建议挂起）"
                            } else {
                                "已挂起（本应用独占 EC）"
                            })
                            .font(FONT_CAPTION)
                            .color(t.text_muted),
                        ),
                )
                .child(pill_button(
                    "oem-toggle",
                    if s.oem_running { "挂起" } else { "恢复" },
                    s.oem_running,
                    t,
                    |st| st.toggle_oem_service(),
                )),
        );

    row()
        .w_full()
        .h(476.0)
        .gap(16.0)
        .child(left_card)
        .child(right_card)
}

fn glass_card(t: AppTheme) -> El {
    col()
        .w_full()
        .radius(20.0)
        .continuous_corners()
        .gradient(t.glass_top, t.glass_bottom)
        .border_gradient(1.0, t.rim_top, t.rim_bottom)
        .shadow(
            0.0,
            10.0,
            Color::BLACK.alpha(if t.dark { 0.24 } else { 0.055 }),
        )
        .motion(Spring::smooth(0.42, 0.0))
}

fn icon_badge(icon: El, active: bool, t: AppTheme) -> El {
    el().size(32.0, 32.0)
        .radius(9.0)
        .fill(if active {
            t.accent_soft
        } else {
            t.surface_alt
        })
        .center()
        .child(icon)
}

fn cap_chip(icon: El, label: &str, supported: bool, t: AppTheme) -> El {
    row()
        .grow(1.0)
        .px(10.0)
        .py(8.0)
        .gap(6.0)
        .radius(10.0)
        .center_y()
        .fill(if supported {
            t.accent_soft
        } else {
            t.surface_alt
        })
        .border(
            1.0,
            if supported {
                t.accent.alpha(0.32)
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
        .min_w(30.0)
        .center()
        .px(10.0)
        .py(5.5)
        .radius(9.0)
        .continuous_corners()
        .gradient(
            if active {
                if t.dark {
                    t.accent.alpha(0.28)
                } else {
                    t.accent_soft
                }
            } else {
                t.glass_top
            },
            if active {
                if t.dark {
                    t.accent.alpha(0.14)
                } else {
                    t.accent.alpha(0.08)
                }
            } else {
                t.surface_alt
            },
        )
        .border_gradient(
            1.0,
            if active { t.accent.alpha(0.75) } else { t.rim_top },
            if active { t.accent.alpha(0.45) } else { t.rim_bottom },
        )
        .shadow(
            0.0,
            if active { 4.0 } else { 2.0 },
            if active {
                t.accent.alpha(0.18)
            } else {
                Color::BLACK.alpha(if t.dark { 0.16 } else { 0.04 })
            },
        )
        .hover(t.hover_tint)
        .press_scale(0.95)
        .motion(spring_press())
        .on_press(on_press)
        .child(
            text(label)
                .font(if active { FONT_MONO_VAL } else { FONT_CAPTION })
                .color(if active { t.accent } else { t.text }),
        )
}

/// Reusable Liquid Glass draggable slider (ported from `bilalgursen/liquid-glass` `RangeSlider.tsx`).
/// Click anywhere on the track to jump, drag smoothly with swollen crystal lens refraction.
fn glass_slider(
    key: &'static str,
    label: &'static str,
    ratio: f32,
    tint: Color,
    s: &AppState,
    t: AppTheme,
    on_change: impl Fn(&mut AppState, f32, bool) + 'static,
) -> El {
    const HIT_H: f32 = 28.0;
    const TRACK_H: f32 = 7.0;
    const KNOB_REST_W: f32 = 24.0;
    const KNOB_REST_H: f32 = 15.0;
    const KNOB_DRAG_W: f32 = 34.0;
    const KNOB_DRAG_H: f32 = 21.0;

    let ratio = ratio.clamp(0.0, 1.0);
    let dragging = s.active_slider_key == Some(key);
    let knob_w = if dragging { KNOB_DRAG_W } else { KNOB_REST_W };
    let knob_h = if dragging { KNOB_DRAG_H } else { KNOB_REST_H };
    let knob_y = (HIT_H - knob_h) * 0.5;
    let track_y = (HIT_H - TRACK_H) * 0.5;

    let knob = effect(crate::glass_fx::MARK_SLIDER_KNOB)
        .key(format!("{key}-knob"))
        .effect_backdrop(true)
        .effect_bleed(16.0)
        .effect_data([if dragging { 1.0 } else { 0.0 }, ratio, 0.0, 0.0])
        .size(knob_w, knob_h)
        .radius(knob_h * 0.5)
        .animated_changes()
        .motion(if dragging {
            spring_drag()
        } else {
            spring_press()
        });

    el().key(key)
        .role("slider")
        .label(label)
        .focusable(true)
        .grow(1.0)
        .min_w(90.0)
        .h(HIT_H)
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
            let span = (d.w - KNOB_REST_W).max(1.0);
            let ratio_at = |x: f32| ((x - KNOB_REST_W * 0.5) / span).clamp(0.0, 1.0);
            match d.phase {
                Phase::Down => {
                    d.data = ratio;
                    st.active_slider_key = Some(key);
                    on_change(st, ratio_at(d.x), false);
                    tx.animated();
                }
                Phase::Move => {
                    st.active_slider_key = Some(key);
                    on_change(st, ratio_at(d.x), false);
                }
                Phase::Up => {
                    st.active_slider_key = None;
                    if d.cancelled() {
                        on_change(st, d.data, true);
                    } else {
                        on_change(st, ratio_at(d.x), true);
                    }
                    tx.animated();
                }
            }
        })
        .child(
            el().absolute(0.0, track_y)
                .w_full()
                .h(TRACK_H)
                .radius(TRACK_H * 0.5)
                .fill(t.surface_alt)
                .border(1.0, t.border),
        )
        .child(
            el().key(format!("{key}-fill"))
                .absolute(0.0, track_y)
                .w_frac(ratio)
                .min_w(if ratio > 0.005 { TRACK_H } else { 0.0 })
                .h(TRACK_H)
                .radius(TRACK_H * 0.5)
                .fill(tint)
                .animated_changes()
                .motion(if dragging {
                    spring_drag()
                } else {
                    spring_slider()
                }),
        )
        .child(
            row()
                .absolute(0.0, knob_y)
                .w_full()
                .h(knob_h)
                .center_y()
                .child(
                    el().key(format!("{key}-sp"))
                        .grow(ratio)
                        .min_w(0.0)
                        .h(1.0)
                        .animated_changes()
                        .motion(if dragging {
                            spring_drag()
                        } else {
                            spring_slider()
                        }),
                )
                .child(knob)
                .child(el().grow(1.0 - ratio).min_w(0.0).h(1.0)),
        )
}

/// Liquid Glass toggle switch (ported from `bilalgursen/liquid-glass` `Switch.tsx`).
/// Supports both click-to-toggle and smooth drag-to-slide with swollen crystal droplet optics.
fn switch_control(
    key: &'static str,
    label: &'static str,
    checked: bool,
    s: &AppState,
    t: AppTheme,
    on_set: impl Fn(&mut AppState, bool) + Copy + 'static,
) -> El {
    const TRACK_W: f32 = 48.0;
    const TRACK_H: f32 = 24.0;
    const REST_W: f32 = 28.0;
    const REST_H: f32 = 18.0;
    const DRAG_W: f32 = 36.0;
    const DRAG_H: f32 = 26.0;
    const TRAVEL: f32 = TRACK_W - REST_W - 6.0; // 14.0pt

    let dragging = s.active_switch_key == Some(key);
    let live_frac = if dragging {
        s.switch_drag_frac
            .unwrap_or(if checked { 1.0 } else { 0.0 })
            .clamp(0.0, 1.0)
    } else if checked {
        1.0
    } else {
        0.0
    };
    let visually_on = live_frac >= 0.5;

    let knob_w = if dragging { DRAG_W } else { REST_W };
    let knob_h = if dragging { DRAG_H } else { REST_H };
    let knob_x = if dragging {
        -1.0 + live_frac * TRAVEL
    } else {
        3.0 + live_frac * TRAVEL
    };
    let knob_y = (TRACK_H - knob_h) * 0.5;

    let knob = effect(crate::glass_fx::MARK_SWITCH_KNOB)
        .key(format!("{key}-knob"))
        .effect_backdrop(true)
        .effect_bleed(16.0)
        .effect_data([if dragging { 1.0 } else { 0.0 }, live_frac, 0.0, 0.0])
        .size(knob_w, knob_h)
        .radius(knob_h * 0.5)
        .animated_changes()
        .motion(if dragging {
            spring_drag()
        } else {
            spring_switch()
        })
        .absolute(knob_x, knob_y);

    el().key(key)
        .role("switch")
        .label(label)
        .checked(checked)
        .focusable(true)
        .size(TRACK_W, TRACK_H)
        .radius(TRACK_H * 0.5)
        .continuous_corners()
        .gradient(
            if visually_on { t.accent } else { t.surface_alt },
            if visually_on {
                t.accent.alpha(0.84)
            } else {
                t.glass_bottom
            },
        )
        .border_gradient(
            1.0,
            if visually_on {
                t.accent.alpha(0.92)
            } else {
                t.rim_top
            },
            if visually_on {
                t.accent.alpha(0.55)
            } else {
                t.rim_bottom
            },
        )
        .shadow(
            0.0,
            if visually_on { 5.0 } else { 2.0 },
            if visually_on {
                t.accent.alpha(0.24)
            } else {
                Color::BLACK.alpha(if t.dark { 0.18 } else { 0.05 })
            },
        )
        .hover(t.hover_tint)
        .press_scale(0.95)
        .motion(spring_switch())
        .on_press_tx(move |st: &mut AppState, tx| {
            st.active_switch_key = None;
            st.switch_drag_frac = None;
            on_set(st, !checked);
            tx.animated();
        })
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx| match d.phase {
            Phase::Down => {
                d.data = if checked { 1.0 } else { 0.0 };
            }
            Phase::Move => {
                if d.dx.abs() > 3.0 {
                    let frac = (d.data + d.dx / 20.0).clamp(0.0, 1.0);
                    st.active_switch_key = Some(key);
                    st.switch_drag_frac = Some(frac);
                }
            }
            Phase::Up => {
                if !d.cancelled() && st.active_switch_key == Some(key) {
                    let target = st.switch_drag_frac.unwrap_or(d.data) >= 0.5;
                    on_set(st, target);
                }
                st.active_switch_key = None;
                st.switch_drag_frac = None;
                tx.animated();
            }
        })
        .child(knob)
}

#[allow(clippy::too_many_arguments)]
fn fan_anim_segmented(
    track_key: &'static str,
    dyn_key: &'static str,
    stat_key: &'static str,
    btn_w: f32,
    btn_h: f32,
    pad: f32,
    gap: f32,
    track_h: f32,
    track_radius: f32,
    btn_radius: f32,
    font_active: rune::tok::TextStyle,
    font_idle: rune::tok::TextStyle,
    s: &AppState,
    t: AppTheme,
) -> El {
    let step = btn_w + gap;
    let track_w = pad * 2.0 + btn_w * 2.0 + gap;

    let dragging = s.fan_anim_drag_key == Some(track_key);
    let active_idx = if s.fan_animation { 0.0 } else { 1.0 };
    let base_x = if dragging {
        s.fan_anim_drag_x.unwrap_or(pad + active_idx * step)
    } else {
        pad + active_idx * step
    };

    let sl_x = if dragging { base_x - 3.0 } else { base_x };
    let sl_y = if dragging {
        (track_h - (btn_h + 6.0)) * 0.5
    } else {
        pad
    };
    let sl_w = if dragging { btn_w + 6.0 } else { btn_w };
    let sl_h = if dragging { btn_h + 6.0 } else { btn_h };
    let progress = ((base_x - pad) / step).clamp(0.0, 1.0);

    let slider = effect(crate::glass_fx::MARK_THEME_LENS)
        .key(format!("{track_key}-slider"))
        .paint_order(if dragging { 3 } else { 1 })
        .effect_backdrop(true)
        .effect_bleed(14.0)
        .effect_data([if dragging { 1.0 } else { 0.0 }, progress, 0.0, 0.0])
        .absolute(sl_x, sl_y)
        .size(sl_w, sl_h)
        .radius(if dragging {
            btn_radius + 2.0
        } else {
            btn_radius
        })
        .animated_changes()
        .motion(if dragging {
            spring_drag()
        } else {
            spring_slide()
        });

    let make_btn = |is_dynamic: bool, key: &'static str, lbl: &'static str| {
        let idx = if is_dynamic { 0.0 } else { 1.0 };
        let selected = s.fan_animation == is_dynamic;
        row()
            .key(key)
            .role("button")
            .label(lbl)
            .focusable(true)
            .w(btn_w)
            .h(btn_h)
            .center()
            .radius(btn_radius)
            .hover(t.hover_tint)
            .motion(spring_press())
            .on_press_tx(move |st: &mut AppState, tx| {
                st.fan_anim_drag_key = None;
                st.fan_anim_drag_x = None;
                st.set_fan_animation(is_dynamic);
                tx.animated();
            })
            .on_drag(move |st: &mut AppState, d: &mut Drag, tx| {
                let max_x = pad + step;
                let origin_x = pad + idx * step;
                match d.phase {
                    Phase::Down => {}
                    Phase::Move => {
                        if d.dx.abs() > 3.0 {
                            let sx = (origin_x + d.dx).clamp(pad, max_x);
                            st.fan_anim_drag_key = Some(track_key);
                            st.fan_anim_drag_x = Some(sx);
                            let target_dynamic = sx < pad + step * 0.5;
                            if st.fan_animation != target_dynamic {
                                st.set_fan_animation(target_dynamic);
                                tx.animated();
                            }
                        }
                    }
                    Phase::Up => {
                        if !d.cancelled()
                            && st.fan_anim_drag_key == Some(track_key)
                            && let Some(sx) = st.fan_anim_drag_x
                        {
                            let target_dynamic = sx < pad + step * 0.5;
                            st.set_fan_animation(target_dynamic);
                        }
                        st.fan_anim_drag_key = None;
                        st.fan_anim_drag_x = None;
                        tx.animated();
                    }
                }
            })
            .child(
                text(lbl)
                    .font(if selected { font_active } else { font_idle })
                    .color(if selected {
                        if is_dynamic { t.accent } else { t.text }
                    } else {
                        t.text_muted
                    }),
            )
    };

    let btns = row()
        .paint_order(2)
        .w_full()
        .h_full()
        .padding(pad)
        .gap(gap)
        .center_y()
        .child(make_btn(true, dyn_key, "动态"))
        .child(make_btn(false, stat_key, "静态"));

    el().key(track_key)
        .size(track_w, track_h)
        .radius(track_radius)
        .continuous_corners()
        .fill(t.surface_alt)
        .border(1.0, t.border)
        .motion(Spring::smooth(0.42, 0.0))
        .child(slider)
        .child(btns)
}
