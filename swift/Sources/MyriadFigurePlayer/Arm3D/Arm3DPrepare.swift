import Foundation

/// The pictures the modelled arm wears, cut from the gesture's layer and the portrait (`arm3dPrepare.ts`,
/// `arm3dFill.ts`, `arm3dGap.ts`; rust/src/arm3d/prepare.rs).
///
/// The reference draws some of these with a Canvas 2D context (layers blitted from the atlas, outlines filled even-odd,
/// CSS `blur()`). Layers are blitted and blurred as Chromium does, to the bit (`Canvas`); outlines are filled at 4 × 4
/// samples a pixel, which differs from Skia's anti-aliasing by some levels of 255 along their edges, and blurred as Skia
/// blurs.
extension Arm3D {
    /// `Arm3DPicture`: a picture cut out of the playback canvas, straight RGBA, and its rectangle on the canvas.
    struct Picture: Equatable, Sendable {
        var pixels: [UInt8]
        var width: Int, height: Int
        var x: Double, y: Double, w: Double, h: Double
    }

    /// `Arm3DSourceLayer`: a layer as it lies at rest, and where its pixels are in the atlas, in the atlas's pixels (x, y,
    /// w, h): its record's `atlas` times the atlas's width and height, as `composeArm3DPicture` takes them (`atlas.y ×
    /// atlas.height`).
    struct SourceLayer: Equatable, Sendable {
        var x: Double, y: Double, w: Double, h: Double
        var atlas: SIMD4<Double>
    }

    /// A rectangle on the canvas.
    struct Rect: Equatable, Sendable { var x: Double, y: Double, w: Double, h: Double }

    /// A value into a `Uint8ClampedArray`: clamped and rounded half to even, as `ToUint8Clamp`.
    static func clampU8(_ v: Double) -> UInt8 {
        if v.isNaN || v <= 0 { return 0 }
        if v >= 255 { return 255 }
        let f = v.rounded(.down)
        let up = v - f > 0.5 || (v - f == 0.5 && f.truncatingRemainder(dividingBy: 2) != 0)
        return UInt8(up ? f + 1 : f)
    }

    /// A number to a byte as Rust's `as u8` takes it: NaN and below zero 0, past 255 255, whole toward zero.
    static func asU8(_ v: Double) -> UInt8 {
        guard v > 0 else { return 0 }
        return v >= 255 ? 255 : UInt8(v)
    }

    /// The atlas's level 0 as premultiplied RGBA, `width` × `height` (as the renderer keeps it).
    struct AtlasPixels: Sendable {
        var pixels: [UInt8]
        var width: Int, height: Int
    }

    /// The most `compose` blurs by, in canvas pixels.
    fileprivate static let mostBlur = 500.0

    /// `composeArm3DPicture`: layers drawn in order, at rest, into `rect` of the canvas: one canvas pixel each, or
    /// `size` pixels in all; each softened by `blurBy` of those pixels as it is drawn. Drawn as Chromium draws them
    /// (`Canvas`).
    static func compose(_ atlas: AtlasPixels, _ layers: [SourceLayer], _ rect: Rect, size: (Double, Double)?, blurBy: Double) -> Picture {
        let width = asIndex(fmax(jsRound(size?.0 ?? rect.w), 1))
        let height = asIndex(fmax(jsRound(size?.1 ?? rect.h), 1))
        // `setTransform(width / rect.w, 0, 0, height / rect.h, 0, 0)`.
        let scale = (Double(width) / rect.w, Double(height) / rect.h)
        var out = [UInt8](repeating: 0, count: width * height * 4)
        // (A blur the web cannot set, as `blur(Infinitypx)`, leaves the filter as it was, none; one far past any an arm
        // asks for, σ ≤ 10, Skia blurs another way, not modelled: left unblurred.)
        let plain = blurBy <= 0 || !blurBy.isFinite || blurBy > mostBlur
        // Under `filter`, each layer is drawn alone into a layer of its own reaching past the picture (`Canvas`),
        // blurred, and laid on.
        let reach = plain ? 0 : Int((3 * Float(blurBy)).rounded(.up)) + 1
        let bw = width + 2 * reach, bh = height + 2 * reach
        var alone = [UInt8](repeating: 0, count: plain ? 0 : bw * bh * 4)
        for layer in layers {
            let dst = SIMD4(layer.x - rect.x, layer.y - rect.y, layer.w, layer.h)
            if plain {
                Canvas.drawImage(&out, width: width, height: height, origin: (0, 0), scale: scale, image: atlas, src: layer.atlas, dst: dst)
                continue
            }
            guard let drawn = Canvas.drawImage(&alone, width: bw, height: bh, origin: (-reach, -reach), scale: scale, image: atlas, src: layer.atlas, dst: dst)
            else { continue }
            let (x0, y0, x1, y1) = Canvas.blur(&alone, width: bw, height: bh, deviation: blurBy, within: drawn)
            alone.withUnsafeMutableBufferPointer { alone in
                out.withUnsafeMutableBufferPointer { out in
                    for y in y0..<y1 {
                        for x in x0..<x1 {
                            let a = (y * bw + x) * 4
                            defer { for c in 0..<4 { alone[a + c] = 0 } }
                            let (cx, cy) = (x - reach, y - reach)
                            guard cx >= 0, cx < width, cy >= 0, cy < height else { continue }
                            let o = (cy * width + cx) * 4, keep = 255 - Int(alone[a + 3])
                            for c in 0..<4 { out[o + c] = Canvas.over(out[o + c], Int(alone[a + c]), keep) }
                        }
                    }
                }
            }
        }
        return Picture(pixels: Canvas.imageData(out), width: width, height: height, x: rect.x, y: rect.y, w: rect.w, h: rect.h)
    }

    /// `coverage`: rings filled even-odd on a `w` × `h` grid, `scale` grid pixels to a ring unit, softened by `blurBy`
    /// pixels; each pixel's share covered. Under `filter = blur()` the canvas fills the outline alone into a layer
    /// reaching past the grid, blurs it as Skia blurs (`Canvas.blur`, the boxes `compose`'s layers are blurred with),
    /// and lays it on the clear grid: what lies just past the grid's edge bleeds in.
    static func coverage(_ rings: [[P2]], _ w: Int, _ h: Int, _ scale: Double, _ blurBy: Double) -> [Double] {
        // (As in `compose`: no blur the web cannot set, nor one far past any an arm asks for.)
        let blurred = blurBy > 0 && blurBy.isFinite && blurBy <= mostBlur
        let reach = blurred ? Int((3 * Float(blurBy)).rounded(.up)) + 1 : 0
        let bw = w + 2 * reach, bh = h + 2 * reach
        let filled = fill(rings, bw, bh, scale, Double(reach))
        if !blurred { return filled.map { Double(clampU8($0 * 255)) / 255 } }
        // (Through the layer's bytes, and the canvas's as `getImageData` reads them.)
        var layer = [UInt8](repeating: 0, count: bw * bh * 4)
        for i in filled.indices { layer[i * 4 + 3] = clampU8(filled[i] * 255) }
        Canvas.blur(&layer, width: bw, height: bh, deviation: blurBy)
        return (0..<(w * h)).map { i in Double(layer[((i / w + reach) * bw + i % w + reach) * 4 + 3]) / 255 }
    }

