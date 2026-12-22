//! Her light (`docs/light.md`, `src/light/light.ts`): a key light across her (her side toward
//! the light lit, the far side in shade, rounded by her outline), a rim on her outline toward the
//! light, a faint glow outside it, a grade of the whole of her and an atmosphere behind her. The
//! light asked for is resolved ([`Light::resolve`]), eased toward ([`Light::ease`]), its atmosphere
//! laid out ([`atmosphere`]) and each pixel lit ([`pixel`]) as every port does; the shader in
//! `light.wgsl` computes [`pixel`]. Nothing here touches the GPU.

use serde_json::Value;

use crate::package::{loose, loose_fields, manifest_fields};

/// The light with every value in range and every default filled in (`ResolvedFigureLight`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The way toward the light on the canvas, a unit vector with y down.
    pub toward: [f64; 2],
    pub key_strength: f64,
    pub key_color: [f64; 3],
    pub key_shadow: f64,
    pub key_shadow_color: [f64; 3],
    pub key_spread: f64,
    pub key_round: f64,
    pub key_cel: f64,
    pub cast_strength: f64,
    pub cast_reach: f64,
    pub cast_rise: f64,
    pub cast_hair: f64,
    pub cast_hair_reach: f64,
    pub cast_hair_color: [f64; 3],
    pub rim_strength: f64,
    pub rim_width: f64,
    pub rim_wrap: f64,
    pub rim_color: [f64; 3],
    pub glow_strength: f64,
    pub glow_radius: f64,
    pub glow_color: [f64; 3],
    pub grade_amount: f64,
    pub grade_color: [f64; 3],
    pub bokeh: f64,
    pub dust: f64,
    pub atmosphere_color: [f64; 3],
    pub atmosphere_accent: [f64; 3],
    pub seed: i32,
}

pub const DEFAULT_ANGLE: f64 = 135.0;
const WARM_WHITE: [f64; 3] = [1.0, 0.96, 0.9];
const GOLD: [f64; 3] = [1.0, 0.75, 0.4];
const VIOLET: [f64; 3] = [0.72, 0.58, 1.0];
const HAIR_SHADE: [f64; 3] = [0.9, 0.68, 0.7];
const KEY_WARM: [f64; 3] = [1.0, 0.9, 0.75];
const SHADE_VIOLET: [f64; 3] = [0.45, 0.45, 0.8];
/// Heights of a light atlas: at and above the second, hair; at and below the first of the skin's, skin under it.
pub const HAIR_HEIGHT: [f64; 2] = [0.72, 0.86];
/// From the first of these heights to the second a surface is above hair (a modelled arm) and casts no hair's shadow.
pub const HAIR_OVER: [f64; 2] = [0.885, 0.9];
pub const SKIN_HEIGHT: [f64; 2] = [0.66, 0.72];
pub const CASTER_HEIGHT: [f64; 2] = [0.58, 0.64];
/// With a surface to read: how much of the key's `round` its normals count for, and how much of `spread` stays.
pub const SURFACE_FORM: f64 = 0.45;
pub const SURFACE_ACROSS: f64 = 0.9;
/// How high the light stands off the canvas, against its unit way across it.
pub const LIGHT_HEIGHT: f64 = 0.7;
/// The heights a modelled arm's surface is given, its bare hand and wrist the higher.
pub const ARM_HEIGHT: f64 = 0.9;
pub const HAND_HEIGHT: f64 = 1.0;
/// From the first of these heights to the second a surface stands clear of her (a modelled arm's hand).
pub const CLEAR_HEIGHT: [f64; 2] = [0.905, 0.915];
/// The surface's mip level a height about the pixel is read at, and the heights it clears between.
pub const CLEAR_LEVEL: f64 = 3.0;
pub const CLEAR_ABOUT: [f64; 2] = [0.93, 0.96];
/// How many heights a cast shadow reads on its way toward the light.
pub const CAST_STEPS: usize = 12;
/// How far round the outline the key light's rounding reaches, as a share of the canvas height.
pub const KEY_REACH: f64 = 0.022;
/// Seconds for a change of light to come 63% of the way.
pub const EASE_SECONDS: f64 = 1.2;
/// Strengths this close to 0 on their way out count as 0, so an eased-out light is off.
const OFF_BELOW: f64 = 1e-3;
/// How many out-of-focus lights and motes the atmosphere has, and the most each covers at its centre.
pub const BOKEH_COUNT: usize = 6;
pub const DUST_COUNT: usize = 24;
pub const BOKEH_PEAK: f64 = 0.7;
pub const DUST_PEAK: f64 = 1.0;
/// Rec. 709 weights: what "lightness kept" means for the grade.
pub const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// The lights a direction can pick from by name (`FIGURE_LIGHT_PRESETS`), in the TypeScript player's order: `backlight`,
/// `warm`, `cool` and `atmosphere` light her outline (`warm` and `cool` grade her too, `atmosphere` adds lights and
/// motes behind her); `lit` and `dramatic` light her herself, gently and strongly; `sunset` and `stage` as a scene would.
pub const PRESETS: [&str; 8] = ["backlight", "warm", "cool", "lit", "dramatic", "sunset", "stage", "atmosphere"];

