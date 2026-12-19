//! A package replaced live (`FigureCore::replace`, `FigurePlayer::swap`) held to the TypeScript player's
//! `replaceLivePackage` (rust/fixtures/swap-oracle*.json, from rust/scripts/swap-oracle.ts: two busts, two standing
//! figures, and a bust taken after one with no sleeve, one that stood, or one drawn smaller or larger, and before or after
//! one whose chest is off), and the thinking sticker as it eases in and out across it.

use crate::driver::{Driver, Key};
use crate::driving::{BasicDriving, BasicFigure, BoundBody, Driving, FrameSample, Switches};
use crate::envelope::Profile;
use crate::package::{Playback, Rig};
use crate::player::{FigurePlayer, Prepared};
use crate::face::Stickers;
use crate::tests_frame::{TEST_FIGURE, match_frames};
use crate::FigureCore;

fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!("../../fixtures/swap-oracle.json")).unwrap()
}

/// The same with both packages standing (`groundY`): her arms hang from her bones.
fn standing_oracle() -> serde_json::Value {
    serde_json::from_str(include_str!("../../fixtures/swap-oracle-standing.json")).unwrap()
}

/// The same replaced by a bust with a sleeve from one whose arm moved otherwise: with no sleeve there at all, and
/// standing, her arm only hanging. Only the sleeve is in them.
fn arm_oracles() -> [serde_json::Value; 2] {
    [include_str!("../../fixtures/swap-oracle-from-bare.json"), include_str!("../../fixtures/swap-oracle-from-standing.json")].map(|text| serde_json::from_str(text).unwrap())
}

/// The same replaced after one drawn smaller or larger: her shoulder, chest and chin are elsewhere, her chest's and her
/// head's pixels another size. Her sleeve, a brow and her top are in them.
fn sized_oracles() -> [serde_json::Value; 2] {
    [include_str!("../../fixtures/swap-oracle-from-smaller.json"), include_str!("../../fixtures/swap-oracle-from-larger.json")].map(|text| serde_json::from_str(text).unwrap())
}

/// The same replaced by a woman from a man, whose chest is off, and by a man from a woman. Her sleeve, a brow and her top
/// are in them.
fn chest_off_oracles() -> [serde_json::Value; 2] {
    [include_str!("../../fixtures/swap-oracle-from-man.json"), include_str!("../../fixtures/swap-oracle-to-man.json")].map(|text| serde_json::from_str(text).unwrap())
}

/// The two packages the oracle played, as manifests: as `packages` has them whole, or the test figure given its
/// `sleeve`, then that given its `neckDepth`, `turnKeyforms` and the layer `added`; the first alone without it or
/// standing, as `first` has it.
fn packages(oracle: &serde_json::Value) -> [Vec<u8>; 2] {
    let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    if let Some(whole) = oracle.get("packages") {
        return ["first", "next"].map(|which| {
            manifest["anime25dPlayback"] = whole[which].clone();
            serde_json::to_vec(&manifest).unwrap()
        });
    }
    let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    add(layers, &oracle["sleeve"]);
    if let Some(ground) = oracle.get("groundY") {
        manifest["anime25dPlayback"]["anchors"]["groundY"] = ground.clone();
    }
    let mut first = manifest.clone();
    if let Some(alone) = oracle.get("first") {
        let playback = &mut first["anime25dPlayback"];
        match alone.get("groundY") {
            Some(ground) => playback["anchors"]["groundY"] = ground.clone(),
            None => drop(playback["layers"].as_array_mut().unwrap().pop()),
        }
    }
    let first = serde_json::to_vec(&first).unwrap();
    let p = &mut manifest["anime25dPlayback"];
    p["shellProfile"]["torso"]["neckDepth"] = oracle["neckDepth"].clone();
    p["turnKeyforms"] = oracle["turnKeyforms"].clone();
    add(p["layers"].as_array_mut().unwrap(), &oracle["added"]);
    [first, serde_json::to_vec(&manifest).unwrap()]
}

/// A layer added on top of `layers` as `given` says: a copy of its layer `from`, with the rest of `given`.
fn add(layers: &mut Vec<serde_json::Value>, given: &serde_json::Value) {
    let mut layer = layers.iter().find(|l| l["name"] == given["from"]).unwrap().clone();
    for (name, value) in given.as_object().unwrap().iter().filter(|(name, _)| *name != "from") {
        layer[name] = value.clone();
    }
    layer["z"] = serde_json::json!(layers.len());
    layers.push(layer);
}

