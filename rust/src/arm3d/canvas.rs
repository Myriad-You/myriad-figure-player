//! The web's Canvas 2D `drawImage` and `getImageData`, as Chromium does them on the CPU (the
//! `willReadFrequently` canvas `composeArm3DPicture` draws on), to the bit.
//!
//! The browser decides these pictures, not the script: `composeArm3DPicture` hands the canvas
//! doubles, and Chromium's Skia draws with its legacy bitmap sampler:
//!
//! - every `drawImage` argument and the canvas transform are taken as floats (f32), and the
//!   source-to-destination matrix is made, joined to the transform and inverted in floats;
//! - the destination rectangle is filled without anti-aliasing (the transform keeps rectangles
//!   upright), every pixel whose middle lies in it, edges rounded as `floor(v + 0.5)`;
//! - each pixel's middle is mapped back to the image in 16.16 fixed point: the row start mapped
//!   in floats, then stepped by the inverse scale in 32.32;
//! - bilinear weights keep 4 bits (16ths of a pixel), the four premultiplied texels are mixed in
//!   integers and the sum truncated (`>> 8`);
//! - the sampler reads past the source rectangle into its neighbours in the image, held only at
//!   the image's own edges;
//! - each pixel goes over the canvas source-over in 8-bit premultiplied colour, the destination
//!   scaled by `255 - alpha` and rounded (`div255`);
//! - `getImageData` unpremultiplies in floats: `c / 255 · (1 / (a / 255)) · 255`, rounded half to even.
//!
//! Under `filter = blur()` each `drawImage` is drawn alone into a layer reaching past the canvas
//! by `⌈3σ⌉ + 1` pixels on each side (σ in canvas pixels, as the blur takes it), drawn there by
//! the canvas's matrix moved by as much, in floats (so not quite where the canvas would draw it),
//! blurred (`blur`), and laid on source-over.
//!
//! Measured on Chromium 156 on arm64 macOS against `composeArm3DPicture` itself: the arm pictures
//! of a real package, 128 random pictures (fractional rectangles, scaled draws, translucent
//! atlases) and about 140 blurred ones (σ from 0.5 to 8.4, scaled and not), every byte the same;
//! 58 of them are kept (`fixtures/canvas-oracle.json`). Not covered: a draw shrinking its source
//! below half in both directions (Chromium then draws from a smaller copy of the image), a
//! destination under one pixel across (drawn anti-aliased), a source rectangle past the image's
//! edges (the web clips it, and the destination with it), and other machines: Skia blends in each
//! machine's own vector code, and on x86 it may round source-over differently.
//!
//! Safari and Firefox draw their own way, so on them the web's pictures differ from these by a
//! level here and there: the web itself is not one picture across browsers. This follows the
//! one the parity runs use.

use super::prepare::AtlasPixels;

/// `drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh)` onto premultiplied pixels whose transform
/// scales by `scale`: `src` in the image's pixels, `dst` in the canvas's units. The pixels are
/// `width` × `height`, their first at `origin` on the canvas: a filter's layer, reaching past the
/// canvas, whose matrix is the canvas's moved by `-origin` (in floats, so it lands a little
/// differently than the canvas would). Whether it drew a pixel.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_image(canvas: &mut [u8], width: usize, height: usize, origin: [i64; 2], scale: [f64; 2], image: &AtlasPixels, src: [f64; 4], dst: [f64; 4]) -> bool {
    if image.width == 0 || image.height == 0 {
        return false;
    }
    let f = |v: f64| v as f32;
    let [sx, sy] = scale.map(f);
    let [src_x, src_y, src_w, src_h] = src.map(f);
    let [dst_x, dst_y, dst_w, dst_h] = dst.map(f);
    // The rectangles as Skia keeps them (left, top, right, bottom), the image's matrix from one
    // to the other, joined to the canvas's scale, and inverted.
    let (src_r, src_b, dst_r, dst_b) = (src_x + src_w, src_y + src_h, dst_x + dst_w, dst_y + dst_h);
    let (ax, ay) = ((dst_r - dst_x) / (src_r - src_x), (dst_b - dst_y) / (src_b - src_y));
    let (bx, by) = (dst_x - src_x * ax, dst_y - src_y * ay);
    let [ox, oy] = origin.map(|o| o as f32);
    let (mx, my, tx, ty) = (sx * ax, sy * ay, sx * bx - ox, sy * by - oy);
    let (ix, iy) = (1.0 / mx, 1.0 / my);
    let (itx, ity) = (-tx * ix, -ty * iy);
    if !(ix.is_finite() && iy.is_finite() && itx.is_finite() && ity.is_finite()) {
        return false;
    }
    // The pixels it covers, without anti-aliasing.
    let round = |v: f32| (v + 0.5).floor();
    let span = |a: f32, b: f32, n: usize| (round(a).clamp(0.0, n as f32) as i64, round(b).clamp(0.0, n as f32) as i64);
    let (x0, x1) = span(dst_x * sx - ox, dst_r * sx - ox, width);
    let (y0, y1) = span(dst_y * sy - oy, dst_b * sy - oy, height);
    if x0 >= x1 || y0 >= y1 {
        return false;
    }
    let (max_x, max_y) = (image.width as i64 - 1, image.height as i64 - 1);
    // The row's start, mapped in floats, in 32.32 less half a pixel; the step, the inverse scale.
    let start = (((x0 as f32 + 0.5) * ix + itx) as f64 * 4294967296.0) as i64 - (1 << 31);
    let step = (ix as f64 * 4294967296.0) as i64;
    let texel = |x: i64, y: i64| {
        let i = (y.clamp(0, max_y) as usize * image.width + x.clamp(0, max_x) as usize) * 4;
        &image.pixels[i..i + 4]
    };
    for y in y0..y1 {
        let fy = ((((y as f32 + 0.5) * iy + ity) * 65536.0) as i64).saturating_sub(1 << 15);
        let (ty0, wy) = (fy >> 16, (fy >> 12) & 15);
        let mut fx = start;
        for x in x0..x1 {
            let fixed = fx >> 16;
            fx = fx.wrapping_add(step);
            let (tx0, wx) = (fixed >> 16, (fixed >> 12) & 15);
            let (a, b, c, d) = (texel(tx0, ty0), texel(tx0 + 1, ty0), texel(tx0, ty0 + 1), texel(tx0 + 1, ty0 + 1));
            let w = [(16 - wx) * (16 - wy), wx * (16 - wy), (16 - wx) * wy, wx * wy];
            let s: [i64; 4] = std::array::from_fn(|k| (a[k] as i64 * w[0] + b[k] as i64 * w[1] + c[k] as i64 * w[2] + d[k] as i64 * w[3]) >> 8);
            let o = &mut canvas[(y as usize * width + x as usize) * 4..][..4];
            over(o, s);
        }
    }
    true
}