/// The preset `name` as a `FigureLight` in JSON, for `Renderer::set_light`; none for a name that is not of `PRESETS`.
/// The TypeScript player's own numbers, written out by `rust/scripts/light-presets.ts`.
pub fn preset(name: &str) -> Option<Value> {
    static ALL: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../fixtures/light-presets.json")).expect("the presets are JSON")).get(name).cloned()
}

fn clamp(value: Option<&Value>, low: f64, high: f64, fallback: f64) -> f64 {
    match value.and_then(Value::as_f64) {
        Some(v) if v.is_finite() => v.max(low).min(high),
        _ => fallback,
    }
}

fn color(value: Option<&Value>, fallback: [f64; 3]) -> [f64; 3] {
    match value.and_then(Value::as_array) {
        Some(c) if c.len() == 3 => std::array::from_fn(|i| clamp(c.get(i), 0.0, 1.0, fallback[i])),
        _ => fallback,
    }
}

/// Exact zeros for the axis-aligned angles, so every port gets the same vector at 90, 180, …
fn round(value: f64) -> f64 {
    if value.abs() < 1e-12 { 0.0 } else { value }
}

impl Default for Light {
    /// All off.
    fn default() -> Self {
        Light::resolve(&Value::Null)
    }
}

impl Light {
    /// The light asked for (a `FigureLight` as JSON), in range with its defaults; `null` or nothing
    /// asked is all off. Never fails.
    pub fn resolve(light: &Value) -> Light {
        let empty = serde_json::Map::new();
        let part = |v: Option<&Value>| v.and_then(Value::as_object).unwrap_or(&empty).clone();
        let asked = part(Some(light));
        let (rim, glow, grade) = (part(asked.get("rim")), part(asked.get("glow")), part(asked.get("grade")));
        let (key, cast, atmosphere) = (part(asked.get("key")), part(asked.get("cast")), part(asked.get("atmosphere")));
        let angle = clamp(asked.get("angle"), -1e6, 1e6, DEFAULT_ANGLE) * std::f64::consts::PI / 180.0;
        Light {
            toward: [round(angle.cos()), round(-angle.sin())],
            key_strength: clamp(key.get("strength"), 0.0, 1.0, 0.0),
            key_color: color(key.get("color"), KEY_WARM),
            key_shadow: clamp(key.get("shadow"), 0.0, 1.0, 0.0),
            key_shadow_color: color(key.get("shadowColor"), SHADE_VIOLET),
            key_spread: clamp(key.get("spread"), 0.0, 3.0, 1.4),
            key_round: clamp(key.get("round"), 0.0, 1.0, 0.9),
            key_cel: clamp(key.get("cel"), 0.0, 1.0, 0.0),
            cast_strength: clamp(cast.get("strength"), 0.0, 1.0, 0.0),
            cast_reach: clamp(cast.get("reach"), 0.005, 0.1, 0.02),
            cast_rise: clamp(cast.get("rise"), 0.0, 0.5, 0.1),
            cast_hair: clamp(cast.get("hair"), 0.0, 1.0, 0.0),
            cast_hair_reach: clamp(cast.get("hairReach"), 0.003, 0.06, 0.011),
            cast_hair_color: color(cast.get("hairColor"), HAIR_SHADE),
            rim_strength: clamp(rim.get("strength"), 0.0, 1.0, 0.0),
            rim_width: clamp(rim.get("width"), 0.001, 0.02, 0.004),
            rim_wrap: clamp(rim.get("wrap"), 0.0, 1.0, 0.3),
            rim_color: color(rim.get("color"), WARM_WHITE),
            glow_strength: clamp(glow.get("strength"), 0.0, 1.0, 0.0),
            glow_radius: clamp(glow.get("radius"), 0.002, 0.05, 0.015),
            glow_color: color(glow.get("color"), WARM_WHITE),
            grade_amount: clamp(grade.get("amount"), 0.0, 1.0, 0.0),
            grade_color: color(grade.get("color"), [1.0, 1.0, 1.0]),
            bokeh: clamp(atmosphere.get("bokeh"), 0.0, 1.0, 0.0),
            dust: clamp(atmosphere.get("dust"), 0.0, 1.0, 0.0),
            atmosphere_color: color(atmosphere.get("color"), GOLD),
            atmosphere_accent: color(atmosphere.get("accent"), VIOLET),
            seed: clamp(atmosphere.get("seed"), -2147483648.0, 2147483647.0, 1.0).trunc() as i32,
        }
    }

