//! Layers that change places in the stack as her head turns (`drawSwitches.ts`, docs/format.md §5.15.1). Each switch has
//! a share, 0 in the layers' own place … 1 moved, that runs from one to the other over the switch's seconds once her head
//! has passed its angle; the stack to draw is made from the shares alone, so a pose that keeps them draws the same
//! picture.

use crate::drawing::{Axis, Drawing, Place, Switch};

/// How far each of her package's switches has moved its layers (`DrawSwitches`).
#[derive(Debug, Clone, Default)]
pub(crate) struct DrawSwitches {
    moved: Vec<bool>,
    shares: Vec<f64>,
}

impl DrawSwitches {
    /// Moves on by `dt` seconds (infinite: to where her head, `yaw` and `pitch`, has them); seen for the first time they
    /// are where her head has them, at once.
    pub(crate) fn step(&mut self, switches: &[Switch<usize>], yaw: f64, pitch: f64, dt: f64) {
        let first = self.shares.len() != switches.len();
        if first {
            self.moved = vec![false; switches.len()];
            self.shares = vec![0.0; switches.len()];
        }
        for ((own, moved), share) in switches.iter().zip(&mut self.moved).zip(&mut self.shares) {
            let further = if own.past > own.back { 1.0 } else { -1.0 };
            let value = further
                * match own.axis {
                    Axis::HeadYaw => yaw,
                    Axis::HeadPitch => pitch,
                };
            if value >= own.past * further {
                *moved = true;
            } else if value <= own.back * further {
                *moved = false;
            }
            let most = if first || own.seconds <= 0.0 { 1.0 } else { dt.max(0.0) / own.seconds };
            let left = if *moved { 1.0 } else { 0.0 } - *share;
            // (Landing on 0 or 1 exactly: only there is the layer drawn once.)
            *share = if left.abs() <= most { *share + left } else { *share + left.signum() * most };
        }
    }

    /// Each switch's share now; empty for a package without any.
    pub(crate) fn now(&self) -> &[f64] {
        &self.shares
    }
}

