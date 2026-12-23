//! Where on her figure a pointer is (`touchHitTest.ts`, `RigTouchPicking`): her hair, her face,
//! her body or what she wears, on her as last drawn.

use crate::mesh::Mesh;
use crate::package::{Atlas, Playback};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Hair,
    Face,
    Body,
    Accessory,
}

impl Region {
    pub fn name(self) -> &'static str {
        match self {
            Region::Hair => "hair",
            Region::Face => "face",
            Region::Body => "body",
            Region::Accessory => "accessory",
        }
    }

    /// The part of her a layer is (`RigTouchPicking.region`).
    fn of(role: &str) -> Option<Region> {
        match role {
            "front-hair" | "back-hair" => Some(Region::Hair),
            "headwear" | "earwear" | "eyewear" | "neckwear" | "handwear" => Some(Region::Accessory),
            "face" | "eyewhite" | "iris" | "eyelash" | "eyelash-l" | "eyelash-r" | "eyebrow" | "eyebrow-l" | "eyebrow-r" | "ears" | "ears-l" | "ears-r" | "mouth" | "eye-close" | "eye-close2" => Some(Region::Face),
            "neck" | "topwear" | "bottomwear" | "collar-front" | "collar-back" => Some(Region::Body),
            _ => None,
        }
    }
}

/// What of her is under a point (`VisibleTouchHit`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The part of her it is; none for a layer of no part she answers to, which is in the way all the same.
    pub region: Option<Region>,
    /// Which of `Playback::layers`.
    pub layer: usize,
    /// Which of the layer's triangles as drawn (`Mesh::drawn_span`), and where on the atlas as the package gives it, its
    /// width and height 1.
    pub triangle: usize,
    pub uv: [f64; 2],
}