    /// Whether nothing of it would be drawn.
    pub fn is_off(&self) -> bool {
        self.key_strength == 0.0
            && self.key_shadow == 0.0
            && self.rim_strength == 0.0
            && self.glow_strength == 0.0
            && self.grade_amount == 0.0
            && self.bokeh == 0.0
            && self.dust == 0.0
    }

    /// Moved toward `target` over `seconds` (clamped to 0…0.1), in place (`easeFigureLight`).
    pub fn ease(&mut self, target: &Light, seconds: f64) {
        let dt = if seconds.is_finite() { seconds.clamp(0.0, 0.1) } else { 0.0 };
        let share = -(-dt / EASE_SECONDS).exp_m1();
        let toward = |from: f64, to: f64| from + (to - from) * share;
        let fade = |from: f64, to: f64| {
            let next = toward(from, to);
            if to == 0.0 && next < OFF_BELOW { 0.0 } else { next }
        };
        let settle = |now: f64, asked: f64, from: f64, to: f64| {
            if now == 0.0 {
                to
            } else if asked == 0.0 {
                from
            } else {
                toward(from, to)
            }
        };
        let blend = |now: f64, asked: f64, from: &mut [f64; 3], to: &[f64; 3]| {
            for i in 0..3 {
                from[i] = settle(now, asked, from[i], to[i]);
            }
        };
        let angle = self.toward[1].atan2(self.toward[0]);
        let wanted = target.toward[1].atan2(target.toward[0]);
        if self.is_off() || !target.is_off() {
            let tau = 2.0 * std::f64::consts::PI;
            let mut turn = wanted - angle;
            turn -= js_round(turn / tau) * tau;
            let next = if self.is_off() { wanted } else { angle + turn * share };
            self.toward = [round(next.cos()), round(next.sin())];
        }
        let key_now = self.key_strength.max(self.key_shadow);
        let key_asked = target.key_strength.max(target.key_shadow);
        blend(key_now, key_asked, &mut self.key_color, &target.key_color);
        blend(key_now, key_asked, &mut self.key_shadow_color, &target.key_shadow_color);
        self.key_spread = settle(key_now, key_asked, self.key_spread, target.key_spread);
        self.key_round = settle(key_now, key_asked, self.key_round, target.key_round);
        self.key_cel = settle(key_now, key_asked, self.key_cel, target.key_cel);
        self.cast_reach = settle(self.cast_strength, target.cast_strength, self.cast_reach, target.cast_reach);
        self.cast_rise = settle(self.cast_strength, target.cast_strength, self.cast_rise, target.cast_rise);
        self.cast_hair_reach = settle(self.cast_hair, target.cast_hair, self.cast_hair_reach, target.cast_hair_reach);
        blend(self.cast_hair, target.cast_hair, &mut self.cast_hair_color, &target.cast_hair_color);
        self.rim_width = settle(self.rim_strength, target.rim_strength, self.rim_width, target.rim_width);
        self.rim_wrap = settle(self.rim_strength, target.rim_strength, self.rim_wrap, target.rim_wrap);
        blend(self.rim_strength, target.rim_strength, &mut self.rim_color, &target.rim_color);
        self.glow_radius = settle(self.glow_strength, target.glow_strength, self.glow_radius, target.glow_radius);
        blend(self.glow_strength, target.glow_strength, &mut self.glow_color, &target.glow_color);
        blend(self.grade_amount, target.grade_amount, &mut self.grade_color, &target.grade_color);
        let atmosphere_now = self.bokeh.max(self.dust);
        let atmosphere_asked = target.bokeh.max(target.dust);
        blend(atmosphere_now, atmosphere_asked, &mut self.atmosphere_color, &target.atmosphere_color);
        blend(atmosphere_now, atmosphere_asked, &mut self.atmosphere_accent, &target.atmosphere_accent);
        self.key_strength = fade(self.key_strength, target.key_strength);
        self.key_shadow = fade(self.key_shadow, target.key_shadow);
        self.cast_strength = fade(self.cast_strength, target.cast_strength);
        self.cast_hair = fade(self.cast_hair, target.cast_hair);
        self.rim_strength = fade(self.rim_strength, target.rim_strength);
        self.glow_strength = fade(self.glow_strength, target.glow_strength);
        self.grade_amount = fade(self.grade_amount, target.grade_amount);
        self.bokeh = fade(self.bokeh, target.bokeh);
        self.dust = fade(self.dust, target.dust);
        // Like the atmosphere's colours: the layout stays while it fades out, so its lights only dim.
        if atmosphere_now == 0.0 || atmosphere_asked > 0.0 {
            self.seed = target.seed;
        }
    }
}

