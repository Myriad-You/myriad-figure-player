import Foundation

/// Long twin tails trailing a turning head (twinTails.ts). Their strands swing with where her head is carried, and a turn
/// hardly carries their ties: the tails stayed all but still in a quick turn. So a turn also bends them, the further down
/// the more, away from the way her head turns, and spreads their ends a little. Nothing is kept of it once she is still.
struct RigTwinTails: Sendable {
    private var tails: [Tail] = []
    /// Where the swing has followed her head's turn to: how far it is behind it, and how fast it goes (turn per second).
    private var turn = 0.0, lag = 0.0, speed = 0.0, placed = false

    fileprivate struct Tail: Sendable {
        /// −1: on the picture's left. 1: on its right.
        let side: Double
        let tie: SIMD2<Double>
        var hair: [Hair] = []
        /// The vertices about its tie, by which its turn with her head is read, and their mean at rest.
        var about: [Int] = []
        var middle = SIMD2<Double>.zero
    }
    /// A vertex of a tail, how much of the bend it takes, how far down the tail it lies (0 at the tie, 1 at the end) and
    /// how far across.
    fileprivate struct Hair: Sendable { let at: Int, share, down, across: Double }

    /// Shorter than this share of the face's height, a pair is the ends of short hair beside the face, not tails.
    fileprivate static let minLength = 0.45
    /// The tie: beyond the face's edge by this share of its width, and below the strand's root by this share of its height.
    fileprivate static let tieOut = 0.17, tieDrop = 0.03
    /// A tail spreads outward as it hangs: its hair reaches this much further from the tie than its strand is long.
    fileprivate static let reach = 1.25
    /// How far about the tie its turn with her head is read, in face heights.
    fileprivate static let aboutTie = 0.44
    /// The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly.
    fileprivate static let follow = 14.0, followDamping = 0.75
    /// The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there.
    fileprivate static let fullSpeed = 4.0, drive = 1.5
    /// The most a tail's end bends, and the most the hair at its edge spreads from its middle, radians.
    fileprivate static let mostBend = 0.44, mostSpread = 0.11
    /// The tail's middle and half its width, as seen from its tie, degrees outward from straight down.
    fileprivate static let middleAngle = 28.0, halfWidth = 48.0
    /// Pieces the bend down a tail is summed in.
    fileprivate static let pieces = 32
    fileprivate static let still = 1e-5

    /// The tails among `strands` of rear hair, nil without one a side. `between` marks what lies between the cells the hair
    /// swings by, which is carried with them (`RigHairSurface.Between`).
    init?(rest: [SIMD2<Float>], strands: [RigHairPhysics.Strand], face: RigFacialAnchor, between: [Bool]?) {
        let height = face.y1 - face.y0
        let long = strands.filter { $0.tipY - $0.rootY >= height * Self.minLength }
        let paired = RigHairPhysics.rearStrandCharacters(long,faceLeft: face.x0,faceRight: face.x1,faceTop: face.y0,faceBottom: face.y1)
        for side in [-1.0,1.0] {
            // One tail a side, whatever strands it was given: its longest.
            var strand: RigHairPhysics.Strand?
            for (s,tied) in zip(long,paired) where tied != nil && (s.x < face.x0 ? -1.0 : 1.0) == side {
                if let longest = strand, s.tipY - s.rootY <= longest.tipY - longest.rootY { continue }
                strand = s
            }
            guard let strand, let tail = Self.bind(rest,side: side,strand: strand,face: face,between: between) else { return nil }
            tails.append(tail)
        }
    }

