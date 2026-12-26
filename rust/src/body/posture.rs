//! Her upper body's rise and pitch (`RigBodyLift`, bodyLift.ts): it rises a little with every
//! breath, with a nod and with raised hands, and leans with a nod, each on a spring; what a
//! performance directs (`torsoRise`, `torsoPitch`) takes its share of that over. The rise is a
//! smooth lift anchored at her hips; the pitch turns her chest about a point inside it, in
//! perspective, so her shoulders come forward or go back.

use crate::driver::{Driver, Key};
use crate::package::Playback;

/// A spring at 11/s, critically damped (`RigBodyLift.Response`).
#[derive(Debug, Clone, Copy, Default)]
struct Response {
    value: f64,
    velocity: f64,
}

impl Response {
    fn step(&mut self, target: f64, dt: f64) {
        if !(dt > 0.0 && dt.is_finite() && target.is_finite()) {
            return;
        }
        let d = self.value - target;
        let k = self.velocity + 11.0 * d;
        let decay = (-11.0 * dt).exp();
        self.value = target + (d + k * dt) * decay;
        self.velocity = (self.velocity - 11.0 * k * dt) * decay;
    }
}

/// Her own rise and pitch, apart from what is directed (`RigBodyLift.Motion`).
#[derive(Debug, Clone, Default)]
pub struct Posture {
    lift: Response,
    pitch: Response,
}

/// Where her upper body is, as the shader takes it: the lift `(center x, upper y, lower y,
/// amount)` and the pitch `(shoulder y, scale − 1, shift, 0)` (`pitchCoefficients`), in double
/// as the CPU works with them (`Anime25DBodyLift`); the shader takes them in single.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub lift: [f64; 4],
    pub pitch: [f64; 4],
}

impl Posture {
    /// `stepAutomatic`: a nod lifts and leans her, raised hands lift her, and so does her breath
    /// (`current` as she shows it, at `t`), while she is `breathing` (idle or voiced), as much of
    /// it as comes through (`weight`).
    pub(crate) fn step(&mut self, current: &Driver, t: f64, dt: f64, breathing: bool, weight: f64) {
        let breath = if breathing { crate::chest::breath_residual(t) * weight * 0.7 } else { 0.0 };
        let lift = current[Key::angleY] * 0.45 + current[Key::armY] * 0.2 + breath;
        self.lift.step(lift.clamp(-1.0, 1.0), dt);
        self.pitch.step((current[Key::angleY] * 0.35).clamp(-1.0, 1.0), dt);
    }

    /// What her nod recruits of her lean, less the share a performance directs (`recruited`).
    pub(crate) fn recruited(&self, pitch_share: f64) -> f64 {
        self.pitch.value * (1.0 - pitch_share)
    }

    /// `field`: her own rise and pitch, less the shares a performance directs (`lift_share`,
    /// `pitch_share`), with what it directs (`current`'s `bodyLift`, `bodyPitch`) on top.
    pub fn field(&self, playback: &Playback, current: &Driver, lift_share: f64, pitch_share: f64) -> Field {
        let a = &playback.anchors;
        let face = a.face.height() as f64;
        let (neck, pivot) = (a.neck_bottom as f64, a.body_pivot.y as f64);
        let span = (pivot - neck).max(1.0);
        // What her body adds of itself takes her no further than 1, or than what is asked past it (`bodyLiftShare`).
        let asked = current[Key::bodyLift];
        let most = asked.abs().max(1.0);
        let amount = (asked + self.lift.value * (1.0 - lift_share)).clamp(-most, most) * (face * 0.05).min(span * 0.035);
        let (pitch, depth) = self.pitch_in_depth(playback, current, pitch_share);
        let upper = neck + (face * 0.65).min(span * 0.5);
        Field { lift: [a.neck_pivot.x as f64, upper, pivot, amount], pitch: pitch_coefficients(neck, pivot, pitch, depth) }
    }

    /// How far she leans, and the depth of her trunk it leans in (`pitch`, `depth`).
    pub(crate) fn pitch_in_depth(&self, playback: &Playback, current: &Driver, pitch_share: f64) -> (f64, f64) {
        let a = &playback.anchors;
        let span = (a.body_pivot.y as f64 - a.neck_bottom as f64).max(1.0);
        let torso = &playback.shell_profile.torso;
        // A bust's posture is its shader's 2D correction; a standing figure leans in depth on its
        // bones (`figurePitch`).
        let pitch = if a.ground_y.is_some() { 0.0 } else { (current[Key::bodyPitch] + self.recruited(pitch_share)).clamp(-1.0, 1.0) * 0.18 };
        // A standing figure's trunk as deep as she turns on it (`figureProfile`).
        let radius = |t: &crate::package::TorsoProfile| if a.ground_y.is_some() { t.radius_x * crate::torso::FIGURE_TORSO_DEPTH } else { t.radius_z };
        (pitch, if torso.enabled { radius(torso).min(span * 0.45) } else { 0.0 })
    }
}

