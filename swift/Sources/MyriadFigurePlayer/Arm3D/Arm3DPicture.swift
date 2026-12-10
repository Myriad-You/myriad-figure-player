import Foundation
import Synchronization

/// The next texture's id: each made is its own (rust/src/arm3d/picture.rs `NEXT`).
private let nextTexture = Atomic<UInt64>(1)

/// A texture the modelled arm wears, made on the CPU at bind and uploaded by the renderer when it first draws it
/// (`Arm3DView.picture`, `arm3DTexture`, `createBodyTexture`; rust/src/arm3d/picture.rs).
extension Arm3D {
    /// RGBA8, straight unless `premultiplied`; with mipmaps (`LINEAR_MIPMAP_LINEAR`) or without (`LINEAR`); repeating
    /// round u (a sleeve's ring) or clamped. Two are the same texture only if made as one (the same id).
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

        /// Its mip chain as GL's `generateMipmap` makes it: each level a 2 × 2 box of the last, rounded.
        func levels() -> [(width: Int, height: Int, pixels: [UInt8])] {
            var out: [(width: Int, height: Int, pixels: [UInt8])] = [(width, height, pixels)]
            guard mip else { return out }
            while let (w, h, last) = out.last, w > 1 || h > 1 {
                let nw = Swift.max(w / 2, 1), nh = Swift.max(h / 2, 1)
                var next = [UInt8](repeating: 0, count: nw * nh * 4)
                func at(_ x: Int, _ y: Int, _ c: Int) -> UInt32 { UInt32(last[(Swift.min(y, h - 1) * w + Swift.min(x, w - 1)) * 4 + c]) }
                for y in 0..<nh {
                    for x in 0..<nw {
                        for c in 0..<4 {
                            let sum = at(2 * x, 2 * y, c) + at(2 * x + 1, 2 * y, c) + at(2 * x, 2 * y + 1, c) + at(2 * x + 1, 2 * y + 1, c)
                            next[(y * nw + x) * 4 + c] = UInt8((sum + 2) / 4)
                        }
                    }
                }
                out.append((nw, nh, next))
            }
            return out
        }
    }
}