    /// Rings filled even-odd at 4 × 4 samples a pixel on a `w` × `h` grid, `scale` grid pixels to a ring unit, moved
    /// `by` grid pixels right and down; each pixel's share covered.
    fileprivate static func fill(_ rings: [[P2]], _ w: Int, _ h: Int, _ scale: Double, _ by: Double) -> [Double] {
        let samples = 4
        var out = [Double](repeating: 0, count: w * h)
        var edges: [(P2, P2)] = []
        for ring in rings where ring.count >= 2 {
            for i in ring.indices {
                let a = ring[i], b = ring[(i + 1) % ring.count]
                edges.append((P2(a.x * scale + by, a.y * scale + by), P2(b.x * scale + by, b.y * scale + by)))
            }
        }
        if edges.isEmpty { return out }
        let share = 1.0 / Double(samples * samples)
        var crossings: [Double] = []
        for y in 0..<h {
            for sy in 0..<samples {
                let yy = Double(y) + (Double(sy) + 0.5) / Double(samples)
                crossings.removeAll(keepingCapacity: true)
                for (a, b) in edges where (a.y <= yy) != (b.y <= yy) {
                    crossings.append(a.x + (yy - a.y) / (b.y - a.y) * (b.x - a.x))
                }
                crossings.sort(by: totalOrderBefore)
                for k in stride(from: 0, to: crossings.count, by: 2) {
                    let x0 = crossings[k], x1 = k + 1 < crossings.count ? crossings[k + 1] : crossings[k]
                    let from = asIndex(fmax(x0.rounded(.down), 0)), to = Swift.min(asIndex(fmax(x1.rounded(.up), 0)), w)
                    for x in stride(from: from, to: to, by: 1) {
                        for sx in 0..<samples {
                            let xx = Double(x) + (Double(sx) + 0.5) / Double(samples)
                            if xx >= x0 && xx < x1 { out[y * w + x] += share }
                        }
                    }
                }
            }
        }
        return out
    }

    /// `BORDER`: how far in from its box the ground is read, where the box cuts it.
    fileprivate static let groundBorder = 8

    /// Along the segment from `a` to `b`, (x, y)'s share of the way (held to it) and its distance from there.
    fileprivate static func along(_ x: Double, _ y: Double, _ a: P2, _ b: P2) -> (Double, Double) {
        let dx = b.x - a.x, dy = b.y - a.y
        let t = clamp(((x - a.x) * dx + (y - a.y) * dy) / fmax(dx * dx + dy * dy, 1e-6), 0, 1)
        return (t, hypot(x - a.x - dx * t, y - a.y - dy * t))
    }

    /// `along` the forearm, off `model`'s sleeve as raised there where that lies off its bone.
    fileprivate static func alongSleeve(_ x: Double, _ y: Double, _ e: P2, _ w: P2, _ model: ArmModel?) -> (Double, Double) {
        let (t, d) = along(x, y, e, w)
        guard let model, model.foreShift != nil else { return (t, d) }
        let dx = w.x - e.x, dy = w.y - e.y
        let place = (0.5 + 0.5 * fmin(t / fmax(model.cuff, 1e-6), 1)) * Double(model.radius.count - 1)
        let k = asideAt(model, place) / fmax(hypot(dx, dy), 1e-6)
        return (t, hypot(x - e.x - dx * t + dy * k, y - e.y - dy * t - dx * k))
    }

    /// `arm3DGroundClip`: where a held arm is cut away (red, its edge green) on a rect of the canvas: the drawing's own
    /// ground well inside it, about the upper arm and elbow as raised, not along the forearm. `portraitOn`: the
    /// portrait's own picture on a rect, softened. `past`: however far past the elbow's end, too (a bust's sleeve hangs on
    /// there, off the drawing). None when nothing is cut.
    static func groundClip(_ ground: [[P2]], s: P2, e: P2, w: P2, reach: Double, foreReach: Double,
                           portraitOn: (Rect) -> [UInt8], past: Bool, sleeve: ArmModel? = nil) -> (pixels: [UInt8], rect: Rect)? {
        let points = ground.flatMap { $0 }
        if points.isEmpty { return nil }
        let x0 = points.reduce(Double.infinity) { fmin($0, $1.x) }.rounded(.down)
        let y0 = points.reduce(Double.infinity) { fmin($0, $1.y) }.rounded(.down)
        let x1 = points.reduce(-Double.infinity) { fmax($0, $1.x) }.rounded(.up)
        let y1 = points.reduce(-Double.infinity) { fmax($0, $1.y) }.rounded(.up)
        let rect = Rect(x: x0, y: y0, w: fmax(x1 - x0, 1), h: fmax(y1 - y0, 1))
        let rw = asIndex(rect.w), rh = asIndex(rect.h)
        // Where the box's foot cuts it (its outline runs along there) it goes on below, so that it is not softened there.
        // (Straight down from where it is cut, so that what comes to the foot aslant keeps its slant. A nick there is
        // left out: its outline would leave nothing of it but a dark speck.)
        let foot = points.reduce(-Double.infinity) { fmax($0, $1.y) } - 1
        let below = rect.h + Double(groundBorder * 3)
        var moved: [[P2]] = []
        let small = Double(groundBorder * 2)
        for ring in ground {
            let wide = ring.reduce(-Double.infinity) { fmax($0, $1.x) } - ring.reduce(Double.infinity) { fmin($0, $1.x) }
            let high = ring.reduce(-Double.infinity) { fmax($0, $1.y) } - ring.reduce(Double.infinity) { fmin($0, $1.y) }
            if wide < small && high < small && ring.contains(where: { $0.y >= foot }) { continue }
            var out: [P2] = []
            for (i, q) in ring.enumerated() {
                let at = P2(q.x - rect.x, q.y - rect.y), under = P2(q.x - rect.x, below)
                let last = ring[(i + ring.count - 1) % ring.count].y >= foot
                let next = ring[(i + 1) % ring.count].y >= foot
                if !(q.y >= foot) || !(last || next) {
                    out.append(at)
                } else if last && next {
                    out.append(under)
                } else {
                    out += next ? [at, under] : [under, at]
                }
            }
            moved.append(out)
        }
        let field = coverage(moved, rw, rh, 1, 3)
        let portrait = portraitOn(rect)
        var pixels = [UInt8](repeating: 0, count: rw * rh * 4)
        for p in 0..<(rw * rh) { pixels[p * 4 + 3] = 255 }
        let border = groundBorder
        let ax = e.x - s.x, ay = e.y - s.y
        let aa = fmax(ax * ax + ay * ay, 1e-6)
        var any = false
        for p in 0..<(rw * rh) {
            let x = rect.x + Double(p % rw) + 0.5
            let y = rect.y + Double(p / rw) + 0.5
            let fy = Swift.min(Swift.max(p / rw, border), Swift.max(Swift.max(rh - 1 - border, 0), border))
            let fx = Swift.min(Swift.max(p % rw, border), Swift.max(Swift.max(rw - 1 - border, 0), border))
            let fi = fy * rw + fx
            let inside = fi < field.count ? field[fi] : field[p]
            // At its foot also as it is there: under an elbow drawn a few pixels off the foot there is none further in.
            let here = Swift.max(p / rw, border) * rw + fx
            let f = fmax(inside, here < field.count ? field[here] : 0)
            let cut = smoothstep(0.85, 1, f)
            let edge = smoothstep(0.35, 0.6, f) * (1 - cut)
            if edge + cut <= 0 { continue }
            let (_, upD) = along(x, y, s, e)
            let (foreT, foreD) = alongSleeve(x, y, e, w, sleeve)
            let notFore = 1 - smoothstep(0.12, 0.25, foreT) * (1 - smoothstep(foreReach * 0.9, foreReach * 1.1, foreD))
            let behind = 1 - smoothstep(0.02, 0.2, Double(portrait[p * 4 + 3]) / 255)
            let about = fmax(1 - smoothstep(reach * 0.9, reach * 1.1, upD), past ? smoothstep(1, 1.05, ((x - s.x) * ax + (y - s.y) * ay) / aa) : 0)
            let zone = about * notFore * behind
            pixels[p * 4] = asU8(jsRound(cut * zone * 255))
            pixels[p * 4 + 1] = asU8(jsRound(edge * zone * 255))
            if cut * zone > 0.004 { any = true }
        }
        return any ? (pixels, rect) : nil
    }

