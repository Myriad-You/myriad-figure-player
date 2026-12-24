import Foundation

/// piecePhysics.ts (docs/format.md §5.10.1): a garment's piece swinging on its own as what it is. A piece split out of a
/// garment (§5.14) with a moving part drawn alone in its layer is rigged by its kind, not given one sway for everything.
///
/// - A **bow** is a knot that stays where it is tied, and loops and tails that swing from it, each its own chain.
/// - A **panel** (an open cardigan's front, a hanging sleeve, a coat's tail) hangs from its top edge and turns about it,
///   stiff across, bending a little down its length.
/// - A **rope** (a tassel, a cord, a ribbon's end) is a soft chain that bends all along.
/// - A **pendant** (a charm, a gem on a chain) is a rigid pendulum on its anchor.
/// - A **collar** is sewn on at the neck: what lies on the shoulders and the front's points only lag a little behind.
/// - A **skirt** hangs from the waist in several chains side by side, so its hem sways across, not as one board.
///
/// Each chain is simulated in the picture as drawn on screen: its root rides where the garment's own deformation carries
/// it, its other joints are pulled toward where the garment would carry them and toward hanging as drawn, and held to
/// their lengths; each vertex follows its chain. What the reference player keeps in a `Float32Array` is kept here as
/// `Float` and read back as it was stored; the rest is worked out in `Double` as it does.
public struct RigPieceSwing: Sendable {
    /// PieceKind.
    public enum Kind: String, Sendable { case bow, panel, rope, pendant, collar, skirt }

    /// PieceMaterial: its spring (Hz, damping ratio), how much it hangs as drawn, how stiff it bends, how far it turns
    /// (radians), how much of idle air it takes and of the body's push it feels.
    public struct Material: Sendable, Equatable {
        public var frequency, damping, gravity, bend, maxAngle, air, inertia: Double
    }

    /// Whether `name` holds any of `words`, ASCII letters in any case (as `/…/i` reads them), other characters as they are.
    /// (By code points, not as `String` compares characters.)
    static func says(_ name: String, _ words: [String]) -> Bool {
        let lower = name.unicodeScalars.map { (65...90).contains($0.value) ? $0.value + 32 : $0.value }
        return words.contains { word in
            let w = word.unicodeScalars.map(\.value)
            return lower.count >= w.count && (0...(lower.count - w.count)).contains { at in lower[at..<(at + w.count)].elementsEqual(w) }
        }
    }

    /// KIND_WORDS, in order: the first kind a name tells.
    static func kind(named name: String) -> Kind? {
        // `领(?!结)`: a 领 not followed by 结 (a 领结 is a bow tie).
        let scalars = Array(name.unicodeScalars)
        let collar = says(name,["collar","衿","襟"]) || scalars.indices.contains { scalars[$0] == "领" && ($0 + 1 == scalars.count || scalars[$0 + 1] != "结") }
        let told: [(Kind,Bool)] = [
            (.rope,says(name,["tassel","fringe","cord","string","strap","lanyard","chain","流苏","穗","绳","链"])),
            (.pendant,says(name,["pendant","charm","earring","gem","jewel","bead","bell","坠","吊","铃","宝石"])),
            (.bow,says(name,["bow","ribbon","knot","蝴蝶","结","リボン"])),
            (.skirt,says(name,["skirt","hakama","裙","袴","スカート"])),
            (.collar,collar),
            (.panel,says(name,["front","panel","hem","tail","cape","coat","cardigan","sleeve","flap","apron","lapel","片","袖","摆","襟","斗篷"])),
        ]
        return told.first { $0.1 }?.0
    }

    /// pieceKindOf: by what it is called (its piece id first), else by how it moves and the shape (`w` × `h`) of what is
    /// drawn of it.
    public static func kind(of part: RigPlaybackDocument.Part, names: [String], w: Double, h: Double) -> Kind {
        for name in names { if let kind = kind(named: name) { return kind } }
        switch part.motion {
        case .dangle: return h > 2.5 * w ? .rope : .pendant
        case .flutter: return w > 0.6 * h ? .bow : .rope
        default: return .panel
        }
    }

    /// MATERIALS: a material by the word the inventory gave it.
    static func material(word: String) -> Material? {
        let named: [(Bool,Material)] = [
            (says(word,["chiffon","lace","tulle","organza","gauze","纱","蕾丝"]),.init(frequency: 0.75,damping: 0.14,gravity: 0.3,bend: 0.3,maxAngle: 0.55,air: 1.4,inertia: 1)),
            (says(word,["satin","silk","ribbon","绸","缎"]),.init(frequency: 0.85,damping: 0.14,gravity: 0.35,bend: 0.5,maxAngle: 0.45,air: 1,inertia: 0.9)),
            (says(word,["knit","wool","cotton","cloth","fabric","linen","针织","毛","棉"]),.init(frequency: 1.1,damping: 0.4,gravity: 0.5,bend: 0.85,maxAngle: 0.12,air: 0.7,inertia: 0.8)),
            (says(word,["leather","denim","felt","皮","牛仔"]),.init(frequency: 1.6,damping: 0.5,gravity: 0.55,bend: 0.95,maxAngle: 0.08,air: 0.35,inertia: 0.6)),
            (says(word,["chain","bead","链","珠"]),.init(frequency: 0,damping: 0.12,gravity: 1,bend: 0.1,maxAngle: 0.6,air: 0.6,inertia: 1)),
            (says(word,["metal","gem","gold","silver","crystal","stone","glass","金","银","石","玉"]),.init(frequency: 0,damping: 0.1,gravity: 1,bend: 1,maxAngle: 0.5,air: 0.5,inertia: 1)),
        ]
        return named.first { $0.0 }?.1
    }

