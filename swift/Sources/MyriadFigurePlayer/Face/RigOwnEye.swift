import Foundation

/// An eye closed as a drawn one is (ownEye.ts; rust/src/face/own_eye.rs): its own lash is carried down to its own closed
/// line, or to its smiling one, the white and the iris cut by it all the way, and only once the lash lies on the line is it
/// changed for the line's own drawing. A blink and a smile are the one motion to two lines.
struct RigOwnEye: Sendable {
    private typealias Line = RigOwnCurve
    /// The lids are closed to this share of the eye's height with the lid at 0, before they shut.
    private static let squint = 0.85
    /// Down to here the lids close as a squint does; below it they shut.
    private static let squintLid = 0.35
    /// Opening under which the line comes in over the lash, and the one under which the lash then goes: each over `swap`.
    private static let lineFrom = 0.3, lashFrom = 0.16, swap = 0.14
    /// The lash is drawn together into the line's own thickness between these openings, so nothing of it is left beside it.
    private static let gatherFrom = 0.27, gatherBy = 0.14
    /// The white is closed by the lash over the last of it.
    private static let whiteShut = 0.22
    /// Closing, the lower lid comes up to meet the upper one, by this much of what lies between it and the closed line.
    private static let lowerMeets = 0.7
    /// At a full smile the open eye's lower lid lies this far down the eye, of its height, at its middle.
    private static let smileLower = 0.64, smileUpperDrop = 0.08
    /// Not smiling, the smile's arch waits this far under the lower lid, of the eye's height.
    private static let smileWaits = 0.8
    /// The two lids run into each other over this much of the eye's height.
    private static let lidRounding = 0.06
    private static let wideUpperLift = 0.2, wideLowerDrop = 0.06
    /// Where the lids are nearer than this share of the eye's height is its corner: what the lash has under it there closes
    /// with them.
    private static let cornerGap = 0.5

    private let left: Bool, centre: SIMD2<Double>, top, height: Double
    private let open: RigOwnCurve
    /// The lower lid under the open lash, and the two closed lines, each between the open lash's or its own ends.
    private let lower, shut, smile: RigOwnCurve
    private let lashWidth, lineWidth: Double
    /// Whether the closed eye has a drawing for each of its lines, or the smiling one for both.
    private let two: Bool

    init(_ own: RigOwnFace.Eye, side: RigOwnFace.Side, eye: RigEyeAnchor) {
        left = side == .left; centre = .init((eye.x0 + eye.x1) / 2,(eye.y0 + eye.y1) / 2); top = eye.y0; height = max(1,eye.y1 - eye.y0)
        open = .init(own.open); lower = .init(own.lower,own.open.x0,own.open.x1); shut = .init(own.shutLine); smile = .init(own.smileLine)
        lashWidth = own.lashWidth; lineWidth = own.lineWidth; two = own.shut != nil
    }

    /// The eye this frame.
    struct Now: Sendable {
        /// How open it is: 1 as drawn, 0 shut.
        fileprivate(set) var open = 1.0
        /// The open eye lies as it is drawn, no lid moved.
        fileprivate var asDrawn = true
        fileprivate var upper, lower: RigOwnCurve
        /// How little of the lash is gathered into the line: 1 none.
        fileprivate var loose = 1.0
        /// What the closed eye's own drivers do, by how shut it is.
        fileprivate var scale = 1.0, dropY = 0.0, turn = 0.0
        /// Of the lash, the white, the closed line and the smiling one.
        fileprivate var opacity = SIMD4<Double>.zero
        func opacity(_ part: RigOwnFace.EyePart) -> Double { opacity[part.rawValue] }
        /// Whether anything of a layer moves this frame (`ownFaceMoves`): a speaking face's eyes mostly lie as drawn.
        func moves(_ part: RigOwnFace.EyePart) -> Bool { !asDrawn || part == .shut || part == .smile }
        /// How far the turned-away eye's lids have come to where its shut line is carried (`ownEyeShutting`): all the way
        /// once the line comes in.
        var shutting: Double { 1 - RigShell.smooth((open - lineFrom) / (1 - lineFrom)) }
    }