    /// `arm3DBodyOver`: the body's picture (`size` over `area` of the canvas) in the coverage of `on`, a picture of `rect`
    /// a pixel each.
    static func bodyOver(_ on: inout [UInt8], _ rect: Rect, _ body: [UInt8], _ size: (Int, Int), _ area: Rect) {
        let rw = asIndex(rect.w), rh = asIndex(rect.h)
        for row in 0..<rh {
            let y = ((rect.y + Double(row) + 0.5 - area.y) / area.h * Double(size.1)).rounded(.down)
            if y < 0 || y >= Double(size.1) { continue }
            for column in 0..<rw {
                let x = ((rect.x + Double(column) + 0.5 - area.x) / area.w * Double(size.0)).rounded(.down)
                if x < 0 || x >= Double(size.0) { continue }
                let o = (row * rw + column) * 4 + 3
                on[o] = Swift.max(on[o], body[(asIndex(y) * size.0 + asIndex(x)) * 4 + 3])
            }
        }
    }

    /// `PAST`: how far past the gesture's box a held arm is still cut: the modelled sleeve is a little wider than any drawn.
    private static let past = 80.0

    /// On the gesture's pixels: the gesture itself, the body its arm leaves, the figure without her drawn arm, and the
    /// portrait whole.
    struct HeldOn { var gesture: [UInt8], body: [UInt8], under: [UInt8], portrait: [UInt8] }

    /// `arm3DHeldClip`: where a bust's held arm is cut away, on its gesture's box (`area`, `size` pixels of `on` over it)
    /// and `past` about it: the ground's red and green, its edge carried on past its box (the line of it below only
    /// where it runs down: one running along the picture's foot would go on as a thick stump), and in blue the forearm
    /// where the gesture draws none and what is under it already shows what the gesture does there. `forearm` (elbow, wrist):
    /// none for one that swings off its drawing.
    static func heldClip(_ ground: (pixels: [UInt8], rect: Rect)?, _ on: HeldOn, _ size: (Int, Int), _ area: Rect,
                         forearm: (P2, P2)?) -> (pixels: [UInt8], rect: Rect)? {
        let x0 = area.x.rounded(.down) - past, y0 = area.y.rounded(.down) - past
        let rect = Rect(x: x0, y: y0, w: (area.x + area.w).rounded(.up) + past - x0, h: (area.y + area.h).rounded(.up) + past - y0)
        let rw = asIndex(rect.w), rh = asIndex(rect.h)
        var pixels = [UInt8](repeating: 0, count: rw * rh * 4)
        var any = false
        for row in 0..<rh {
            let y = rect.y + Double(row) + 0.5
            for column in 0..<rw {
                let x = rect.x + Double(column) + 0.5
                let o = (row * rw + column) * 4
                pixels[o + 3] = 255
                if let ground {
                    let g = ground.rect
                    let gx = (x - g.x).rounded(.down), gy = (y - g.y).rounded(.down)
                    if gx >= -past && gx < g.w + past && gy >= -past && gy < g.h + past {
                        let i = (asIndex(clamp(gy, 0, g.h - 1)) * asIndex(g.w) + asIndex(clamp(gx, 0, g.w - 1))) * 4
                        let above = (Swift.max(0, asIndex(g.h) - 1 - groundBorder * 2) * asIndex(g.w) + asIndex(clamp(gx, 0, g.w - 1))) * 4
                        let line = gy < g.h ? ground.pixels[i + 1] : Swift.min(ground.pixels[i + 1], ground.pixels[above + 1])
                        pixels[o] = UInt8(Swift.min(255, Int(ground.pixels[i]) + Int(ground.pixels[i + 1] - line)))
                        pixels[o + 1] = line
                    }
                }
                if let (e, w) = forearm {
                    // (Past the box as at its edge: the sleeve cut within it alone would leave a strip standing beside.)
                    let lx = clamp(((x - area.x) / area.w * Double(size.0)).rounded(.down), 0, Double(size.0) - 1)
                    let ly = clamp(((y - area.y) / area.h * Double(size.1)).rounded(.down), 0, Double(size.1) - 1)
                    let i = (asIndex(ly) * size.0 + asIndex(lx)) * 4
                    let undrawn = 1 - smoothstep(0, 0.6, Double(on.gesture[i + 3]) / 255)
                    if undrawn > 0 {
                        let b = Double(on.body[i + 3]) / 255
                        let u = Double(on.under[i + 3]) / 255 * (1 - b)
                        let p = Double(on.portrait[i + 3]) / 255
                        var off = 255 * abs(b + u - p)
                        for c in 0..<3 {
                            off += abs(Double(on.body[i + c]) * b + Double(on.under[i + c]) * u - Double(on.portrait[i + c]) * p)
                        }
                        let vx = w.x - e.x, vy = w.y - e.y
                        let along = ((x - e.x) * vx + (y - e.y) * vy) / fmax(vx * vx + vy * vy, 1e-6)
                        pixels[o + 2] = asU8(jsRound(255 * undrawn * (1 - smoothstep(24, 72, off)) * smoothstep(-0.05, 0.1, along)))
                    }
                }
                if pixels[o] > 1 || pixels[o + 2] > 1 { any = true }
            }
        }
        return any ? (pixels, rect) : nil
    }

    /// What `split` gives: the hand alone, the arm as the sleeve's source, the body the portrait's arm leaves bare, and
    /// the portrait's arm's share at each pixel.
    struct Split: Sendable { var hand: [UInt8], arm: [UInt8], body: [UInt8], portraitArm: [Double] }

    /// The portrait on the layer's pixels: as it rests, its arm alone, and that arm spread a little.
    struct PortraitOn: Sendable { var whole: [UInt8], arm: [UInt8], near: [UInt8] }

    /// `arm3DWholeHand`: a gesture's whole drawn hand (`scale` of its pixels to a unit, its corner at `at` on the gesture's
    /// layer) with what was painted away of it made good in its skin, some way in from its outline: the modelled hand is
    /// cut where this one has nothing.
    static func wholeHand(_ pixels: inout [UInt8], _ w: Int, _ h: Int, _ model: ArmModel, _ scale: Double, _ at: P2) {
        let rings: [[P2]] = model.handOutline.map { ring in ring.map { P2($0.x - at.x, $0.y - at.y) } }
        let soft = coverage(rings, w, h, scale, 4 * scale)
        for p in 0..<(w * h) {
            let i = p * 4
            let a = Double(pixels[i + 3]) / 255
            let inside: Double = clamp((soft[p] - 0.9) / 0.07, 0, 1)
            let fill: Double = (1 - a) * inside
            if fill <= 0 { continue }
            for c in 0..<3 {
                let mixed: Double = Double(pixels[i + c]) * a + model.skin[c] * fill
                pixels[i + c] = clampU8(mixed / (a + fill))
            }
            pixels[i + 3] = clampU8((a + fill) * 255)
        }
    }