/// `order` with what the switches have moved in its place, each layer with how much of its opacity it is drawn at there
/// (`switchedStack`). Part way, a moving layer is there twice: first its other place fades in with its own still whole,
/// then its own fades out.
///
/// With `among` (what of the stack is drawn again over a raised arm), only what is in it: a layer in its own place when
/// it is one of them, a moved one when the layer it is moved to is. `made`: whether a layer is drawn at all; one that is
/// not is no place to move to.
pub(crate) fn switched_stack(order: &[usize], drawing: Option<&Drawing<usize>>, shares: &[f64], made: impl Fn(usize) -> bool, among: Option<&[usize]>) -> Vec<(usize, f64)> {
    let switches = drawing.map_or(&[][..], |d| &d.switches);
    if !shares.iter().zip(switches).any(|(share, _)| *share > 0.0) {
        return among.unwrap_or(order).iter().map(|&i| (i, 1.0)).collect();
    }
    let mut left = vec![1.0f64; order.len()];
    // What is drawn just before and just after each place of the stack.
    let mut around: Vec<[Vec<(usize, f64)>; 2]> = vec![Default::default(); order.len()];
    for (own, &share) in switches.iter().zip(shares).filter(|(_, share)| **share > 0.0) {
        let there = |i: &usize| own.to.contains(i) && made(*i);
        let place = match own.place {
            Place::Under => order.iter().position(there),
            Place::Over => order.iter().rposition(there),
        };
        let Some(place) = place else { continue };
        for (at, &layer) in order.iter().enumerate().filter(|(_, layer)| own.layers.contains(layer)) {
            around[place][usize::from(own.place == Place::Over)].push((layer, (share * 2.0).min(1.0)));
            left[at] = left[at].min((2.0 - share * 2.0).min(1.0));
        }
    }
    let mut stack = Vec::with_capacity(order.len());
    for ((&layer, own), [before, after]) in order.iter().zip(left).zip(around) {
        if among.is_some_and(|among| !among.contains(&layer)) {
            continue;
        }
        stack.extend(before);
        if own > 0.0 {
            stack.push((layer, own));
        }
        stack.extend(after);
    }
    stack
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAIR: usize = 0;
    const BOW: usize = 1;

    fn switch(layers: &[usize], place: Place, to: &[usize]) -> Switch<usize> {
        Switch { layers: layers.to_vec(), axis: Axis::HeadYaw, past: 0.4, back: 0.3, place, to: to.to_vec(), seconds: 0.1 }
    }

    fn stack(order: &[usize], own: Switch<usize>, share: f64, among: Option<&[usize]>) -> Vec<(usize, f64)> {
        switched_stack(order, Some(&Drawing { switches: vec![own], clips: Vec::new(), own_face: None }), &[share], |_| true, among)
    }

    fn whole(layers: &[usize]) -> Vec<(usize, f64)> {
        layers.iter().map(|&i| (i, 1.0)).collect()
    }

    #[test]
    fn a_switch_moves_past_its_angle_back_short_of_the_other_and_stays_put_between() {
        for side in [1.0, -1.0] {
            let own = [Switch { past: 0.4 * side, back: 0.3 * side, ..switch(&[BOW], Place::Under, &[HAIR]) }];
            let mut s = DrawSwitches::default();
            let got = [-0.9, 0.35, 0.4, 0.31, 0.399, 0.3, 0.39].map(|yaw| {
                s.step(&own, yaw * side, 0.0, 1.0);
                s.now()[0]
            });
            assert_eq!(got, [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn a_move_takes_its_seconds_and_turns_round_where_it_is() {
        let own = [switch(&[BOW], Place::Under, &[HAIR])];
        let mut s = DrawSwitches::default();
        s.step(&own, 1.0, 0.0, 1.0 / 60.0);
        assert_eq!(s.now(), [1.0], "first seen, at once");
        s.step(&own, 0.0, 0.0, 0.05);
        assert!((s.now()[0] - 0.5).abs() < 1e-9);
        s.step(&own, 1.0, 0.0, 0.025);
        assert!((s.now()[0] - 0.75).abs() < 1e-9);
        s.step(&own, 0.0, 0.0, f64::INFINITY);
        assert_eq!(s.now(), [0.0], "before anything is drawn, at once");
        s.step(&[Switch { seconds: 0.0, ..own[0].clone() }], 1.0, 0.0, 0.0);
        assert_eq!(s.now(), [1.0]);
    }

    #[test]
    fn the_moved_lie_under_the_lowest_or_over_the_uppermost_of_their_place() {
        // back, hair, face, hair, bow, top, tail
        let order = [0, 1, 2, 3, 4, 5, 6];
        let bow = || switch(&[4, 6], Place::Under, &[1, 3]);
        assert_eq!(stack(&order, bow(), 0.0, None), whole(&order));
        assert_eq!(stack(&order, bow(), 1.0, None), whole(&[0, 4, 6, 1, 2, 3, 5]));
        assert_eq!(stack(&order, switch(&[0], Place::Over, &[1, 3]), 1.0, None), whole(&[1, 2, 3, 0, 4, 5, 6]));
        assert_eq!(stack(&order, switch(&[4], Place::Under, &[]), 1.0, None), whole(&order), "no such layer drawn");
        assert_eq!(switched_stack(&order, Some(&Drawing { switches: vec![bow()], clips: Vec::new(), own_face: None }), &[1.0], |i| i != 1, None), whole(&[0, 1, 2, 4, 6, 3, 5]), "one not drawn is no place");
    }

    #[test]
    fn part_way_one_of_the_two_places_is_whole() {
        assert_eq!(stack(&[HAIR, BOW], switch(&[BOW], Place::Under, &[HAIR]), 0.25, None), [(BOW, 0.5), (HAIR, 1.0), (BOW, 1.0)]);
        assert_eq!(stack(&[HAIR, BOW], switch(&[BOW], Place::Under, &[HAIR]), 0.75, None), [(BOW, 1.0), (HAIR, 1.0), (BOW, 0.5)]);
    }

    #[test]
    fn what_is_drawn_again_over_a_raised_arm_keeps_to_where_the_switches_have_its_layers() {
        // back, top, hair, bow; over the arm: hair, bow
        let (order, over) = ([0, 1, 2, 3], [2, 3]);
        assert_eq!(stack(&order, switch(&[3], Place::Under, &[2]), 0.0, Some(&over)), whole(&over));
        assert_eq!(stack(&order, switch(&[3], Place::Under, &[2]), 1.0, Some(&over)), whole(&[3, 2]));
        assert_eq!(stack(&order, switch(&[3], Place::Under, &[0]), 1.0, Some(&over)), whole(&[2]), "gone behind the arm");
        assert_eq!(stack(&order, switch(&[0], Place::Over, &[2]), 1.0, Some(&over)), whole(&[2, 0, 3]), "come in front of it");
    }
}
