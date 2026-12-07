import Foundation

/// hiddenCollar.ts (279900044, dc2436de7, b698ab4be): what a garment has behind the neck is the inside of its collar,
/// which the picture never shows and a decomposition paints as anything (the neck's skin with stray strokes, a grey
/// band, holes). Turning the head carries the neck off part of it. The garment's layers behind the neck (the top and
/// the back of a collar split from it) take the cloth the garments show right around the neck instead, the front
/// collar's too, as one smooth colour field blended into what was there at the edge; holes close, from the garment
/// that shows beside them where it is near. The same goes for what the front collar hides over the neck. Nothing that
/// shows at rest changes.
extension RigHiddenMaterial {
    struct CollarGarment {
        public let layer: RigLayerBounds, image: RigContactRaster
        /// In front of the neck (the front collar): its cloth is read, but what of it lies over the neck shows.
        public var inFront = false
        /// The back of a collar split from the top: all of what is hidden becomes cloth, drawn or not.
        public var backing = false
    }
    /// Covered: the neck hides it.
    static let collarCovered: UInt8 = 128
    /// The front collar hides what is behind it at rest.
    static let opaqueFront: UInt8 = 230
    /// Drawn: a garment pixel the neck hides, not empty.
    static let collarDrawn: UInt8 = 64
    /// The cloth is read in a ring this share of the neck's width around what the neck hides.
    static let collarRing = 0.08
    /// Holes this share of the neck's width across, in what the neck hides of a garment, are closed.
    static let collarHole = 0.04
    /// Of the ring, what lies within this colour distance of its middle is the cloth there.
    static let clothDistance = 48.0
    static let collarMinSamples = 40
    /// The new cloth blends into the old over this many canvas pixels inside what is hidden.
    static let collarFeather = 1.5

