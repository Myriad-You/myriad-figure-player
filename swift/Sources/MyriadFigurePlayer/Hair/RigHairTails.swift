import Foundation

/// Hair tied in tails trailing a turning head, where the package says which hair is (`tails` of a layer of rear hair,
/// docs/format.md §5.3.8; hairTails.ts). Its strands swing with where her head is carried, and a turn hardly carries the
/// ties: the tails stayed all but still in a quick turn. So a turn also bends them, the further down the more, away from
/// the way her head turns, and spreads their ends a little. Nothing is kept of it once she is still.
struct RigHairTails: Sendable {
    private var tails: [Tail]
    /// Where the swing has followed her head's turn to: how far it is behind it, and how fast it goes (turn per second).
    private var turn = 0.0, lag = 0.0, speed = 0.0, placed = false

    fileprivate struct Tail: Sendable {
        /// Which way it hangs, a unit long, how long its bend is, and how wide it is.
        let along: SIMD2<Double>, length, width: Double
        /// The most its end bends, radians: toward the picture's right for one hanging down, back for one that stands up.
        let bend: Double
        var hair: [Hair]
        /// The vertices about its tie, by which its turn with her head is read, and their mean at rest.
        let about: [Int], middle: SIMD2<Double>
    }
    /// A vertex of a tail, how much of the bend it takes, how far down the tail it lies (0 at the tie, 1 at the end), how
    /// far beside its middle line (canvas pixels, to the right of one hanging down), and how much it spreads.
    fileprivate struct Hair: Sendable { let at: Int; var share: Double; let down, beside, spread: Double }

    /// Its bend runs on past the tip it is given by this much of its length: hair spreads as it hangs, past its middle's end.
    fileprivate static let reach = 1.25
    /// How far about the tie its turn with her head is read, as a share of its length.
    fileprivate static let aboutTie = 0.55
    /// The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly.
    fileprivate static let follow = 14.0, followDamping = 0.75
    /// The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there.
    fileprivate static let fullSpeed = 4.0, drive = 1.5
    /// The most the end of a tail hanging straight down bends, radians, and the most its edge spreads, as a share of its
    /// width or its length, the less.
    fileprivate static let mostBend = 0.46, mostSpread = 0.09
    /// Hair beside the tail goes with it less and less, none of it this many widths past its edge: loose hair beside it does
    /// not tear off or fold.
    fileprivate static let fade = 1.5
    /// So that it does not, the end of a long thin tail swings no further than about this share of its width.
    fileprivate static let room = 0.5
    /// Nor does a tail wide for its length bend more than this, radians, for each time its bend is as long as it is wide: its
    /// edges would cross.
    fileprivate static let wide = 0.44
    /// How often what is looked at about a tie is doubled.
    fileprivate static let doublings = 32
    /// Pieces the bend down a tail is summed in.
    fileprivate static let pieces = 32
    fileprivate static let still = 1e-5

    /// The tails a layer of rear hair is `given`, as its vertices follow them; one with no hair of the layer in its reach is
    /// left out. `between` marks what lies between the cells the hair swings by, which is carried with them
    /// (`RigHairSurface.Between`).
    init?(rest: [SIMD2<Float>], given: [RigPlaybackDocument.Tail], between: [Bool]?) {
        tails = given.compactMap { Self.bind(rest,given: $0,between: between) }
        if tails.isEmpty { return nil }
        // Hair in the reach of several goes partly with each, together as far as with the one it goes with most.
        var sum = [Double](repeating: 0,count: rest.count), most = sum
        for tail in tails { for one in tail.hair { sum[one.at] += one.share; most[one.at] = max(most[one.at],one.share) } }
        for i in tails.indices {
            for k in tails[i].hair.indices { let at = tails[i].hair[k].at; tails[i].hair[k].share *= most[at] / sum[at] }
        }
    }

    private static func bind(_ rest: [SIMD2<Float>], given: RigPlaybackDocument.Tail, between: [Bool]?) -> Tail? {
        guard given.hasSize else { return nil }
        let tieX = given.tie[0], tieY = given.tie[1], width = given.width, long = given.long
        let alongX = (given.tip[0] - tieX) / long, alongY = (given.tip[1] - tieY) / long, length = reach * long
        var hair: [Hair] = [], swung: [(at: Int, distance: Double)] = []
        for (at,p) in rest.enumerated() where between?[at] != true {
            let x = Double(p.x) - tieX, y = Double(p.y) - tieY
            swung.append((at,(x * x + y * y).squareRoot()))
            let far = (x * alongX + y * alongY) / length
            let beside = x * alongY - y * alongX
            // Hair by the tie, over it, and well beside the tail or below its end stays as it is.
            let share = RigShell.smooth((far - 0.12) / 0.38) * ramp((width * (0.5 + fade) - abs(beside)) / (width * fade)) * ramp(1 - (far - 1) * length / (width * fade))
            guard share > 0 else { continue }
            let down = min(1,far)
            // (Past its edge, hair goes the way the edge goes.)
            let across = max(-1,min(1,beside / (width / 2))), spread = across * RigShell.smooth((far - 0.1) / 0.5) * down
            hair.append(.init(at: at,share: share,down: down,beside: across * width / 2,spread: spread))
        }
        guard !hair.isEmpty, swung.count >= 2 else { return nil }
        // As far about the tie as takes in four vertices, however coarse the mesh.
        var about: [Int] = [], within = aboutTie * long
        for _ in 0..<doublings where about.count < min(4,swung.count) {
            about = swung.filter { $0.distance < within }.map(\.at)
            within *= 2
        }
        guard about.count >= min(4,swung.count) else { return nil }
        var middle = SIMD2<Double>.zero
        for v in about { middle.x += Double(rest[v].x); middle.y += Double(rest[v].y) }
        middle /= Double(about.count)
        let bend = min(mostBend,room * width / (length / 2),wide * length / width) * alongY
        return Tail(along: SIMD2(alongX,alongY),length: length,width: width,bend: bend,hair: hair,about: about,middle: middle)
    }