    /// `arm3DMendHandSteps`: a gesture's cut-out hand (`hand`, the gesture layer's pixels) with what its outline bit off it given
    /// back, from the whole drawn hand (`full`, whose uv is `map` of the layer's: offset, scale): a small patch of skin
    /// shut in by its drawn lines, two fifths of whose edge or more are the hand's, the line about it, and where the
    /// drawing ends close beside it, all of it up to there. A knuckle the
    /// outline cut across, or a palm in shadow it left out as a hole, is the hand's; the neck and the hair beside a hand
    /// run on (past the picture's edge, too), or touch it along less. White is no skin, and what lies down from the wrist
    /// is left as it is. (A small patch of the neck or of skin-coloured cloth, seen shut in between the fingers, cannot be
    /// told from the hand.) `wrist` and `knuckle` (the middle one): the hand's, in the layer's pixels.
    static func mendHand(_ hand: inout [UInt8], _ w: Int, _ h: Int, _ full: [UInt8], _ fw: Int, _ fh: Int, _ map: SIMD4<Double>,
                         _ model: ArmModel, wrist: P2, knuckle: P2) {
        let skin: V3 = model.skin
        let shade: V3 = model.shade
        let sr: Double = skin.x - shade.x
        let sg: Double = skin.y - shade.y
        let sb: Double = skin.z - shade.z
        let span: Double = fmax(sr * sr + sg * sg + sb * sb, 1e-6)
        func light(_ r: Double, _ g: Double, _ b: Double) -> Double { 0.3 * r + 0.59 * g + 0.11 * b }
        let dark: Double = light(shade.x, shade.y, shade.z) - 12
        let lightest: Double = light(skin.x, skin.y, skin.z)
        let warm: Double = 0.15 * (skin.x - skin.z)
        let ux: Double = knuckle.x - wrist.x
        let uy: Double = knuckle.y - wrist.y
        let square: Double = ux * ux + uy * uy
        // Where each pixel lies in the whole hand's picture (-1 off it), and what it is: 1 skin the cut-out
        // lacks, 2 a warm dark line, 3 what may lie at the drawing's edge with them (what is no darker than the skin, and
        // any of the three half see-through).
        var from = [Int](repeating: -1, count: w * h)
        var kind = [UInt8](repeating: 0, count: w * h)
        for y in 0..<h {
            let v: Double = (Double(y) + 0.5) / Double(h) * map.w + map.y
            let fy: Double = (v * Double(fh)).rounded(.down)
            // (Said so, a place that is no number is off the picture.)
            if !(fy >= 0 && fy < Double(fh)) { continue }
            for x in 0..<w {
                let u: Double = (Double(x) + 0.5) / Double(w) * map.z + map.x
                let fx: Double = (u * Double(fw)).rounded(.down)
                if !(fx >= 0 && fx < Double(fw)) { continue }
                let f = (Int(fy) * fw + Int(fx)) * 4
                let p = y * w + x
                from[p] = f
                if hand[p * 4 + 3] >= 128 { continue }
                let cr = Double(full[f]), cg = Double(full[f + 1]), cb = Double(full[f + 2])
                let r: Double = skin.x - cr
                let g: Double = skin.y - cg
                let b: Double = skin.z - cb
                // How far off the skin's own way into shadow it is.
                let t: Double = fmax(0, (r * sr + g * sg + b * sb) / span)
                let dr: Double = r - sr * t
                let dg: Double = g - sg * t
                let db: Double = b - sb * t
                let off: Double = (dr * dr + dg * dg + db * db).squareRoot() / 255
                let lit: Double = light(cr, cg, cb)
                let warmth: Double = cr - cb
                if warmth >= warm {
                    if lit >= dark { kind[p] = off < 0.12 ? 1 : 0 } else if off < 0.35 { kind[p] = 2 }
                }
                if kind[p] == 0 ? lit >= lightest : full[f + 3] < 250 { kind[p] = 3 }
            }
        }
        // Each pixel within `r` of p, a square of them, p's own too.
        func around(_ p: Int, _ r: Int, _ take: (Int) -> Void) {
            let x = p % w, y = p / w
            for v in max(0, y - r)...min(h - 1, y + r) {
                for u in max(0, x - r)...min(w - 1, x + r) { take(v * w + u) }
            }
        }
        let most: Double = 0.1 * square
        // The patch each pixel is of, and the last one it was found beside.
        var seen = [Int32](repeating: 0, count: w * h)
        var met = [Int32](repeating: 0, count: w * h)
        var given: [Int] = []
        var cells: Int32 = 0
        for start in 0..<kind.count where kind[start] == 1 && seen[start] == 0 {
            cells += 1
            var cell = [start]
            var whole = true
            var along = 0.0
            seen[start] = cells
            var i = 0
            while i < cell.count {
                let p = cell[i]
                i += 1
                let x = p % w, y = p / w
                if x == 0 || x == w - 1 || y == 0 || y == h - 1 { whole = false }
                let ax: Double = (Double(x) + 0.5 - wrist.x) * ux
                let ay: Double = (Double(y) + 0.5 - wrist.y) * uy
                along += ax + ay
                for q in [x > 0 ? p - 1 : -1, x < w - 1 ? p + 1 : -1, p - w, p + w] {
                    if q < 0 || q >= kind.count || kind[q] != 1 || seen[q] != 0 { continue }
                    seen[q] = cells
                    cell.append(q)
                }
            }
            let count = Double(cell.count)
            if !whole || count > most || count < 0.001 * square || along < 0.1 * square * count { continue }
            // What is about it, each pixel once: the hand's, of all.
            var about = 0
            var hands = 0
            for p in cell {
                around(p, 1) { q in
                    if seen[q] == cells || met[q] == cells { return }
                    met[q] = cells
                    about += 1
                    if hand[q * 4 + 3] >= 128 { hands += 1 }
                }
            }
            if hands * 5 >= about * 2 { given += cell }
        }
        // How solid the drawing is there.
        func drawn(_ p: Int) -> UInt8 { from[p] < 0 ? 0 : full[from[p] + 3] }
        // Where the drawing ends within five pixels of the patch, what is drawn up to there: its line, the pale light along
        // it, which is no skin, and its soft edge. (Hair or cloth of another colour in the way is not the hand's;
        // of a pixel all but clear, the colour says nothing.)
        var rim: [Int] = []
        for p in given {
            let x = p % w, y = p / w
            for v in -1...1 {
                for u in -1...1 where u != 0 || v != 0 {
                    for k in 1...(u != 0 && v != 0 ? 3 : 5) {
                        let a: Int = x + u * k
                        let b: Int = y + v * k
                        if a < 0 || a >= w || b < 0 || b >= h { break }
                        let q: Int = b * w + a
                        if from[q] < 0 || hand[q * 4 + 3] >= 128 { break }
                        if drawn(q) >= 16 && kind[q] == 0 { break }
                        if drawn(q) >= 128 { continue }
                        let step: Int = v * w + u
                        for i in 1...k { rim.append(p + step * i) }
                        break
                    }
                }
            }
        }
        func give(_ p: Int) {
            for c in 0..<3 { hand[p * 4 + c] = full[from[p] + c] }
            hand[p * 4 + 3] = drawn(p) >= 250 ? 255 : drawn(p)
        }
        for p in given {
            // (With the soft edge the cut-out had there.)
            around(p, 2) { q in if drawn(q) >= 250 && (kind[q] == 2 || hand[q * 4 + 3] >= 128) { give(q) } }
        }
        for p in given { give(p) }
        for p in rim where drawn(p) > hand[p * 4 + 3] { give(p) }
    }

