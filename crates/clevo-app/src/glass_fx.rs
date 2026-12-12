use crate::state::AppState;
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune_fx::{Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, LensParams, Rgb, Shape, rgb};

/// Effect slot marks rendered as real GPU-refracting Liquid Glass lenses via `rune-fx`
/// for the floating navigation capsule and switching/sliding controls only.
pub const MARK_NAV_LENS: u32 = 1;
pub const MARK_THEME_LENS: u32 = 2;
pub const MARK_SWITCH_KNOB: u32 = 3;
pub const MARK_MODE_LENS: u32 = 5;
pub const MARK_SLIDER_KNOB: u32 = 7;
pub const MARK_NAV_SHELL: u32 = 8;

/// Upper-left studio key light (~-120 deg) with softer lower-right counter-specular.
const STUDIO_LIGHT_ANGLE: f32 = -2.09;

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    Rgb([
        lerp(a.0[0], b.0[0], t),
        lerp(a.0[1], b.0[1], t),
        lerp(a.0[2], b.0[2], t),
    ])
}

/// Smoothly morphs between a resting sculpted pill and a swollen crystal-clear refracting droplet
/// (following `bilalgursen/liquid-glass` `pressedLens` / `GlassLens` optical physics).
fn lerp_lens(rest: LensParams, active: LensParams, t: f32) -> LensParams {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return rest;
    }
    if t >= 1.0 {
        return active;
    }
    LensParams {
        bevel: lerp(rest.bevel, active.bevel, t),
        depth: lerp(rest.depth, active.depth, t),
        dispersion: lerp(rest.dispersion, active.dispersion, t),
        magnification: lerp(rest.magnification, active.magnification, t),
        presence: lerp(rest.presence, active.presence, t),
        frost: lerp(rest.frost, active.frost, t),
        frost_sigma: lerp(rest.frost_sigma, active.frost_sigma, t),
        rim: lerp(rest.rim, active.rim, t),
        light_angle: rest.light_angle,
        shadow: lerp(rest.shadow, active.shadow, t),
        tint: lerp_rgb(rest.tint, active.tint, t),
        tint_amount: lerp(rest.tint_amount, active.tint_amount, t),
        veil: lerp(rest.veil, active.veil, t),
        ..Default::default()
    }
}

pub struct LiquidGlassCompositor {
    fx: Option<FxRenderer>,
    device_key: Option<DeviceKey>,
}

impl LiquidGlassCompositor {
    pub fn new() -> Self {
        Self {
            fx: None,
            device_key: None,
        }
    }
}

impl Compositor<AppState> for LiquidGlassCompositor {
    fn release_gpu(&mut self) {
        self.fx = None;
        self.device_key = None;
    }