    private static func bind(_ rest: [SIMD2<Float>], side: Double, strand: RigHairPhysics.Strand, face: RigFacialAnchor, between: [Bool]?) -> Tail? {
        let height = face.y1 - face.y0, length = reach * (strand.tipY - strand.rootY)
        var tail = Tail(side: side,tie: SIMD2((side < 0 ? face.x0 : face.x1) + side * tieOut * (face.x1 - face.x0),strand.rootY + tieDrop * height))
        for (at,p) in rest.enumerated() where between?[at] != true {
            let x = (Double(p.x) - tail.tie.x) * side, y = Double(p.y) - tail.tie.y
            let distance = (x * x + y * y).squareRoot()
            if distance < height * aboutTie {
                tail.about.append(at); tail.middle.x += Double(p.x); tail.middle.y += Double(p.y)
            }
            let outward = atan2(x,y) * 180 / Double.pi
            // Hair by the tie, over it, and in behind her head stays as it is.
            let share = RigShell.smooth((distance / length - 0.12) / 0.38) * RigShell.smooth((outward + 50) / 54) * RigShell.smooth((150 - outward) / 50)
            guard share > 0 else { continue }
            let across = max(-1,min(1,(outward - middleAngle) / halfWidth)) * RigShell.smooth((distance / length - 0.1) / 0.5)
            tail.hair.append(.init(at: at,share: share,down: distance / length,across: across))
        }
        guard !tail.hair.isEmpty, tail.about.count >= 2 else { return nil }
        tail.middle /= Double(tail.about.count)
        return tail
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

    /// Bends the tails of a rear layer's swung vertices (`candidate`), turned as her head has turned its hair (`base`). Not
    /// inlined: its frame is off the stack before the surface is held together.
    @inline(never) func bend(_ candidate: inout [SIMD2<Float>], rest: [SIMD2<Float>], base: [SIMD2<Float>], amplitude: Double) {
        let swing = swing(amplitude)
        guard swing != 0 else { return }
        for tail in tails { tail.bend(&candidate,rest: rest,base: base,outward: swing * tail.side,by: Self.line(Self.mostBend * swing * tail.side)) }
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

fileprivate extension RigTwinTails.Tail {
    /// Bends it by `outward` of its most, away from her where that is above nothing, its middle along `line`.
    func bend(_ candidate: inout [SIMD2<Float>], rest: [SIMD2<Float>], base: [SIMD2<Float>], outward: Double, by line: [SIMD2<Double>]) {
        // How her head has turned the hair about the tie.
        var along = 0.0, aside = 0.0
        for v in about {
            let x = Double(rest[v].x) - middle.x, y = Double(rest[v].y) - middle.y
            let toX = Double(base[v].x), toY = Double(base[v].y)
            along += x * toX + y * toY
            aside += x * toY - y * toX
        }
        let size = (along * along + aside * aside).squareRoot()
        guard size > 0 else { return }
        let cosine = along / size, sine = aside / size
        let bend = RigTwinTails.mostBend * outward, endX = sin(bend), endY = cos(bend)
        let pieces = RigTwinTails.pieces, count = Double(pieces)
        // It spreads whichever way it swings.
        let spread = RigTwinTails.mostSpread * abs(outward) * tanh(3 * abs(outward))
        for one in hair {
            let v = one.at, down = one.down
            let x = (Double(rest[v].x) - tie.x) * side, y = Double(rest[v].y) - tie.y
            let lineX: Double, lineY: Double
            if down >= 1 { lineX = line[pieces].x + (down - 1) * endX; lineY = line[pieces].y + (down - 1) * endY } else {
                let piece = min(pieces - 1,Int((down * count).rounded(.down))), over = down * count - Double(piece)
                lineX = line[piece].x + (line[piece + 1].x - line[piece].x) * over
                lineY = line[piece].y + (line[piece + 1].y - line[piece].y) * over
            }
            // Turned from the tie by the line, then by its own place across the tail.
            let angle = spread * one.across, c = cos(angle), s = sin(angle)
            let turnX = (lineX * c + lineY * s) / down, turnY = (lineY * c - lineX * s) / down
            let movedX = (x * turnY + y * turnX - x) * one.share * side
            let movedY = (y * turnY - x * turnX - y) * one.share
            candidate[v].x = Float(Double(candidate[v].x) + (movedX * cosine - movedY * sine))
            candidate[v].y = Float(Double(candidate[v].y) + (movedX * sine + movedY * cosine))
        }
    }
}
