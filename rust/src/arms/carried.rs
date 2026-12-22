//! What her drawn arms wear that is a layer of its own (`armCarried.ts`).

use crate::package::Layer;

/// A piece an arm wears, and the middle of the one straight on the arm: itself, or the one it hangs from or is worn on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CarriedPiece {
    pub(crate) layer: usize,
    pub(crate) at: [f64; 2],
}

/// `carriedPieces`: what each side's (`[L, R]`) drawn arm wears that is a layer of its own: mounted on it
/// (docs/format.md §5.3.7), on such a piece, or cut out of one to swing. One worn on either arm (`handwear`, no side) is
/// the nearer one's.
pub(crate) fn carried_pieces(layers: &[Layer]) -> [Vec<CarriedPiece>; 2] {
    let side = |i: usize| ["L", "R"].iter().position(|&code| layers[i].side.as_deref() == Some(code));
    let arms: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role == "handwear" && side(i).is_some()).collect();
    let mut out = [Vec::new(), Vec::new()];
    if arms.is_empty() {
        return out;
    }
    let middle = |i: usize| {
        let [x, y, w, h] = layers[i].rect();
        [x + w / 2.0, y + h / 2.0]
    };
    let holds = |mount: &crate::mount::Mount, i: usize| mount.holds(crate::mount::package_name(layers, i), &layers[i].role, layers[i].side.as_deref());
    // (Each layer found, its side, and the one straight on the arm, in the order they are found.)
    let mut found: Vec<(usize, usize, usize)> = Vec::new();
    let mut more = true;
    // (What a piece is worn on, all of it on an arm: the side and the piece straight on it of the first.)
    let all_on = |found: &[(usize, usize, usize)], host: &dyn Fn(usize) -> bool| {
        let on = |l: usize| found.iter().find(|(it, ..)| *it == l).map(|(_, s, on)| (*s, *on));
        let mut hosts = (0..layers.len()).filter(|&l| host(l)).map(on);
        let first = hosts.next()??;
        hosts.all(|it| it.is_some()).then_some(first)
    };
    while more {
        more = false;
        for i in 0..layers.len() {
            if arms.contains(&i) || found.iter().any(|(l, ..)| *l == i) {
                continue;
            }
            let from = layers[i].cut.as_ref().map(|c| c.from.as_str());
            let mount = if from.is_some() { None } else { crate::mount::of(&layers[i]) };
            let off = |arm: usize| (middle(arm)[0] - middle(i)[0]).abs();
            let arm = mount.as_ref().and_then(|m| arms.iter().copied().filter(|&a| holds(m, a)).reduce(|best, it| if off(best) <= off(it) { best } else { it }));
            let on = match (arm, from, &mount) {
                (Some(arm), ..) => side(arm).map(|s| (s, i)),
                (None, Some(from), _) => all_on(&found, &|l| l != i && layers[l].name == from),
                (None, None, Some(m)) => all_on(&found, &|l| l != i && holds(m, l)),
                (None, None, None) => None,
            };
            if let Some((s, on)) = on {
                found.push((i, s, on));
                more = true;
            }
        }
    }
    found.sort_unstable();
    for (layer, s, on) in found {
        out[s].push(CarriedPiece { layer, at: middle(on) });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `armCarried.test.ts` has it.
    #[test]
    fn what_an_arm_wears_goes_with_it() {
        let piece = |name: &str, role: &str, x: f64, side: Option<&str>, mount: Option<&str>| -> Layer {
            serde_json::from_value(serde_json::json!({ "name": name, "role": role, "side": side, "mount": mount, "x": x, "y": 100, "w": 10, "h": 20, "atlas": { "x": 0, "y": 0, "w": 0, "h": 0 } })).unwrap()
        };
        let mut layers = vec![
            piece("handwear-L", "handwear", 200.0, Some("L"), None),
            piece("handwear-R", "handwear", 0.0, Some("R"), None),
            piece("objects:charm", "objects", 230.0, None, Some("objects:band")),
            piece("objects:band", "objects", 205.0, None, Some("handwear@l")),
            piece("objects:ring", "objects", 20.0, None, Some("handwear")),
            piece("objects:brooch", "objects", 100.0, None, Some("torso")),
            piece("objects:loose", "objects", 210.0, None, None),
            piece("objects:tag", "objects", 210.0, None, Some("objects")),
        ];
        let at = [210.0, 110.0];
        let [l, r] = carried_pieces(&layers);
        assert_eq!(l, [CarriedPiece { layer: 2, at }, CarriedPiece { layer: 3, at }]);
        assert_eq!(r.iter().map(|p| p.layer).collect::<Vec<_>>(), [4]);
        layers.drain(..2);
        assert_eq!(carried_pieces(&layers), [Vec::new(), Vec::new()]);
    }
}