/// JavaScript's `Math.round`: halves toward +∞.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The light asked and the light drawn, eased toward it as the stage ticks (`FigureLighting`).
#[derive(Clone, Debug, Default)]
pub struct Lighting {
    target: Light,
    current: Light,
}

impl Lighting {
    /// Asks for `light` (a `FigureLight` as JSON; `null` for none), eased toward from the light now;
    /// `immediate` takes it at once.
    pub fn set(&mut self, light: &Value, immediate: bool) {
        self.target = Light::resolve(light);
        if immediate {
            self.current = self.target;
        }
    }
    /// The light drawn now.
    pub fn now(&self) -> &Light {
        &self.current
    }
    /// Moves the light on by `seconds` toward what was asked: with the stage's ticks, not with each drawing.
    pub fn advance(&mut self, seconds: f64) {
        let target = self.target;
        self.current.ease(&target, seconds);
    }
}

/// One light or mote at a moment: its centre as a share of the canvas width and height, its radius
/// as a share of the canvas height, how bright, and where its colour lies between `color` and `accent`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub alpha: f64,
    pub hue: f64,
}

/// mulberry32: the same 32-bit stream in every port (`figureLightRandom`).
pub fn random(seed: i32) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_add(0x6D2B79F5_u32 as i32);
        let s = state as u32;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

/// `value` wrapped into −margin…1 + margin, so a spot leaves wholly past one edge before it comes in at the other.
fn wrap_past(value: f64, margin: f64) -> f64 {
    let span = 1.0 + 2.0 * margin;
    let t = (value + margin) / span;
    (t - t.floor()) * span - margin
}

/// The atmosphere at `time` seconds: [`BOKEH_COUNT`] lights, then [`DUST_COUNT`] motes (`figureAtmosphere`).
pub fn atmosphere(seed: i32, time: f64) -> (Vec<Spot>, Vec<Spot>) {
    let mut random = random(seed);
    let t = if time.is_finite() { time } else { 0.0 };
    let tau = std::f64::consts::PI * 2.0;
    let mut bokeh = Vec::with_capacity(BOKEH_COUNT);
    for _ in 0..BOKEH_COUNT {
        let side = if random() < 0.5 { random() * 0.3 } else { 0.7 + random() * 0.3 };
        let height = random() * 0.55;
        let drift = 0.003 + random() * 0.004;
        let sway = random() * tau;
        let breath = 0.05 + random() * 0.07;
        let radius = 0.04 + random() * 0.06;
        let bright = 0.3 + 0.7 * random().powi(2);
        let hue = random();
        bokeh.push(Spot {
            x: wrap_past(side + 0.015 * (t * 0.11 + sway).sin(), 2.0 * radius),
            y: wrap_past(height - t * drift, radius),
            radius,
            alpha: bright * (0.75 + 0.25 * (t * breath * tau + sway).sin()),
            hue,
        });
    }
    let mut dust = Vec::with_capacity(DUST_COUNT);
    for _ in 0..DUST_COUNT {
        let x = random();
        let y = random();
        let rise = 0.008 + random() * 0.012;
        let sway = random() * tau;
        let twinkle = 0.15 + random() * 0.35;
        let radius = 0.0025 + random() * 0.0025;
        let hue = random();
        dust.push(Spot {
            x: wrap_past(x + 0.02 * (t * 0.23 + sway).sin(), 2.0 * radius),
            y: wrap_past(y - t * rise, radius),
            radius,
            alpha: 0.5 + 0.5 * (t * twinkle * tau + sway).sin(),
            hue,
        });
    }
    (bokeh, dust)
}

/// Her surface at a pixel, where the package has a light atlas (`FigureLightSample.surface`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub normal: [f64; 2],
    pub height: f64,
    /// The heights met on the way toward the light, [`CAST_STEPS`] of them.
    pub ahead: Vec<f64>,
    /// At each of `ahead`, the most of it and of the eight heights about it (docs/light.md §4); `ahead` without them.
    pub ahead_most: Option<Vec<f64>>,
    /// The heights half of and all of `cast.hairReach` toward the light.
    pub hair_ahead: Option<[f64; 2]>,
    /// At each of `hair_ahead`, the most of it and of the five heights about it (docs/light.md §4); `hair_ahead` without them.
    pub hair_ahead_most: Option<[f64; 2]>,
    /// The height about the pixel; `height` without one.
    pub about: Option<f64>,
}

/// What one pixel's lighting reads (`FigureLightSample`). Colours premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub figure: [f64; 4],
    pub place: [f64; 2],
    pub slope: [f64; 2],
    pub surface: Option<Surface>,
    pub toward: f64,
    pub near: f64,
    pub far: f64,
    pub wide: f64,
    pub behind: [f64; 4],
}