    /// KIND_MATERIAL: a kind's material where its part's word names none.
    static func material(of kind: Kind) -> Material {
        switch kind {
        case .bow: .init(frequency: 0.85,damping: 0.14,gravity: 0.35,bend: 0.5,maxAngle: 0.45,air: 1,inertia: 0.9)
        case .panel: .init(frequency: 1.1,damping: 0.4,gravity: 0.5,bend: 0.85,maxAngle: 0.12,air: 1,inertia: 0.8)
        case .rope: .init(frequency: 0,damping: 0.12,gravity: 0.9,bend: 0.15,maxAngle: 0.6,air: 1,inertia: 1)
        case .pendant: .init(frequency: 0,damping: 0.1,gravity: 1,bend: 1,maxAngle: 0.5,air: 1,inertia: 1)
        case .collar: .init(frequency: 1.1,damping: 0.4,gravity: 0.3,bend: 0.9,maxAngle: 0.18,air: 1,inertia: 0.85)
        case .skirt: .init(frequency: 0.8,damping: 0.3,gravity: 0.5,bend: 0.8,maxAngle: 0.2,air: 1,inertia: 0.9)
        }
    }
    /// HANG: how much of the way to hanging as drawn each kind goes at most.
    static func hang(_ kind: Kind) -> Double { [.panel,.collar,.skirt].contains(kind) ? 0.3 : 1 }
    /// MAX_TURN: how far each kind turns at most.
    static func maxTurn(_ kind: Kind) -> Double { kind == .panel ? 0.14 : kind == .collar ? 0.18 : kind == .skirt ? 0.2 : 1 }
    /// DRIVE: how many times harder than the body's own push each kind is swung.
    static func drive(_ kind: Kind) -> Double {
        switch kind { case .bow: 3.5; case .rope: 2.1; case .pendant: 1.4; case .collar: 3.2; case .skirt: 4.9; case .panel: 3.9 }
    }
    /// STOP: how far each kind is thrown on past the body as a hard push stops.
    static func stop(_ kind: Kind) -> Double {
        switch kind { case .bow, .collar: 2; case .rope: 1.8; case .pendant: 1.4; case .skirt: 2.2; case .panel: 1.7 }
    }
    /// WIND_SWAY: how far idle air holds each kind's tip aside, in face heights for each unit of wind.
    static func windSway(_ kind: Kind) -> Double {
        switch kind { case .bow: 0.016; case .rope: 0.012; case .pendant: 0.0032; case .collar: 0.002; case .skirt: 0.0175; case .panel: 0.0065 }
    }
    /// LEVER: how a push grows down each kind, as a power of how far along it is.
    static func lever(_ kind: Kind) -> Double {
        switch kind { case .bow, .collar: 1; case .rope: 0.5; case .pendant: 0; case .skirt: 1.7; case .panel: 1.5 }
    }
    /// GENTLE, START, TAPER, TAPER_PIVOT, THROW, KNEE.
    static let gentle = 3.0, start = 0.85, taper = 1.0, taperPivot = 0.85, throwShare = 1.0, knee = 0.6
    /// FINEST: how far round its swing (rad) a joint is stepped at once, at most. A joint is sprung to the one before it too,
    /// up to 5.5 times its own spring, and a step diverges from about 0.45; none unbraked is stepped finer for it.
    static let finest = 0.2
    /// CHEST_DROP, BELOW_CHEST: how far below the chin a bow is tied to hang on the chest, in face heights, and what a bow
    /// on the hips or a limb is carried by.
    static let chestDrop = 0.45
    static let belowChest = ["pelvis","hip","waist","thigh","knee","leg","shin","ankle","foot","arm","elbow","wrist","hand"]

    /// pieceSettles: whether a piece is brought to rest once its body is still (RigRestBrake): all but a bow at the throat
    /// or on the waist, told by where it is tied, which rings out as its spring does.
    static func settles(_ kind: Kind, anchorY: Double, bone: String, face: (y0: Double, y1: Double)) -> Bool {
        kind != .bow || (!says(bone,belowChest) && anchorY - face.y1 >= chestDrop * (face.y1 - face.y0))
    }

    /// `Math.min`, `Math.max`: not a number if either is not.
    static func jsMin(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.min(a,b) }
    static func jsMax(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.max(a,b) }
    /// `value || 1`.
    static func orOne(_ v: Double) -> Double { v == 0 || v.isNaN ? 1 : v }
    static func hypot(_ a: Double, _ b: Double) -> Double { RigGarmentOutline.jsHypot(a,b) }
    static func atan2(_ y: Double, _ x: Double) -> Double { RigGarmentOutline.jsAtan2(y,x) }
    static func sign(_ v: Double) -> Double { v > 0 ? 1 : v < 0 ? -1 : v }
    static func clamp01(_ v: Double) -> Double { jsMax(0,jsMin(1,v.isFinite ? v : 0.5)) }
    static func smoothstep(_ v: Double) -> Double { let t = jsMax(0,jsMin(1,v)); return t * t * (3 - 2 * t) }

    /// pieceMaterialOf: a part's material by its word (else its kind's), tuned by its stiffness and weight. A frequency
    /// of 0 is a pendulum's, set by its length.
    public static func material(of part: RigPlaybackDocument.Part, kind: Kind) -> Material {
        let base = material(word: part.material) ?? material(of: kind)
        let stiffness = clamp01(part.stiffness), weight = clamp01(part.weight)
        let stiffAcross = [.panel,.collar,.skirt].contains(kind)
        let bend = stiffAcross ? jsMax(base.bend,0.75) : kind == .pendant ? 1 : base.bend
        let hangs = kind == .rope || kind == .pendant
        return .init(frequency: hangs ? 0 : base.frequency * (0.75 + 0.5 * stiffness),
                     damping: base.damping + 0.15 * weight,
                     gravity: jsMin(hang(kind),jsMax(hangs ? 0.85 : 0,base.gravity + 0.2 * (weight - 0.5))),
                     bend: kind == .pendant ? 1 : jsMin(1,bend + 0.2 * (stiffness - 0.5)),
                     maxAngle: (kind == .collar || kind == .skirt ? maxTurn(kind) : jsMin(base.maxAngle,maxTurn(kind))) * (1.2 - 0.4 * stiffness),
                     air: base.air * (1.3 - 0.6 * weight),
                     inertia: hangs ? jsMax(base.inertia,0.9) : base.inertia)
    }

