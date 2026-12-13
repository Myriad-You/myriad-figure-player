import Foundation

/// legOrder.ts (upstream 49af12386): which of a standing figure's legs is drawn over the other. A drawing puts one leg's
/// layers over the other's once and for all; a rigger keys the draw order to the stance (a 2D rig's parameter-keyed draw
/// order), so the free leg, its knee bent towards the viewer, comes over the leg bearing the weight where the two meet.
/// The legs' layers trade places only among the places they hold in the stack; everything drawn between them keeps its
/// place.
public struct RigLegOrder: Sendable, Equatable {
    /// One layer of the stack as the order reads it: its name, role and side, the host it hangs from, and the layer it
    /// is drawn on and stands with without hanging from it (standOnLimb's `rides`).
    public struct Layer: Sendable {
        public let name, role: String, side: String?, hostName: String?, rides: String?
        public init(name: String, role: String, side: String?, hostName: String?, rides: String? = nil) { self.name = name; self.role = role; self.side = side; self.hostName = hostName; self.rides = rides }
    }
    /// LEAD (`:19`): the freer leg comes over the other once it bends this much more: about as soon as the two pass, while
    /// the knees are still apart, and not back and forth (512c58b37: the knees no longer cross).
    public static let lead = 0.02
    /// The stack's places the legs' layers hold, lowest first, and whose leg each is.
    public let slots: [Int], sides: [String]
    public private(set) var front: String?

    /// LegOrder.of (`:37`): each leg's legwear and footwear, and what hangs from them or stands with them; nil without two legs.
    public init?(_ layers: [Layer]) {
        var legSide = [String:String]()
        for layer in layers where ["legwear","footwear"].contains(layer.role) {
            if let side = layer.side, side == "L" || side == "R" { legSide[layer.name] = side }
        }
        var slots = [Int](), sides = [String]()
        for (index,layer) in layers.enumerated() {
            guard let side = legSide[layer.name] ?? legSide[layer.hostName ?? layer.rides ?? ""] else { continue }
            slots.append(index); sides.append(side)
        }
        guard sides.contains("L") && sides.contains("R") else { return nil }
        self.slots = slots; self.sides = sides
    }
    /// step (`:56`): this frame's bends (0 bearing weight … 1 free); the freer leg leads once it is clearly freer.
    public mutating func step(bendL: Double, bendR: Double) {
        if bendL - bendR > Self.lead { front = "L" } else if bendR - bendL > Self.lead { front = "R" }
    }
    /// order (`:62`): the stack's indices to draw, as given until a leg leads, then that leg's layers over the other's.
    public func order(_ count: Int) -> [Int] {
        var ordered = Array(0..<count)
        guard let front else { return ordered }
        var slot = 0
        for side in [front == "L" ? "R" : "L",front] {
            for (index,own) in sides.enumerated() where own == side { ordered[slots[slot]] = slots[index]; slot += 1 }
        }
        return ordered
    }
}