    /// plainHiddenCollars: the garments' new pixels by index; empty when the neck hides none of them or too little
    /// cloth shows near. Through a collar the neck is drawn only within its clip (`clip`, rows of left and right
    /// points at rest): outside it, only what the front collar covers over the neck is hidden.
    static func plainCollars(_ garments: [CollarGarment], neck: RigLayerBounds, neckImage: RigContactRaster, clip: [SIMD2<Float>]?) -> [(Int, RigContactRaster)] {
        guard neckImage.pixels.count == neckImage.width * neckImage.height * 4 else { return [] }
        func alphaOf(_ box: RigLayerBounds, _ image: RigContactRaster, _ cx: Double, _ cy: Double) -> UInt8 {
            let ix = Int(floor((cx - box.x) / box.w * Double(image.width))), iy = Int(floor((cy - box.y) / box.h * Double(image.height)))
            if ix < 0 || iy < 0 || ix >= image.width || iy >= image.height { return 0 }
            return image.pixels[(iy * image.width + ix) * 4 + 3]
        }
        let fronts = garments.filter { $0.inFront && $0.image.pixels.count == $0.image.width * $0.image.height * 4 }
        func frontAlpha(_ cx: Double, _ cy: Double) -> UInt8 { fronts.reduce(0) { max($0,alphaOf($1.layer,$1.image,cx,cy)) } }
        func neckAlpha(_ cx: Double, _ cy: Double) -> UInt8 {
            let own = alphaOf(neck,neckImage,cx,cy)
            guard let clip, !insideClip(clip,cx,cy) else { return own }
            if own < collarCovered { return 0 }
            return frontAlpha(cx,cy)
        }
        func backingCovered(_ cx: Double, _ cy: Double) -> Bool { neckAlpha(cx,cy) >= collarCovered || frontAlpha(cx,cy) >= opaqueFront }
        var hiddenOf = [[UInt8]?](), samples = [[Double]]()
        for g in garments {
            let width = g.image.width, height = g.image.height, pixels = g.image.pixels
            guard width >= 4, height >= 4, pixels.count == width * height * 4 else { hiddenOf.append(nil); continue }
            let pixelX = g.layer.w / Double(width), pixelY = g.layer.h / Double(height), count = width * height
            var covered = [UInt8](repeating: 0,count: count)
            for y in 0..<height { for x in 0..<width {
                let cx = g.layer.x + (Double(x) + 0.5) * pixelX, cy = g.layer.y + (Double(y) + 0.5) * pixelY
                if g.backing ? backingCovered(cx,cy) : neckAlpha(cx,cy) >= collarCovered { covered[y * width + x] = 1 }
            } }
            // Holes are closed against the whole garment, not only what is hidden: a hole under the neck's lower edge
            // has the garment that shows below it on one side.
            var drawn = [UInt8](repeating: 0,count: count)
            for p in 0..<count { drawn[p] = (g.backing ? covered[p] != 0 : pixels[p * 4 + 3] > collarDrawn) ? 1 : 0 }
            let hole = max(1,Int(RigHeadTurn.jsRound(collarHole * neck.w / pixelX)))
            let closed = RigPixelMasks.erode(RigPixelMasks.dilate(drawn,width: width,height: height,radius: hole),width: width,height: height,radius: hole)
            var hidden = [UInt8](repeating: 0,count: count), any = false
            for p in 0..<count where covered[p] != 0 && closed[p] != 0 { hidden[p] = 1; any = true }
            hiddenOf.append(any && !g.inFront ? hidden : nil)
            let ring = RigPixelMasks.dilate(covered,width: width,height: height,radius: max(1,Int(RigHeadTurn.jsRound(collarRing * neck.w / pixelX))))
            for p in 0..<count {
                if ring[p] == 0 || covered[p] != 0 || pixels[p * 4 + 3] <= 250 { continue }
                let x = p % width, y = p / width
                samples.append([(g.layer.x + (Double(x) + 0.5) * pixelX - neck.x) / neck.w,(g.layer.y + (Double(y) + 0.5) * pixelY - neck.y) / neck.h,
                                Double(pixels[p * 4]),Double(pixels[p * 4 + 1]),Double(pixels[p * 4 + 2])])
            }
        }
        guard hiddenOf.contains(where: { $0 != nil }), samples.count >= collarMinSamples else { return [] }
        let middle = [2,3,4].map { k in quantile(samples.map { $0[k] },0.5) }
        let cloth = samples.filter { s in
            let a = s[2] - middle[0], b = s[3] - middle[1], c = s[4] - middle[2]
            return (a * a + b * b + c * c).squareRoot() <= clothDistance
        }
        guard cloth.count >= collarMinSamples else { return [] }
        let field = [2,3,4].map { clothPlane(cloth,$0) }
        var out = [(Int, RigContactRaster)]()
        for (index,g) in garments.enumerated() {
            guard let hidden = hiddenOf[index] else { continue }
            let width = g.image.width, height = g.image.height, pixels = g.image.pixels
            let pixelX = g.layer.w / Double(width), pixelY = g.layer.h / Double(height)
            let distance = RigPixelMasks.insideDistance(hidden,width: width,height: height), feather = max(1,collarFeather / pixelX)
            var next = pixels
            // A hole in the garment (not a backing) takes the garment that shows beside it.
            let holes = g.backing ? nil : fillCollarHoles(pixels,width,height,hidden,reach: max(1,Int(RigHeadTurn.jsRound(2 * collarHole * neck.w / pixelX))))
            for p in 0..<(width * height) where hidden[p] != 0 {
                if let colour = holes?[p] { next.replaceSubrange((p * 4)..<(p * 4 + 4),with: colour); continue }
                let x = p % width, y = p / width
                let u = (g.layer.x + (Double(x) + 0.5) * pixelX - neck.x) / neck.w, v = (g.layer.y + (Double(y) + 0.5) * pixelY - neck.y) / neck.h
                let weight = min(1,Double(distance[p]) / feather)
                for channel in 0..<3 {
                    let plane = field[channel], value = max(plane.low,min(plane.high,plane.a + plane.b * u + plane.c * v))
                    next[p * 4 + channel] = RigPixelMasks.byte(Double(pixels[p * 4 + channel]) * (1 - weight) + value * weight)
                }
                next[p * 4 + 3] = RigPixelMasks.byte(Double(pixels[p * 4 + 3]) + (255 - Double(pixels[p * 4 + 3])) * weight)
            }
            out.append((index,.init(width: width,height: height,pixels: next)))
        }
        return out
    }
    /// fillHoles: the colours of the hidden pixels the garment left empty, spread in from the garment that shows
    /// (drawn, not hidden) up to `reach` pixels away; farther holes take the collar's cloth.
    private static func fillCollarHoles(_ pixels: [UInt8], _ width: Int, _ height: Int, _ hidden: [UInt8], reach: Int) -> [Int:[UInt8]] {
        var filled = [Int:[UInt8]]()
        func source(_ p: Int) -> Bool { hidden[p] == 0 && pixels[p * 4 + 3] > 250 }
        var front = (0..<(width * height)).filter { hidden[$0] != 0 && pixels[$0 * 4 + 3] <= collarDrawn }
        var pass = 0
        while pass < reach && !front.isEmpty {
            var next = [Int](), found = [(Int,[UInt8])]()
            for p in front {
                let x = p % width, y = p / width
                var r = 0.0, g = 0.0, b = 0.0, n = 0.0
                for dy in -1...1 { for dx in -1...1 {
                    let nx = x + dx, ny = y + dy
                    if nx < 0 || ny < 0 || nx >= width || ny >= height { continue }
                    let q = ny * width + nx
                    if let known = filled[q] { r += Double(known[0]); g += Double(known[1]); b += Double(known[2]); n += 1 }
                    else if source(q) { r += Double(pixels[q * 4]); g += Double(pixels[q * 4 + 1]); b += Double(pixels[q * 4 + 2]); n += 1 }
                } }
                if n > 0 { found.append((p,[RigPixelMasks.byte(r / n),RigPixelMasks.byte(g / n),RigPixelMasks.byte(b / n),255])) } else { next.append(p) }
            }
            for (p,colour) in found { filled[p] = colour }
            front = next; pass += 1
        }
        return filled
    }
    /// Within the clip's rows (left and right points) at rest, between consecutive rows.
    private static func insideClip(_ rows: [SIMD2<Float>], _ x: Double, _ y: Double) -> Bool {
        var row = 0
        while row + 3 < rows.count {
            let y0 = Double(rows[row].y), y1 = Double(rows[row + 2].y)
            defer { row += 2 }
            if y < min(y0,y1) || y > max(y0,y1) { continue }
            let t = y1 == y0 ? 0 : (y - y0) / (y1 - y0)
            let left = Double(rows[row].x) + (Double(rows[row + 2].x) - Double(rows[row].x)) * t
            let right = Double(rows[row + 1].x) + (Double(rows[row + 3].x) - Double(rows[row + 1].x)) * t
            if x >= left && x <= right { return true }
        }
        return false
    }
    /// fitPlane: value ≈ a + b·u + c·v over the samples' channel k, clamped to what they span.
    private static func clothPlane(_ samples: [[Double]], _ k: Int) -> (a: Double, b: Double, c: Double, low: Double, high: Double) {
        var n = 0.0, su = 0.0, sv = 0.0, suu = 0.0, svv = 0.0, suv = 0.0, sz = 0.0, suz = 0.0, svz = 0.0
        for s in samples {
            let u = s[0], v = s[1], z = s[k]
            n += 1; su += u; sv += v; suu += u * u; svv += v * v; suv += u * v; sz += z; suz += u * z; svz += v * z
        }
        let (a,b,c) = solve3([[n,su,sv],[su,suu,suv],[sv,suv,svv]],[sz,suz,svz]), values = samples.map { $0[k] }
        return (a,b,c,quantile(values,0.05),quantile(values,0.95))
    }
}