    /// softLimit: a turn as far as cloth lets it go, unchanged up to the knee, then easing into the limit, never past it.
    public static func softLimit(_ turn: Double, _ limit: Double) -> Double {
        let size = abs(turn), knee = Self.knee * limit
        if size <= knee { return turn }
        let room = limit - knee
        return sign(turn) * (knee + room * Foundation.tanh((size - knee) / room))
    }

    /// pendulumFrequency: a pendulum of this length (canvas px) at a figure's scale swings at about this, Hz.
    static func pendulumFrequency(_ length: Double, faceHeight: Double) -> Double {
        let metres = jsMax(0.02,(length / jsMax(1,faceHeight)) * 0.22)
        return (9.81 / metres).squareRoot() / (2 * Double.pi)
    }
    /// windAt: the hair's wind, so cloth and hair stir together.
    static func windAt(_ time: Double, _ phase: Double) -> Double { 1.8 * sin(time * 0.8 + phase) + sin(time * 1.9 + phase * 2.3) }

    /// Chain: its joints at rest (the layer's px), each joint's three nearest drawn vertices and their weights, and its
    /// joints as simulated on screen.
    struct Chain: Sendable {
        var rest: [Float], count: Int
        var near: [Int], nearWeight: [Float]
        var at, offset, velocity, carried, lastCarried, carriedVelocity, carriedAcceleration: [Float]
        var frequency: [Float], reach = 1.0, along: [Float]
        /// The highest of its frequencies.
        var quickest = 0.0
        var brake = RigRestBrake()
    }
    /// Skin: the chain a vertex follows, where along it, and how much (0, held where the garment holds it); a skirt's
    /// vertex rides the next chain too (`blend`).
    struct Skin: Sendable {
        var chain = 0, segment = 0, t = 0.0, share = 0.0
        var blend: (chain: Int, segment: Int, t: Double, weight: Double)? = nil
    }

    public let kind: Kind, material: Material
    var chains: [Chain]
    let skins: [Skin]
    /// For chains the package gives: how each vertex follows their joints, in place of its skin.
    let weights: RigGivenChains.Weights?
    /// Whether its chains are the package's, not worked out here.
    public let given: Bool
    var time = Double.nan
    /// Frames left that hang it as it is carried (`hangStill`).
    var hanging = 0
    let phase: Double
    /// The screen's linear map at rest (the first frame): which way is down as drawn.
    var restMap: [Double]? = nil
    let faceHeight: Double
    /// Whether it is brought to rest once its body is still (RigRestBrake), or rings out as its spring does.
    let settles: Bool

    /// A piece of `kind` and `material` whose vertices at rest are `rest` (the layer's px), `drawn` of them its own,
    /// tied at `anchor`, on a figure whose face is `faceHeight` px high; `given`: the chains the package gives it.
    public init(kind: Kind, material: Material, rest: [SIMD2<Float>], drawn: [Int], anchor: SIMD2<Double>, faceHeight: Double, settles: Bool = true, given: [[SIMD2<Double>]]? = nil) {
        self.kind = kind; self.material = material; self.faceHeight = faceHeight; self.settles = settles
        phase = (anchor.x * 0.013 + anchor.y * 0.007).truncatingRemainder(dividingBy: 2 * Double.pi)
        let points = drawn.map { SIMD2(Double(rest[$0].x),Double(rest[$0].y)) }
        // (A charm on one straight link turns whole about it, as the player's own does; by any other chains it is given it
        // bends.)
        let bent = kind == .pendant ? nil : given
        let built = bent.map { (chains: $0,skins: [Skin](),reaches: kind == .bow ? $0.map(Self.loopReach) : nil) }
            ?? Self.buildChains(kind,points: points,rest: rest,drawn: drawn,anchor: anchor,link: given?.first)
        weights = bent.map { RigGivenChains.weights($0,rest: rest) }
        self.given = given != nil
        // Chains given are given as the package is drawn: down is down there, whatever pose they are first met in.
        if given != nil { restMap = [1,0,0,1] }
        chains = built.chains.enumerated().map { index, joints in
            var chain = Self.makeChain(joints,rest: rest,drawn: drawn)
            chain.reach = built.reaches?[index] ?? 1
            let first = joints[0], tip = joints[joints.count - 1]
            // (A chain given may wind: it is as long as its line is, and its joints as far along it.)
            let wound = given == nil ? nil : RigGivenChains.along(joints)
            let reach = wound?.length ?? Self.hypot(tip.x - first.x,tip.y - first.y)
            let arm: Double = Self.jsMin(1.2,Self.jsMax(0.75,((0.5 * faceHeight) / Self.jsMax(1,reach)).squareRoot()))
            for i in 1..<chain.count {
                let length: Double = wound.map { $0.along[i] * $0.length } ?? Self.hypot(joints[i].x - first.x,joints[i].y - first.y)
                chain.along[i] = Float(wound?.along[i] ?? (reach > 0 ? Self.jsMin(1,length / reach) : 1))
                let tapered: Double = 1 + Self.taper * (1 - material.bend) * (Self.taperPivot - Double(chain.along[i]))
                let frequency: Double = material.frequency > 0 ? material.frequency * arm * tapered : Self.pendulumFrequency(length,faceHeight: faceHeight)
                chain.frequency[i] = Float(frequency)
                chain.quickest = Self.jsMax(chain.quickest,Double(chain.frequency[i]))
            }
            return chain
        }
        skins = built.skins
    }

    /// hangStill: for a package taken in place of another, its next two frames hang it as it is carried.
    mutating func hangStill() { hanging = 2 }