fn atlas() -> Vec<u8> {
    std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap()
}

#[test]
fn a_package_replaced_mid_motion_goes_on_as_the_typescript_player_goes_on() {
    replaced_mid_motion(&oracle());
}

#[test]
fn a_standing_package_replaced_mid_motion_swings_her_arms_on_as_the_typescript_player_does() {
    replaced_mid_motion(&standing_oracle());
}

/// Each side's pendulum and the lead and follow of her lift go on in a package that shows nothing of them, and the next
/// package's sleeve from there.
#[test]
fn a_sleeve_goes_on_from_a_package_that_had_none_or_stood_as_the_typescript_player_does() {
    for oracle in arm_oracles() {
        replaced_mid_motion(&oracle);
    }
}

/// From where her shoulders, chest and chin were on a package drawn smaller or larger, nothing of her is flung.
#[test]
fn a_package_after_one_drawn_smaller_or_larger_goes_on_as_the_typescript_player_goes_on() {
    for oracle in sized_oracles() {
        replaced_mid_motion(&oracle);
    }
}

/// A chest that did not move says nothing of how the next one moves, and one that is not to takes nothing on.
#[test]
fn a_package_whose_chest_is_off_takes_her_place_and_gives_it_up_as_the_typescript_player_has_it() {
    for oracle in chest_off_oracles() {
        replaced_mid_motion(&oracle);
    }
}

fn replaced_mid_motion(oracle: &serde_json::Value) {
    let swap_at = oracle["swapAt"].as_u64().unwrap() as usize;
    let ([first, next], atlas) = (packages(oracle), atlas());
    let core = FigureCore::read(&first, &atlas).unwrap();
    match_frames(core, oracle, |core, index| {
        if index == swap_at {
            core.replace(&next, &atlas).unwrap();
        }
    });
}

/// What can fail is made apart from her, on whatever thread a host makes it on.
#[test]
fn a_package_is_made_ready_on_any_thread() {
    fn sent<T: Send>() {}
    sent::<Prepared>();
}

#[test]
fn a_package_that_cannot_be_read_leaves_her_as_she_was() {
    let ([first, _], atlas) = (packages(&oracle()), atlas());
    let mut core = FigureCore::read(&first, &atlas).unwrap();
    let mut same = FigureCore::read(&first, &atlas).unwrap();
    for core in [&mut core, &mut same] {
        core.set("headYaw", 0.6);
        core.step(0.3);
    }
    assert!(core.replace(b"{}", &atlas).is_err());
    assert!(core.replace(&first, b"not a png").is_err());
    assert_eq!(core.layout().layers.len(), same.layout().layers.len());
    for _ in 0..30 {
        assert_eq!(core.step(1.0 / 60.0).positions, same.step(1.0 / 60.0).positions);
    }
}

/// The basic driving, asking for the thinking sticker as `level` says (the basic driving's own never does).
pub(crate) struct Spinning {
    pub(crate) basic: BasicDriving,
    pub(crate) level: f32,
}

impl Driving for Spinning {
    type Measured = BasicFigure;

    fn step(&mut self, dt: f64, time: f64) {
        self.basic.step(dt, time);
    }

    fn current(&self) -> &Driver {
        self.basic.current()
    }

    fn switches(&self) -> &Switches {
        self.basic.switches()
    }

    fn working(&self) -> &Driver {
        self.basic.working()
    }

    fn directed_body_weight(&self, control: Key) -> f32 {
        self.basic.directed_body_weight(control)
    }

    fn jaw_boost(&self) -> f32 {
        self.basic.jaw_boost()
    }

    fn sticker_faces(&self) -> Option<&Stickers> {
        self.basic.sticker_faces()
    }

    fn sticker_head_offset(&self) -> f32 {
        self.basic.sticker_head_offset()
    }

    fn sticker_mouth_share(&self) -> f32 {
        self.basic.sticker_mouth_share()
    }

    fn spinner_level(&self) -> f32 {
        self.level
    }

    fn drawn(&mut self) {
        self.basic.drawn();
    }

    fn frame(&mut self, sample: FrameSample) {
        self.basic.frame(sample);
    }

    fn measure(&self, playback: &Playback) -> BasicFigure {
        self.basic.measure(playback)
    }

    fn bind(&mut self, measured: BasicFigure, envelope: &Profile) {
        self.basic.bind(measured, envelope);
    }

