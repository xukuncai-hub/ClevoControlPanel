use super::components::*;
use super::*;
/// Wave 4 "设置" tab: two calm, unified side-by-side hero cards with open typography and
/// zero nested boxes or peeking cards behind the floating dock.
pub(super) fn settings_view(s: &AppState, t: AppTheme) -> El {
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
            .unwrap_or(TH_PAD + if s.dark { TH_STEP } else { 0.0 });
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

        let visual_dark = if th_dragging {
            base_x >= TH_PAD + TH_STEP * 0.5
        } else {
            s.dark
        };

        let make_th_btn = |is_dark_target: bool, key: &'static str, lbl: &'static str| {
            let idx = if is_dark_target { 1 } else { 0 };
            let selected = visual_dark == is_dark_target;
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
        .gap(11.0)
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
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(icon_badge(
                    icon_sparkle(
                        if s.restore_power_mode_on_startup {
                            t.accent
                        } else {
                            t.text_muted
                        },
                        16.0,
                    ),
                    s.restore_power_mode_on_startup,
                    t,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("启动/唤醒恢复性能模式").font(FONT_CARD_TITLE).color(t.text))
                        .child(
                            text("开机或睡眠唤醒自动下发档位，解除 EC 限频")
                                .font(FONT_CAPTION)
                                .color(t.text_muted),
                        ),
                )
                .child(switch_control(
                    "restore-power-mode-switch",
                    "启动/唤醒恢复性能模式",
                    s.restore_power_mode_on_startup,
                    s,
                    t,
                    |st, on| st.set_restore_power_mode_on_startup(on),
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
                .child(if s.oem_installed {
                    pill_button(
                        "oem-toggle",
                        if s.oem_running { "挂起" } else { "恢复" },
                        s.oem_running,
                        t,
                        |st| st.toggle_oem_service(),
                    )
                } else {
                    row()
                        .key("oem-not-installed")
                        .px(10.0)
                        .py(5.0)
                        .radius(10.0)
                        .fill(t.surface_alt)
                        .border(1.0, t.border)
                        .child(text("无需操作").font(FONT_CAPTION).color(t.text_muted))
                }),
        );

    row()
        .w_full()
        .h(476.0)
        .gap(16.0)
        .child(left_card)
        .child(right_card)
}