    /// `splitArm3DLayer`: the gesture layer split by its model's outlines. `scale`: layer pixels to a model unit.
    /// `portraitOnly`: the body without the gesture's picture beside its arm.
    static func split(_ pixels: [UInt8], _ w: Int, _ h: Int, _ model: ArmModel, _ scale: Double, _ portrait: PortraitOn, portraitOnly: Bool) -> Split {
        let handCover = coverage(model.handOutline, w, h, scale, 0)
        // The hand's softened: near 1 only some way in from its outline.
        let handSoft = coverage(model.handOutline, w, h, scale, 4 * scale)
        let armCover = coverage(model.armOutline, w, h, scale, 2 * scale)
        let armHard = coverage(model.armOutline, w, h, scale, 0)
        let hx = model.hand[0].x, hy = model.hand[0].y
        let size = hypot(model.hand[9].x - hx, model.hand[9].y - hy)
        let fx = model.raised.wrist.x - model.raised.elbow.x, fy = model.raised.wrist.y - model.raised.elbow.y
        let fl0 = hypot(fx, fy), fl = fl0 == 0 ? 1 : fl0
        var hand = [UInt8](repeating: 0, count: pixels.count)
        var arm = [UInt8](repeating: 0, count: pixels.count)
        var body = [UInt8](repeating: 0, count: pixels.count)
        var portraitArm = [Double](repeating: 0, count: w * h)
        let ex = model.raised.elbow.x, ey = model.raised.elbow.y
        let cuffX = ex + fx * model.cuff, cuffY = ey + fy * model.cuff
        let r = model.radius
        func core(_ p: Int) -> Double {
            let x = Double(p % w) / scale, y = Double(p / w) / scale
            let vx = cuffX - ex, vy = cuffY - ey
            let t = clamp(((x - ex) * vx + (y - ey) * vy) / fmax(vx * vx + vy * vy, 1e-6), 0, 1)
            let k = (0.5 + 0.5 * t) * Double(r.count - 1)
            let j = Swift.min(r.count - 2, asIndex(k.rounded(.down)))
            let rr = 0.8 * (r[j] + (r[j + 1] - r[j]) * (k - Double(j)))
            let aside = asideAt(model, k)
            let d = hypot(x - ex - vx * t + fy / fl * aside, y - ey - vy * t - fx / fl * aside)
            return clamp((rr - d) * scale + 0.5, 0, 1) * 255
        }
        let bare = model.bare != nil
        func alongFore(_ p: Int) -> Double { ((Double(p % w) / scale - ex) * fx + (Double(p / w) / scale - ey) * fy) / (fl * fl) }
        func bareAt(_ p: Int) -> Double {
            let x = Double(p % w) / scale - ex, y = Double(p / w) / scale - ey
            let across = (x * -fy + y * fx) / fl - model.bareShift
            return clamp(((model.bare ?? 0) - abs(across)) * scale + 0.5, 0, 1)
        }
        for p in 0..<(w * h) {
            let i = p * 4
            let a = Double(pixels[i + 3])
            let near = fmin(Double(portrait.near[i + 3]) / 255 * 3, 1)
            let fa = portraitOnly ? 0 : a / 255 * (1 - armHard[p]) * near
            let pa = armHard[p] * Double(portrait.arm[i + 3]) / 255
            portraitArm[p] = pa
            let ba = portraitOnly ? 0 : fa + pa * (1 - fa)
            if ba > 0 {
                for c in 0..<3 { body[i + c] = clampU8((Double(pixels[i + c]) * fa + Double(portrait.whole[i + c]) * pa * (1 - fa)) / ba) }
                body[i + 3] = clampU8(ba * 255)
            }
            let armA = fmax(core(p), clamp((armCover[p] * 255 - 128) * 2.5 + 128, 0, 255))
            let k = a / 255
            let x = Double(p % w) / scale, y = Double(p / w) / scale
            let intoHand = fmax(((x - hx) * fx + (y - hy) * fy) / fl + 0.12 * size, 0) / (0.08 * size)
            var foreA = 0.0
            if bare {
                let af = alongFore(p)
                foreA = bareAt(p) * fmin(fmin(fmax((af - model.cuff - 0.02) / 0.05, 0), fmax((1.04 - af) / 0.04, 0)), 1)
            }
            let handA = handCover[p] * fmin(intoHand, 1)
            if handA <= 0 && foreA <= 0 && armA <= 0 { continue }
            let w3 = Double(portrait.whole[i + 3])
            // Only where either picture has anything: past both it is solid black, which a sleeve or a bare forearm would wear.
            let have = k + (1 - k) * w3 / 255
            // The hand is where its outline has it: painted away in the arm's picture, it is whole all the same, what is
            // left over its skin. Not along the outline itself, which can take in what is no hand (a pale fringe).
            let inside: Double = clamp((handSoft[p] - 0.9) / 0.07, 0, 1)
            let fill: Double = handA > 0 ? (1 - have) * inside : 0
            for c in 0..<3 {
                let g = Double(pixels[i + c]), o = Double(portrait.whole[i + c])
                let seen: Double = have > 0 ? (g * k + o * (1 - k) * w3 / 255) / have : 0
                arm[i + c] = clampU8(seen)
                if fill > 0 {
                    let over: Double = seen * have + model.skin[c] * fill
                    hand[i + c] = clampU8(over / (have + fill))
                } else {
                    hand[i + c] = have > 0 || handA <= 0 ? arm[i + c] : clampU8(model.skin[c])
                }
            }
            hand[i + 3] = clampU8(fmax(handA * (have + fill), foreA * have) * 255)
            arm[i + 3] = clampU8(armA * have)
        }
        return Split(hand: hand, arm: arm, body: body, portraitArm: portraitArm)
    }

    /// `arm3DWristTone`: the drawn skin just up the hand from its wrist point, 0–1 RGB.
    static func wristTone(_ hand: [UInt8], _ w: Int, _ h: Int, _ shape: Shape, _ toLayer: (Double, Double) -> P2) -> V3 {
        let wp = toLayer(shape.hand[0].x, shape.hand[0].y)
        let kp = toLayer(shape.hand[9].x, shape.hand[9].y)
        let cx = wp.x + (kp.x - wp.x) * 0.15, cy = wp.y + (kp.y - wp.y) * 0.15
        let r = fmax(hypot(kp.x - wp.x, kp.y - wp.y) * 0.25, 4)
        var got: [V3] = []
        let y0 = asIndex(fmax((cy - r).rounded(.down), 0)), y1 = Swift.min(asIndex(fmax((cy + r).rounded(.up), 0)), h)
        let x0 = asIndex(fmax((cx - r).rounded(.down), 0)), x1 = Swift.min(asIndex(fmax((cx + r).rounded(.up), 0)), w)
        for y in stride(from: y0, to: y1, by: 1) {
            for x in stride(from: x0, to: x1, by: 1) {
                let i = (y * w + x) * 4
                if hand[i + 3] > 240 && hypot(Double(x) - cx, Double(y) - cy) < r {
                    got.append(V3(Double(hand[i]), Double(hand[i + 1]), Double(hand[i + 2])))
                }
            }
        }
        let skin = V3(shape.skin.x / 255, shape.skin.y / 255, shape.skin.z / 255)
        if got.count < 20 { return skin }
        // Brightest first; ties as they came (Rust's sort is stable).
        func sum(_ q: V3) -> Double { q.x + q.y + q.z }
        got = got.enumerated().sorted { p, q in
            sum(p.element) > sum(q.element) || (sum(p.element) == sum(q.element) && p.offset < q.offset)
        }.map(\.element)
        let top = got[asIndex((Double(got.count) * 0.1).rounded(.down))..<asIndex((Double(got.count) * 0.5).rounded(.down))]
        func tone(_ c: Int) -> Double { top.reduce(0.0) { $0 + $1[c] } / Double(top.count) / 255 }
        let t = V3(tone(0), tone(1), tone(2))
        // A standing figure's wrist may wear a band there: what is far off its skin is not its skin.
        if shape.restFore != nil && (0..<3).contains(where: { abs(t[$0] - skin[$0]) > 0.1 }) { return skin }
        return t
    }