    fn measure_capabilities(&self, playback: &Playback, body: &BoundBody) -> Vec<String> {
        self.basic.measure_capabilities(playback, body)
    }

    fn bind_capabilities(&mut self, capabilities: &[String]) {
        self.basic.bind_capabilities(capabilities);
    }
}

/// The thinking sticker its driving asks for (the oracle's `spinner`), every frame as drawn, and how far her brows show
/// through her hair (`brows`), across the swap.
#[test]
fn her_thinking_sticker_and_her_brows_go_on_across_a_swap_as_the_typescript_player_draws_them() {
    let oracle = oracle();
    let swap_at = oracle["swapAt"].as_u64().unwrap() as usize;
    let ([first, next], atlas) = (packages(&oracle), atlas());
    let mut player = FigurePlayer::with_driving(Rig::read(&first, &atlas).unwrap(), Spinning { basic: BasicDriving::seeded(1), level: 0.0 }).unwrap();
    let dt = oracle["dt"].as_f64().unwrap();
    let (stickers, brows) = (oracle["stickers"].as_array().unwrap(), oracle["brows"].as_array().unwrap());
    let (mut shown, mut worst, mut raised) = (0, 0.0f32, 0.0f32);
    for (index, numbers) in oracle["frames"].as_array().unwrap().iter().enumerate() {
        if index == swap_at {
            player.swap(Prepared::read(&next, &atlas).unwrap());
        }
        let driving = player.driving_mut();
        driving.basic.rest();
        for (name, on) in oracle["switches"].as_object().unwrap() {
            assert!(driving.basic.set_switch(name, on.as_bool().unwrap()), "{name}");
        }
        for (name, value) in numbers.as_object().unwrap() {
            match value.as_bool() {
                Some(on) => assert!(driving.basic.set_switch(name, on), "{name}"),
                None => assert!(driving.basic.set(name, value.as_f64().unwrap() as f32), "{name}"),
            }
        }
        driving.level = oracle["spinner"][index].as_f64().unwrap() as f32;
        let pose = player.tick(oracle["dts"][index].as_f64().unwrap_or(dt));
        let shows = brows[index].as_f64().unwrap() as f32;
        raised = raised.max(shows);
        assert!((pose.brows_over_hair - shows).abs() < 1e-4, "frame {index}: her brows show {} for {shows}", pose.brows_over_hair);
        let theirs = &stickers[index];
        let Some(ours) = pose.sticker else {
            assert!(theirs.is_null(), "frame {index}: no sticker for {theirs}");
            continue;
        };
        assert!(!theirs.is_null(), "frame {index}: a sticker of {} for none", ours.amount);
        shown += 1;
        let at = ours.at;
        let number = |name: &str| theirs[name].as_f64().unwrap() as f32;
        for (what, ours, theirs, within) in [("amount", ours.amount, number("amount"), 1e-4), ("x", at[0], number("x"), 1e-3), ("y", at[1], number("y"), 1e-3), ("size", ours.size, number("size"), 1e-3)] {
            worst = worst.max((ours - theirs).abs() / within);
            assert!((ours - theirs).abs() < within, "frame {index}: its {what} {ours} for {theirs}");
        }
    }
    assert!(shown > 60 && raised > 0.3, "{shown} frames with a sticker, her brows shown {raised} at most");
    eprintln!("worst sticker error {worst} of its bound");
}

/// Her driving is measured anew on the package she takes (`measurePackage`): a bust replaced by a standing figure is
/// driven as one.
#[test]
fn her_driving_takes_the_next_package_as_it_is() {
    let ([first, _], atlas) = (packages(&oracle()), atlas());
    let mut manifest: serde_json::Value = serde_json::from_slice(&first).unwrap();
    let p = &mut manifest["anime25dPlayback"];
    p["anchors"]["groundY"] = p["pixelCanvas"]["height"].clone();
    let standing = Rig::read(&serde_json::to_vec(&manifest).unwrap(), &atlas).unwrap();
    let mut player = FigurePlayer::with_driving(Rig::read(&first, &atlas).unwrap(), BasicDriving::seeded(1)).unwrap();
    assert!(!player.driving().figure().standing);
    let measured = BasicFigure::measure(&standing.playback);
    player.swap(Prepared::of(standing).unwrap());
    assert!(player.driving().figure().standing);
    assert_eq!(player.driving().figure().head_rides_body, measured.head_rides_body);
}
