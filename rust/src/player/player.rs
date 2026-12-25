//! Her figure moved on its own (player.ts `FigurePlayer`, stage.ts `tick`): the stage moved by a driving, the basic
//! one unless another is given. Each tick, the seconds since the last are caught up on at most a quarter second, in
//! even substeps of at most 50 ms; each substep her driving writes her driver, her head and body follow it with their
//! weight, her body answers a hand she raises, and the stage steps. Drawing is the renderer's: `tick` gives the pose,
//! `positions` its vertices.

use crate::driver::{Driver, Key};
use crate::driving::{BasicDriving, BoundBody, Driving, FrameSample};
use crate::gesture_carry::GestureCarry;
use crate::arm3d::reach::Aim as ArmAim;
use crate::hit::{Hit, Region};
use crate::loop_rate::loop_length;
use crate::mesh::Mesh;
use crate::package::{Rig, RigError, Side};
use crate::pose::FigurePose;
use crate::response::Inertia;
use crate::stage::{Pose, PoseFrame, Stage, StageFrame};

/// The longest substep (frameClock.ts `MAX_ANIMATION_STEP_SECONDS`).
pub const SUBSTEP: f64 = 0.05;
/// The most a tick catches up on (`MAX_ANIMATION_CATCHUP_SECONDS`): a page or app coming back does not fast-forward.
pub const CATCHUP: f64 = 0.25;

/// A tick's clock (stage.ts `tick`): the seconds that passed (at least a millisecond), how much of them is caught up
/// on, and the substeps it is caught up on in.
pub fn clock(delta: f64) -> (f64, f64, usize) {
    let elapsed = if delta.is_finite() { delta.max(0.001) } else { 0.001 };
    let catchup = elapsed.min(CATCHUP);
    (elapsed, catchup, ((catchup / SUBSTEP).ceil() as usize).max(1))
}

/// The body controls a driving may direct, as `StageFrame::authority` has them.
const DIRECTED: [Key; 7] = [Key::torsoTurn, Key::bodyLift, Key::bodyPitch, Key::armRaiseL, Key::armRaiseR, Key::armSwingL, Key::armSwingR];

/// A package read and made ready beside the live one (stage.ts `prepareSwap`), to take its place (`FigurePlayer::swap`):
/// all that can fail is done here, nothing of her live figure touched, so a host can make it while she goes on being
/// drawn (on another thread, say), and she stays as she was if it fails.
pub struct Prepared {
    rig: Rig,
    mesh: Mesh,
    stage: Stage,
}

impl Prepared {
    /// Reads a package (`manifest.json`, `atlas.png`) as `Rig::read` does and makes her stage for it.
    pub fn read(manifest: &[u8], atlas_png: &[u8]) -> Result<Prepared, RigError> {
        Prepared::of(Rig::read(manifest, atlas_png)?)
    }

    /// A read package's stage.
    pub fn of(mut rig: Rig) -> Result<Prepared, RigError> {
        let mesh = Mesh::build(&rig.playback)?;
        let stage = Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
        // Her arms are bound: the atlas as it came, kept for them, is let go.
        rig.playback.atlas_as_read = None;
        Ok(Prepared { rig, mesh, stage })
    }
}

/// A package read and moved by a driving.
pub struct FigurePlayer<D: Driving = BasicDriving> {
    rig: Rig,
    mesh: Mesh,
    stage: Stage,
    driving: D,
    /// The seconds she has moved through, which her driver is written for.
    time: f64,
    inertia: Inertia,
    carry: GestureCarry,
    /// Her body answers her modelled arms' gestures too (`answer_modelled_arms`).
    answers_modelled: bool,
    /// How far a blink a host plays lets each eye open (1 open), laid over her lids as drawn.
    lids: [f32; 2],
    /// The thinking sticker, eased after what her driving asks.
    thinking: Thinking,
    /// The loop asked for (`set_loop`), seconds; 0 for none.
    loop_seconds: f64,
}

/// How far the thinking sticker shows, eased toward what the driving asks each substep (`SpinnerSticker.update`): in
/// at 10 a second, out at 6, over at most a tenth of a second at a time, none over its first.
#[derive(Debug, Clone, Copy, Default)]
struct Thinking {
    amount: f64,
    last: Option<f64>,
}

impl Thinking {
    fn update(&mut self, time: f64, target: f64) {
        let dt = self.last.map_or(0.0, |last| (time - last).clamp(0.0, 0.1));
        self.last = Some(time);
        self.amount += (target - self.amount) * -(-dt * if target > self.amount { 10.0 } else { 6.0 }).exp_m1();
    }
}

impl FigurePlayer<BasicDriving> {
    /// Reads a package (`manifest.json`, `atlas.png`) as `Rig::read` does, moved by the basic driving, whose blinks
    /// `random` decides (each call a chance, 0 to 1): the same chances, the same figure.
    pub fn read(manifest: &[u8], atlas_png: &[u8], random: impl FnMut() -> f64 + Send + 'static) -> Result<FigurePlayer, RigError> {
        FigurePlayer::with_driving(Rig::read(manifest, atlas_png)?, BasicDriving::new(random))
    }