fn ramp(edges: [f64; 2], v: f64) -> f64 {
    let s = ((v - edges[0]) / (edges[1] - edges[0])).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// The lit pixel, premultiplied (`figureLightPixel`): her graded and rimmed, over the glow, over the atmosphere.
// Channel by channel, as light.ts writes it.
#[allow(clippy::needless_range_loop)]
pub fn pixel(light: &Light, sample: &Sample) -> [f64; 4] {
    let [r, g, b, a] = sample.figure;
    let mut straight = if a > 0.0 { [r / a, g / a, b / a] } else { [0.0; 3] };
    let luma = |c: &[f64; 3]| c[0] * LUMA[0] + c[1] * LUMA[1] + c[2] * LUMA[2];
    if light.grade_amount > 0.0 {
        let before = luma(&straight);
        let tinted: [f64; 3] = std::array::from_fn(|i| straight[i] * light.grade_color[i]);
        let after = luma(&tinted);
        let keep = if after > 1e-4 { before / after } else { 1.0 };
        for i in 0..3 {
            straight[i] += ((tinted[i] * keep).min(1.0) - straight[i]) * light.grade_amount;
        }
    }
    if light.key_strength > 0.0 || light.key_shadow > 0.0 {
        let [u, v] = sample.place;
        let [sx, sy] = sample.slope;
        let [tx, ty] = light.toward;
        let unit = |value: f64| value.clamp(-1.0, 1.0);
        let across = unit(((u - 0.5) * tx + (v - 0.5) * ty) * light.key_spread);
        let facing = unit(-(sx * tx + sy * ty) * 1.5);
        let mut t = unit(across + facing * light.key_round);
        let mut cast = 0.0;
        let mut hair_shade = 0.0;
        if let Some(surface) = &sample.surface {
            let [nx, ny] = surface.normal;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt() + 0.05;
            let length = (nx * nx + ny * ny + nz * nz).sqrt();
            let reach = (1.0 + LIGHT_HEIGHT * LIGHT_HEIGHT).sqrt();
            let flat = LIGHT_HEIGHT / reach;
            let form = unit(((nx * tx + ny * ty + nz * LIGHT_HEIGHT) / (length * reach) - flat) * 1.8);
            let clear = ramp(CLEAR_HEIGHT, surface.height) * ramp(CLEAR_ABOUT, surface.about.unwrap_or(surface.height));
            t = unit(across * SURFACE_ACROSS * (1.0 - clear) + form * light.key_round * SURFACE_FORM);
            let skin = 1.0 - ramp(SKIN_HEIGHT, surface.height);
            let mut shade: f64 = 0.0;
            for i in 1..=CAST_STEPS {
                let f = i as f64 / CAST_STEPS as f64;
                let h = surface.ahead.get(i - 1).copied().unwrap_or(0.0);
                let most = surface.ahead_most.as_ref().and_then(|v| v.get(i - 1)).copied().unwrap_or(h);
                // Hair's soft edge over a garment reads as some height between the two, a collar's: what is about it tells.
                let over = h - surface.height - light.cast_rise * f;
                let s = ((over - 0.03) / 0.06).clamp(0.0, 1.0);
                shade = shade.max(s * s * (3.0 - 2.0 * s) * (1.0 - 0.6 * f) * (1.0 - skin * ramp(CASTER_HEIGHT, most)));
            }
            cast = shade * light.cast_strength;
            let [half, all] = surface.hair_ahead.unwrap_or([0.0, 0.0]);
            let [half_most, all_most] = surface.hair_ahead_most.unwrap_or([half, all]);
            // A modelled arm's blurred edge goes down through hair's height: what is about it tells it from hair.
            let hair_at = |h: f64, most: f64| ramp(HAIR_HEIGHT, h) * (1.0 - ramp(HAIR_OVER, most));
            hair_shade = 0.5 * (hair_at(half, half_most) + hair_at(all, all_most)) * skin * light.cast_hair;
        }
        if light.key_cel > 0.0 {
            let step = |v: f64| ramp([0.18, 0.3], v);
            t += ((step(t) - step(-t)) * 0.8 - t) * light.key_cel;
        }
        t += (t.min(-0.8) - t) * cast;
        for i in 0..3 {
            let gain = 1.0 + light.key_color[i] * light.key_strength * t.max(0.0) - (1.0 - light.key_shadow_color[i]) * light.key_shadow * (-t).max(0.0);
            let lit = straight[i] * gain;
            // Lit, it rolls off toward 1 above 0.75 rather than clipping, never below the colour unlit.
            let rolled = if lit > 0.75 { 0.75 + 0.25 * (1.0 - (-(lit - 0.75) / 0.25).exp()) } else { lit };
            straight[i] = if lit < straight[i] { lit } else { straight[i].max(rolled) };
            straight[i] *= 1.0 + (light.cast_hair_color[i] - 1.0) * hair_shade;
        }
    }
    if light.rim_strength > 0.0 {
        let facing = 1.0 - sample.toward;
        let around = (2.0 * (1.0 - sample.near)).clamp(0.0, 1.0);
        let rim = light.rim_strength * (facing + (around - facing) * light.rim_wrap);
        for i in 0..3 {
            straight[i] = 1.0 - (1.0 - straight[i]) * (1.0 - light.rim_color[i] * rim);
        }
    }
    let glow = light.glow_strength * sample.far * (1.0 - a);
    // The atmosphere keeps its distance from the outline.
    let under = (1.0 - glow) * (1.0 - (2.0 * sample.wide).min(1.0));
    let mut out = [0.0; 4];
    for i in 0..3 {
        let behind = light.glow_color[i] * glow + sample.behind[i] * under;
        out[i] = straight[i] * a + behind * (1.0 - a);
    }
    out[3] = a + (glow + sample.behind[3] * under) * (1.0 - a);
    out
}

/// The atmosphere at a point, premultiplied (`figureAtmosphereBehind`): (x, y) in a frame of
/// `width` × `height` pixels.
#[allow(clippy::needless_range_loop)]
pub fn behind(light: &Light, spots: &(Vec<Spot>, Vec<Spot>), x: f64, y: f64, width: f64, height: f64) -> [f64; 4] {
    let smooth = |low: f64, high: f64, v: f64| ramp([low, high], v);
    let mut out = [0.0; 4];
    let mut over = |spot: &Spot, a: f64| {
        for i in 0..3 {
            let c = light.atmosphere_color[i] + (light.atmosphere_accent[i] - light.atmosphere_color[i]) * spot.hue;
            out[i] = c * a + out[i] * (1.0 - a);
        }
        out[3] = a + out[3] * (1.0 - a);
    };
    let distance = |spot: &Spot| (x - spot.x * width).hypot(y - spot.y * height) / (spot.radius * height);
    if light.bokeh > 0.0 {
        for spot in &spots.0 {
            let d = distance(spot);
            over(spot, spot.alpha * light.bokeh * BOKEH_PEAK * (1.0 - smooth(0.35, 1.0, d)) * (0.85 + 0.15 * smooth(0.55, 0.95, d)));
        }
    }
    if light.dust > 0.0 {
        for spot in &spots.1 {
            over(spot, spot.alpha * light.dust * DUST_PEAK * (1.0 - smooth(0.0, 1.0, distance(spot))));
        }
    }
    out
}

/// What the light atlas needs of a layer: where it lies in the atlas (shares of its size), its role, its depth.
#[derive(Clone, Debug, PartialEq)]
pub struct AtlasLayer {
    pub atlas: Option<[f64; 4]>,
    pub role: String,
    pub depth: Option<f64>,
}

/// Layers the light passes through: features drawn on the face and effects over it.
const FLAT_ROLES: [&str; 9] = ["mouth", "nose", "eye", "iri", "maniac", "lovestruck", "anger", "speechless", "accent"];
const SOLID: u8 = 128;
const MARGIN: usize = 48;
const SCALES: [(usize, f64); 3] = [(3, 0.25), (9, 0.35), (22, 0.4)];
const FACE_SCALES: [(usize, f64); 2] = [(24, 0.4), (44, 0.6)];
const LEAN: f64 = 0.9;
const FACE_LEAN: f64 = 0.25;
const MOST_LEAN: f64 = 0.92;
const DEPTH_SHARE: f64 = 0.85;
const ROUND_SHARE: f64 = 0.03;

/// Two box passes as `lightAtlas.ts` has them: kept in 32-bit floats, summed in 64.
fn box_blur(source: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut across = vec![0f32; width * height];
    let mut out = vec![0f32; width * height];
    let count = (2 * radius + 1) as f64;
    let r = radius as isize;
    let (w, h) = (width as isize, height as isize);
    for y in 0..height {
        let row = y * width;
        let mut sum = 0f64;
        for x in -r..=r {
            sum += source[row + x.clamp(0, w - 1) as usize] as f64;
        }
        for x in 0..w {
            across[row + x as usize] = (sum / count) as f32;
            sum += source[row + (x + r + 1).min(w - 1) as usize] as f64 - source[row + (x - r).max(0) as usize] as f64;
        }
    }
    for x in 0..width {
        let mut sum = 0f64;
        for y in -r..=r {
            sum += across[y.clamp(0, h - 1) as usize * width + x] as f64;
        }
        for y in 0..h {
            out[y as usize * width + x] = (sum / count) as f32;
            sum += across[(y + r + 1).min(h - 1) as usize * width + x] as f64 - across[(y - r).max(0) as usize * width + x] as f64;
        }
    }
    out
}

/// The same small offset for the same texel and channel everywhere: 8 bits a channel then band less.
fn dither(index: usize, channel: usize) -> f64 {
    let mut h = ((index * 4 + channel + 1) as u32).wrapping_mul(0x9E3779B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EBCA6B);
    h ^= h >> 13;
    h as f64 / 4294967296.0
}

/// JavaScript's `Math.max` and `Math.min`: NaN if either is.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// The light atlas for an atlas of `width` × `height` RGBA texels (straight alpha) and its layers
/// (`makeFigureLightAtlas`, `docs/light.md` §7): RGBA, not premultiplied, laid out as the atlas is.
pub fn make_atlas(pixels: &[u8], width: usize, height: usize, layers: &[AtlasLayer]) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    if pixels.len() < out.len() {
        return out;
    }
    let store = |v: f64| v.floor().clamp(0.0, 255.0) as u8;
    for layer in layers {
        let Some(rect) = layer.atlas else { continue };
        if FLAT_ROLES.iter().any(|r| layer.role.starts_with(r)) {
            continue;
        }
        // As `lightAtlas.ts` places it, in doubles: a rectangle with a part missing (NaN) or lying off
        // the atlas is no rectangle, and is passed over.
        let (fw, fh) = (width as f64, height as f64);
        let left = js_max(0.0, js_round(rect[0] * fw));
        let top = js_max(0.0, js_round(rect[1] * fh));
        let w = js_min(fw - left, js_round(rect[2] * fw));
        let h = js_min(fh - top, js_round(rect[3] * fh));
        if !(w >= 2.0 && h >= 2.0) {
            continue;
        }
        // Now in the atlas: w ≥ 2 leaves `left` at most two short of its width, and so for `top`.
        let (left, top, w, h) = (left as usize, top as usize, w as usize, h as usize);
        let (pw, ph) = (w + 2 * MARGIN, h + 2 * MARGIN);
        let mut alpha = vec![0f32; pw * ph];
        for y in 0..h {
            for x in 0..w {
                let a = pixels[((top + y) * width + left + x) * 4 + 3];
                alpha[(y + MARGIN) * pw + x + MARGIN] = if a >= SOLID { (a as f64 / 255.0) as f32 } else { 0.0 };
            }
        }
        let mut rounding = vec![0f32; pw * ph];
        let mut slope_x = vec![0f32; pw * ph];
        let mut slope_y = vec![0f32; pw * ph];
        let scales: &[(usize, f64)] = if layer.role == "face" { &FACE_SCALES } else { &SCALES };
        for &(radius, weight) in scales {
            let blurred = box_blur(&box_blur(&alpha, pw, ph, radius), pw, ph, radius);
            for y in 1..ph - 1 {
                for x in 1..pw - 1 {
                    let i = y * pw + x;
                    rounding[i] = (rounding[i] as f64 + weight * blurred[i] as f64) as f32;
                    slope_x[i] = (slope_x[i] as f64 + weight * radius as f64 * (blurred[i + 1] as f64 - blurred[i - 1] as f64)) as f32;
                    slope_y[i] = (slope_y[i] as f64 + weight * radius as f64 * (blurred[i + pw] as f64 - blurred[i - pw] as f64)) as f32;
                }
            }
        }
        let lean_by = if layer.role == "face" { FACE_LEAN } else { LEAN };
        let depth = layer.depth.filter(|d| d.is_finite()).unwrap_or(1.0);
        let base = ((depth - 0.5) / 0.8).clamp(0.0, 1.0) * DEPTH_SHARE;
        for y in 0..h {
            for x in 0..w {
                let texel = (top + y) * width + left + x;
                let a = pixels[texel * 4 + 3];
                if a < SOLID {
                    continue;
                }
                let i = (y + MARGIN) * pw + x + MARGIN;
                let mut nx = -(slope_x[i] as f64) * lean_by;
                let mut ny = -(slope_y[i] as f64) * lean_by;
                let lean = (nx * nx + ny * ny).sqrt();
                if lean > MOST_LEAN {
                    nx *= MOST_LEAN / lean;
                    ny *= MOST_LEAN / lean;
                }
                out[texel * 4] = store((nx * 0.5 + 0.5) * 255.0 + dither(texel, 0));
                out[texel * 4 + 1] = store((ny * 0.5 + 0.5) * 255.0 + dither(texel, 1));
                out[texel * 4 + 2] = store((base + ROUND_SHARE * rounding[i] as f64).min(1.0) * 255.0 + dither(texel, 2));
                out[texel * 4 + 3] = a;
            }
        }
    }
    out
}