/// What of her is at `point` on her canvas as drawn (`positions`, layers at `opacities`, in
/// `order`, rolled by `bend` and lifted by `lift`): the topmost layer opaque enough there to be
/// touched, as the Mac picks it (`RigTouchPicking.visibleHit`). A layer of no part she answers
/// to is still in the way; an iris only where its white shows; her scalp drawn over her face
/// is her hair (`crowns`); a crying eye's water is not where she is touched.
#[allow(clippy::too_many_arguments)]
pub fn hit_at(
    playback: &Playback,
    mesh: &Mesh,
    positions: &[[f32; 2]],
    opacities: &[[f32; 4]],
    bend: [f32; 4],
    lift: &crate::posture::Field,
    order: Option<&[usize]>,
    atlas: &Atlas,
    point: [f32; 2],
) -> Option<Hit> {
    // Her body risen or pitched, her mesh is bent and lifted where it is drawn and the point
    // picked on it there; else the point is turned back from her roll (`RigTouchPicking.meshHit`).
    let lifted = field_on(lift);
    let p = if lifted { [point[0] as f64, point[1] as f64] } else { unroll(point, bend) };
    let at = |vertex: usize| if lifted { drawn_at(positions[vertex], bend, lift) } else { positions[vertex] };
    // Only on her canvas (`touchPointInView`).
    let canvas = playback.pixel_canvas;
    if !((0.0..canvas.width).contains(&point[0]) && (0.0..canvas.height).contains(&point[1])) {
        return None;
    }
    // How opaque she is is asked of the atlas as the package gives it, nothing patched into it (`touchAtlas`).
    let came = playback.atlas_alpha.as_ref();
    let drawn = atlas.levels.first()?;
    let (aw, ah) = came.map_or((atlas.width as usize, atlas.height as usize), |a| (a.width, a.height));
    // Her mesh's places are shares of the atlas's rows on the GPU (`Playback::uv_rect`); here are all of them.
    let rows = playback.atlas_rows.map_or(1.0, |(height, rows)| rows as f64 / height as f64);
    if aw == 0 || ah == 0 || (came.is_none() && drawn.len() < aw * ah * 4) {
        return None;
    }
    // Between texels, as the GPU reads it (`RigTouchPicking.alpha`).
    let alpha = |(u, v): (f64, f64)| {
        if !(u.is_finite() && v.is_finite() && (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)) {
            return 0.0;
        }
        let (x, y) = (u * aw as f64 - 0.5, v * ah as f64 - 0.5);
        let (x0, y0, fx, fy) = (x.floor() as isize, y.floor() as isize, x - x.floor(), y - y.floor());
        let at = |x: isize, y: isize| {
            let texel = y.clamp(0, ah as isize - 1) as usize * aw + x.clamp(0, aw as isize - 1) as usize;
            came.map_or_else(|| drawn[texel * 4 + 3], |a| a.alpha[texel]) as f64 / 255.0
        };
        (at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx) * (1.0 - fy) + (at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx) * fy
    };
    // Where on a layer the point falls, its last-drawn triangle there first, and which that is: on the atlas as it is, and
    // as the package gives it, from which a layer cut out or painted here has been moved (`exact_atlas`).
    #[allow(clippy::type_complexity)]
    let triangle = |index: usize| -> Option<(usize, (f64, f64), (f64, f64))> {
        // Her neck through her front collar is picked where it is drawn, in its opening (`touchLayersFor`).
        let span = mesh.ranges.get(index)?.as_ref().map(|_| mesh.drawn_span(index))?;
        mesh.indices[span.start as usize..span.end as usize].chunks(3).enumerate().rev().find_map(|(at_triangle, tri)| {
            let tri = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let w = barycentric(p, at(tri[0]), at(tri[1]), at(tri[2]))?;
            let uv = |k: usize| mesh.vertices[tri[k]].uv.map(f64::from);
            let u = uv(0)[0] * w[0] + uv(1)[0] * w[1] + uv(2)[0] * w[2];
            let v = (uv(0)[1] * w[0] + uv(1)[1] * w[1] + uv(2)[1] * w[2]) * rows;
            let (is, was) = (playback.uv_rect(index), playback.layers[index].exact_atlas);
            let given = if came.is_some() && is[2] > 0.0 && is[3] > 0.0 { (was[0] + (u - is[0]) / is[2] * was[2], was[1] + (v / rows - is[1]) / is[3] * was[3]) } else { (u, v) };
            (u.is_finite() && v.is_finite()).then_some((at_triangle, (u, v), given))
        })
    };
    let hit = |index: usize| triangle(index).map(|(_, _, uv)| uv);
    let found = |index: usize, triangle: usize, uv: (f64, f64)| Some(Hit { region: Region::of(&playback.layers[index].role), layer: index, triangle, uv: [uv.0, uv.1] });
    let opacity = |index: usize| opacities.get(index).map_or(0.0, |s| s[0] as f64);
    let shown = |index: usize| {
        let o = opacity(index);
        o.is_finite() && o >= 0.004
    };
    let white = crate::package::Layer::white;
    let iris = crate::package::Layer::iris;
    let stacked: Vec<usize> = order.map_or_else(|| (0..playback.layers.len()).collect(), <[usize]>::to_vec);
    // An eye's white is there where it shows enough, her own kept for this though hidden (`retainWhenHidden`); a comic
    // eye's only while it shows.
    let eye_seen = |side: Option<crate::package::Side>| {
        side.is_some()
            && stacked.iter().any(|&i| {
                let l = &playback.layers[i];
                white(l) && l.side() == side && (shown(i) || l.name.starts_with("eyewhite")) && hit(i).is_some_and(|uv| alpha(uv) >= 0.25)
            })
    };
    // What it is cut to does not lie there, or what it is cut out of does (docs/format.md §5.15.2, `cutAway`).
    let cut_away = |index: usize| {
        let Some((_, clip)) = playback.drawing.as_ref().and_then(|d| d.clip_of(index)) else { return false };
        let touches = |among: &[usize]| among.iter().any(|&i| hit(i).is_some_and(|uv| alpha(uv) >= 0.5));
        clip.inside.as_ref().is_some_and(|inside| !touches(inside)) || touches(&clip.outside)
    };
    for index in stacked.iter().copied().rev() {
        let Some(layer) = playback.layers.get(index) else { continue };
        if !shown(index) || layer.fade.as_deref() == Some("eyeCry") {
            continue;
        }
        let Some((at_triangle, uv, given)) = triangle(index) else { continue };
        if iris(layer) && !eye_seen(layer.side()) {
            continue;
        }
        if let Some(crown) = playback.crown.as_ref().filter(|c| c.face == index)
            && alpha(given) >= 0.25
            && let Some(hair) = playback.layers.get(crown.back)
            && shown(crown.back)
            && !cut_away(crown.back)
            && hair.atlas.h > 0.0
            && let Some((hair_triangle, at, hair_given)) = triangle(crown.back)
        {
            let local = (at.1 - hair.atlas.y as f64) / hair.atlas.h as f64;
            let band = crown.band;
            let t = if band.end > band.start { ((local - band.start) / (band.end - band.start)).clamp(0.0, 1.0) } else { 0.0 };
            if alpha(hair_given) * opacity(crown.back) * (1.0 - t * t * (3.0 - 2.0 * t)) >= 0.1 {
                return found(crown.back, hair_triangle, hair_given);
            }
        }
        if cut_away(index) {
            continue;
        }
        if alpha(given) * opacity(index) * neck_opacity(playback, index, layer, uv.0 as f32, uv.1 as f32) as f64 >= 0.1 {
            return found(index, at_triangle, given);
        }
    }
    None
}

/// A touch at `point` on her modelled arm, of the gesture layer `layer`: it has no place on the atlas to tell.
pub(crate) fn on_arm(playback: &Playback, layer: usize, point: [f32; 2]) -> Option<Hit> {
    let canvas = playback.pixel_canvas;
    ((0.0..canvas.width).contains(&point[0]) && (0.0..canvas.height).contains(&point[1])).then(|| Hit { region: Region::of(&playback.layers[layer].role), layer, triangle: 0, uv: [0.0; 2] })
}

