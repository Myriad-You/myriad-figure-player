import Foundation

/// A mouth opened as a drawn one is (ownMouth.ts; rust/src/face/own_mouth.rs): one drawing (the figure's own "ah": the
/// inside, the tongue, the upper teeth, the outline), its lips run along lines between the closed mouth's own line and the
/// lines of its "ah" and its "ee". Every shape is those lines at some size, so nothing is ever changed for another drawing
/// while it speaks.
///
/// All of it is worked out upright, along the drawn face's own axes, and tilted with the face at the end. The two vowels
/// come from drawings that hold the mouth at some other tilt; that is taken off them first.
struct RigOwnMouth: Sendable {
    fileprivate typealias Line = RigOwnCurve
    /// What a shape is: how much of the "ee" there is in it, how far it is rounded to an oval, and whether its teeth show.
    /// The drawn vowels smile, their corners up at the upper lip. With a still face the corners lie `corner` of the height
    /// down from the top of the upper lip instead, and the lower lip is lifted by `lift` of it at its middle.
    private struct Shape { let ee, oval, teeth, corner, lift: Double }
    /// Open, wide, round, narrow, a maniac's and a crying one, in the order they are summed in.
    private static let shapes: [Shape] = [
        .init(ee: 0,oval: 0,teeth: 1,corner: 0.33,lift: 0), .init(ee: 1,oval: 0,teeth: 1,corner: 0.42,lift: 0), .init(ee: 0,oval: 0.85,teeth: 0,corner: 0.5,lift: 0),
        .init(ee: 0.7,oval: 0.2,teeth: 0,corner: 0.45,lift: 0), .init(ee: 0.45,oval: 0,teeth: 1,corner: 0,lift: 0), .init(ee: 0.35,oval: 0,teeth: 0,corner: 0.92,lift: 0.2),
    ]
    private static let spokenShapes = 1...3, maniacShape = 4, cryShape = 5
    /// How square a still mouth is: its lips fall to the corners by this power of the way out from the middle.
    private static let stillSquare = 2.5
    /// The corners are up as drawn from this much of a smile.
    private static let smileBy = 0.5
    /// The teeth come in while the opening grows between these many widths of the outline: in less room they are a smear.
    private static let teethFrom = 7.0, teethBy = 14.0
    /// A still mouth's teeth: this share of a smile's, and at the corners this much less again.
    private static let stillTeeth = 0.55, stillTeethCorner = 0.6
    /// Open enough to show any, they show no less than this many widths of the outline.
    private static let teethLeast = 2.6
    /// Parted this far, the lips have left the closed line's own wobbles for its plain curve.
    private static let plainBy = 0.12
    /// The two the package gives no size for, of the wide mouth's width and the open one's height.
    private static let maniacSize = SIMD2(1.25,1.8), crySize = SIMD2(0.95,1.05)
    /// A round mouth at its largest, of the "ah" as drawn.
    private static let roundOfDrawn = SIMD2(0.62,0.95)
    /// A plain open mouth's corners reach their width by this much of the opening, a shape's by `plainBy`; the lips go on parting.
    private static let cornersBy = 1 / 1.6
    /// The closed line goes and the open mouth comes, over these openings.
    private static let closedBy = 0.35, openFrom = 0.02, swap = 0.16
    /// How much of their depth the teeth have with the lips just parted; the tongue has none.
    private static let teethParted = 0.15
    /// The outline is laid out to this many of its widths from the edge, and what is inside stretched between.
    static let rim = 1.3