    /// loopReach: how far a chain given to a bow turns, of its material's: a loop, out to a side of the knot, half as far as
    /// a tail.
    static func loopReach(_ joints: [SIMD2<Double>]) -> Double {
        let tip = joints[joints.count - 1]
        return isTail(tip.x - joints[0].x,tip.y - joints[0].y) ? 1 : 0.5
    }
    /// isTail: whether what lies this way from a bow's knot is a tail, not a loop.
    static func isTail(_ dx: Double, _ dy: Double) -> Bool { dy > 0.55 * abs(dx) }
    /// lineLength: a chain's length along its line, joints at x, y, x, y, …
    static func lineLength(_ at: [Float]) -> Double {
        var length = 0.0
        for k in stride(from: 2,to: at.count,by: 2) { length += RigGivenChains.distance(Double(at[k]) - Double(at[k - 2]),Double(at[k + 1]) - Double(at[k - 1])) }
        return length
    }

    /// apply: moves the garment's vertices (`deformed`, the layer's px, as `transform` puts them on screen: a 3 × 3
    /// matrix by columns) by the chains, after stepping them to `time` (s). With `physics` off it holds them where the
    /// garment carries them; with `wind`, idle air stirs them as it does the hair. Whether a vertex moved.
    @discardableResult
    public mutating func apply(time: Double, physics: Bool, wind: Bool, rest: [SIMD2<Float>], deformed: inout [SIMD2<Float>], transform: [Float]) -> Bool {
        let dt = self.time.isFinite ? Self.jsMin(1.0 / 15,Self.jsMax(0,time - self.time)) : 0
        let settle = !self.time.isFinite || !physics || hanging > 0
        if hanging > 0, dt > 0 || !self.time.isFinite { hanging -= 1 }
        self.time = time
        let a = Double(transform[0]), b = Double(transform[1]), c = Double(transform[3]), d = Double(transform[4]), tx = Double(transform[6]), ty = Double(transform[7])
        if restMap == nil { restMap = [a,b,c,d] }
        for k in chains.indices { Self.carry(&chains[k],rest: rest,deformed: deformed,a,b,c,d,tx,ty) }
        if settle {
            for k in chains.indices {
                chains[k].at = chains[k].carried
                chains[k].offset = .init(repeating: 0,count: chains[k].offset.count)
                chains[k].velocity = .init(repeating: 0,count: chains[k].velocity.count)
                chains[k].lastCarried = chains[k].carried
                chains[k].carriedVelocity = .init(repeating: 0,count: chains[k].carriedVelocity.count)
                chains[k].carriedAcceleration = .init(repeating: 0,count: chains[k].carriedAcceleration.count)
                chains[k].brake = .init()
            }
            return false
        }
        if dt > 0 {
            // How hard the body pushes each joint: its carry's change of speed, no more than a body moves.
            let face = faceHeight * abs(a * d - b * c).squareRoot(), cap = 30 * face
            for n in chains.indices {
                var chain = chains[n]
                let tip = chain.count * 2 - 2
                let long: Double = weights != nil ? Self.lineLength(chain.carried) : Self.hypot(Double(chain.carried[tip]) - Double(chain.carried[0]),Double(chain.carried[tip + 1]) - Double(chain.carried[1]))
                let swiftest: Double = Self.throwShare * material.maxAngle * chain.reach * long
                    * 2 * Double.pi * Double(chain.frequency[chain.count - 1]) / Self.stop(kind)
                // The joint carried fastest says how its body moves: a tilt carries a front's top and leaves its hem.
                var ledX = 0.0, ledY = 0.0, pushed = 0.0
                for k in stride(from: 0,to: chain.count * 2,by: 2) {
                    var vx = (Double(chain.carried[k]) - Double(chain.lastCarried[k])) / dt
                    var vy = (Double(chain.carried[k + 1]) - Double(chain.lastCarried[k + 1])) / dt
                    let speed = Self.hypot(vx,vy)
                    if speed > Self.knee * swiftest { let eased = Self.softLimit(speed,swiftest) / speed; vx *= eased; vy *= eased }
                    let cvx = Double(chain.carriedVelocity[k]), cvy = Double(chain.carriedVelocity[k + 1])
                    var ax = (vx - cvx) / dt, ay = (vy - cvy) / dt
                    let size = Self.hypot(ax,ay)
                    if size > cap { ax *= cap / size; ay *= cap / size }
                    // How many times over it is swung: as a sway while the push is gentle; a hard one by whether the
                    // body is gathering speed or losing it.
                    let mx = (vx + cvx) / 2, my = (vy + cvy) / 2
                    let hard = Self.jsMin(size,cap) / face
                    let gentle = 1 / (1 + pow(hard / Self.gentle,2))
                    let gathering = (ax * mx + ay * my) / Self.orOne(Self.hypot(ax,ay) * (Self.hypot(mx,my) + 0.05 * face))
                    let swung = gentle * Self.drive(kind) + (1 - gentle) * (Self.stop(kind) + (Self.start - Self.stop(kind)) * (0.5 + 0.5 * gathering))
                    chain.carriedAcceleration[k] = Float(ax * swung)
                    chain.carriedAcceleration[k + 1] = Float(ay * swung)
                    chain.carriedVelocity[k] = Float(vx)
                    chain.carriedVelocity[k + 1] = Float(vy)
                    if Self.hypot(vx,vy) > Self.hypot(ledX,ledY) { ledX = vx; ledY = vy }
                    pushed = Self.jsMax(pushed,size)
                }
                if settles { chain.brake.carry(dt,ledX,ledY,change: pushed / (2 * Double.pi * Double(chain.frequency[chain.count - 1]))) }
                chain.lastCarried = chain.carried
                chains[n] = chain
            }
            let steps = Int(Self.jsMax(1,(dt / (1.0 / 120)).rounded(.up)))
            let map = restMap!
            for s in 0..<steps {
                let at = wind ? time - dt + Double(s + 1) * dt / Double(steps) : .nan
                for n in chains.indices {
                    // A braked spring is a quicker one: a short chain's is stepped finer, or it would run away.
                    let cuts = Self.jsMax(1,(chains[n].brake.rate(2 * Double.pi * chains[n].quickest) * (dt / Double(steps)) / Self.finest).rounded(.up))
                    for _ in 0..<Int(cuts) { Self.step(&chains[n],h: dt / Double(steps) / cuts,time: at,map: map,kind: kind,material: material,phase: phase,faceHeight: faceHeight,settles: settles) }
                }
            }
        }
        for n in chains.indices { let limit = material.maxAngle * chains[n].reach; Self.pose(&chains[n],limit: limit) }
        // Skin: each vertex moves as its chain has moved at its height; a pendant turns with it.
        let det = a * d - b * c
        if !(abs(det) > 1e-9) { return false }
        if let weights { return Self.follow(chains,weights,&deformed,a,b,c,d,det) }
        var moved = false
        for (v, skin) in skins.enumerated() where skin.share > 0 {
            let lx = Double(deformed[v].x), ly = Double(deformed[v].y)
            let wx = a * lx + c * ly + tx, wy = b * lx + d * ly + ty
            var m = kind == .pendant ? Self.ride(chains[skin.chain],skin.segment,skin.t,wx,wy) : Self.shift(chains[skin.chain],skin.segment,skin.t)
            if let blend = skin.blend {
                let o = Self.shift(chains[blend.chain],blend.segment,blend.t)
                m.x += blend.weight * (o.x - m.x); m.y += blend.weight * (o.y - m.y)
            }
            let nx = wx + skin.share * m.x, ny = wy + skin.share * m.y
            // Back to the layer's own px.
            let dx = nx - tx, dy = ny - ty
            let x = Float((d * dx - c * dy) / det), y = Float((-b * dx + a * dy) / det)
            if x != deformed[v].x || y != deformed[v].y { moved = true }
            deformed[v] = SIMD2(x,y)
        }
        return moved
    }