/// `RigTouchPicking.neckOpacity`: how much of her neck shows at `(u, v)` in the atlas, where it
/// fades into her open top's skin.
fn neck_opacity(playback: &Playback, index: usize, layer: &crate::package::Layer, u: f32, v: f32) -> f32 {
    let Some(neck) = playback.neck.as_ref().filter(|n| n.neck == index && n.fade_end > n.fade_start) else { return 1.0 };
    let r = layer.atlas;
    if r.w <= 0.0 || r.h <= 0.0 {
        return 0.0;
    }
    let (x, y) = (((u - r.x) / r.w) as f64, ((v - r.y) / r.h) as f64);
    let c = &neck.contour;
    let (mut start, mut end) = (neck.fade_start, neck.fade_end);
    if c.right > c.left {
        let column = ((x - c.left) / (c.right - c.left)).clamp(0.0, 1.0) * 15.0;
        let left = (column.floor() as usize).min(14);
        let weight = column - left as f64;
        start = c.bands[left * 2] as f64 * (1.0 - weight) + c.bands[left * 2 + 2] as f64 * weight;
        end = c.bands[left * 2 + 1] as f64 * (1.0 - weight) + c.bands[left * 2 + 3] as f64 * weight;
    }
    if end <= start {
        return if y < start { 1.0 } else { 0.0 };
    }
    let t = ((y - start) / (end - start)).clamp(0.0, 1.0);
    (1.0 - t * t * (3.0 - 2.0 * t)) as f32
}

fn barycentric(p: [f64; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<[f64; 3]> {
    let d = |p: [f32; 2]| [p[0] as f64, p[1] as f64];
    let (a, b, c) = (d(a), d(b), d(c));
    let (ab, ac) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let area = ab[0] * ac[1] - ab[1] * ac[0];
    if !area.is_finite() || area.abs() < 1e-12 {
        return None;
    }
    let q = [p[0] - a[0], p[1] - a[1]];
    let wb = (q[0] * ac[1] - q[1] * ac[0]) / area;
    let wc = (ab[0] * q[1] - ab[1] * q[0]) / area;
    let wa = 1.0 - wb - wc;
    ([wa, wb, wc].iter().all(|w| w.is_finite()) && wa.min(wb).min(wc) >= -1e-7).then_some([wa, wb, wc])
}

/// Whether her body is risen or pitched (`RigBodyLift`'s `amount`, `pitch`).
fn field_on(lift: &crate::posture::Field) -> bool {
    lift.lift[3] != 0.0 || lift.pitch[3] != 0.0
}

/// Her roll at `y` (`bend`: pivot, how high it reaches, the roll), as rig.wgsl's `bent` shares it.
fn roll_at(y: f64, bend: [f32; 4]) -> f64 {
    let [_, pivot_y, height, roll] = bend.map(f64::from);
    if height <= 0.0 {
        return roll;
    }
    let t = ((pivot_y - y) / height).clamp(0.0, 1.0);
    roll * t * t * (3.0 - 2.0 * t)
}

/// Where a vertex at `p` is drawn: rolled with her body, then risen and pitched (`lifted(bent())`
/// in rig.wgsl), worked in double and rounded to single as the Mac's picking keeps it.
fn drawn_at(p: [f32; 2], bend: [f32; 4], lift: &crate::posture::Field) -> [f32; 2] {
    let ([x, y], [pivot_x, pivot_y]) = ([p[0] as f64, p[1] as f64], [bend[0] as f64, bend[1] as f64]);
    let (s, c) = roll_at(y, bend).sin_cos();
    let q = crate::posture::project64(lift, [pivot_x + (x - pivot_x) * c - (y - pivot_y) * s, pivot_y + (x - pivot_x) * s + (y - pivot_y) * c]);
    [q[0] as f32, q[1] as f32]
}

/// Where a point drawn at `q` was before her roll turned it, found as the Mac does (four
/// rounds of turning it back by the roll where it was last thought to be, one if she rolls whole).
fn unroll(q: [f32; 2], bend: [f32; 4]) -> [f64; 2] {
    let (pivot_x, pivot_y) = (bend[0] as f64, bend[1] as f64);
    let (dx, dy) = (q[0] as f64 - pivot_x, q[1] as f64 - pivot_y);
    let (mut x, mut y) = (q[0] as f64, q[1] as f64);
    for _ in 0..if bend[2] > 0.0 { 4 } else { 1 } {
        let (s, c) = roll_at(y, bend).sin_cos();
        (x, y) = (c * dx + s * dy + pivot_x, -s * dx + c * dy + pivot_y);
    }
    [x, y]
}