    /// The drawn face's axes, and the point they are turned about.
    private struct Tilt: Sendable {
        let axes: RigFaceAxes, at: SIMD2<Double>
        /// A point turned about the tilt's own: down with the face (`way` 1), or back to upright (−1).
        func turned(_ p: SIMD2<Double>, _ way: Double) -> SIMD2<Double> {
            if axes.sin == 0 { return p }
            let d = p - at, sin = axes.sin * way
            return .init(at.x + d.x * axes.cos - d.y * sin,at.y + d.x * sin + d.y * axes.cos)
        }
    }
    /// Where the drawing of the four flats lies: a point of it on the canvas, the same one upright, and its slope.
    private struct Drawn: Sendable {
        let at, upright: SIMD2<Double>, slope: Double
        /// Where a vowel's drawing stands upright, and how it slopes: the line nearest the middle between its lips.
        init(_ own: RigOwnFace.Vowel, _ tilt: Tilt) {
            var along = 0.0, spread = 0.0
            for i in own.upper.indices {
                let u = Double(i) / Double(own.upper.count - 1) - 0.5
                along += u * (own.upper[i] + own.lower[i]) / 2; spread += u * u
            }
            at = .init((own.x0 + own.x1) / 2,Line.at(own.upper,0.5)); upright = tilt.turned(at,-1); slope = along / spread / (own.x1 - own.x0)
        }
    }
    private struct Vowel: Sendable {
        let upper, lower: RigOwnCurve, width, height, centre, teeth, tongue: Double
        /// (Its slope is taken off as a slant: its own strokes stay as they are, and its columns columns.)
        init(_ own: RigOwnFace.Vowel, _ drawn: Drawn) {
            let x0 = drawn.upright.x + own.x0 - drawn.at.x, x1 = drawn.upright.x + own.x1 - drawn.at.x
            func lip(_ y: [Double]) -> RigOwnCurve {
                var line = RigOwnCurve(y,from: x0,to: x1,x0,x1)
                for i in line.y.indices { line.y[i] += drawn.upright.y - drawn.at.y - drawn.slope * (own.x1 - own.x0) * (Double(i) / Double(Line.steps) - 0.5) }
                return line
            }
            upper = lip(own.upper); lower = lip(own.lower); width = x1 - x0
            height = zip(upper.y,lower.y).reduce(1) { max($0,$1.1 - $1.0) }
            centre = (x0 + x1) / 2; teeth = own.teeth; tongue = own.tongue
        }
    }

    /// The lines are upright; `tilt` and `drawn` lead from the canvas and back.
    private let tilt: Tilt, drawn: Drawn, rest: RigOwnCurve
    /// The same line without its wobbles: what the parted lips leave from.
    private let plain: RigOwnCurve
    private let ah, ee: Vowel, lineWidth: Double, talk: RigOwnFace.Talk
    /// How large a maniac's mouth is without a drawing of its own.
    private let maniac: SIMD2<Double>
    /// The drawing's own teeth and tongue, px at its middle.
    private let teeth, tongue: Double

    init(_ own: RigOwnFace.Mouth, axes: RigFaceAxes) {
        tilt = .init(axes: axes,at: .init((own.rest.x0 + own.rest.x1) / 2,Line.at(own.rest.y,0.5)))
        drawn = .init(own.ah,tilt); ah = .init(own.ah,drawn); ee = .init(own.ee,.init(own.ee,tilt))
        rest = Self.upright(own.rest,tilt); plain = Self.plain(rest)
        lineWidth = own.lineWidth; talk = own.talk
        maniac = .init(min(own.talk.wide.x * Self.maniacSize.x,max(ah.width,ee.width) * 1.1),min(own.talk.open.y * Self.maniacSize.y,ah.height))
        teeth = max(1,ah.teeth * ah.height); tongue = max(1,ah.tongue * ah.height)
    }

    /// The mouth this frame.
    struct Now: Sendable {
        /// 0 shut … 1 the shape fully open; and how far the lips have left the closed line's own wobbles for its plain curve.
        fileprivate var open, parted: Double
        fileprivate var upper, lower: RigOwnCurve
        /// How much less of the teeth there is at the corners.
        fileprivate var teeth, teethTaper, tongue: Double
        let closedShown, openShown: Double
        fileprivate let lipCurve, scale, dropY, turn, sob, jawDrop: Double
    }
    /// What a frame's mouth is worked out from, beside the driver.
    struct Input {
        /// How open the mouth is, and how wide, round and narrow.
        let morph: RigMouthMorph
        /// How far a maniac's and a crying face have taken the mouth.
        let maniac, cry: Double
        let jawDrop, time, faceScale: Double
    }