    /// follow: moves each vertex as the joints it follows have moved off where the garment carries them.
    static func follow(_ chains: [Chain], _ weights: RigGivenChains.Weights, _ deformed: inout [SIMD2<Float>], _ a: Double, _ b: Double, _ c: Double, _ d: Double, _ det: Double) -> Bool {
        let off = chains.flatMap { chain in
            (0..<chain.count).map { SIMD2(Double(chain.at[$0 * 2]) - Double(chain.carried[$0 * 2]),Double(chain.at[$0 * 2 + 1]) - Double(chain.carried[$0 * 2 + 1])) }
        }
        var moved = false
        for v in deformed.indices {
            var mx = 0.0, my = 0.0
            for (joint, share) in weights.joints[weights.start[v]..<weights.start[v + 1]] {
                mx += Double(share) * off[joint].x
                my += Double(share) * off[joint].y
            }
            if mx == 0 && my == 0 { continue }
            let x = Float(Double(deformed[v].x) + (d * mx - c * my) / det), y = Float(Double(deformed[v].y) + (-b * mx + a * my) / det)
            if x != deformed[v].x || y != deformed[v].y { moved = true }
            deformed[v] = SIMD2(x,y)
        }
        return moved
    }

    /// step: one step of a chain, a damped spring back toward hanging as drawn, pushed the other way by the body's
    /// acceleration and aside by the air (at `time`; none when it is not a number), each joint sprung again toward the
    /// line of the joint before it.
    static func step(_ chain: inout Chain, h: Double, time: Double, map: [Double], kind: Kind, material m: Material, phase: Double, faceHeight: Double, settles: Bool) {
        let ra = map[0], rb = map[1], rc = map[2], rd = map[3]
        let rootX = Double(chain.carried[0]), rootY = Double(chain.carried[1])
        let face = faceHeight * abs(ra * rd - rb * rc).squareRoot()
        let sway = !time.isNaN && m.air > 0 ? windSway(kind) * m.air * chain.reach * face : 0
        let across = phase + rootX / Self.jsMax(1,face)
        let straighten = 0.5 + 4 * m.bend, lever = Self.lever(kind), damping = chain.brake.damping(m.damping)
        var hungX = 0.0, hungY = 0.0
        for i in 1..<chain.count {
            let kx = Double(chain.carried[i * 2]), ky = Double(chain.carried[i * 2 + 1])
            // Hanging as drawn: the way the joint hung at rest, from the root, at the length the garment carries it to.
            let lx = Double(chain.rest[i * 2]) - Double(chain.rest[0]), ly = Double(chain.rest[i * 2 + 1]) - Double(chain.rest[1])
            let restX = ra * lx + rc * ly, restY = rb * lx + rd * ly
            let reach = Self.hypot(kx - rootX,ky - rootY)
            let restReach = Self.orOne(Self.hypot(restX,restY))
            let targetX = m.gravity * (rootX + (restX / restReach) * reach - kx)
            let targetY = m.gravity * (rootY + (restY / restReach) * reach - ky)
            let omega = chain.brake.rate(2 * Double.pi * Double(chain.frequency[i]))
            let s = Double(chain.along[i])
            let pushed = pow(s,lever)
            let blown = sway != 0 && !sway.isNaN ? sway * s * Self.windAt(time,across - 0.9 * s) * omega * omega : 0
            let ux = Double(chain.offset[i * 2]), uy = Double(chain.offset[i * 2 + 1])
            let vx = Double(chain.velocity[i * 2]), vy = Double(chain.velocity[i * 2 + 1])
            var ax = omega * omega * (targetX - ux) - 2 * damping * omega * vx - m.inertia * pushed * Double(chain.carriedAcceleration[i * 2]) + blown
            var ay = omega * omega * (targetY - uy) - 2 * damping * omega * vy - m.inertia * pushed * Double(chain.carriedAcceleration[i * 2 + 1])
            if i > 1 {
                let out = pow(s / Self.jsMax(1e-6,Double(chain.along[i - 1])),lever)
                let pull = straighten * omega * omega, drag = 2 * 0.35 * straighten.squareRoot() * omega
                ax += pull * (out * (Double(chain.offset[i * 2 - 2]) - hungX) - (ux - targetX)) + drag * (out * Double(chain.velocity[i * 2 - 2]) - vx)
                ay += pull * (out * (Double(chain.offset[i * 2 - 1]) - hungY) - (uy - targetY)) + drag * (out * Double(chain.velocity[i * 2 - 1]) - vy)
            }
            hungX = targetX; hungY = targetY
            chain.velocity[i * 2] = Float(vx + ax * h)
            chain.velocity[i * 2 + 1] = Float(vy + ay * h)
            chain.offset[i * 2] = Float(ux + Double(chain.velocity[i * 2]) * h)
            chain.offset[i * 2 + 1] = Float(uy + Double(chain.velocity[i * 2 + 1]) * h)
        }
        if settles {
            let tip = chain.count * 2 - 2
            chain.brake.step(h,x: Double(chain.offset[tip]) - hungX,y: Double(chain.offset[tip + 1]) - hungY,vx: Double(chain.velocity[tip]),vy: Double(chain.velocity[tip + 1]))
        }
    }

