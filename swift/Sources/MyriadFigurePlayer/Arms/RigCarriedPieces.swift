import Foundation

/// A piece an arm wears, and the middle of the one straight on the arm: itself, or the one it hangs from or is worn on
/// (armCarried.ts).
struct RigCarriedPiece: Equatable, Sendable {
    /// Its place among the layers asked of.
    var layer: Int
    var x: Double, y: Double

    /// `carriedPieces`: what each side's ([L, R]) drawn arm wears that is a layer of its own: mounted on it
    /// (docs/format.md §5.3.7), on such a piece, or cut out of one to swing. One worn on either arm (`handwear`, no side)
    /// is the nearer one's; one worn on what is only partly on an arm (a class alone, `objects`) is not the arm's.
    static func of(_ layers: [RigPlaybackDocument.Layer]) -> [[RigCarriedPiece]] {
        func side(_ i: Int) -> Int? { ["L", "R"].firstIndex { layers[i].side == $0 } }
        func middle(_ i: Int) -> Double { layers[i].x + layers[i].w / 2 }
        func holds(_ mount: RigLayerMount, _ i: Int) -> Bool { mount.holds(name: layers[i].packageName, role: layers[i].role, side: layers[i].side) }
        let arms = layers.indices.filter { layers[$0].role == "handwear" && side($0) != nil }
        var out: [[RigCarriedPiece]] = [[], []]
        if arms.isEmpty { return out }
        // (Each layer found, its side, and the one straight on the arm, in the order they are found.)
        var found: [(layer: Int, side: Int, on: Int)] = [], more = true
        while more {
            more = false
            for i in layers.indices where !arms.contains(i) && !found.contains(where: { $0.layer == i }) {
                let from = layers[i].cutFrom, mount = from == nil ? layers[i].layerMount : nil
                if from == nil && mount == nil { continue }
                var arm: Int?
                if let mount {
                    for a in arms where holds(mount, a) {
                        if let best = arm, abs(middle(best) - middle(i)) <= abs(middle(a) - middle(i)) { continue }
                        arm = a
                    }
                }
                if let arm {
                    found.append((i, side(arm)!, i))
                } else {
                    // (What it is worn on, all of it on an arm: the first's.)
                    let hosts = layers.indices.filter { l in l != i && (from.map { layers[l].name == $0 } ?? holds(mount!, l)) }
                        .map { l in found.first { $0.layer == l } }
                    guard let first = hosts.first, let host = first, hosts.allSatisfy({ $0 != nil }) else { continue }
                    found.append((i, host.side, host.on))
                }
                more = true
            }
        }
        for f in found.sorted(by: { $0.layer < $1.layer }) {
            out[f.side].append(RigCarriedPiece(layer: f.layer, x: middle(f.on), y: layers[f.on].y + layers[f.on].h / 2))
        }
        return out
    }
}
