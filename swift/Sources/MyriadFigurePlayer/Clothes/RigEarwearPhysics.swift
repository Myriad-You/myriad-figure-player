import Foundation

/// earwearPhysics.ts: a rigid pendant driven by its final surface support.
public struct RigEarwearPhysics: Codable, Sendable {
    public let length, faceHeight, side: Double
    /// partPhysics.ts PendulumTuning (318ecb73b): an earring's default, or what a part's inventory says it is made of.
    public let tuning: RigPartPhysics.PendulumTuning
    /// Where it hangs from when that is not its attachment: the bottom of a head ornament's pinned piece (ornamentHangStart).
    public let from: SIMD2<Double>?
    public private(set) var time: Double? = nil
    public private(set) var x = 0.0, y = 0.0, z = 0.0, vx = 0.0, vy = 0.0, vz = 0.0
    public private(set) var hasVelocity = false, roll = 0.0, rollVelocity = 0.0, pitch = 0.0, pitchVelocity = 0.0
    /// Frames left that hang it still as it rests from where they find its host (earwearPhysics.ts `hanging`). Optional,
    /// so that a pendulum stored before it reads as none.
    private(set) var hanging: Int?
    /// Whether it rings out as its spring does, rather than being brought to rest once what it hangs from is still
    /// (RigRestBrake): what hangs from the hair or from a head ornament. (Optional as `hanging` is, and so its brake.)
    let rings: Bool?
    /// None, or the one: in an array, so that a copy of a pendulum (a debug build's large functions keep many on the stack)
    /// does not carry it along.
    private var brake: [RigRestBrake]?
    public init(length: Double, faceHeight: Double, side: Double, tuning: RigPartPhysics.PendulumTuning = RigPartPhysics.pendulumDefault, from: SIMD2<Double>? = nil, settles: Bool = true) {
        self.length = length; self.faceHeight = faceHeight; self.side = side; self.tuning = tuning; self.from = from; rings = settles ? nil : true
    }
    public static func bind(source: RigPlaybackDocument.Layer, attachmentY: Double?, image: RigContactRaster?, faceHeight: Double) -> Self? {
        bind(role: source.role,phys: source.phys,fade: source.fade,side: source.side,y: source.y,w: source.w,h: source.h,attachmentY: attachmentY,image: image,faceHeight: faceHeight)
    }
    /// bindHangingPhysics (earwearPhysics.ts:15, 318ecb73b/d620481b8): a part the inventory says hangs swings by what
    /// it is made of when drawn alone in its layer or cut out to one; an earring it said nothing of still swings when
    /// its drawing hangs. One drawn with other things only marks where its host sways or is cut.
    /// `cutHost`: the role of the layer it was cut out of, if it was.
    static func bindHanging(_ source: RigLayerAttachment.Source, cutHost: String? = nil, attachment: SIMD2<Double>, parts: RigPlaybackDocument.PartProfile?, face: RigFacialAnchor, image: RigContactRaster?) -> Self? {
        let faceHeight = face.y1 - face.y0
        if let part = RigPartPhysics.movingPart(parts,layer: source.name), part.separate || source.cutFrom != nil {
            // A head ornament is pinned in the hair: only what hangs from it swings.
            if source.role == "headwear" && source.cutFrom == nil {
                guard let from = ornamentHangStart(x: source.x,y: source.y,w: source.w,h: source.h,image: image) else { return nil }
                return bindPart(y: source.y,h: source.h,attachment: attachment,part: part,faceHeight: faceHeight,centerX: face.cx,from: from,settles: false)
            }
            return bindPart(y: source.y,h: source.h,attachment: attachment,part: part,faceHeight: faceHeight,centerX: face.cx,settles: !(cutHost == "headwear" || cutHost?.hasSuffix("hair") == true))
        }
        return source.role == "earwear" ? bind(role: source.role,phys: source.phys,fade: source.fade,side: source.side,y: source.y,w: source.w,h: source.h,attachmentY: attachment.y,image: image,faceHeight: faceHeight) : nil
    }
    /// bindPartPhysics (`:157`): a part the inventory says hangs and swings, whatever its layer: its pendulum runs from
    /// its anchor to the bottom of its drawing, tuned by what it is made of.
    /// `from`: where a head ornament's pinned piece ends, which it hangs from instead (to the bottom of its drawing).
    static func bindPart(y: Double, h: Double, attachment: SIMD2<Double>, part: RigPlaybackDocument.Part, faceHeight: Double, centerX: Double, from: SIMD2<Double>? = nil, settles: Bool = true) -> Self? {
        guard faceHeight > 0 else { return nil }
        let pivot = from ?? attachment
        let length = max(y + h,from != nil ? 0 : part.box[3]) - pivot.y
        guard length > faceHeight * 0.05 else { return nil }
        return .init(length: length,faceHeight: faceHeight,side: attachment.x < centerX ? -1 : 1,tuning: RigPartPhysics.pendulumTuning(part),from: from,settles: settles)
    }
    /// HANG_COVER, HANG_MIN, HANG_BLEND (earwearPhysics.ts:35): rows of a head ornament filled less than HANG_COVER of its
    /// fullest row hang from it; less than HANG_MIN of it hanging is nothing that swings; the swing takes over below the
    /// pinned piece over HANG_BLEND of what hangs.
    static let hangCover = 0.45, hangMin = 0.15, hangBlend = 0.08
    /// ornamentHangStart (earwearPhysics.ts:48): where a head ornament drawn whole in its layer starts to hang: below the
    /// last row it fills at least HANG_COVER as much as its fullest row, under the middle of what hangs there. Above is
    /// the piece pinned in the hair, which goes with the head and never swings. Nil when too little hangs below it.
    static func ornamentHangStart(x sourceX: Double, y sourceY: Double, w sourceW: Double, h sourceH: Double, image art: RigContactRaster?) -> SIMD2<Double>? {
        guard let art, art.width > 0, art.height > 0, art.pixels.count == art.width * art.height * 4 else { return nil }
        var cover = [Float](repeating: 0,count: art.height), fullest: Float = 0, bottom = -1
        for y in 0..<art.height {
            for x in 0..<art.width where art.pixels[(y * art.width + x) * 4 + 3] >= 32 { cover[y] += 1 }
            fullest = max(fullest,cover[y])
            if cover[y] > 0 { bottom = y }
        }
        guard fullest > 0 else { return nil }
        var pinned = -1
        for y in 0...bottom where Double(cover[y]) >= Double(fullest) * hangCover { pinned = y }
        guard pinned >= 0, Double(bottom - pinned) >= Double(bottom + 1) * hangMin else { return nil }
        // Across, the middle of the top of what hangs (Math.round: halves up).
        let band = min(bottom,pinned + max(2,Int(floor(Double(bottom - pinned) * 0.1 + 0.5))))
        var sum = 0.0, count = 0
        if pinned + 1 <= band {
            for y in (pinned + 1)...band { for x in 0..<art.width where art.pixels[(y * art.width + x) * 4 + 3] >= 32 { sum += Double(x) + 0.5; count += 1 } }
        }
        guard count > 0 else { return nil }
        return SIMD2(sourceX + (sum / Double(count) / Double(art.width)) * sourceW,sourceY + (Double(pinned + 1) / Double(art.height)) * sourceH)
    }
    public static func bind(role: String, phys: String?, fade: String?, side: String?, y sourceY: Double, w sourceW: Double, h sourceH: Double, attachmentY: Double?, image: RigContactRaster?, faceHeight: Double) -> Self? {
        guard role == "earwear", let attachmentY, let image, image.valid,
              (phys ?? "").isEmpty, (fade ?? "").isEmpty else { return nil }
        var left = image.width, right = -1, top = image.height, bottom = -1
        for y in 0..<image.height { for x in 0..<image.width where image.pixels[(y * image.width + x) * 4 + 3] >= 32 {
            left = min(left,x); right = max(right,x); top = min(top,y); bottom = max(bottom,y)
        } }
        guard right >= left, bottom >= top, faceHeight > 0 else { return nil }
        let width = Double(right - left + 1) * sourceW / Double(image.width)
        let height = Double(bottom - top + 1) * sourceH / Double(image.height)
        guard height >= faceHeight * 0.09, height >= width * 1.25 else { return nil }
        let length = sourceY + Double(bottom + 1) * sourceH / Double(image.height) - attachmentY
        guard length > 0 else { return nil }
        return .init(length: length,faceHeight: faceHeight,side: side == "L" ? -1 : 1)
    }
    /// bindHangBend (earwearPhysics.ts:96, 188649d47): a piece cut out of the layer it shared bends from its cut
    /// instead of swinging stiff; its top stays on its host and its swing takes over below, over 60% of its length
    /// (a stiff gem or metal charm, stiffness ≥ 0.5, only over its link, 25%). Each vertex's share of the swing, Float32.
    /// A head ornament (one hanging `from` its pinned piece): the pinned piece stays on its host, and what hangs below
    /// swings, taking over over HANG_BLEND of what hangs.
    static func hangBend(_ source: RigLayerAttachment.Source, rest: [SIMD2<Float>], attachmentY: Double, parts: RigPlaybackDocument.PartProfile?, from: SIMD2<Double>? = nil) -> [Float]? {
        if let from {
            let blend = hangBlend * max(1,source.y + source.h - from.y)
            return rest.map { p in let t = max(0,min(1,(Double(p.y) - from.y) / blend)); return Float(t * t * (3 - 2 * t)) }
        }
        guard source.cutFrom != nil, let part = RigPartPhysics.movingPart(parts,layer: source.name) else { return nil }
        let reach = (part.stiffness >= 0.5 ? 0.25 : 0.6) * max(1,source.y + source.h - attachmentY)
        return rest.map { p in let t = max(0,min(1,(Double(p.y) - attachmentY) / reach)); return Float(t * t * (3 - 2 * t)) }
    }
    /// bendHanging (`:73`): a cut piece's vertices bent by its swing; `host` carries it as drawn, `swung` where its
    /// swing would carry it whole (both column-major 3×3). The swing in the piece's own space is host⁻¹ · swung.
    public static func bend(_ weights: [Float], host: [Float], swung: [Float], rest: [SIMD2<Float>], deformed: inout [SIMD2<Float>]) -> Bool {
        let h0 = Double(host[0]), h1 = Double(host[1]), h3 = Double(host[3]), h4 = Double(host[4]), det = h0 * h4 - h3 * h1
        guard det != 0 else { return false }
        let ia = h4 / det, ib = -h1 / det, ic = -h3 / det, id = h0 / det
        let s0 = Double(swung[0]), s1 = Double(swung[1]), s3 = Double(swung[3]), s4 = Double(swung[4]), s6 = Double(swung[6]) - Double(host[6]), s7 = Double(swung[7]) - Double(host[7])
        let r0 = ia * s0 + ic * s1, r1 = ib * s0 + id * s1, r3 = ia * s3 + ic * s4, r4 = ib * s3 + id * s4, r6 = ia * s6 + ic * s7, r7 = ib * s6 + id * s7
        var moved = false
        for i in weights.indices {
            let x = Double(rest[i].x), y = Double(rest[i].y), w = Double(weights[i])
            let nx = x + w * (r0 * x + r3 * y + r6 - x), ny = y + w * (r1 * x + r4 * y + r7 - y)
            moved = moved || abs(nx - Double(deformed[i].x)) > 1e-3 || abs(ny - Double(deformed[i].y)) > 1e-3
            deformed[i] = .init(Float(nx),Float(ny))
        }
        return moved
    }
    /// hangStill (earwearPhysics.ts): for a package taken in place of another, its next two frames hang it still as it
    /// hangs from where they find its host, the first of them on bones not yet posed, rather than carried as drawn and
    /// then swung by the jump.
    public mutating func hangStill() { hanging = 2 }
    /// Matrix is freshly resolved from the host. Float storage boundaries match the renderer.
    /// `keyRoll`, for a keyed earring: the rotation of the host's key at the anchor, which its vertices
    /// have taken off. The pendulum swings about the keyed pose: it hangs from the host's carry without
    /// that rotation, gives it back, and leaves foreshortening to the key.
    /// `ahead`: how far toward the viewer a standing figure's lean has carried the head besides, pixels (headAhead).
    public mutating func apply(anchor given: SIMD2<Double>, matrix m: inout [Float], time now: Double, yaw: Double, nod: Double, enabled: Bool, keyRoll: Double? = nil, ahead: Double = 0) {
        let anchor = from ?? given
        let x = Double(m[0]) * anchor.x + Double(m[3]) * anchor.y + Double(m[6])
        let y = Double(m[1]) * anchor.x + Double(m[4]) * anchor.y + Double(m[7])
        let z = faceHeight * (side * yaw * 0.12 + nod * 0.08) + ahead, dt = time.map { now - $0 } ?? 0
        let hostRoll = atan2(Double(m[1]),Double(m[0])) - (keyRoll ?? 0)
        if enabled, let held = hanging, held > 0 {
            // A repeat of a frame does not count.
            if dt != 0 || time == nil { hanging = held - 1 }
            // Where the spring below rests: a share of the host's roll, and no pitch.
            roll = hostRoll * 0.15; pitch = 0; rollVelocity = 0; pitchVelocity = 0; hasVelocity = false
        } else if !enabled || time == nil || dt < 0 || dt > 0.1 || hypot(hypot(x - self.x,y - self.y),z - self.z) > faceHeight * 0.4 {
            brake = nil
            roll = hostRoll; pitch = 0; rollVelocity = 0; pitchVelocity = 0; hasVelocity = false
        } else if dt > 0 {
            let vx = (x - self.x) / dt, vy = (y - self.y) / dt, vz = (z - self.z) / dt, limit = faceHeight * 30
            let ax = hasVelocity ? Self.clamp((vx - self.vx) / dt,-limit,limit) : 0
            let ay = hasVelocity ? Self.clamp((vy - self.vy) / dt,-limit,limit) : 0
            let az = hasVelocity ? Self.clamp((vz - self.vz) / dt,-limit,limit) : 0
            // 318ecb73b: the spring, damping and limits by the part's tuning (1, 0.65, 1 for an earring).
            let omega2 = Self.clamp(faceHeight / length * 24,36,180) * tuning.stiffness, omega = sqrt(omega2), settles = rings != true
            var brake = self.brake?.first ?? .init()
            if settles && hasVelocity { brake.carry(dt,vx,vz,change: Self.jsHypot(ax,ay,az) / omega) }
            let rollLimit = 0.65 * tuning.reach, pitchLimit = 0.55 * tuning.reach
            let count = Int(ceil(dt * 240)), h = dt / Double(count)
            for _ in 0..<count {
                let rate = brake.rate(omega), spring = rate * rate, damping = 2 * brake.damping(tuning.damping / 2) * rate
                rollVelocity += (-spring * sin(roll - hostRoll * 0.15) - damping * rollVelocity + (ax * cos(roll) + ay * sin(roll)) / length) * h
                pitchVelocity += (-spring * sin(pitch) - damping * pitchVelocity + (-az * cos(pitch) + ay * sin(pitch)) / length) * h
                roll += rollVelocity * h; pitch += pitchVelocity * h
                // Its foot goes against the roll, and with the pitch.
                if settles { brake.step(h,x: hostRoll * 0.15 - roll,y: pitch,vx: -rollVelocity,vy: pitchVelocity) }
                if abs(roll) > rollLimit { roll = Self.clamp(roll,-rollLimit,rollLimit); rollVelocity = 0 }
                if abs(pitch) > pitchLimit { pitch = Self.clamp(pitch,-pitchLimit,pitchLimit); pitchVelocity = 0 }
            }
            if self.brake == nil { self.brake = [brake] } else { self.brake![0] = brake }
            self.vx = vx; self.vy = vy; self.vz = vz; hasVelocity = true
        }
        if dt != 0 || time == nil { self.x = x; self.y = y; self.z = z; time = now }
        guard enabled else { return }
        let c = cos(roll), s = sin(roll), cp = cos(pitch), sp = sin(pitch), twist = keyRoll == nil ? Self.clamp(yaw * 0.4,-0.45,0.45) : 0
        let ct = cos(twist), st = sin(twist)
        let m0 = c * ct - s * sp * st, m1 = s * ct + c * sp * st, m3 = -s * cp, m4 = c * cp
        // Then Rz(keyRoll), the key's rotation the vertices took off.
        let kc = cos(keyRoll ?? 0), ks = sin(keyRoll ?? 0)
        m[0] = Float(m0 * kc + m3 * ks); m[1] = Float(m1 * kc + m4 * ks)
        m[3] = Float(m3 * kc - m0 * ks); m[4] = Float(m4 * kc - m1 * ks)
        m[6] = Float(x - Double(m[0]) * anchor.x - Double(m[3]) * anchor.y)
        m[7] = Float(y - Double(m[1]) * anchor.x - Double(m[4]) * anchor.y)
    }
    /// `Math.hypot` of three as the reference runtime computes it (RigGarmentOutline.jsHypot of two).
    private static func jsHypot(_ a: Double, _ b: Double, _ c: Double) -> Double {
        let largest = max(abs(a),abs(b),abs(c))
        if largest == 0 { return 0 }
        var sum = 0.0, compensation = 0.0
        for v in [a,b,c] {
            let n = abs(v) / largest, summand = n * n - compensation, preliminary = sum + summand
            compensation = (preliminary - sum) - summand; sum = preliminary
        }
        return sum.squareRoot() * largest
    }
    private static func clamp(_ v: Double, _ lower: Double, _ upper: Double) -> Double { max(lower,min(upper,v)) }
}