    /// Asks for a driver number by its `docs/driver.json` name, clamped to its range: she eases there. False for a name
    /// it has none for.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        self.driving.set(name, value)
    }

    /// A switch by its `docs/driver.json` name. False for a name it has none for.
    pub fn set_switch(&mut self, name: &str, on: bool) -> bool {
        self.driving.set_switch(name, on)
    }

    /// What has been asked for (`set`), not what is drawn now (`current`).
    pub fn get(&self) -> &Driver {
        self.driving.target()
    }

    /// The pointer over the canvas, −1…1 across and down it; followed while `followPointer` is on.
    pub fn set_pointer(&mut self, x: f64, y: f64, inside: bool) {
        self.driving.set_pointer(x, y, inside);
    }

    /// Blinks now, then goes on blinking at her own pace.
    pub fn blink_now(&mut self) {
        self.driving.blink_now(self.time);
    }
}

impl<D: Driving> FigurePlayer<D> {
    /// A read package moved by `driving`: measured and bound to it, then told what of her it can move
    /// (`measure_capabilities`, playerSwap.ts).
    pub fn with_driving(rig: Rig, driving: D) -> Result<FigurePlayer<D>, RigError> {
        let Prepared { rig, mesh, stage } = Prepared::of(rig)?;
        let mut player = FigurePlayer { rig, mesh, stage, driving, time: 0.0, inertia: Inertia::default(), carry: GestureCarry::default(), answers_modelled: true, lids: [1.0; 2], thinking: Thinking::default(), loop_seconds: 0.0 };
        player.bind_driving();
        Ok(player)
    }

    /// Takes `next` in place of her package (stage.ts `commitSwap`): her driving, her clock and her head and body's
    /// weight go on as they were, and so does what her body carries from one package to the next (`Stage::carry_on`);
    /// the rest is the next package's, from rest. Cannot fail: all that could is done in `Prepared`.
    pub fn swap(&mut self, next: Prepared) {
        let Prepared { rig, mesh, mut stage } = next;
        stage.carry_on(&self.stage);
        (self.rig, self.mesh, self.stage) = (rig, mesh, stage);
        self.bind_driving();
    }

    /// Her driving measured and bound to her package, then told what of her it can move (playerSwap.ts
    /// `measurePackage`, `measureCapabilities`).
    fn bind_driving(&mut self) {
        let measured = self.driving.measure(&self.rig.playback);
        self.driving.bind(measured, self.stage.envelope());
        let playback = &self.rig.playback;
        let shell = &playback.shell_profile;
        let body = BoundBody {
            torso_volume: shell.enabled && shell.blend > 0.0 && shell.torso.enabled && shell.torso.blend > 0.0,
            // Her drawn arms swung as modelled meshes, on a bust whose outfit lets them move.
            arms: if self.stage.envelope().moves_arms() && playback.anchors.ground_y.is_none() {
                self.stage.swung_arms().into_iter().filter_map(|layer| playback.layers[layer].side()).collect()
            } else {
                Vec::new()
            },
        };
        let capabilities = self.driving.measure_capabilities(playback, &body);
        self.driving.bind_capabilities(&capabilities);
    }

    /// Moves her on by `delta` seconds (at least a millisecond; a quarter second at most is caught up on, the rest let
    /// go) and gives the pose to draw her with (`positions` has its vertices).
    pub fn tick(&mut self, delta: f64) -> Pose {
        self.tick_seeing(delta, |_, _| {})
    }

    /// `tick`, `each` shown her after each substep, with its length.
    pub(crate) fn tick_seeing(&mut self, delta: f64, mut each: impl FnMut(&Self, f64)) -> Pose {
        let (elapsed, catchup, substeps) = clock(delta);
        let dt = catchup / substeps as f64;
        self.time += elapsed - catchup;
        let mut pose = None;
        for step in 1..=substeps {
            self.time += dt;
            pose = self.substep(dt, step == substeps);
            each(self, dt);
        }
        // Drawn, then the tick's frame told (stage.ts `draw`, then `frame`): untimed here, so only a late one.
        self.driving.drawn();
        if elapsed > SUBSTEP {
            self.driving.frame(FrameSample { dropped: true, cpu_ms: None });
        }
        pose.expect("a last substep")
    }