    /// How open the eye is at a lid (`ownEyeOpening`): narrowing as a squint does, then shut where the closed drawing takes
    /// over.
    static func opening(lid: Double, ease: Double) -> Double {
        let shutAt = 0.05 + ease * 0.45, squint = 1 - Self.squint * (1 - lid)
        return squint * RigShell.smooth((lid - shutAt) / max(0.08,squintLid - shutAt))
    }

    /// The eye as `d` has it (`poseOwnEye`).
    func pose(_ d: RigDriver, faceScale: Double) -> Now {
        let limit = RigEyeTakeover.openLimit(RigEyeTakeover.amount(eyeDizzy: d.eyeDizzy,eyeCry: d.eyeCry,eyeSqueeze: d.eyeSqueeze,silly: d.silly,maniac: d.maniac))
        let g = Self.opening(lid: Line.clamp(min(left ? d.eyeOpenL : d.eyeOpenR,limit),0,1),ease: d.eyeEase)
        let s = RigEyeTakeover.share(d.eyeSmile), wide = RigEyeTakeover.share(d.eyeWide), smooth = RigShell.smooth, mix = Line.mix
        // The corners are drawn in to the line's ends late, when there is little left between the lids for them to pull along.
        let spread = 1 - (1 - g) * (1 - g)
        let x0 = mix(mix(shut.x0,smile.x0,s),open.x0,spread), x1 = mix(mix(shut.x1,smile.x1,s),open.x1,spread)
        // The smile comes up from under the eye as an arch, its smiling line's own, and meets the lash as it comes down.
        let middle = Line.steps / 2, lowered = top + height * Self.smileLower - smile.y[middle]
        let waits = g * mix(height * Self.smileWaits + lowered,lowered,s) + (1 - g) * (1 - s) * height * Self.smileWaits
        let rounding = height * Self.lidRounding, meets = (1 - g) * (1 - s) * Self.lowerMeets * max(0,lower.y[middle] - shut.y[middle])
        let white = smooth(g / Self.whiteShut)
        var over = Line(x0: x0,x1: x1), under = Line(x0: x0,x1: x1)
        for i in 0...Line.steps {
            let across = (2 * Double(i) / Double(Line.steps) - 1) / 1.25, arch = 1 - 0.55 * across * across
            let drop = height * arch * (s * Self.smileUpperDrop - wide * Self.wideUpperLift)
            let upper = mix(mix(shut.y[i],smile.y[i],s),open.y[i] + drop,g)
            var low = lower.y[i] + wide * height * Self.wideLowerDrop * arch - meets * arch
            if s > 0 { low = Self.higher(low,smile.y[i] + waits,rounding) }
            over.y[i] = upper
            // At the corners the two lids are one line as drawn; nowhere does the lower one come over the upper.
            let drawn = lower.y[i] - open.y[i]
            under.y[i] = upper + max(min(drawn,0),low - upper) * (drawn > 0 ? white : 1)
        }
        let closed = 1 - g, line = 1 - smooth((g - (Self.lineFrom - Self.swap)) / Self.swap)
        var now = Now(upper: over,lower: under)
        now.open = g; now.asDrawn = g == 1 && s == 0 && wide == 0
        now.loose = smooth((g - Self.gatherBy) / (Self.gatherFrom - Self.gatherBy))
        now.scale = mix(1,left ? d.eyeScaleL : d.eyeScaleR,closed); now.dropY = d.eyeCY * 14 * faceScale * closed; now.turn = d.eyeCAng * 0.3 * (left ? 1 : -1) * closed
        // One closed drawing comes over the other while both lie on the same line, then the one under it goes.
        now.opacity[0] = smooth((g - (Self.lashFrom - Self.swap)) / Self.swap)
        now.opacity[1] = smooth(g / 0.06)
        now.opacity[2] = two ? line * (1 - smooth((s - 0.5) / 0.15)) : 0
        now.opacity[3] = line * (two ? smooth((s - 0.35) / 0.15) : 1)
        return now
    }