    /// From 0 to 1 as evenly as it goes with soft ends: no steeper than 4/3, where `smooth` is 3/2.
    private static func ramp(_ value: Double) -> Double {
        let t = max(0,min(1,value))
        if t < 0.25 { return t * t * 8 / 3 }
        return t < 0.75 ? (t - 0.125) * 4 / 3 : 1 - (1 - t) * (1 - t) * 8 / 3
    }

    /// Follows her head's turn over `elapsed` seconds. What is followed is where her head is, not how fast it went since the
    /// last frame, and each step is exact: the same turn swings them alike at any frame rate, and over a dropped frame.
    mutating func step(turn to: Double, elapsed: Double, swinging: Bool) {
        guard to.isFinite, elapsed.isFinite, elapsed > 0 else { return }
        if !swinging || !placed { turn = to; lag = 0; speed = 0; placed = swinging; return }
        let pace = (to - turn) / elapsed
        turn = to
        // Behind a head turning evenly by `behind`, and swinging about there.
        let behind = -2 * Self.followDamping * pace / Self.follow
        let decay = Self.followDamping * Self.follow, beat = Self.follow * (1 - Self.followDamping * Self.followDamping).squareRoot()
        let left = exp(-decay * elapsed), cosine = cos(beat * elapsed), sine = sin(beat * elapsed) / beat
        let lagged = lag - behind, sped = speed - pace
        lag = behind + left * (lagged * (cosine + decay * sine) + sped * sine)
        speed = pace + left * (sped * (cosine - decay * sine) - lagged * Self.follow * Self.follow * sine)
        if pace == 0 && abs(lag) < Self.still && abs(speed) < Self.still { lag = 0; speed = 0 }
    }

    /// How far the tails swing now, −1 (toward the picture's left) … 1.
    func swing(_ amplitude: Double) -> Double {
        speed == 0 ? 0 : max(-1,min(1,-Self.drive * tanh(speed / Self.fullSpeed) * amplitude))
    }

    /// Bends the tails of a layer of rear hair's swung vertices (`candidate`), turned as her head has turned its hair
    /// (`base`). Not inlined: its frame is off the stack before the surface is held together.
    @inline(never) func bend(_ candidate: inout [SIMD2<Float>], rest: [SIMD2<Float>], base: [SIMD2<Float>], amplitude: Double) {
        let swing = swing(amplitude)
        guard swing != 0 else { return }
        for tail in tails { tail.bend(&candidate,rest: rest,base: base,swing: swing,by: Self.line(tail.bend * swing)) }
    }

    /// Where a tail's middle line, bent, comes to at each piece's end, by the way each piece points: 1 along it at the tie.
    private static func line(_ bend: Double) -> [SIMD2<Double>] {
        var line = [SIMD2<Double>.zero]
        for piece in 0..<pieces {
            let turned = bend * RigShell.smooth((Double(piece) + 0.5) / Double(pieces)), from = line[piece]
            line.append(SIMD2(from.x + sin(turned) / Double(pieces),from.y + cos(turned) / Double(pieces)))
        }
        return line
    }
}

fileprivate extension RigHairTails.Tail {
    /// Bends it by `swing` of its most, its middle along `line`.
    func bend(_ candidate: inout [SIMD2<Float>], rest: [SIMD2<Float>], base: [SIMD2<Float>], swing: Double, by line: [SIMD2<Double>]) {
        // How her head has turned the hair about the tie.
        var onto = 0.0, aside = 0.0
        for v in about {
            let x = Double(rest[v].x) - middle.x, y = Double(rest[v].y) - middle.y
            let toX = Double(base[v].x), toY = Double(base[v].y)
            onto += x * toX + y * toY
            aside += x * toY - y * toX
        }
        let size = (onto * onto + aside * aside).squareRoot()
        guard size > 0 else { return }
        let cosine = onto / size, sine = aside / size
        let bend = bend * swing, pieces = RigHairTails.pieces, count = Double(pieces)
        // It spreads whichever way it swings.
        let spreads = RigHairTails.mostSpread * min(width,length) * abs(swing) * tanh(3 * abs(swing))
        for one in hair {
            let down = one.down, piece = min(pieces - 1,Int((down * count).rounded(.down))), over = down * count - Double(piece)
            let lineX = line[piece].x + (line[piece + 1].x - line[piece].x) * over
            let lineY = line[piece].y + (line[piece + 1].y - line[piece].y) * over
            // Carried with the line, and turned as it is there, as far beside it as the spread has it.
            let angle = bend * RigShell.smooth(down), out = one.beside + spreads * one.spread
            let across = (lineX * length + out * cos(angle) - one.beside) * one.share
            let onward = ((lineY - down) * length - out * sin(angle)) * one.share
            let movedX = across * along.y + onward * along.x, movedY = onward * along.y - across * along.x
            let v = one.at
            candidate[v].x = Float(Double(candidate[v].x) + (movedX * cosine - movedY * sine))
            candidate[v].y = Float(Double(candidate[v].y) + (movedX * sine + movedY * cosine))
        }
    }
}