    /// One substep of `dt` seconds, ending at `self.time` (stage.ts `smoothDriver`): her driving writes her driver, her
    /// head and body are carried after it with their weight (on a copy, so the driving goes on from its own), her body
    /// answers a raised hand, and the stage steps; drawn after the tick's last.
    fn substep(&mut self, dt: f64, drawn: bool) -> Option<Pose> {
        // The thinking sticker eases toward what the driving had before this step.
        self.thinking.update(self.time, self.driving.spinner_level() as f64);
        self.driving.step(dt, self.time);
        let mut carried = self.driving.current().clone();
        // A blink the host plays is laid over her lids as drawn, as her own is (`set_blink`).
        carried[Key::eyeOpenL] = carried[Key::eyeOpenL].min(self.lids[0] as f64);
        carried[Key::eyeOpenR] = carried[Key::eyeOpenR].min(self.lids[1] as f64);
        self.inertia.step(&mut carried, dt, self.stage.leans());
        // Her body's small answer to a raised hand, on top of all the pose's own (`gestureCarry`): to her modelled arms'
        // too, unless the host does not draw them (`answer_modelled_arms`).
        let raised = if self.answers_modelled { self.stage.raised() } else { self.stage.raised_drawn() };
        self.carry.step(&mut carried, dt, raised);
        let mut authority = Driver::default();
        for key in DIRECTED {
            authority[key] = self.driving.directed_body_weight(key) as f64;
        }
        let switches = *self.driving.switches();
        let mut frame = StageFrame::new(self.time, dt, &carried);
        frame.followed = self.driving.current();
        frame.target = self.driving.working();
        frame.authority = &authority;
        frame.jaw_boost = self.driving.jaw_boost();
        frame.stickers = self.driving.sticker_faces();
        frame.head_offset = self.driving.sticker_head_offset();
        frame.spinner = self.thinking.amount as f32;
        frame.sticker_mouth_share = self.driving.sticker_mouth_share();
        frame.breath = switches.breathing;
        frame.breathing = switches.lifts();
        frame.idle = switches.hair_wind;
        frame.physics = switches.physics;
        frame.loop_seconds = self.loop_seconds;
        if drawn {
            return Some(self.stage.step(&self.rig.playback, &self.mesh, &frame));
        }
        self.stage.substep(&self.rig.playback, &self.mesh, &frame);
        None
    }

    /// The seconds she has moved through (`animationTime`).
    pub fn animation_time(&self) -> f64 {
        self.time
    }

    /// Her driving.
    pub fn driving(&self) -> &D {
        &self.driving
    }

    pub fn driving_mut(&mut self) -> &mut D {
        &mut self.driving
    }

    /// Her driver as drawn now, before her head and body's weight (`inspect().driver`).
    pub fn current(&self) -> &Driver {
        self.driving.current()
    }

    /// A blink the host plays over her own: how far each eye is let open now, left and right, 0 shut to 1 (none).
    pub fn set_blink(&mut self, left: f32, right: f32) {
        let open = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
        self.lids = [open(left), open(right)];
    }

    /// Whether her body answers a hand raised on her modelled arms too, as the TypeScript player's always does: on at
    /// first. Off for a host that does not draw them (this crate's `Renderer` does).
    pub fn answer_modelled_arms(&mut self, on: bool) {
        self.answers_modelled = on;
    }

    /// Her rig, as read.
    pub fn rig(&self) -> &Rig {
        &self.rig
    }

    /// Her mesh, as built.
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// Her stage.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Her vertices as the last tick left them, before her body's give: what `Renderer::draw` draws its pose with.
    pub fn positions(&self) -> &[[f32; 2]] {
        self.stage.positions()
    }

    /// The last frame she was moved to, as plain data (`getPose`): keep it, write it (`FigurePose::to_json`), draw it
    /// again with `pose_frame`. None before the first tick, and until the next one for a package taken in (`swap`).
    pub fn get_pose(&self) -> Option<FigurePose> {
        self.stage.pose(&self.rig.playback, &self.mesh, self.driving.switches())
    }

    /// The frame that draws a pose of this package, this player's or either of the others', to be given to the renderer
    /// in place of a tick's (`renderPose`); none for a pose of another package or not whole. Nothing of her is moved:
    /// the next tick goes on from where she was. (What `region_at` finds is her own last frame's still.)
    pub fn pose_frame(&self, pose: &FigurePose) -> Option<PoseFrame> {
        self.stage.pose_frame(&self.rig.playback, &self.mesh, pose)
    }

    /// Makes her, held in a pose, come round whole in `seconds`, for a recording that is to loop: the sway of a modelled
    /// arm held up, its wave, and the breeze in her hair and clothes each run at the rate nearest their own that goes a
    /// whole number of times into it; `None`, as at first, lets each run at its own (`setLoop`). Her breath comes round
    /// every 3.4 s: ask for a whole number of those, and before what is recorded, for her hand and the breeze jump to
    /// where the new rates have them. Her idle sway, her crying, her thinking sticker and a light's
    /// atmosphere keep their own rates.
    pub fn set_loop(&mut self, seconds: Option<f64>) {
        self.loop_seconds = loop_length(seconds);
    }

    /// Puts `side`'s hand where `aim` says until told otherwise (`Stage::aim_arm`); none lets it follow the driver again.
    pub fn aim_arm(&mut self, side: Side, aim: Option<ArmAim>) {
        self.stage.aim_arm(side, aim);
    }

    /// `region_at`, with which of her layers it is and where on it (`hitTestTouch`).
    pub fn hit_at(&self, point: [f32; 2]) -> Option<Hit> {
        self.stage.hit_at(&self.rig.playback, &self.mesh, &self.rig.atlas, point)
    }

    /// What of her is at `point` on her canvas as she was last drawn; none before she is first drawn.
    pub fn region_at(&self, point: [f32; 2]) -> Option<Region> {
        self.stage.region_at(&self.rig.playback, &self.mesh, &self.rig.atlas, point)
    }
}