    /// How far past speaking size the mouth opens, 0 … 1 (`ownMouthFull`): only wide open in a laugh (the eyes smile) or a
    /// start (they are wide). However loud she speaks with a still face, it keeps the size a speaking mouth has.
    static func full(_ d: RigDriver) -> Double {
        RigShell.smooth((d.mouthOpen - 0.6) / 0.35) * max(RigShell.smooth((d.eyeSmile - 0.55) / 0.35),RigShell.smooth((d.eyeWide - 0.2) / 0.25))
    }

    /// The mouth as `d` has it (`poseOwnMouth`).
    func pose(_ d: RigDriver, _ input: Input) -> Now {
        let smooth = RigShell.smooth, mix = Line.mix, m = input.morph
        let maniac = Line.clamp(input.maniac,0,1), cry = Line.clamp(input.cry,0,1) * (1 - maniac)
        // (What a maniac's and a crying mouth leave: the shapes are places, and have to come to one whole.)
        let speaking = 1 - maniac - cry, full = Self.full(d)
        // How far her face smiles: how far her speaking mouth's corners are up.
        let smile = max(full,smooth(max(d.mouthForm,d.eyeSmile) / Self.smileBy))
        // (`openMix` already takes a maniac's in.)
        let open = max(m.openMix * (1 - cry),maniac,cry * 0.9)
        let weights = [max(0,1 - m.wide - m.round - m.narrow) * speaking,m.wide * speaking,m.round * speaking,m.narrow * speaking,maniac,cry]
        func size(_ talk: SIMD2<Double>, _ width: Double, _ height: Double) -> SIMD2<Double> { .init(mix(talk.x,max(talk.x,width),full),mix(talk.y,max(talk.y,height),full)) }
        let sizes = [size(talk.open,ah.width,ah.height),size(talk.wide,ee.width,ee.height),size(talk.round,ah.width * Self.roundOfDrawn.x,ah.height * Self.roundOfDrawn.y),
                     talk.narrow,self.maniac,SIMD2(talk.wide.x * Self.crySize.x,talk.open.y * Self.crySize.y)]
        // The lips' lines, the shapes mixed by how much of each there is.
        var x0 = 0.0, x1 = 0.0, teeth = 0.0, toothed = 0.0, tongue = 0.0, upper = Line(x0: 0,x1: 1), lower = upper
        let corners = min(1,open / Self.cornersBy), parted = smooth(open / Self.plainBy)
        // (By her speech's own parting: a face coming over shut lips does not purse them.)
        let shaped = max(corners,smooth(RigMouthRuntime.openMix(d.mouthRuntimeDriver) / Self.plainBy))
        for k in weights.indices where weights[k] > 0 {
            let shape = Self.shapes[k], weight = weights[k], width = sizes[k].x, height = sizes[k].y, centre = mix(ah.centre,ee.centre,shape.ee)
            let reach = Self.spokenShapes.contains(k) ? shaped : corners
            x0 += weight * mix(rest.x0,centre - width / 2,reach); x1 += weight * mix(rest.x1,centre + width / 2,reach)
            teeth += weight * mix(ah.teeth,ee.teeth,shape.ee) * height * shape.teeth; toothed += weight * shape.teeth
            tongue += weight * mix(ah.tongue,ee.tongue,shape.ee) * height
            add(shape,weight: weight,height: height,up: k == Self.maniacShape ? 1 : k == Self.cryShape ? 0 : smile,to: &upper.y,&lower.y)
        }
        upper.x0 = x0; upper.x1 = x1; lower.x0 = upper.x0; lower.x1 = upper.x1
        var room = 0.0
        for i in 0...Line.steps {
            let from = mix(rest.y[i],plain.y[i],parted)
            upper.y[i] = mix(from - lineWidth / 2,upper.y[i],open); lower.y[i] = mix(from + lineWidth / 2,lower.y[i],open)
            room = max(room,lower.y[i] - upper.y[i])
        }
        let up = max(smile,maniac), shown = max(teeth * mix(Self.stillTeeth,1,up) * mix(Self.teethParted,1,open),toothed * Self.teethLeast * lineWidth)
        let articulation = 1 - open * (0.2 + 0.4 * full + m.round * 0.45 + m.narrow * 0.1), held = max(1 - open,maniac,cry)
        return .init(open: open,parted: parted,upper: upper,lower: lower,
                     teeth: shown * smooth((room / lineWidth - Self.teethFrom) / (Self.teethBy - Self.teethFrom)),teethTaper: Self.stillTeethCorner * (1 - up),tongue: tongue * open,
                     closedShown: smooth((Self.closedBy - open) / Self.swap),openShown: smooth((open - Self.openFrom) / Self.swap),
                     lipCurve: d.mouthForm * (upper.x1 - upper.x0) * 0.28 * articulation * (1 - cry),scale: d.mouthScale,
                     dropY: d.mouthCY * 14 * input.faceScale * held,turn: d.mouthCAng * 0.35 * held,sob: cry * sin(input.time * 2.55 + 0.35) * 0.42 * input.faceScale,jawDrop: input.jawDrop)
    }
    /// Adds `weight` of a shape `height` high to the lips' lines, its corners up as drawn by `up`.
    private func add(_ shape: Shape, weight: Double, height: Double, up: Double, to upper: inout [Double], _ lower: inout [Double]) {
        let middle = rest.y[Line.steps / 2], byAh = height / ah.height, byEe = height / ee.height, mix = Line.mix
        func at(_ a: RigOwnCurve, _ e: RigOwnCurve, _ i: Int) -> Double { middle + mix((a.y[i] - middle) * byAh,(e.y[i] - middle) * byEe,shape.ee) }
        let top = at(ah.upper,ee.upper,Line.steps / 2), bottom = at(ah.lower,ee.lower,Line.steps / 2)
        for i in 0...Line.steps {
            let u = 2 * Double(i) / Double(Line.steps) - 1, oval = max(0,1 - u * u).squareRoot() * (bottom - top) / 2, out = pow(abs(u),Self.stillSquare)
            let stillUpper = top + (bottom - top) * shape.corner * out
            let stillLower = bottom - (bottom - top) * ((1 - shape.corner) * out + shape.lift * (1 - u * u))
            upper[i] += weight * mix(mix(stillUpper,at(ah.upper,ee.upper,i),up),(top + bottom) / 2 - oval,shape.oval)
            lower[i] += weight * mix(mix(stillLower,at(ah.lower,ee.lower,i),up),(top + bottom) / 2 + oval,shape.oval)
        }
    }