    /// pose: where a chain's joints are drawn, held to their lengths from the root down, each segment turned no
    /// further than the cloth goes, softly.
    static func pose(_ chain: inout Chain, limit: Double) {
        chain.at[0] = chain.carried[0]; chain.at[1] = chain.carried[1]
        for i in 1..<chain.count {
            let px = Double(chain.at[i * 2 - 2]), py = Double(chain.at[i * 2 - 1])
            let kx = Double(chain.carried[i * 2]) - Double(chain.carried[i * 2 - 2]), ky = Double(chain.carried[i * 2 + 1]) - Double(chain.carried[i * 2 - 1])
            let length = hypot(kx,ky), carriedAngle = atan2(ky,kx)
            let wantX = Double(chain.carried[i * 2]) + Double(chain.offset[i * 2]) - px
            let wantY = Double(chain.carried[i * 2 + 1]) + Double(chain.offset[i * 2 + 1]) - py
            let turn = softLimit(wrap(atan2(wantY,wantX) - carriedAngle),limit)
            chain.at[i * 2] = Float(px + cos(carriedAngle + turn) * length)
            chain.at[i * 2 + 1] = Float(py + sin(carriedAngle + turn) * length)
        }
    }

    /// ride: how far a point on screen moves riding a chain's segment rigidly, along with it and turned as it turns.
    static func ride(_ chain: Chain, _ j: Int, _ t: Double, _ wx: Double, _ wy: Double) -> SIMD2<Double> {
        let k = chain.carried.map(Double.init), p = chain.at.map(Double.init)
        let k0x = k[j * 2], k0y = k[j * 2 + 1], k1x = k[j * 2 + 2], k1y = k[j * 2 + 3]
        let p0x = p[j * 2], p0y = p[j * 2 + 1], p1x = p[j * 2 + 2], p1y = p[j * 2 + 3]
        let angle = atan2(p1y - p0y,p1x - p0x) - atan2(k1y - k0y,k1x - k0x)
        let c = cos(angle), s = sin(angle)
        let bx = k0x + t * (k1x - k0x), by = k0y + t * (k1y - k0y)
        let qx = p0x + t * (p1x - p0x), qy = p0y + t * (p1y - p0y)
        let ox = wx - bx, oy = wy - by
        return SIMD2(qx + c * ox - s * oy - wx,qy + s * ox + c * oy - wy)
    }

    /// shift: how far a chain has moved off where the garment carries it at segment `j`, `t` of the way along, clamped.
    static func shift(_ chain: Chain, _ j: Int, _ t: Double) -> SIMD2<Double> {
        let u = jsMax(0,jsMin(1,t)), k = j * 2
        let off = { (i: Int) in Double(chain.at[i]) - Double(chain.carried[i]) }
        let x0 = off(k), y0 = off(k + 1), x1 = off(k + 2), y1 = off(k + 3)
        return SIMD2(x0 + u * (x1 - x0),y0 + u * (y1 - y0))
    }

    static func wrap(_ angle: Double) -> Double { atan2(sin(angle),cos(angle)) }

    /// carry: where the garment's deformation carries each joint, its nearest vertices' move, on screen.
    static func carry(_ chain: inout Chain, rest: [SIMD2<Float>], deformed: [SIMD2<Float>], _ a: Double, _ b: Double, _ c: Double, _ d: Double, _ tx: Double, _ ty: Double) {
        for i in 0..<chain.count {
            var x = Double(chain.rest[i * 2]), y = Double(chain.rest[i * 2 + 1])
            for k in 0..<3 {
                let v = chain.near[i * 3 + k], w = Double(chain.nearWeight[i * 3 + k])
                x += w * (Double(deformed[v].x) - Double(rest[v].x))
                y += w * (Double(deformed[v].y) - Double(rest[v].y))
            }
            chain.carried[i * 2] = Float(a * x + c * y + tx)
            chain.carried[i * 2 + 1] = Float(b * x + d * y + ty)
        }
    }

    static func makeChain(_ joints: [SIMD2<Double>], rest: [SIMD2<Float>], drawn: [Int]) -> Chain {
        let count = joints.count, zeros = { (n: Int) in [Float](repeating: 0,count: n) }
        var chain = Chain(rest: joints.flatMap { [Float($0.x),Float($0.y)] },count: count,near: .init(repeating: 0,count: count * 3),nearWeight: zeros(count * 3),
                          at: zeros(count * 2),offset: zeros(count * 2),velocity: zeros(count * 2),carried: zeros(count * 2),lastCarried: zeros(count * 2),
                          carriedVelocity: zeros(count * 2),carriedAcceleration: zeros(count * 2),frequency: zeros(count),along: zeros(count))
        for (i, joint) in joints.enumerated() {
            var best = [(v: Int, dist: Double)]()
            for v in drawn {
                let dist = hypot(Double(rest[v].x) - joint.x,Double(rest[v].y) - joint.y)
                if best.count < 3 || dist < best[2].dist {
                    best.append((v,dist))
                    // (A stable sort, as `Array.prototype.sort` is: of equals, the one found first.)
                    best = best.enumerated().sorted { $0.element.dist < $1.element.dist || ($0.element.dist == $1.element.dist && $0.offset < $1.offset) }.map(\.element)
                    if best.count > 3 { best.removeLast() }
                }
            }
            let weights = best.map { 1 / jsMax(1,$0.dist) }
            let sum = orOne(weights.reduce(0,+))
            for (k, near) in best.enumerated() {
                chain.near[i * 3 + k] = near.v
                chain.nearWeight[i * 3 + k] = Float(weights[k] / sum)
            }
        }
        return chain
    }