    /// Where a point of one of the eye's layers, at rest at `p`, is as `now` has the eye (`deformOwnEyePoint`).
    func place(_ now: Now, _ part: RigOwnFace.EyePart, _ p: SIMD2<Double>) -> SIMD2<Double> {
        let rest: RigOwnCurve = switch part { case .shut: shut; case .smile: smile; case .lash, .white: open }
        let width = rest.x1 - rest.x0, at = (p.x - rest.x0) / width
        // Gathered into the line, the lash's ends come in to the line's.
        let t = part == .lash ? Line.mix(Line.clamp(at,0,1),at,now.loose) : at
        let over = Line.at(rest.y,at), upperY = Line.at(now.upper.y,t)
        let x = now.upper.x0 + (now.upper.x1 - now.upper.x0) * t
        var y = upperY
        if part == .white { y = whiteY(now,at,p.y,over,upperY) } else {
            let offset = p.y - over
            if part == .lash, offset > 0 { y += underLash(now,at,t,offset) } else {
                let drawn = offset * Line.strokeScale(from: Line.slope(rest.y,width,at),to: Line.slope(now.upper.y,now.upper.x1 - now.upper.x0,t))
                y += part == .lash ? Line.mix(max(-lineWidth * 0.6,drawn),drawn,now.loose) : drawn
            }
        }
        if now.scale == 1, now.turn == 0, now.dropY == 0 { return .init(x,y) }
        let dx = (x - centre.x) * now.scale, dy = (y - centre.y) * now.scale, sine = sin(now.turn), cosine = cos(now.turn)
        return .init(centre.x + dx * cosine - dy * sine,centre.y + dx * sine + dy * cosine + now.dropY)
    }

    /// How far under the upper lid what the lash drawing has `offset` under it now is. It keeps its share of the way between
    /// the lids, as the white beside it does, so the outer corner's ink folds up as one piece; the lower lashes go with the
    /// lower lid, and keep their length but in the corners.
    private func underLash(_ now: Now, _ at: Double, _ t: Double, _ offset: Double) -> Double {
        let gap = max(0,Line.at(lower.y,at) - Line.at(open.y,at)), gapNow = max(0,Line.at(now.lower.y,t) - Line.at(now.upper.y,t))
        let corner = 1 - RigShell.smooth(gap / (height * Self.cornerGap))
        // (Eyes opened wider than drawn part the lids, not the corner's ink: there is no way between them to keep a share of.)
        let between = gap > 0 ? min(offset,gap) / gap * (min(gapNow,gap) + max(0,gapNow - gap) * (1 - corner)) : 0
        return between * Line.mix(1,now.loose,corner) + max(0,offset - gap) * Line.mix(RigShell.smooth(now.open / Self.gatherBy),now.open * now.loose,corner)
    }

    /// The white fills what is between the lids: its upper edge goes with the lash's under edge and its lower one with the
    /// lower lid. What is drawn of it above the lash's under edge lies under the lash, and is kept there from the first of
    /// the closing: the iris is cut to the white, and would be seen through anything of it left above.
    private func whiteY(_ now: Now, _ at: Double, _ y: Double, _ over: Double, _ upperY: Double) -> Double {
        let lowerRest = Line.at(lower.y,at), lowerY = Line.at(now.lower.y,at), offset = y - over
        if offset <= 0 {
            let kept = max(offset,-lashWidth * 0.5), thin = max(offset,-lineWidth * 0.3)
            return upperY + Line.mix(Line.mix(offset,kept,RigShell.smooth((1 - now.open) / 0.1)),thin,1 - now.loose)
        }
        let gap = lowerRest - over
        if gap < 1 { return upperY + offset * now.loose }
        return offset >= gap ? lowerY + (offset - gap) * now.loose : upperY + (lowerY - upperY) * offset / gap
    }

    /// The higher of two lines on the canvas (the lesser y), rounded where they meet.
    private static func higher(_ a: Double, _ b: Double, _ rounding: Double) -> Double { (a + b - ((a - b) * (a - b) + rounding * rounding).squareRoot()) / 2 }
}