/// The mip level whose texels are about half of `pixels` across: four taps of it blur over about `pixels` (`lodFor`).
pub fn lod_for(pixels: f64) -> f64 {
    (pixels.max(1.0).log2() - 1.0).clamp(0.0, 6.0)
}

/// How many mip levels the frame's copy has at most: its blur reaches 2^(LEVELS−1) buffer pixels.
pub const LEVELS: u32 = 7;
/// How many floats `light.wgsl`'s `LightUniforms` takes.
pub const UNIFORM_FLOATS: usize = 18 * 4 + BOKEH_COUNT * 4 + 8 + DUST_COUNT * 4 + 24;

/// `light.wgsl`'s uniforms (`lightPass.ts` `send`): `light` over a buffer of `width` × `height`
/// pixels, with her surface to read or not, its atmosphere as at `time` seconds.
pub fn uniforms(light: &Light, width: f64, height: f64, surface: bool, time: f64) -> Vec<f32> {
    let mut u: Vec<f64> = Vec::with_capacity(UNIFORM_FLOATS);
    let c = |c: [f64; 3], w: f64| [c[0], c[1], c[2], w];
    let key = KEY_REACH * height;
    let (rim, glow) = (light.rim_width * height, light.glow_radius * height);
    let rows = [
        [width, height, 0.0, 0.0],
        [light.toward[0], light.toward[1], 0.0, 0.0],
        [light.key_strength, light.key_shadow, light.key_spread, light.key_round],
        c(light.key_color, 0.0),
        c(light.key_shadow_color, 0.0),
        [key, lod_for(key), 0.0, 0.0],
        [if surface { light.cast_strength.max(1e-4) } else { 0.0 }, light.cast_reach * height, light.cast_rise, LIGHT_HEIGHT],
        [SURFACE_FORM, light.key_cel, SURFACE_ACROSS, 0.0],
        [light.cast_hair, light.cast_hair_reach * height, 0.0, 0.0],
        c(light.cast_hair_color, 0.0),
        [light.rim_strength, rim, light.rim_wrap, lod_for(rim)],
        c(light.rim_color, 0.0),
        [light.glow_strength, glow, lod_for(glow), 0.0],
        c(light.glow_color, 0.0),
        c(light.grade_color, light.grade_amount),
        [light.bokeh, light.dust, 0.0, 0.0],
        c(light.atmosphere_color, 0.0),
        c(light.atmosphere_accent, 0.0),
    ];
    rows.iter().for_each(|r| u.extend_from_slice(r));
    let (bokeh, dust) = if light.bokeh > 0.0 || light.dust > 0.0 {
        atmosphere(light.seed, time)
    } else {
        (vec![Spot { x: 0.0, y: 0.0, radius: 1.0, alpha: 0.0, hue: 0.0 }; BOKEH_COUNT], vec![Spot { x: 0.0, y: 0.0, radius: 1.0, alpha: 0.0, hue: 0.0 }; DUST_COUNT])
    };
    for (spots, quads) in [(&bokeh, 2), (&dust, 6)] {
        for s in spots {
            u.extend_from_slice(&[s.x * width, s.y * height, s.radius * height, s.alpha]);
        }
        let mut hues = vec![0.0; quads * 4];
        for (i, s) in spots.iter().enumerate() {
            hues[i] = s.hue;
        }
        u.extend_from_slice(&hues);
    }
    debug_assert_eq!(u.len(), UNIFORM_FLOATS);
    u.into_iter().map(|v| v as f32).collect()
}