    fn render(&mut self, f: &mut Frame<'_, AppState>) {
        let dev_key = f.device_key();
        if self.device_key != Some(dev_key) {
            self.fx = None;
            self.device_key = Some(dev_key);
        }

        let (device, queue, size) = (f.device, f.queue, f.size);
        let clear = f.rt.clear_color();
        let dark = f.rt.state.dark;
        let nav_dragging = f.rt.state.nav_drag_x.is_some();
        let theme_dragging = f.rt.state.theme_drag_x.is_some();

        let slots: Vec<(u32, rune::render::Instance)> = f
            .rt
            .instances
            .iter()
            .enumerate()
            .filter_map(|(n, i)| {
                if i.params[1] != KIND_EFFECT {
                    return None;
                }
                Some((n as u32, *i))
            })
            .collect();

        if slots.is_empty() {
            f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
            f.ui.draw(f.encoder, f.target, clear);
            return;
        }

        let layers: Vec<FxLayer> = slots
            .iter()
            .map(|(_, i)| {
                let k = i.params[3].max(0.01);
                let [x, y, w, h] = i.rect.map(|v| v / k);
                let r = (i.radii[0] / k).min(w * 0.5).min(h * 0.5);
                let mark = i.effect_mark().unwrap_or(0);
                // Per-slot drag/press state from `El::effect_data([drag_0_to_1, frac, ..])`.
                let slot_drag = i.uv[0].clamp(0.0, 1.0);

                // Note on `rim` in `distort.wgsl`: rim specular light is added in LINEAR RGB.
                // Dark backdrops sit near ~0.01 linear, so dark-mode `rim` stays ~0.58..1.40
                // for crisp obsidian specular highlights without milky white washout.
                match mark {
                    MARK_NAV_SHELL => {
                        // Floating frosted Liquid Glass bottom capsule matching the reference
                        // `[ 照片 | 图集 | 创作 ]` dock in light mode and obsidian glass in dark mode.
                        // `shadow: 0.0` keeps the top rim pure & airy (Rune paints downward drop shadow).
                        let params = LensParams {
                            bevel: 15.0,
                            depth: if dark { 19.0 } else { 18.0 },
                            dispersion: 0.22,
                            magnification: 1.02,
                            frost: if dark { 0.38 } else { 0.34 },
                            frost_sigma: 18.0,
                            rim: if dark { 0.72 } else { 1.9 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: 0.0,
                            tint: if dark { rgb(0x1b212e) } else { rgb(0xffffff) },
                            tint_amount: if dark { 0.10 } else { 0.0 },
                            veil: if dark { 0.48 } else { 0.70 },
                            ..Default::default()
                        };
                        Fx::lens(params).on(Shape::capsule(x, y, w, h))
                    }
                    MARK_NAV_LENS => {
                        let drag_t = slot_drag.max(if nav_dragging { 1.0 } else { 0.0 });
                        let rest = LensParams {
                            bevel: 10.0,
                            depth: 8.0,
                            dispersion: 0.06,
                            magnification: 1.00,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 0.56 } else { 1.05 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: 0.0,
                            tint: if dark { rgb(0x3a465c) } else { rgb(0xe4ebf5) },
                            tint_amount: 0.06,
                            veil: if dark { 0.42 } else { 0.36 },
                            ..Default::default()
                        };
                        let active = LensParams {
                            bevel: (h * 0.26).clamp(10.0, 13.5),
                            depth: 18.0,
                            dispersion: 0.24,
                            magnification: 1.13,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 1.25 } else { 2.4 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.28 } else { 0.14 },
                            tint: if dark { rgb(0x9bc8ff) } else { rgb(0xf4f8ff) },
                            tint_amount: if dark { 0.06 } else { 0.02 },
                            veil: 0.05,
                            ..Default::default()
                        };
                        Fx::lens(lerp_lens(rest, active, drag_t)).on(Shape::capsule(x, y, w, h))
                    }
                    MARK_MODE_LENS => {
                        // Sleek full-pill capsule lens for 44px mode switchers (`power-mode-bar` &
                        // `fan-mode-bar`; rest h=36px -> drag h=46px).
                        // `effect_data([drag_0_to_1, pos_0_to_1, mode_tint_id, 0.0])`:
                        // `i.uv[2]` semantic mode ID: 0=Quiet cyan, 1=Eco emerald, 2=Balanced cobalt, 3=Perf coral.
                        let tone = i.uv[2].round() as u32;
                        let (rest_tint, active_tint) = if dark {
                            let rest = match tone {
                                0 => rgb(0x213542),
                                1 => rgb(0x21362e),
                                2 => rgb(0x233149),
                                3 => rgb(0x3e2a27),
                                _ => rgb(0x2b3447),
                            };
                            let act = match tone {
                                0 => rgb(0x7be4ff),
                                1 => rgb(0x7cf0ad),
                                2 => rgb(0x8ec4ff),
                                3 => rgb(0xffa67a),
                                _ => rgb(0x98c6ff),
                            };
                            (rest, act)
                        } else {
                            let rest = match tone {
                                0 => rgb(0xf7fcfe),
                                1 => rgb(0xf7fcf9),
                                2 => rgb(0xf7faff),
                                3 => rgb(0xfff9f6),
                                _ => rgb(0xffffff),
                            };
                            let act = match tone {
                                0 => rgb(0xe8f9ff),
                                1 => rgb(0xe9fbf1),
                                2 => rgb(0xeef5ff),
                                3 => rgb(0xfff1ea),
                                _ => rgb(0xf6f9ff),
                            };
                            (rest, act)
                        };
                        let rest = LensParams {
                            bevel: 8.5,
                            depth: 8.0,
                            dispersion: 0.06,
                            magnification: 1.00,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 0.62 } else { 1.45 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.20 } else { 0.055 },
                            tint: rest_tint,
                            tint_amount: if dark { 0.06 } else { 0.02 },
                            veil: if dark { 0.78 } else { 0.88 },
                            ..Default::default()
                        };
                        let active = LensParams {
                            bevel: (h * 0.25).clamp(9.0, 12.5),
                            depth: 17.5,
                            dispersion: 0.23,
                            magnification: 1.12,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 1.25 } else { 2.35 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.28 } else { 0.13 },
                            tint: active_tint,
                            tint_amount: if dark { 0.07 } else { 0.025 },
                            veil: 0.05,
                            ..Default::default()
                        };
                        Fx::lens(lerp_lens(rest, active, slot_drag))
                            .on(Shape::capsule(x, y, w, h))
                    }
                    MARK_THEME_LENS => {
                        let drag_t = slot_drag.max(if theme_dragging { 1.0 } else { 0.0 });
                        let rest = LensParams {
                            bevel: 7.0,
                            depth: 7.0,
                            dispersion: 0.06,
                            magnification: 1.00,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 0.62 } else { 1.60 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.20 } else { 0.06 },
                            tint: if dark { rgb(0x2d374c) } else { rgb(0xffffff) },
                            tint_amount: if dark { 0.06 } else { 0.02 },
                            veil: if dark { 0.76 } else { 0.88 },
                            ..Default::default()
                        };
                        let active = LensParams {
                            bevel: 8.0,
                            depth: 14.0,
                            dispersion: 0.22,
                            magnification: 1.11,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 1.20 } else { 2.35 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.26 } else { 0.13 },
                            tint: if dark { rgb(0x9bc8ff) } else { rgb(0xf4f8ff) },
                            tint_amount: if dark { 0.06 } else { 0.02 },
                            veil: 0.05,
                            ..Default::default()
                        };
                        Fx::lens(lerp_lens(rest, active, drag_t))
                            .on(Shape::rounded(x, y, w, h, r))
                    }
                    MARK_SWITCH_KNOB => {
                        // Crisp white liquid-glass capsule at rest in both themes (`Switch.tsx`),
                        // melting into a clear magnifying crystal droplet while dragged/pressed.
                        let rest = LensParams {
                            bevel: (h * 0.44).min(8.5),
                            depth: 10.0,
                            dispersion: 0.14,
                            magnification: 1.04,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 0.85 } else { 1.9 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.22 } else { 0.10 },
                            tint: rgb(0xffffff),
                            tint_amount: 0.04,
                            veil: if dark { 0.80 } else { 0.82 },
                            ..Default::default()
                        };
                        let active = LensParams {
                            bevel: (h * 0.44).min(11.0),
                            depth: 17.0,
                            dispersion: 0.28,
                            magnification: 1.17,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 1.35 } else { 2.6 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.30 } else { 0.15 },
                            tint: rgb(0xffffff),
                            tint_amount: 0.04,
                            veil: 0.08,
                            ..Default::default()
                        };
                        Fx::lens(lerp_lens(rest, active, slot_drag))
                            .on(Shape::capsule(x, y, w, h))
                    }
                    MARK_SLIDER_KNOB => {
                        // Crisp white pill thumb at rest (`RangeSlider.tsx`), transforming into a
                        // crystal-clear magnifying lens refracting the colored fill track on drag.
                        let rest = LensParams {
                            bevel: (h * 0.44).min(7.5),
                            depth: 9.5,
                            dispersion: 0.14,
                            magnification: 1.04,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 0.85 } else { 1.9 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.22 } else { 0.11 },
                            tint: rgb(0xffffff),
                            tint_amount: 0.04,
                            veil: if dark { 0.82 } else { 0.84 },
                            ..Default::default()
                        };
                        let active = LensParams {
                            bevel: (h * 0.38).clamp(6.5, 9.5),
                            depth: 16.5,
                            dispersion: 0.26,
                            magnification: 1.16,
                            frost: 0.0,
                            frost_sigma: 4.0,
                            rim: if dark { 1.35 } else { 2.6 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.30 } else { 0.15 },
                            tint: rgb(0xffffff),
                            tint_amount: 0.04,
                            veil: 0.06,
                            ..Default::default()
                        };
                        Fx::lens(lerp_lens(rest, active, slot_drag))
                            .on(Shape::capsule(x, y, w, h))
                    }
                    _ => {
                        let params = LensParams {
                            bevel: 10.0,
                            depth: 14.0,
                            dispersion: 0.28,
                            magnification: 1.06,
                            frost: 0.0,
                            frost_sigma: 4.5,
                            rim: if dark { 1.1 } else { 2.2 },
                            light_angle: STUDIO_LIGHT_ANGLE,
                            shadow: if dark { 0.28 } else { 0.16 },
                            tint: if dark { rgb(0x8cd1ff) } else { rgb(0xe4eeff) },
                            tint_amount: 0.08,
                            veil: 0.10,
                            ..Default::default()
                        };
                        Fx::lens(params).on(Shape::capsule(x, y, w, h))
                    }
                }
            })
            .collect();

        let fx = self.fx.get_or_insert_with(|| {
            let mut r = FxRenderer::new(device, f.format, FxOptions::default());
            r.add_format(device, rune::render::OFFSCREEN_FORMAT);
            r.add_format(device, rune::render::OFFSCREEN_FORMAT_LINEAR);
            r
        });
        fx.set_srgb_blend(f.srgb_blend());

        let placements: Vec<_> = slots
            .iter()
            .map(|(_, i)| FxSlot::default().scale(i.params[3]).clip(i.clip, i.fade))
            .collect();

        if !layers.is_empty() {
            fx.prepare_with_slots(
                device,
                queue,
                &FxFrame {
                    viewport: [size.0, size.1],
                    scale: 1.0,
                    layers: &layers,
                    backdrop: None,
                    sources: &[],
                },
                &placements,
            );
        }

        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        f.ui.draw_with_backdrop(
            f.encoder,
            f.target,
            clear,
            &mut |phase, s: &EffectSite<'_>| match phase {
                EffectPhase::Backdrop(enc) => {
                    fx.add_format(device, s.format);
                    if let (Some(bd), Some(k)) =
                        (s.backdrop, slots.iter().position(|(at, _)| *at == s.index))
                    {
                        fx.blur_backdrop(device, queue, enc, bd, k);
                    }
                }
                EffectPhase::Draw(pass) => {
                    if let Some(k) = slots.iter().position(|(at, _)| *at == s.index) {
                        fx.draw_layer_in(pass, s.format, s.origin, k);
                    }
                }
            },
        );
    }
}
