//! The colour shift of a `recolor` step, and its tint (docs/edit-record.md §4.2). Plain IEEE arithmetic only (no trigonometry, no
//! fused multiply-add), so every platform makes the same bytes.

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shift {
    /// Degrees, -180..=180.
    pub hue: i32,
    /// Percent toward full (+) or none (-), -100..=100.
    pub saturation: i32,
    pub lightness: i32,
    /// What each channel is multiplied by once shifted (`factors`); all 1, nothing.
    pub tint: [f64; 3],
}

/// What a tint multiplies red, green and blue by: `color` (0..=255) at `strength` percent, and 1 at none.
pub(crate) fn factors(color: [u8; 3], strength: u32) -> [f64; 3] {
    let share = f64::from(strength) / 100.0;
    color.map(|value| 1.0 - share * (1.0 - f64::from(value) / 255.0))
}

/// Moves `value` (0..=1) the given percent of the way toward 1 (positive) or toward 0 (negative).
fn toward(value: f64, percent: i32) -> f64 {
    let amount = f64::from(percent) / 100.0;
    if amount >= 0.0 { value + (1.0 - value) * amount } else { value * (1.0 + amount) }
}

fn channel(p: f64, q: f64, t: f64) -> f64 {
    let t = if t < 0.0 { t + 1.0 } else if t > 1.0 { t - 1.0 } else { t };
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn byte(value: f64) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

/// One pixel's colour, straight (not premultiplied). A grey keeps no hue to turn, so it only grows lighter or darker:
/// outlines and grey shading stay grey instead of taking on the hue's red. The tint then multiplies what the shift
/// made, before it is rounded: a white takes the tint's colour, a darker pixel a darker one.
pub(crate) fn shift(rgb: [u8; 3], by: Shift) -> [u8; 3] {
    let [r, g, b] = shifted(rgb, by);
    let [red, green, blue] = by.tint;
    [byte(r * red), byte(g * green), byte(b * blue)]
}

fn shifted(rgb: [u8; 3], by: Shift) -> [f64; 3] {
    let [r, g, b] = rgb.map(|value| f64::from(value) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let spread = max - min;
    if spread == 0.0 {
        let grey = toward(lightness, by.lightness);
        return [grey, grey, grey];
    }
    let saturation = if lightness > 0.5 { spread / (2.0 - max - min) } else { spread / (max + min) };
    let mut hue = if max == r {
        (g - b) / spread + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    } / 6.0;
    hue += f64::from(by.hue) / 360.0;
    hue -= hue.floor();
    let saturation = toward(saturation, by.saturation);
    let lightness = toward(lightness, by.lightness);
    if saturation == 0.0 {
        return [lightness, lightness, lightness];
    }
    let q = if lightness < 0.5 { lightness * (1.0 + saturation) } else { lightness + saturation - lightness * saturation };
    let p = 2.0 * lightness - q;
    [channel(p, q, hue + 1.0 / 3.0), channel(p, q, hue), channel(p, q, hue - 1.0 / 3.0)]
}