    /// `bareBelowSleeve`: a baked sleeve's rows from a short sleeve's end `from` to a little past the bare elbow's row
    /// `to` as the nearest skin from the row `to` on.
    static func bareBelowSleeve(_ px: inout [UInt8], _ w: Int, _ h: Int, _ from: Double, _ to: Double, _ skin: V3, _ shade: V3) {
        let y0 = asIndex(fmax((from * Double(h)).rounded(.down), 0))
        let y1 = Swift.min(h - 1, asIndex(((to + 0.12) * Double(h)).rounded(.down)))
        let at = Swift.min(h - 1, asIndex((to * Double(h)).rounded(.down)))
        func off(_ i: Int, _ c: V3) -> Double { hypot3(Double(px[i]) - c.x, Double(px[i + 1]) - c.y, Double(px[i + 2]) - c.z) }
        func bare(_ i: Int) -> Bool { px[i + 3] > 0 && fmin(off(i, skin), off(i, shade)) < 48 }
        for x in 0..<w {
            var src: Int? = nil
            var y = at
            while y <= y1 && src == nil {
                if bare((y * w + x) * 4) { src = (y * w + x) * 4 }
                y += 1
            }
            guard var s = src else { continue }
            for y in stride(from: y1, through: y0, by: -1) {
                let i = (y * w + x) * 4
                if bare(i) {
                    s = i
                } else {
                    for c in 0..<4 { px[i + c] = px[s + c] }
                }
            }
        }
    }

    /// `clothCuffMouth`: a cuff's last rows as its cloth all round; a dark band worn round its end is its trim and is
    /// left.
    static func clothCuffMouth(_ px: inout [UInt8], _ w: Int, _ h: Int) {
        let from = asIndex((Double(h) * 0.88).rounded(.down))
        let above = asIndex((Double(h) * 0.76).rounded(.down))
        func light(_ i: Int) -> Double { (Double(px[i]) * 0.3 + Double(px[i + 1]) * 0.59 + Double(px[i + 2]) * 0.11) / 255 }
        func tint(_ i: Int) -> Double {
            let hi = Double(Swift.max(px[i], px[i + 1], px[i + 2]))
            return hi > 0 ? (hi - Double(Swift.min(px[i], px[i + 1], px[i + 2]))) / hi : 1
        }
        func plain(_ i: Int) -> Bool { tint(i) < 0.24 }
        var lights: [Double] = []
        for y in stride(from: above, to: from, by: 1) {
            for x in 0..<w {
                let i = (y * w + x) * 4
                if px[i + 3] > 0 && plain(i) { lights.append(light(i)) }
            }
        }
        if !lights.isEmpty {
            lights.sort()
            let dark = lights[lights.count >> 1] * 0.5
            var banded = 0
            for y in stride(from: from, to: h, by: 1) {
                var drawn = 0, under = 0
                for x in 0..<w {
                    let i = (y * w + x) * 4
                    if px[i + 3] == 0 { continue }
                    drawn += 1
                    if light(i) < dark { under += 1 }
                }
                if drawn > 0 && Double(under) >= 0.85 * Double(drawn) { banded += 1 }
            }
            if Double(banded) >= 0.3 * Double(h - from) { return }
        }
        for x in 0..<w {
            // (Rust's sort is stable: equally light texels keep their rows' order.)
            let cloth = stride(from: above, to: from, by: 1).map { ($0 * w + x) * 4 }.filter { px[$0 + 3] > 0 && plain($0) }
                .sorted { a, b in light(a) < light(b) || (light(a) == light(b) && a < b) }
            if cloth.count < 3 { continue }
            let at = cloth[asIndex((Double(cloth.count) * 0.75).rounded(.down))]
            let colour = (px[at], px[at + 1], px[at + 2])
            let reference = light(at)
            for y in stride(from: from, to: h, by: 1) {
                let i = (y * w + x) * 4
                if px[i + 3] > 0 && (tint(i) < 0.4 || (tint(i) < 0.6 && light(i) < reference * 0.5)) {
                    px[i] = colour.0; px[i + 1] = colour.1; px[i + 2] = colour.2
                }
            }
        }
    }

    /// `ringFill`: each row's unwritten texels take the nearest written one round the ring; a row with none, the
    /// nearest row. With `inset`, taken that many texels further into the written run.
    static func ringFill(_ px: inout [UInt8], _ w: Int, _ h: Int, _ inset: Int) {
        var rowHas = [Bool](repeating: false, count: h)
        var near = [Int](repeating: -1, count: w)
        var dist = [Int](repeating: 1 << 30, count: w)
        var ahead = [Int](repeating: 0, count: w), behind = [Int](repeating: 0, count: w)
        for y in 0..<h {
            let row = y * w * 4
            for x in 0..<w { near[x] = -1; dist[x] = 1 << 30 }
            var any = false
            for x in 0..<w where px[row + x * 4 + 3] > 0 {
                near[x] = x; dist[x] = 0; any = true
            }
            if !any { continue }
            rowHas[y] = true
            // Twice round each way, so the nearest is found across the seam too.
            for _ in 0..<2 {
                for k in 1..<(2 * w) {
                    let x = k % w, p = (k - 1) % w
                    if near[p] >= 0 && dist[p] + 1 < dist[x] { near[x] = near[p]; dist[x] = dist[p] + 1 }
                }
                for k in stride(from: 2 * w - 2, through: 0, by: -1) {
                    let x = k % w, p = (k + 1) % w
                    if near[p] >= 0 && dist[p] + 1 < dist[x] { near[x] = near[p]; dist[x] = dist[p] + 1 }
                }
            }
            if inset > 0 {
                for x in 0..<w { ahead[x] = 0; behind[x] = 0 }
                for k in stride(from: 2 * w - 1, through: 0, by: -1) {
                    ahead[k % w] = dist[k % w] == 0 ? Swift.min(w, 1 + ahead[(k + 1) % w]) : 0
                }
                for k in 0..<(2 * w) {
                    behind[k % w] = dist[k % w] == 0 ? Swift.min(w, 1 + behind[(k + w - 1) % w]) : 0
                }
            }
            for x in 0..<w where dist[x] != 0 {
                let n = near[x]
                let toward = Double((n + w - x) % w) <= Double(w) / 2 ? 1 : -1
                let run = inset > 0 ? (toward > 0 ? ahead[n] : behind[n]) : 1
                let step = Swift.min(inset, (Swift.max(run, 1) - 1) >> 1)
                let s = row + ((n + toward * step + w) % w) * 4
                let d = row + x * 4
                px[d] = px[s]; px[d + 1] = px[s + 1]; px[d + 2] = px[s + 2]
                px[d + 3] = 255
            }
        }
        for y in 0..<h where !rowHas[y] {
            var best: Int? = nil
            var k = 1
            while k < h && best == nil {
                if y >= k && rowHas[y - k] {
                    best = y - k
                } else if y + k < h && rowHas[y + k] {
                    best = y + k
                }
                k += 1
            }
            if let best {
                for i in 0..<(w * 4) { px[y * w * 4 + i] = px[best * w * 4 + i] }
            }
        }
    }

    /// `clothFill`: what a texture's drawn texels leave undrawn, worn from `cloth` (as large): the drawing's own colours
    /// spread out from its edge, turning into the cloth's within `reach` texels of it.
    static func clothFill(_ px: inout [UInt8], _ cloth: inout [UInt8], _ w: Int, _ h: Int, _ reach: Int) {
        let drawn = (0..<(w * h)).map { px[$0 * 4 + 3] > 0 ? 1 : 0 }
        // How many drawn texels are within `reach` of each: summed along the rows, then down them.
        var along = [Int](repeating: 0, count: w * h)
        for y in 0..<h {
            let row = y * w
            var sum = 0
            for x in 0...(2 * reach) { sum += drawn[row + (x + w - reach) % w] }
            for x in 0..<w {
                along[row + x] = sum
                sum += drawn[row + (x + reach + 1) % w] - drawn[row + (x + w - reach) % w]
            }
        }
        spreadFill(&px, w, h)
        spreadFill(&cloth, w, h)
        var down = [Int](repeating: 0, count: w)
        for y in 0..<Swift.min(h, reach) { for x in 0..<w { down[x] += along[y * w + x] } }
        for y in 0..<h {
            if y + reach < h { for x in 0..<w { down[x] += along[(y + reach) * w + x] } }
            if y > reach { for x in 0..<w { down[x] -= along[(y - reach - 1) * w + x] } }
            let all = Double((2 * reach + 1) * (Swift.min(h - 1, y + reach) - Swift.max(0, y - reach) + 1))
            for x in 0..<w {
                let o = y * w + x
                // (Beside a straight edge half of what is about it is drawn.)
                let t = 1 - 2 * Double(down[x]) / all
                // (No cloth was seen at all: the drawing's own colours are kept.)
                if drawn[o] > 0 || t <= 0 || cloth[o * 4 + 3] == 0 { continue }
                for k in (o * 4)..<(o * 4 + 3) {
                    let from = Double(px[k]), to = Double(cloth[k])
                    px[k] = UInt8((from + (to - from) * t + 0.5).rounded(.down))
                }
            }
        }
    }