/// The `blur()` filter as Skia blurs on the CPU (its Gauss pass): `deviation` canvas pixels, the
/// transform not counted, a run of three box filters standing in for the Gaussian, across then
/// down, each direction kept to bytes as it goes. A box is `⌊deviation · 3√(2π) / 4 + ½⌋` pixels
/// wide (`D`); an even one is run twice, then once a pixel wider. Under 2 there is no blur. Each
/// direction's sum is divided by the boxes' product `N` (`D³`, or `D²(D + 1)`) as Skia divides it:
/// `(sum + ⌈N / 2⌉) · round(2³² / N) >> 32`, which rounds a little differently from `sum / N`
/// when `N` is odd. Beyond the pixels is clear.
pub(crate) fn blur(px: &mut [u8], width: usize, height: usize, deviation: f64) {
    // The deviation as Skia holds it, a float.
    let window = (deviation as f32 as f64 * 3.0 * (2.0 * std::f64::consts::PI).sqrt() / 4.0 + 0.5).floor();
    if window.is_nan() || window <= 1.0 {
        return;
    }
    let d = window as usize;
    let boxes = if d % 2 == 1 { [d, d, d] } else { [d, d, d + 1] };
    let norm = boxes.iter().map(|&n| n as u64).product::<u64>();
    let (half, divider) = (norm.div_ceil(2), ((1u64 << 32) + norm / 2) / norm);
    // The boxes run one after another as running sums are the kernel they make, whole numbers
    // both ways; its middle is `reach` in (it is always an odd number long).
    let reach = (boxes.iter().sum::<usize>() - 2) / 2;
    let (mut line, mut next) = (Vec::new(), Vec::new());
    for across in [true, false] {
        let (n, lines) = if across { (width, height) } else { (height, width) };
        let at = |l: usize, i: usize| if across { (l * width + i) * 4 } else { (i * width + l) * 4 };
        for l in 0..lines {
            for c in 0..4 {
                line.clear();
                line.extend((0..n).map(|i| px[at(l, i) + c] as u64));
                for &k in &boxes {
                    next.clear();
                    let mut sum = 0;
                    for i in 0..line.len() + k - 1 {
                        sum += line.get(i).copied().unwrap_or(0);
                        sum -= i.checked_sub(k).map_or(0, |j| line[j]);
                        next.push(sum);
                    }
                    std::mem::swap(&mut line, &mut next);
                }
                for i in 0..n {
                    px[at(l, i) + c] = (((line[i + reach] + half) * divider) >> 32).min(255) as u8;
                }
            }
        }
    }
}

/// Premultiplied `s` source-over onto `o`, in bytes.
pub(crate) fn over(o: &mut [u8], s: [i64; 4]) {
    let keep = 255 - s[3];
    for (o, s) in o.iter_mut().zip(s) {
        let v = *o as i64 * keep + 128;
        *o = (s + ((v + (v >> 8)) >> 8)).min(255) as u8;
    }
}

/// `getImageData`: the canvas's premultiplied bytes, straight.
pub(crate) fn image_data(canvas: &[u8]) -> Vec<u8> {
    let k = 1.0f32 / 255.0;
    canvas
        .chunks(4)
        .flat_map(|p| {
            if p[3] == 0 {
                return [0; 4];
            }
            let inv = 1.0 / (p[3] as f32 * k);
            let c = |v: u8| ((v as f32 * k * inv) * 255.0).round_ties_even().min(255.0) as u8;
            [c(p[0]), c(p[1]), c(p[2]), p[3]]
        })
        .collect()
}