/// Her package's light atlas, as a host makes it (`makeFigureLightAtlas` over the package's own
/// atlas and layers): from the manifest and the atlas PNG as they came, before anything here clears,
/// fills or cuts them. Its width and height are the PNG's; straight RGBA.
pub fn atlas_of(manifest: &[u8], atlas_png: &[u8]) -> Result<(u32, u32, Vec<u8>), crate::package::RigError> {
    let invalid = crate::package::RigError("rig manifest invalid");
    let said = || {
        let fields = manifest_fields(manifest)?;
        let playback = match fields.get("anime25dPlayback") {
            Some(playback) => loose_fields(playback)?,
            None => fields,
        };
        loose::<Vec<Value>>(playback.get("layers")?)
    };
    let layers: Vec<AtlasLayer> = said()
        .ok_or(invalid)?
        .iter()
        .map(|l| AtlasLayer {
            atlas: l.get("atlas").and_then(Value::as_object).map(|a| ["x", "y", "w", "h"].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN))),
            role: l.get("role").and_then(Value::as_str).unwrap_or("").to_string(),
            depth: l.get("depth").and_then(Value::as_f64),
        })
        .collect();
    let (width, height, rgba) = crate::package::Atlas::straight(atlas_png)?;
    Ok((width, height, make_atlas(&rgba, width as usize, height as usize, &layers)))
}