    /// `spreadFill`: a texture's unwritten texels made the written ones' colours spread smoothly into them (round the
    /// ring; `w` and `h` powers of two). Single precision, as the reference's `Float32Array`s.
    static func spreadFill(_ px: inout [UInt8], _ w: Int, _ h: Int) {
        precondition(w > 0 && h > 0 && w & (w - 1) == 0 && h & (h - 1) == 0, "spreadFill: a power of two each way")
        struct Level { var w: Int, h: Int, c: [Float], a: [Float] }
        var first = Level(w: w, h: h, c: [Float](repeating: 0, count: w * h * 3), a: [Float](repeating: 0, count: w * h))
        for i in 0..<(w * h) where px[i * 4 + 3] != 0 {
            first.a[i] = 1
            for k in 0..<3 { first.c[i * 3 + k] = Float(px[i * 4 + k]) }
        }
        var levels = [first]
        while let from = levels.last, from.w > 1 && from.h > 1 {
            let tw = from.w >> 1, th = from.h >> 1
            var to = Level(w: tw, h: th, c: [Float](repeating: 0, count: tw * th * 3), a: [Float](repeating: 0, count: tw * th))
            for y in 0..<th {
                for x in 0..<tw {
                    let o = y * tw + x
                    let i0 = 2 * y * from.w + 2 * x, i2 = (2 * y + 1) * from.w + 2 * x
                    func box(_ i: Int) {
                        to.a[o] += from.a[i] / 4
                        for k in 0..<3 { to.c[o * 3 + k] += from.c[i * 3 + k] / 4 }
                    }
                    box(i0); box(i0 + 1); box(i2); box(i2 + 1)
                }
            }
            levels.append(to)
        }
        var top = levels[levels.count - 1]
        for i in top.a.indices where top.a[i] > 0 {
            for k in 0..<3 { top.c[i * 3 + k] /= top.a[i] }
            top.a[i] = 1
        }
        levels[levels.count - 1] = top
        for l in stride(from: levels.count - 2, through: 0, by: -1) {
            let from = levels[l + 1]
            var to = levels[l]
            for y in 0..<to.h {
                let fy = clamp((Double(y) - 0.5) / 2, 0, Double(from.h - 1))
                let y0 = asIndex(fy.rounded(.down))
                let y1 = Swift.min(from.h - 1, y0 + 1)
                let ty = Float(fy - Double(y0))
                for x in 0..<to.w {
                    let o = y * to.w + x
                    if to.a[o] >= 1 { continue }
                    let fx = (Double(x) - 0.5) / 2
                    let fx0 = asInt(fx.rounded(.down))
                    let x0 = ((fx0 % from.w) + from.w) % from.w
                    let x1 = (x0 + 1) % from.w
                    let tx = Float(fx - fx.rounded(.down))
                    var a: Float = 0
                    var c: (Float, Float, Float) = (0, 0, 0)
                    // (The four taps unrolled, in Rust's order: no array made for each texel.)
                    func tap(_ i: Int, _ wt: Float) {
                        a += from.a[i] * wt
                        c.0 += from.c[i * 3] * wt
                        c.1 += from.c[i * 3 + 1] * wt
                        c.2 += from.c[i * 3 + 2] * wt
                    }
                    tap(y0 * from.w + x0, (1 - tx) * (1 - ty))
                    tap(y0 * from.w + x1, tx * (1 - ty))
                    tap(y1 * from.w + x0, (1 - tx) * ty)
                    tap(y1 * from.w + x1, tx * ty)
                    if a <= 0 { continue }
                    let lack = 1 - to.a[o]
                    to.c[o * 3] += c.0 / a * lack
                    to.c[o * 3 + 1] += c.1 / a * lack
                    to.c[o * 3 + 2] += c.2 / a * lack
                    to.a[o] = 1
                }
            }
            levels[l] = to
        }
        let done = levels[0]
        for i in 0..<(w * h) {
            if px[i * 4 + 3] > 0 || done.a[i] <= 0 { continue }
            for k in 0..<3 { px[i * 4 + k] = asU8(clamp(jsRound(Double(done.c[i * 3 + k])), 0, 255)) }
            px[i * 4 + 3] = 255
        }
    }

    /// Nowhere in a picture (`OFF_PICTURE`): past its edge by far, where the hand's shading takes none of it (at its corner,
    /// 0, it would).
    static let offPicture: Float = -1e3

    /// `arm3DWristPic`: where each vertex of the wrist (the bare forearm too; `n` of them), as it is at `pose`, lies in the
    /// gesture's picture, and how squarely that saw it. As bound where that was for a wrist of these rings. A forearm on its
    /// way from another gesture's cuff, or bent so its cuff is further off the hand than drawn, has others: its place is
    /// found anew, at the drawn pose with the cuff it has now. Not with more of it bare than was drawn, which has its sleeve
    /// there; that has no picture.
    static func wristPic(_ bound: Bound, count n: Int, _ pose: Pose, hanging: Double) -> (uv: [Float], wt: [Float]) {
        if bound.wristPic.count == n * 2 { return (bound.wristPic, bound.wristWt) }
        if hanging >= 1 || bound.shape.cuff < bound.drawnCuff - 1e-3 { return ([Float](repeating: offPicture, count: n * 2), [Float](repeating: 0, count: n)) }
        return wristPicAnew(bound.shape, hand: bound.drawnHand, fore: bound.drawnFore, picture: bound.drawnPic, bare: wristBare(bound.shape, pose, rest: hanging))
    }

    /// Where each vertex of the wrist (the bare forearm too) lies in the gesture's picture, which has the canvas at `picture`,
    /// found anew: at the drawn pose (`hand`, `fore`), `bare` as it is now (`arm3DWristPic`).
    static func wristPicAnew(_ shape: Shape, hand: [V3], fore: (e: V3, w: V3), picture at: SIMD4<Double>, bare: Bool) -> (uv: [Float], wt: [Float]) {
        project(wristMesh(shape, Pose(s: fore.e, e: fore.e, w: fore.w, hand: hand), rest: 0, bare: bare)) { x, y in P2((x - at.x) * at.z, (y - at.y) * at.w) }
    }

    /// `arm3DProject`: where each vertex of the hand lies in its picture, and how squarely the picture saw it.
    static func project(_ m: Mesh, _ toPicture: (Double, Double) -> P2) -> (uv: [Float], wt: [Float]) {
        let n = m.pos.count / 3
        var uv = [Float](repeating: 0, count: n * 2)
        var wt = [Float](repeating: 0, count: n)
        for i in 0..<n {
            let q = toPicture(m.pos[i * 3], m.pos[i * 3 + 1])
            uv[i * 2] = Float(q.x)
            uv[i * 2 + 1] = Float(q.y)
            let t = clamp((m.nrm[i * 3 + 2] - 0.1) / 0.3, 0, 1)
            wt[i] = Float(t * t * (3 - 2 * t) * (1 - (m.tip?[i] ?? 0)))
        }
        return (uv, wt)
    }