/// `pitchCoefficients`: worked out once here, the shader takes them as they are; the last is
/// the pitch itself, which the shader leaves alone and her touch looks at (`RigBodyLift.pitch`).
pub(crate) fn pitch_coefficients(top: f64, lower: f64, pitch: f64, depth: f64) -> [f64; 4] {
    let angle = pitch.clamp(-0.18, 0.18);
    if angle == 0.0 || depth <= 0.0 {
        return [top, 0.0, 0.0, pitch];
    }
    let span = (lower - top).max(1.0);
    let z = depth.min(span * 0.45);
    let local_y = -span * 0.55;
    let (sin, cos) = angle.sin_cos();
    let rotated_y = local_y * cos - z * sin;
    let rotated_z = local_y * sin + z * cos;
    let focal = (span * 6.0).max(z * 12.0);
    let scale = (focal - z) / (focal - rotated_z);
    [top, scale - 1.0, rotated_y * scale - local_y, pitch]
}

/// `bodyLiftLimit`: the most `bodyLift` this figure takes, either way (over 1, up to the driver's own 2.4): further, she is
/// drawn as at this. The shorter her body is drawn below her neck, for the size of her face, the less it has to give.
pub fn body_lift_limit(playback: &Playback) -> f64 {
    let a = &playback.anchors;
    let face = a.face.height() as f64;
    let (neck, pivot) = (a.neck_bottom as f64, a.body_pivot.y as f64);
    let span = (pivot - neck).max(1.0);
    let gives = (pivot - (neck + (face * 0.65).min(span * 0.5))).max(1.0);
    (gives * 0.08 / (face * 0.05).min(span * 0.035)).min(Key::bodyLift.range().1)
}

/// `RigBodyLift.project`: where `p` goes as her upper body leans and rises (as `lifted` in
/// rig.wgsl does it).
pub fn project(field: &Field, p: [f32; 2]) -> [f32; 2] {
    let q = project64(field, [p[0] as f64, p[1] as f64]);
    [q[0] as f32, q[1] as f32]
}