    /// line: joints along a line from the root to the tip, `segments` of them.
    static func line(_ x0: Double, _ y0: Double, _ x1: Double, _ y1: Double, _ segments: Int) -> [SIMD2<Double>] {
        (0...segments).map { SIMD2(x0 + (x1 - x0) * Double($0) / Double(segments),y0 + (y1 - y0) * Double($0) / Double(segments)) }
    }

    /// along: where a point is along a chain, its segment and how far along it (clamped to the chain, extended past its
    /// tip), and how far before its root.
    static func along(_ joints: [SIMD2<Double>], _ x: Double, _ y: Double) -> (segment: Int, t: Double, before: Double) {
        var best = (segment: 0, t: 0.0, before: 0.0, dist: Double.infinity)
        for j in 0..<(joints.count - 1) {
            let p0 = joints[j], p1 = joints[j + 1], ex = p1.x - p0.x, ey = p1.y - p0.y
            let len2 = orOne(ex * ex + ey * ey)
            let raw = ((x - p0.x) * ex + (y - p0.y) * ey) / len2
            let t = jsMax(j == 0 ? -.infinity : 0,jsMin(j == joints.count - 2 ? .infinity : 1,raw))
            let u = jsMax(0,jsMin(1,t))
            let dist = hypot(x - (p0.x + u * ex),y - (p0.y + u * ey))
            if dist < best.dist { best = (j,t,j == 0 ? -raw * len2.squareRoot() : 0,dist) }
        }
        return (best.segment,jsMax(0,best.t),best.before)
    }

    /// The farthest of `of` from (ax, ay), the first of the farthest.
    static func farthest(_ of: [Int], _ rest: [SIMD2<Float>], _ ax: Double, _ ay: Double) -> (v: Int, dist: Double) {
        var tip = of[0], far = -1.0
        for v in of {
            let dist = hypot(Double(rest[v].x) - ax,Double(rest[v].y) - ay)
            if dist > far { far = dist; tip = v }
        }
        return (tip,far)
    }

    /// buildChains: the chains a piece is rigged with, by its kind, and each vertex's place on them. `link`, for a pendant:
    /// the one it is given.
    static func buildChains(_ kind: Kind, points: [SIMD2<Double>], rest: [SIMD2<Float>], drawn: [Int], anchor: SIMD2<Double>, link: [SIMD2<Double>]? = nil) -> (chains: [[SIMD2<Double>]], skins: [Skin], reaches: [Double]?) {
        let count = rest.count, ax = link?[0].x ?? anchor.x, ay = link?[0].y ?? anchor.y
        var skins = [Skin](repeating: .init(),count: count), chains = [[SIMD2<Double>]]()
        var x0 = Double.infinity, y0 = Double.infinity, x1 = -Double.infinity, y1 = -Double.infinity
        for p in points { x0 = jsMin(x0,p.x); x1 = jsMax(x1,p.x); y0 = jsMin(y0,p.y); y1 = jsMax(y1,p.y) }
        let size = jsMax(1,jsMin(x1 - x0,y1 - y0))
        let at = { (v: Int) in SIMD2(Double(rest[v].x),Double(rest[v].y)) }
        func assign(_ chain: Int, _ joints: [SIMD2<Double>], _ v: Int, _ share: Double) {
            let p = at(v), place = along(joints,p.x,p.y)
            skins[v] = .init(chain: chain,segment: place.segment,t: place.t,share: share)
        }
        let isDrawn = Set(drawn)
        switch kind {
        case .bow:
            // The knot is where it is tied; around it, four arms: a loop each side, a tail each side below.
            let knot = jsMax(4,0.16 * size)
            var groups = [[Int]](repeating: [],count: 4)
            for v in 0..<count {
                let p = at(v), dx = p.x - ax, dy = p.y - ay
                if hypot(dx,dy) > knot { groups[(dx < 0 ? 0 : 1) + (isTail(dx,dy) ? 2 : 0)].append(v) }
            }
            var reaches = [Double]()
            for (group, members) in groups.enumerated() {
                let own = members.filter { isDrawn.contains($0) }
                if own.count < 3 { continue }
                let tip = at(farthest(own,rest,ax,ay).v), joints = line(ax,ay,tip.x,tip.y,4)
                chains.append(joints); reaches.append(group < 2 ? 0.5 : 1)
                for v in members { let p = at(v); assign(chains.count - 1,joints,v,smoothstep((hypot(p.x - ax,p.y - ay) - knot) / knot)) }
            }
            return (chains,skins,reaches)
        case .collar:
            // Sewn on at the neck: each side's shoulder flap and front point lag, the more the further out.
            var groups = [[Int]](repeating: [],count: 4)
            for v in 0..<count {
                let p = at(v), dx = p.x - ax, dy = p.y - ay
                groups[(dx < 0 ? 0 : 1) + (abs(dx) > 1.2 * jsMax(0,dy) ? 0 : 2)].append(v)
            }
            for members in groups {
                let own = members.filter { isDrawn.contains($0) }
                if own.count < 3 { continue }
                let (tipV, far) = farthest(own,rest,ax,ay), tip = at(tipV), joints = line(ax,ay,tip.x,tip.y,3)
                chains.append(joints)
                let inner = 0.4 * far
                for v in members { let p = at(v); assign(chains.count - 1,joints,v,smoothstep((hypot(p.x - ax,p.y - ay) - inner) / (far - inner))) }
            }
            return (chains,skins,nil)
        case .skirt:
            // From the waist to the hem, `lanes` chains side by side; each vertex rides the two it is between.
            let lanes = 5
            let top = jsMax(y0,jsMin(ay,y1)), span = jsMax(1,y1 - top)
            func extent(_ from: Double, _ to: Double) -> (Double, Double) {
                let xs = points.filter { $0.y >= from && $0.y <= to }.map(\.x)
                return xs.isEmpty ? (x0,x1) : (xs.reduce(.infinity,jsMin),xs.reduce(-.infinity,jsMax))
            }
            let (wl, wr) = extent(top,top + 0.15 * span), (hl, hr) = extent(y1 - 0.15 * span,y1)
            for k in 0..<lanes {
                let f = Double(k) / Double(lanes - 1)
                chains.append(line(wl + f * (wr - wl),top,hl + f * (hr - hl),y1,4))
            }
            let fade = jsMax(1,0.15 * span)
            for v in 0..<count {
                let p = at(v), g = jsMax(0,jsMin(1,(p.y - top) / span))
                let left = wl + g * (hl - wl), right = wr + g * (hr - wr)
                let across = jsMax(0,jsMin(1,(p.x - left) / jsMax(1,right - left))) * Double(lanes - 1)
                let lane = Int(jsMin(Double(lanes - 2),across.rounded(.down)))
                let main = along(chains[lane],p.x,p.y), next = along(chains[lane + 1],p.x,p.y)
                skins[v] = .init(chain: lane,segment: main.segment,t: main.t,share: smoothstep((p.y - top) / fade),blend: (lane + 1,next.segment,next.t,across - Double(lane)))
            }
            return (chains,skins,nil)
        case .panel:
            // Down its middle from its top edge, by the middle of what is drawn at each height.
            let top = jsMax(y0,jsMin(ay,y1)), levels = 5
            var joints = [SIMD2(ax,top)]
            for k in 1...levels {
                let yk = top + (y1 - top) * Double(k) / Double(levels), band = (y1 - top) / Double(levels) / 2
                let xs = points.filter { abs($0.y - yk) <= band }.map(\.x)
                joints.append(SIMD2(xs.isEmpty ? joints[k - 1].x : (xs.reduce(.infinity,jsMin) + xs.reduce(-.infinity,jsMax)) / 2,yk))
            }
            chains.append(joints)
            let fade = jsMax(1,0.12 * (y1 - top))
            for v in 0..<count { assign(0,joints,v,smoothstep((at(v).y - top) / fade)) }
            return (chains,skins,nil)
        case .rope, .pendant:
            // From its anchor to its far end.
            var tx = ax, ty = ay, far = -1.0
            for p in points {
                let dist = hypot(p.x - ax,p.y - ay)
                if dist > far { far = dist; tx = p.x; ty = p.y }
            }
            if let link { tx = link[1].x; ty = link[1].y; far = hypot(tx - ax,ty - ay) }
            let joints = line(ax,ay,tx,ty,kind == .pendant ? 1 : 5)
            chains.append(joints)
            let hold = jsMax(2,0.06 * far)
            for v in 0..<count {
                let p = at(v), place = along(joints,p.x,p.y)
                assign(0,joints,v,place.before > 0 ? 0 : smoothstep(hypot(p.x - ax,p.y - ay) / hold))
            }
            return (chains,skins,nil)
        }
    }