extension RigEarwearPhysics {
    /// earSideOf (earwearPhysics.ts:319, 52c0b0c7b): which side of the head an earring hangs on (+1 the right of the
    /// picture), or 0 in front of the face (within 0.3 of the face's half-width of its middle).
    public static func earSide(_ x: Double,face: RigFacialAnchor) -> Double {
        let out = (x - face.cx) / max(1,(face.x1 - face.x0) / 2)
        return abs(out) < 0.3 ? 0 : (out > 0 ? 1 : -1)
    }
    /// longEar (earwearPhysics.ts): whether the ear on a side of the head is a long one (an elf's), drawn past the face's
    /// edge by more than half its half-width: it still stands out past the cheek at a full turn away. A layer reaching up
    /// over the face says nothing of it: a cat's ears may be drawn there, in one with her own.
    static func longEar(_ side: Double,face: RigFacialAnchor,layers: some Sequence<RigLayerAttachment.Source>) -> Bool {
        layers.contains { ear in
            ["ears","ears-l","ears-r"].contains(ear.role) && ear.y >= face.y0
                && (side > 0 ? ear.x + ear.w - face.x1 : face.x0 - ear.x) > 0.5 * (face.x1 - face.x0) / 2
        }
    }
    /// liesOnFace (earwearPhysics.ts): whether an earring, all its layers together (`pieces`), is drawn over the face at rest
    /// by more than a fiftieth of it (one beside it only touches its edge): it stays there, in front, however the head turns.
    static func liesOnFace(_ pieces: [RigLayerAttachment.Source],face: RigLayerAttachment.Source,readPixels: @escaping RigLayerAttachment.ReadPixels) -> Bool {
        guard let skin = RigLayerAttachment.image(face,readPixels) else { return false }
        var drawn = 0, over = 0
        for piece in pieces {
            guard let image = RigLayerAttachment.image(piece,readPixels) else { continue }
            for row in 0..<image.height {
                for column in 0..<image.width where image.pixels[(row * image.width + column) * 4 + 3] >= 128 {
                    drawn += 1
                    let px: Double = piece.x + ((Double(column) + 0.5) * piece.w) / Double(image.width)
                    let py: Double = piece.y + ((Double(row) + 0.5) * piece.h) / Double(image.height)
                    let x: Double = (((px - face.x) * Double(skin.width)) / face.w).rounded(.down)
                    let y: Double = (((py - face.y) * Double(skin.height)) / face.h).rounded(.down)
                    guard x >= 0, y >= 0, x < Double(skin.width), y < Double(skin.height) else { continue }
                    let at: Int = Int(y) * skin.width + Int(x)
                    if skin.pixels[at * 4 + 3] >= 128 { over += 1 }
                }
            }
        }
        return Double(over) > Double(drawn) * 0.02
    }
    /// earBehindFace (layerFrameDeformation.ts): whether the face hides what it covers of an earring: from the head's
    /// turning its side away by 2° until it is back within 0.5° (`before`: whether it did), so a head held still by either
    /// does not go back and forth. Beside the face at rest, it is nowhere on it yet as that begins.
    public static func behindFace(side: Double,turnSine: Double,before: Bool = false) -> Bool {
        side * turnSine >= sin((before ? 0.5 : 2) * Double.pi / 180)
    }
}