/// `project` in double, as the Mac works it out on the CPU.
pub(crate) fn project64(field: &Field, p: [f64; 2]) -> [f64; 2] {
    let [cx, upper, lower, amount] = field.lift;
    let [top, scale, shift, _] = field.pitch;
    let mut p = p;
    if scale != 0.0 || shift != 0.0 {
        let span = (lower - top).max(1.0);
        let t = ((lower - p[1]) / span).clamp(0.0, 1.0);
        let share = t * t * (3.0 - 2.0 * t);
        p[0] = cx + (p[0] - cx) * (1.0 + scale * share);
        p[1] += shift * share + if p[1] < top { (p[1] - top) * scale } else { scale * span * t * t * (1.0 - t) };
    }
    if amount != 0.0 {
        let span = (lower - upper).max(1.0);
        let t = ((lower - p[1]) / span).clamp(0.0, 1.0);
        let a = amount.clamp(-span * 0.08, span * 0.08);
        let gradient = a * 6.0 * t * (1.0 - t) / span;
        // The torso's only: what hangs beside it would swing out above the cut (`applyBodyLift`).
        let away = (((p[0] - cx).abs() / span - 0.5) / 0.5).clamp(0.0, 1.0);
        let widened = (1.0 / (1.0 + gradient).sqrt() - 1.0) * (1.0 - away * away * (3.0 - 2.0 * away));
        p[0] = cx + (p[0] - cx) * (1.0 + widened);
        p[1] -= a * t * t * (3.0 - 2.0 * t);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pitch_turns_her_chest_in_perspective_and_leaves_her_hips() {
        // The Mac's full pitch, 0.18 rad, about a chest 80 deep, shoulders at 200, hips at 600:
        // her shoulders go up and in by her chest's turning away (scale ≈ −1.7%, shift ≈ −6.7).
        let field = Field { lift: [150.0, 300.0, 600.0, 0.0], pitch: pitch_coefficients(200.0, 600.0, 0.18, 80.0) };
        let [top, scale, shift, _] = field.pitch;
        assert_eq!(top, 200.0);
        assert!((scale + 0.0172).abs() < 0.001 && (shift + 6.7).abs() < 0.2, "{scale} {shift}");
        let shoulder = project(&field, [250.0, 200.0]);
        assert!(shoulder[1] < 200.0 && shoulder[0] < 250.0, "{shoulder:?}");
        assert_eq!(project(&field, [250.0, 600.0]), [250.0, 600.0]);
        // The other way, down and out.
        let back = Field { pitch: pitch_coefficients(200.0, 600.0, -0.18, 80.0), ..field };
        let shoulder = project(&back, [250.0, 200.0]);
        assert!(shoulder[1] > 200.0 && shoulder[0] > 250.0, "{shoulder:?}");
        // Without a chest's depth (no torso), no pitch drawn, though she is still pitched.
        assert_eq!(pitch_coefficients(200.0, 600.0, 0.18, 0.0), [200.0, 0.0, 0.0, 0.18]);
    }

    #[test]
    fn a_rise_widens_her_torso_and_not_what_hangs_beside_it() {
        // `applyBodyLift`: past the height of the part that gives, a point keeps its sideways place.
        let field = Field { lift: [500.0, 800.0, 1200.0, -30.0], pitch: [0.0; 4] };
        assert_eq!(project64(&field, [900.0, 1000.0])[0], 900.0);
        assert_eq!(project64(&field, [90.0, 1100.0])[0], 90.0);
        let side = project64(&field, [700.0, 1000.0])[0];
        assert!((side - (500.0 + 200.0 / (1.0f64 - 30.0 * 1.5 / 400.0).sqrt())).abs() < 1e-9, "{side}");
    }

    #[test]
    fn a_figure_says_how_much_of_a_rise_she_takes_and_her_own_takes_her_no_further_than_asked() {
        // bodyLift.test.ts's own figures.
        let mut figure = crate::tests::sample();
        let mut limit = |face: f32, neck: f32, pivot: f32| {
            (figure.anchors.face.y0, figure.anchors.face.y1) = (0.0, face);
            (figure.anchors.neck_bottom, figure.anchors.body_pivot.y) = (neck, pivot);
            body_lift_limit(&figure)
        };
        assert!((limit(437.0, 850.0, 1511.0) - 1.3803).abs() < 1e-3 && (limit(481.0, 794.0, 1827.0) - 2.3963).abs() < 1e-3);
        assert_eq!(limit(100.0, 100.0, 2000.0), 2.4);
        assert!(limit(1000.0, 100.0, 400.0) > 1.14);
        // Full is a twentieth of a face of 100: 5 px. (`bodyLiftShare`'s cases.)
        limit(100.0, 100.0, 2000.0);
        for (asked, own, share) in [(0.9, 0.4, 1.0), (-0.9, -0.4, -1.0), (0.3, 0.4, 0.7), (2.0, 0.4, 2.0), (-2.0, 0.5, -1.5)] {
            let (mut posture, mut d) = (Posture::default(), Driver::default());
            posture.lift.value = own;
            d[Key::bodyLift] = asked;
            let amount = posture.field(&figure, &d, 0.0, 0.0).lift[3];
            assert!((amount - share * 5.0).abs() < 1e-9, "{asked} {own}: {amount}");
        }
    }

    #[test]
    fn her_breath_lifts_her_only_as_much_as_comes_through() {
        let d = Driver::default();
        let (mut still, mut breathing) = (Posture::default(), Posture::default());
        for i in 0..60 {
            still.step(&d, 0.85 + i as f64 / 60.0, 1.0 / 60.0, true, 0.0);
            breathing.step(&d, 0.85 + i as f64 / 60.0, 1.0 / 60.0, true, 1.0);
        }
        assert_eq!(still.lift.value, 0.0);
        assert!(breathing.lift.value.abs() > 0.01, "{}", breathing.lift.value);
    }

    #[test]
    fn a_nod_lifts_and_leans_her_on_a_spring() {
        let mut posture = Posture::default();
        let mut d = Driver::default();
        d[Key::angleY] = 0.8;
        posture.step(&d, 0.0, 1.0 / 60.0, true, 1.0);
        let early = (posture.lift.value, posture.pitch.value);
        for _ in 0..120 {
            posture.step(&d, 0.0, 1.0 / 60.0, true, 1.0);
        }
        assert!(early.0 < 0.2 && early.1 < 0.2, "{early:?}");
        assert!((posture.lift.value - 0.36).abs() < 0.01 && (posture.pitch.value - 0.28).abs() < 0.01, "{:?}", (posture.lift.value, posture.pitch.value));
    }
}
