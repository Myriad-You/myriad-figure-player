import Foundation
import Synchronization

/// The next texture's id: each made is its own (rust/src/arm3d/picture.rs `NEXT`).
private let nextTexture = Atomic<UInt64>(1)

/// A texture the modelled arm wears, made on the CPU at bind and uploaded by the renderer when it first draws it
/// (`Arm3DView.picture`, `arm3DTexture`, `createBodyTexture`; rust/src/arm3d/picture.rs).
extension Arm3D {
    /// RGBA8, straight unless `premultiplied`; with mipmaps (`LINEAR_MIPMAP_LINEAR`, made on the GPU when uploaded:
    /// `Arm3D.View.upload`) or without (`LINEAR`); repeating round u (a sleeve's ring) or clamped. Two are the same
    /// texture only if made as one (the same id).
    struct Tex: Equatable, Sendable {
        let id: UInt64
        let pixels: [UInt8]
        let width: Int, height: Int
        let mip: Bool
        let repeatU: Bool
        let premultiplied: Bool

        static func == (a: Tex, b: Tex) -> Bool { a.id == b.id }

        private init(_ pixels: [UInt8], _ width: Int, _ height: Int, mip: Bool, repeatU: Bool, premultiplied: Bool) {
            id = nextTexture.add(1, ordering: .relaxed).oldValue
            self.pixels = pixels; self.width = width; self.height = height
            self.mip = mip; self.repeatU = repeatU; self.premultiplied = premultiplied
        }

        /// `picture`: straight colour, mipmapped or not.
        init(pixels: [UInt8], width: Int, height: Int, mip: Bool) {
            self.init(pixels, width, height, mip: mip, repeatU: false, premultiplied: false)
        }

        /// A baked sleeve: mipmapped, repeating round its ring.
        static func sleeve(_ pixels: [UInt8], _ width: Int, _ height: Int) -> Tex {
            Tex(pixels, width, height, mip: true, repeatU: true, premultiplied: false)
        }

        /// `createBodyTexture`: premultiplied as the atlas is, no mipmaps.
        static func body(_ straight: [UInt8], _ width: Int, _ height: Int) -> Tex {
            var pixels = straight
            for i in stride(from: 0, to: pixels.count - 3, by: 4) {
                let a = Double(straight[i + 3])
                for c in 0..<3 { pixels[i + c] = asU8((Double(straight[i + c]) * a / 255 + 0.5).rounded(.down)) }
            }
            return Tex(pixels, width, height, mip: false, repeatU: false, premultiplied: true)
        }

        /// A picture already premultiplied (a cloth's piece, a layer without it: as read from the atlas), mipmapped or not.
        static func premultiplied(_ pixels: [UInt8], _ width: Int, _ height: Int, mip: Bool) -> Tex {
            Tex(pixels, width, height, mip: mip, repeatU: false, premultiplied: true)
        }
    }
}
