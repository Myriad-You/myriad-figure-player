import Foundation

/// One side's modelled arm (`arm3dArm.ts`; rust/src/arm3d/side.rs): for now only what it decides between two gestures,
/// which needs nothing drawn. The side itself comes with its meshes and pictures.
extension Arm3D {
    /// `arm3DSameFace` (`arm3dMesh.ts`; rust/src/arm3d/mesh.rs): whether two hands show the same face (palm or back) to
    /// the viewer, their knuckle lines turning the same way about the wrist.
    static func sameFace(_ a: [V3], _ b: [V3]) -> Bool {
        func z(_ h: [V3]) -> Double { (h[5].x - h[0].x) * (h[17].y - h[0].y) - (h[5].y - h[0].y) * (h[17].x - h[0].x) }
        return z(a) * z(b) > 0
    }

    /// Whether the arm takes the picture of the gesture it is going to (`drawn`, its hand as drawn) before it is there:
    /// once the last one's is all gone from it (`near`, and `off`, how far its hand still is that one's), and not while
    /// it still shows the face the last one did and this one does not (the new drawing laid on it would be the wrong way
    /// round, its palm a slab past the fingers).
    static func takesPicture(near: Double, off: () -> Double, drawn: [V3], hand: [V3]) -> Bool {
        near <= 0.004 && off() <= 0.004 && sameFace(drawn, hand)
    }

    /// `switching`: on its way from one gesture to another, how much of the way is left; 0 at rest in one, and while
    /// aiming (an aimed hand is its drawing grown or shrunk with the reach, its own picture all the way).
    static func switching(_ transit: Transit, aiming: Bool) -> Double { transit.idle || aiming ? 0 : transit.left() }
}