    /// piecePhysicsFor: the physics of a layer that is a piece of a split garment, with a moving part drawn alone in it, or
    /// of one whose part the package gives chains, a worn one's too; nil for any other layer. `rest`: its vertices at rest in canvas px; `indices`: its triangles as drawn;
    /// `label`: its piece's in the table; `face`: the face's top and bottom.
    public static func forLayer(_ source: RigPlaybackDocument.Layer, profile: RigPlaybackDocument.PartProfile?, label: String?, rest: [SIMD2<Float>], indices: [UInt16], face: (y0: Double, y1: Double)) -> RigPieceSwing? {
        let given = RigGivenChains.of(source,profile)
        // A garment's piece only: what is worn on the ear, in the hair or in the hand swings its own way.
        guard let part = given?.part ?? (RigGivenChains.garmentPiece(source) ? profile?.parts.first { $0.layer == source.name && $0.separate && $0.motion != .rigid } : nil) else { return nil }
        // Its own vertices: those drawn, within the part's box. Chains given say themselves where it is.
        let bx0 = part.box[0], by0 = part.box[1], bx1 = part.box[2], by1 = part.box[3]
        let margin = 0.05 * jsMax(bx1 - bx0,by1 - by0)
        var drawn = [Int](), seen = Set<Int>()
        for i in indices where seen.insert(Int(i)).inserted {
            let x = Double(rest[Int(i)].x), y = Double(rest[Int(i)].y)
            if given != nil || (x >= bx0 - margin && x <= bx1 + margin && y >= by0 - margin && y <= by1 + margin) { drawn.append(Int(i)) }
        }
        if drawn.count < 3 { return nil }
        var x0 = Double.infinity, y0 = Double.infinity, x1 = -Double.infinity, y1 = -Double.infinity
        for v in drawn {
            let x = Double(rest[v].x), y = Double(rest[v].y)
            x0 = jsMin(x0,x); x1 = jsMax(x1,x); y0 = jsMin(y0,y); y1 = jsMax(y1,y)
        }
        // (Its id by code points, as the reference runtime reads a string, not by characters.)
        let parts = (source.piece ?? source.packageName).unicodeScalars.split(separator: ":",omittingEmptySubsequences: false)
        let named = kind(of: part,names: [parts.count > 1 ? String(String.UnicodeScalarView(parts[1])) : "",label ?? "",part.name],w: x1 - x0,h: y1 - y0)
        // A charm given more than one straight link is to bend, as a cord does.
        let kind = named == .pendant && given.map { $0.chains.count > 1 || $0.chains[0].count > 2 } == true ? .rope : named
        return .init(kind: kind,material: material(of: part,kind: kind),rest: rest,drawn: drawn,anchor: SIMD2(part.anchor[0],part.anchor[1]),faceHeight: face.y1 - face.y0,
                     settles: settles(kind,anchorY: part.anchor[1],bone: part.bone,face: face),given: given?.chains)
    }
}