    /// What `upperArmAlone` gives: laid over the sleeve, beside it, and a still forearm as drawn, apart where the
    /// portrait draws in front of it.
    struct UpperArm: Sendable { var over: [UInt8], beside: [UInt8], fore: [UInt8]?, foreFront: [UInt8]? }

    /// `asideAt`: how far off its bone the raised forearm's sleeve is drawn, `k` the place among all of `radius`: as
    /// `sleeveAside` has it there.
    private static func asideAt(_ model: ArmModel, _ k: Double) -> Double {
        guard let s = model.foreShift else { return 0 }
        let x = fmax(k - Double(model.radius.count - s.count), 0)
        let i = Swift.min(s.count - 2, Int(x.rounded(.down)))
        let fore = sub(model.raised.wrist, model.raised.elbow)
        let drawn = s[i] + (s[i + 1] - s[i]) * (x - Double(i))
        return drawn * (hypot(fore.x, fore.y) / fmax(len(fore), 1e-6))
    }

    /// `arm3DUpperArmAlone`: the gesture as drawn about its upper arm and elbow alone.
    static func upperArmAlone(_ gesture: [UInt8], _ portrait: [UInt8], _ front: [UInt8], _ w: Int, _ h: Int, _ model: ArmModel,
                              _ scale: Double, _ portraitArm: [Double], still: Bool) -> UpperArm {
        var out = [UInt8](repeating: 0, count: gesture.count)
        var beside = [UInt8](repeating: 0, count: gesture.count)
        var fore = [UInt8](repeating: 0, count: still ? gesture.count : 0)
        var foreFront = [UInt8](repeating: 0, count: still ? gesture.count : 0)
        let s = P2(model.raised.shoulder.x, model.raised.shoulder.y)
        let e = P2(model.raised.elbow.x, model.raised.elbow.y)
        let wr = P2(model.raised.wrist.x, model.raised.wrist.y)
        let r = model.radius
        let half = r.count >> 1
        let upperR = 1.25 * r[...half].reduce(-Double.infinity, fmax)
        let foreR = 1.1 * r[half...].reduce(0, +) / Double(r.count - half)
        let foreWide = fmax(foreR, 1.1 * r[half...].reduce(-Double.infinity, fmax))
        for p in 0..<(w * h) {
            let x = Double(p % w) / scale, y = Double(p / w) / scale
            let (_, upD) = along(x, y, s, e)
            let (foreT, foreD) = alongSleeve(x, y, e, wr, model)
            let pastElbow = smoothstep(0.12, 0.25, foreT)
            let notFore = 1 - pastElbow * (1 - smoothstep(foreR * 0.9, foreR * 1.1, foreD))
            let keep = (1 - smoothstep(upperR * 0.9, upperR * 1.1, upD)) * notFore
            let i = p * 4
            let k = Double(gesture[i + 3]) / 255
            let a = fmax(k, Double(portrait[i + 3]) / 255)
            for c in 0..<3 {
                let v = clampU8(Double(gesture[i + c]) * k + Double(portrait[i + c]) * (1 - k))
                out[i + c] = v
                beside[i + c] = v
            }
            let inFront = Double(front[i + 3]) / 255
            out[i + 3] = clampU8(a * keep * (1 - inFront) * 255)
            beside[i + 3] = clampU8(portraitArm[p] * (1 - pastElbow) * (1 - inFront) * 255)
            if still {
                for c in 0..<3 { fore[i + c] = out[i + c]; foreFront[i + c] = out[i + c] }
                let sleeve = 1 - smoothstep(foreWide * 1.15, foreWide * 1.35, foreD)
                let drawn = k * pastElbow * sleeve
                let before = drawn * (1 - inFront)
                fore[i + 3] = clampU8(before * 255)
                foreFront[i + 3] = before < 1 ? clampU8(fmin((drawn - before) / (1 - before), 1) * 255) : 0
            }
        }
        return UpperArm(over: out, beside: beside, fore: still ? fore : nil, foreFront: still ? foreFront : nil)
    }

    /// How far in from its outer edge a cut arm is still solid, in pixels of the canvas, and how solid.
    private static let cutWithin = 3
    private static let cutSolid: UInt8 = 200

    /// `arm3DCutEdge`: the points (layer, vertex) of the hanging arm's outer edge, as they rest, where the picture's
    /// edge cuts it (`arm`, its layers drawn alone, is solid along that edge a tenth of `height`, and nothing of
    /// `figure`, what of her is always shown, lies farther out); empty for one that ends inside the picture.
    static func cutEdge(_ layers: [[SIMD2<Float>]], _ arm: Picture, figure: [[SIMD2<Float>]], out: Double, height: Double) -> [(layer: Int, vertex: Int)] {
        var solid = 0
        for y in 0..<arm.height {
            for k in 0..<Swift.min(cutWithin, arm.width) {
                let x: Int = out < 0 ? k : arm.width - 1 - k
                if arm.pixels[(y * arm.width + x) * 4 + 3] <= cutSolid { continue }
                solid += 1
                break
            }
        }
        if Double(solid) <= 0.1 * height { return [] }
        func reach(_ of: [[SIMD2<Float>]]) -> Double { of.joined().reduce(-Double.infinity) { fmax($0, out * Double($1.x)) } }
        let edge: Double = reach(layers), farthest: Double = reach(figure)
        if farthest > edge + Double(cutWithin) { return [] }
        var on: [(layer: Int, vertex: Int)] = []
        for (l, layer) in layers.enumerated() {
            for (i, p) in layer.enumerated() where out * Double(p.x) >= edge - 0.5 { on.append((l, i)) }
        }
        return on
    }

    /// `ARM3D_INK`: a sleeve's outline as dark as the drawings have theirs where nothing is measured.
    static let armInk = 0.4

    /// `arm3DInk`: how dark the picture draws the line round its arm, of the cloth just inside it.
    static func ink(_ arm: [UInt8], _ width: Int, _ height: Int) -> Double {
        func solid(_ x: Int, _ y: Int) -> Bool { x >= 0 && y >= 0 && x < width && y < height && arm[(y * width + x) * 4 + 3] > 250 }
        func ringed(_ x: Int, _ y: Int, _ r: Double) -> Bool {
            (0..<8).allSatisfy { k in
                let a = Double(k) * (Double.pi / 4)
                return solid(asInt(jsRound(Double(x) + cos(a) * r)), asInt(jsRound(Double(y) + sin(a) * r)))
            }
        }
        func luma(_ x: Int, _ y: Int) -> Double {
            let i = (y * width + x) * 4
            return 0.299 * Double(arm[i]) + 0.587 * Double(arm[i + 1]) + 0.114 * Double(arm[i + 2])
        }
        let r = fmax(jsRound(Double(Swift.max(width, height)) / 400), 2)
        var edge: [Double] = [], inside: [Double] = []
        for y in stride(from: 0, to: height, by: 2) {
            for x in stride(from: 0, to: width, by: 2) where solid(x, y) {
                if !ringed(x, y, r * 2) {
                    edge.append(luma(x, y))
                } else if ringed(x, y, r * 5) && !ringed(x, y, r * 9) {
                    inside.append(luma(x, y))
                }
            }
        }
        if edge.count < 200 || inside.count < 200 { return armInk }
        edge.sort()
        inside.sort()
        let cloth = inside[inside.count >> 1]
        if cloth < 1 { return armInk }
        return clamp(edge[asIndex((Double(edge.count) * 0.2).rounded(.down))] / cloth, armInk, 0.8)
    }
}