    struct Box { let x, y, w, h: Double }
    /// The boxes the speaking mouths would be drawn in (`ownMouthBoxes`), and a maniac's: what other drawings of the mouth
    /// are placed and sized by. Its own four layers are cut at a laugh's size, and are no measure of it.
    var boxes: [RigMouthMaterial: Box] {
        let middle = rest.y[Line.steps / 2]
        func of(_ v: Vowel, _ size: SIMD2<Double>) -> Box { box(v.centre,middle + (v.upper.y[Line.steps / 2] - middle) * size.y / v.height + size.y / 2,size.x,size.y) }
        return [.mouthOpen: of(ah,talk.open),.mouthWide: of(ee,talk.wide),.mouthRound: of(ah,talk.round),.mouthNarrow: of(ee,talk.narrow),.mouthManiac: of(ee,maniac)]
    }
    /// The box on the canvas of a mouth so wide and high upright, about `x`, `y` there: that of an oval, as a trimmed
    /// drawing of one has.
    private func box(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> Box {
        let at = tilt.turned(.init(x,y),1), axes = tilt.axes
        let w = hypot(width * axes.cos,height * axes.sin), h = hypot(width * axes.sin,height * axes.cos)
        return .init(x: at.x - w / 2,y: at.y - h / 2,w: w,h: h)
    }
    /// Gives `morph` `share` of the lips' place and size as they are this frame (`readOwnMouth`).
    func read(_ now: Now, into morph: inout RigMouthMorph, share: Double) {
        guard share > 0 else { return }
        let top = now.upper.y.min()!, bottom = now.lower.y.max()!
        let b = box((now.upper.x0 + now.upper.x1) / 2,(top + bottom) / 2,max(1,now.upper.x1 - now.upper.x0),max(1,bottom - top))
        morph.centerX = Line.mix(morph.centerX,b.x + b.w / 2,share); morph.width = Line.mix(morph.width,b.w,share)
        morph.centerY = Line.mix(morph.centerY,b.y + b.h / 2,share); morph.height = Line.mix(morph.height,b.h,share)
        morph.openCenterY = Line.mix(morph.openCenterY,b.y + b.h / 2,share); morph.openHeight = Line.mix(morph.openHeight,b.h,share)
    }

    /// Where a point of one of the mouth's layers, at rest at `p`, is as `now` has the mouth (`deformOwnMouthPoint`), sized
    /// and turned about `mouth`.
    func place(_ now: Now, _ part: RigOwnFace.MouthPart, _ p: SIMD2<Double>, about mouth: SIMD2<Double>) -> SIMD2<Double> {
        let (t, x, from) = part == .closed ? closed(now,p) : flat(now,part,p)
        var y = from
        let u = 2 * t - 1
        y -= now.lipCurve * (Line.mix(pow(min(1,abs(u)),1.5),min(1,u * u),now.open) - 0.4)
        if now.sob != 0 { y += now.sob * (0.45 + 0.55 * (1 - min(1,abs(u)))) }
        var dropped = 0.0
        if now.jawDrop != 0 {
            let across = Line.clamp(t,0,1), top = Line.at(now.upper.y,across)
            let down = Line.clamp((y - top) / max(1,Line.at(now.lower.y,across) - top),0,1)
            dropped = now.jawDrop * (0.08 + 0.72 * (part == .closed ? 0.5 : RigShell.smooth((down - 0.18) / 0.82)))
        }
        // (The jaw goes straight down, as the face under the mouth does.)
        var q = tilt.turned(.init(x,y),1)
        q.y += dropped
        if now.scale == 1, now.turn == 0, now.dropY == 0 { return q }
        let dx = (q.x - mouth.x) * now.scale, dy = (q.y - mouth.y) * now.scale, sine = sin(now.turn), cosine = cos(now.turn)
        return .init(mouth.x + dx * cosine - dy * sine,mouth.y + dx * sine + dy * cosine + now.dropY)
    }
    /// A point of the closed line: how far along the lips it is, and where.
    private func closed(_ now: Now, _ rested: SIMD2<Double>) -> (t: Double, x: Double, y: Double) {
        let p = tilt.turned(rested,-1), t = (p.x - rest.x0) / (rest.x1 - rest.x0)
        // Its wobbles are the drawing's: it keeps them as it goes. Laid straight along the lips, what the line under it has
        // that the ink has not (a hook at its end) would be bent into the ink the other way.
        let lips = (Line.at(now.upper.y,t) + Line.at(now.lower.y,t)) / 2
        return (t,now.upper.x0 + (now.upper.x1 - now.upper.x0) * t,lips + p.y - Line.mix(Line.at(rest.y,t),Line.at(plain.y,t),now.parted))
    }
    /// A point of one of the four flats.
    private func flat(_ now: Now, _ part: RigOwnFace.MouthPart, _ rested: SIMD2<Double>) -> (t: Double, x: Double, y: Double) {
        let along = rested.x - drawn.at.x, p = SIMD2(drawn.upright.x + along,rested.y + (drawn.upright.y - drawn.at.y - drawn.slope * along))
        // Across, the outline keeps its width at the corners and what is between them is stretched.
        let own = ah, width = now.upper.x1 - now.upper.x0, span = own.upper.x1 - own.upper.x0, rim = lineWidth * Self.rim
        let from = (p.x - own.upper.x0) / span, end = SIMD2(min(rim,span / 4,width / 4),min(rim,span / 4))
        let x = now.upper.x0 + Self.stretched(p.x - own.upper.x0,span,width,end,end), t = (x - now.upper.x0) / width
        let upperRest = Line.at(own.upper.y,from), lowerRest = Line.at(own.lower.y,from), upperY = Line.at(now.upper.y,t), lowerY = Line.at(now.lower.y,t)
        switch part {
        case .teeth: return (t,x,upperY + (p.y - upperRest) * now.teeth * (1 - now.teethTaper * pow(min(1,abs(2 * t - 1)),Self.stillSquare)) / teeth)
        case .tongue: return (t,x,lowerY + (p.y - lowerRest) * (now.tongue / tongue))
        default: break
        }
        let height = max(0.01,lowerY - upperY), drawn = max(0.01,lowerRest - upperRest)
        // Down the canvas a stroke is as much taller as its lip is steep, there where it was drawn and here where it lies.
        let topRest = Self.upright(slope: Line.slope(own.upper.y,span,from)), bottomRest = Self.upright(slope: Line.slope(own.lower.y,span,from))
        let top = Self.upright(slope: Line.slope(now.upper.y,width,t)), bottom = Self.upright(slope: Line.slope(now.lower.y,width,t)), down = p.y - upperRest
        if down <= 0 { return (t,x,upperY + down * top / topRest) }
        if down >= drawn { return (t,x,lowerY + (down - drawn) * bottom / bottomRest) }
        return (t,x,upperY + Self.stretched(down,drawn,height,.init(min(rim * top,height / 2),min(rim * topRest,drawn / 2)),.init(min(rim * bottom,height / 2),min(rim * bottomRest,drawn / 2))))
    }

    /// The parabola nearest a line.
    private static func plain(_ line: RigOwnCurve) -> RigOwnCurve {
        func across(_ i: Int) -> Double { 2 * Double(i) / Double(Line.steps) - 1 }
        var uu = 0.0, uuuu = 0.0, y = 0.0, uy = 0.0, uuy = 0.0
        for (i, at) in line.y.enumerated() {
            let u = across(i)
            uu += u * u; uuuu += u * u * u * u; y += at; uy += u * at; uuy += u * u * at
        }
        let n = Double(line.y.count), bend = (n * uuy - uu * y) / (n * uuuu - uu * uu)
        var plain = line
        for i in plain.y.indices { let u = across(i); plain.y[i] = (y - bend * uu) / n + uy / uu * u + bend * u * u }
        return plain
    }
    /// A line stood upright, read again at even steps.
    private static func upright(_ own: RigOwnFace.Curve, _ tilt: Tilt) -> RigOwnCurve {
        var line = RigOwnCurve(own)
        if tilt.axes.sin == 0 { return line }
        func across(_ line: RigOwnCurve, _ i: Int) -> Double { line.x0 + (line.x1 - line.x0) * Double(i) / Double(Line.steps) }
        let at = line.y.indices.map { tilt.turned(.init(across(line,$0),line.y[$0]),-1) }
        line.x0 = at[0].x; line.x1 = max(at[Line.steps].x,line.x0 + 1)
        var from = 0
        for i in line.y.indices {
            let x = across(line,i)
            while from < Line.steps - 1, at[from + 1].x < x { from += 1 }
            let a = at[from], b = at[from + 1]
            line.y[i] = a.y + (b.y - a.y) * Line.clamp((x - a.x) / max(1e-6,b.x - a.x),0,1)
        }
        return line
    }
    /// How much taller than thick a stroke along `slope` is, down the canvas.
    static func upright(slope: Double) -> Double { min(6,(1 + slope * slope).squareRoot()) }
    /// A place `at` along a length `from` laid on a length `to`: at the start what lies within `start.y` is laid out over
    /// `start.x`, at the end within `end.y` over `end.x`, and between them evenly. Past the ends it goes on unstretched.
    private static func stretched(_ at: Double, _ from: Double, _ to: Double, _ start: SIMD2<Double>, _ end: SIMD2<Double>) -> Double {
        if at <= 0 { return at }
        if at >= from { return to + at - from }
        if at < start.y { return at * start.x / start.y }
        if at > from - end.y { return to - (from - at) * end.x / end.y }
        return start.x + (at - start.y) * (to - start.x - end.x) / max(0.01,from - start.y - end.y)
    }
}
