import Foundation

/// Generated grid, atlas coordinates and hair weights from layerBinding.ts.
public struct RigLayerMesh: Sendable {
    public struct Source: Decodable, Sendable {
        public var role, group: String
        public var phys, fade: String?
        public var x, y, w, h: Double
        public var atlas: RigCollarMotion.AtlasRect
        public var strands: [RigHairPhysics.Strand]
        public var name: String?
        /// Its eye, `L` or `R`: an iris with one swells (layerGpuAssembly binds no other), so its grid is finer.
        public var side: String? = nil
        /// A piece cut out of its host (partSplit, 188649d47): it bends from its cut by its swing, over at least ten rows.
        public var cutPiece: Bool? = nil
    }
    public struct Face: Decodable, Sendable { public var cx, x0, x1, y0, y1: Double }
    public struct Input: Decodable, Sendable {
        public var source: Source, canvasWidth: Double, face: Face, layerZ: Double
        public var extraGridX, extraGridY: [Double]?
        public var faceShell: RigShellProfile?
        /// A standing figure rather than a bust (layerGpuBinding.ts figureRestOf, 235b8cab9).
        public var figure: Bool? = nil
        /// The layer turns and nods by keys, not by the computed head (turnKeyforms.ts turnsAndNodsByKey).
        public var hairKeyed: Bool? = nil
        /// The least cells across and down of a layer of her own face (RigOwnFace.cells): its lines bend between them.
        public var leastCells: SIMD2<Double>? = nil
    }
    /// FIGURE_TORSO_FACE_WIDTH, FIGURE_TORSO_ROLES (235b8cab9): a figure stands small on a wide canvas (room to sway), so
    /// the top and the collar cut from it, which turn as the torso's curved surface, are meshed to its face: a face this
    /// wide gets the cell a 768-wide canvas gets, a bust's density.
    static let figureTorsoFaceWidth = 310.0
    static let figureTorsoRoles: Set<String> = ["topwear","collar-front","collar-back"]
    /// layerGrid.ts FIGURE_LIMB_ROLES, FIGURE_LIMB_COLS: a standing figure's limbs turn each as a column of its own
    /// (figureColumns), what is drawn on one sliding across it, most at its middle. Canvas-sized cells would leave a leg
    /// three vertices across, a tent, not a column: it has at least this many cells across.
    static let figureLimbRoles: Set<String> = ["legwear","footwear","handwear"]
    static let figureLimbCols = 10.0
    /// FIGURE_LEG_ROWS: a leg has this many rows, enough for its top's handing over (figureColumns) to be done where it
    /// is meant to be, not a canvas cell further down, on the thigh in view.
    static let figureLegRows = 40.0
    /// FIGURE_SHOE_ROWS: a shoe's ankle bones blend and its toe swings out within its height.
    static let figureShoeRows = 16.0
    /// FIGURE_RIDER_CELLS: what is drawn on a leg or a shoe in a layer of its own stands and turns as that limb does
    /// under it, point by point (layerGpuAssembly's standOnLimb): it has this many cells each way.
    static let figureRiderCells = 12.0
    /// FIGURE_BACK_HAIR_CELL, BACK_HAIR_VERTICES: a standing figure's back hair turns with her head as a surface seen from
    /// the side: canvas-sized cells, a fifth to a third of her face each, would draw the crown and the long locks as a few straight
    /// pieces. So each cell her hair swings by is drawn as several, about this share of her face's width; the swing stays
    /// with the cells it had (`swingCells`), whose size its strands' weights and its surface's limits were made for. A
    /// layer comes to no more than this many vertices by it, and a cell to no less than a pixel (lines much closer are laid as one).
    /// Only where its turn and its nod are both keyed (`hairKeyed`): the computed head breaks off at the ball's edge and at
    /// its crown, which its hair's own cells pass over and finer ones would show as a crease.
    static let figureBackHairCell = 0.05, backHairVertices = 4096.0
    public private(set) var rest, atlasUvs: [SIMD2<Float>]
    public let indices: [UInt16]
    public let cols, rows: Int
    /// How many of these cells, each way, make one of those its hair swings by; 1 for most layers.
    let swingCells: Int
    public let frontHair: Bool
    public private(set) var frontHairParallaxScale, strandWeights, alongStrand, bangWeights: [Float]?
    public private(set) var springs: [RigHairPhysics.Spring]?
    public private(set) var extensions: [String]
    /// layerGrid.ts IRIS_CELL, IRIS_MAX_CELLS.
    static let irisCell = 3.5, irisMaxCells = 32.0
    /// A head drawing's mesh cell, as a share of the face's width.
    static let headTurnCell = 0.03

    public init(_ input: Input) throws {
        let s = input.source, f = input.face
        guard [s.x,s.y,s.w,s.h,input.canvasWidth,input.layerZ,f.cx,f.x0,f.x1,f.y0,f.y1,s.atlas.x,s.atlas.y,s.atlas.w,s.atlas.h].allSatisfy(\.isFinite), s.w > 0, s.h > 0, input.canvasWidth > 0,
              s.strands.count <= 512, s.strands.allSatisfy({ [$0.x,$0.rootY,$0.tipY].allSatisfy(\.isFinite) }),
              [input.extraGridX,input.extraGridY].allSatisfy({ $0.map { $0.count <= 65536 && $0.allSatisfy(\.isFinite) } ?? true }) else { throw FigureError.invalid(String(localized: "rigAsset.error.layerMeshParameters", defaultValue: "图层网格参数无效")) }
        var ext = [String](), gx = input.extraGridX ?? [], gy = input.extraGridY ?? []
        if s.role == "face", let shell = input.faceShell, shell.faceProfile.enabled {
            ext.append("face-profile-grid")
            let width = max(1,shell.head.radiusX * 0.34), p = shell.faceProfile
            gx += (0..<17).map { shell.head.centerX + Double($0 - 8) * width / 4 }
            for i in p.points.indices {
                let start = p.points[i].v, end = i + 1 < p.points.count ? p.points[i + 1].v : start
                for n in 0..<(end == start ? 1 : 8) { gy.append(p.startY + (start + (end - start) * Double(n) / 8) * (p.endY - p.startY)) }
            }
        }
        var flexible: Double?
        if s.role == "neck" { ext.append("neck-mesh-density"); flexible = 28 }
        else if s.role == "collar-front" { ext.append("collar-mesh-density"); flexible = 22 }
        if !(input.extraGridX ?? []).isEmpty || !(input.extraGridY ?? []).isEmpty { ext.append("collar-contact-grid") }
        let eye = s.group == "head" && ["eyewhite","eyelash","irides","eye-close","eye-close2","eyebrow"].contains(s.role)
        let curvedLid = s.role == "eyewhite" || s.role == "eyelash"
        // The head turns vertex by vertex: canvas-sized cells would fold a drawn line at every cell edge.
        // Hair keeps the topology its strands are bound to (a standing figure's back hair in finer cells between, below); faded expression and mouth art have their own.
        let headSurface = s.group == "head" && !eye && (s.phys ?? "").isEmpty && (s.fade ?? "").isEmpty
        // An iris swells more in its middle than at its rim (irisRebound): a few px a cell, no more than 32 each way.
        // Its lifted highlight goes by role, not name, and is meshed alike.
        let iris = eye && s.role == "irides" && s.fade == "eyeOpen" && !(s.side ?? "").isEmpty
        let cell: Double
        if iris { ext.append("iris-mesh-density"); cell = Self.irisCell * max(0.25,(f.x1 - f.x0) / 333) }
        else if eye { ext.append("eye-mesh-density"); cell = (curvedLid ? 4 : 12) * max(0.25,(f.x1 - f.x0) / 333) }
        else if headSurface { ext.append("head-turn-mesh-density"); cell = max(4,(f.x1 - f.x0) * Self.headTurnCell) }
        else { cell = (flexible ?? ((s.phys ?? "").isEmpty ? 42 : 30)) * max(0.6,input.figure == true && Self.figureTorsoRoles.contains(s.role) ? (f.x1 - f.x0) / Self.figureTorsoFaceWidth : input.canvasWidth / 768) }
        let mouth = ["mouthOpen","mouthWide","mouthRound","mouthNarrow","mouthClose","mouthManiac","mouthSilly"].contains(s.fade ?? "")
        let maniac = s.fade == "mouthManiac", silly = s.fade == "mouthSilly"
        if mouth { ext.append("mouth-mesh-density") }; if s.role == "eye-cry" { ext.append("cry-eye-mesh-density") }
        let cellsAcross = floor(s.w / cell + 0.5), cellsDown = floor(s.h / cell + 0.5)
        let figureBody = input.figure == true && s.group == "body", rider = figureBody && s.role == "objects"
        let nc = max(Double(maniac ? 14 : silly ? 10 : eye ? 8 : mouth ? 6 : 2),figureBody && Self.figureLimbRoles.contains(s.role) ? Self.figureLimbCols : 0,
                     rider ? Self.figureRiderCells : 0,iris ? min(Self.irisMaxCells,cellsAcross) : cellsAcross,input.leastCells?.x ?? 0)
        let nr = max(input.leastCells?.y ?? 0,s.cutPiece == true ? 10 : 0,figureBody && s.role == "legwear" ? Self.figureLegRows : 0,rider ? Self.figureRiderCells : 0,
                     figureBody && s.role == "footwear" ? Self.figureShoeRows : 0,
                     max(Double(maniac ? 10 : silly ? 8 : curvedLid ? 16 : mouth || eye ? 4 : s.role == "eye-cry" ? 3 : 2),iris ? min(Self.irisMaxCells,cellsDown) : cellsDown))
        guard nc.isFinite, nr.isFinite, nc < 65536, nr < 65536 else { throw FigureError.invalid(String(localized: "rigAsset.error.layerMeshTooDense", defaultValue: "图层网格过密")) }
        func axis(_ origin: Double, _ length: Double, _ count: Int, _ extra: [Double]) -> [Double] {
            let all = (0...count).map { origin + length * Double($0) / Double(count) } + extra.filter { $0 >= origin && $0 <= origin + length }
            var unique = [Double]()
            for x in all.sorted() { if unique.last.map({ abs(x - $0) > 0.05 }) ?? true { unique.append(x) } }
            return unique
        }
        // How many cells each way one of these is drawn as: as many as wanted, or as leave the layer within its limits.
        var swing = 1.0
        if input.figure == true, input.hairKeyed == true, s.role == "back-hair", s.phys == "hair", s.cutPiece != true {
            swing = max(1,floor(cell / max(1,(f.x1 - f.x0) * Self.figureBackHairCell) + 0.5))
            while swing > 1, (nc * swing + 1) * (nr * swing + 1) > Self.backHairVertices || s.w < nc * swing || s.h < nr * swing { swing -= 1 }
        }
        swingCells = Int(swing)
        if swingCells > 1 { ext.append("back-hair-mesh-density") }
        let xs = axis(s.x,s.w,Int(nc) * swingCells,gx), ys = axis(s.y,s.h,Int(nr) * swingCells,gy)
        cols = xs.count - 1; rows = ys.count - 1
        guard cols > 0, rows > 0, xs.count * ys.count <= 65536 else { throw FigureError.invalid(String(localized: "rigAsset.error.layerMeshIndexRange", defaultValue: "图层网格超出 UInt16 索引范围")) }
        var r = [SIMD2<Float>](), uv = [SIMD2<Float>](), triangles = [UInt16]()
        for (row,y) in ys.enumerated() {
            let v = gy.isEmpty ? Double(Float(Double(row) / Double(rows))) : (y - s.y) / max(1,s.h)
            for (col,x) in xs.enumerated() {
                let u = gx.isEmpty ? Double(Float(Double(col) / Double(cols))) : (x - s.x) / max(1,s.w)
                r.append(SIMD2(Float(x),Float(y))); uv.append(SIMD2(Float(s.atlas.x + u * s.atlas.w),Float(s.atlas.y + v * s.atlas.h)))
            }
        }
        for row in 0..<rows { for col in 0..<cols { let a = row * (cols + 1) + col, b = a + cols + 1; triangles += [a,a + 1,b,a + 1,b + 1,b].map(UInt16.init) } }
        guard r.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), uv.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.layerMeshCoordinateRange", defaultValue: "图层网格坐标超出 Float32 范围")) }
        rest = r; atlasUvs = uv; indices = triangles; frontHair = s.role == "front-hair"; extensions = ext
        guard !s.strands.isEmpty else { return }
        extensions.append("hair-length-dynamics"); if frontHair { extensions.append("front-hair-upper-parallax") }
        let strands = s.strands, count = strands.count
        var spacing = 120.0
        if count > 1 { let gaps = (1..<count).map { strands[$0].x - strands[$0 - 1].x }.sorted(); spacing = gaps[gaps.count >> 1] }
        let sigma = spacing * 0.6, dynamics = strands.map { RigHairPhysics.dynamics(rootY: $0.rootY,tipY: $0.tipY,referenceHeight: max(1,f.y1 - f.y0)) }
        // A lock left with one strand longer than her face is a side lock; bangs cut into it hold no strand of their own.
        // Hair further than about a strand's spacing from that strand goes with her head instead of swinging with the
        // side lock (layerBinding.ts bindHair); all of the layer hangs back from a tilt alike, by its height (RigHairHang).
        let sideLock = frontHair && count == 1 && dynamics[0].lengthRatio > 1
        let depths = frontHair ? strands : RigHairPhysics.depthStrands(strands,faceHeight: max(1,f.y1 - f.y0))
        var weights = [Float](repeating: 0,count: r.count * count), along = [Float](repeating: 0,count: r.count)
        var parallax = frontHair ? [Float](repeating: 0,count: r.count) : nil
        for (vertex,p) in r.enumerated() {
            let x = Double(p.x), y = Double(p.y)
            if frontHair { parallax![vertex] = Float(RigHairPhysics.frontParallax(vertexY: y,layerY: s.y,layerHeight: s.h,faceTop: f.y0,faceBottom: f.y1)) }
            var total = 0.0, root = 0.0, tip = 0.0
            for j in 0..<count { let w = exp(-pow((x - strands[j].x) / sigma,2)); weights[vertex * count + j] = Float(w); total += w }
            let reach = sideLock ? min(1,total) : 1
            if total > 1e-6 {
                for j in 0..<count {
                    let index = vertex * count + j; weights[index] = Float(Double(weights[index]) / total)
                    let w = Double(weights[index]); root += w * depths[j].rootY; tip += w * depths[j].tipY
                    weights[index] = Float(w * reach * dynamics[j].amplitudeScale)
                }
            } else { weights[vertex * count] = sideLock ? 0 : Float(dynamics[0].amplitudeScale); root = depths[0].rootY; tip = depths[0].tipY }
            along[vertex] = Float(RigShell.clamp((y - root) / max(1,tip - root)))
        }
        // Duplicate strand positions can produce NaN upstream. Fail at the native asset boundary.
        guard weights.allSatisfy(\.isFinite), along.allSatisfy(\.isFinite) else { throw FigureError.invalid(String(localized: "rigAsset.error.hairStrandSpacing", defaultValue: "发束间距或权重无效")) }
        strandWeights = weights; alongStrand = along; frontHairParallaxScale = parallax
        if frontHair {
            bangWeights = r.flatMap { p -> [Float] in
                let l = RigShell.smooth((Double(p.x) - (f.cx - (f.x1 - f.x0) * 0.22)) / 36 + 0.5)
                let r = RigShell.smooth((Double(p.x) - (f.cx + (f.x1 - f.x0) * 0.22)) / 36 + 0.5)
                return [Float(1 - l),Float(l * (1 - r)),Float(r)]
            }
        }
        let character = frontHair ? RigHairPhysics.lockCharacter(name: s.name,y: s.y,h: s.h,faceTop: f.y0,faceBottom: f.y1) : nil
        // Rear hair: a pair of twin tails swings from its ties, looser than hair from the crown.
        let tied = frontHair ? nil : RigHairPhysics.rearStrandCharacters(strands,faceLeft: f.x0,faceRight: f.x1,faceTop: f.y0,faceBottom: f.y1)
        springs = try dynamics.enumerated().map { try .init(strand: strands[$0.offset],dynamics: $0.element,phase: Double($0.offset) * 1.37 + input.layerZ,character: character ?? tied?[$0.offset]) }
    }

    /// The outline takes this many rows of cells along either lip, over `RigOwnMouth.rim` of its widths.
    private static let rimRows = 2
    /// The mesh of the layer `name` at `s`: laid along the lips if it is an own mouth's inside or outline.
    func laid(_ name: String, _ s: Source, in own: RigOwnFace?) -> Self {
        guard let own, let mouth = own.mouth, case .mouth(let part)? = own.part(name), part == .fill || part == .line else { return self }
        var laid = self; laid.layAlongLips(s,mouth); return laid
    }
    /// Lays an own mouth's mesh along its lips as drawn (lipMesh.ts `layAlongLips`, docs/format.md §5.15.3): its columns
    /// closer to the corners, its rows with the outline. Cells straight across the canvas would cut the outline slantwise,
    /// and a mouth nearly shut would have it in steps. As many vertices as before, joined as they were.
    private mutating func layAlongLips(_ s: Source, _ mouth: RigOwnFace.Mouth) {
        guard cols >= 6, rows >= 2 * Self.rimRows + 4 else { return }
        typealias Line = RigOwnCurve
        let ah = mouth.ah, width = ah.x1 - ah.x0, right = s.x + s.w, bottom = s.y + s.h, rims = Double(Self.rimRows)
        for col in 0...cols {
            let x = col == 0 ? s.x : col == cols ? right : Line.clamp(ah.x0 + width * (1 - cos(.pi * Double(col - 1) / Double(cols - 2))) / 2,s.x,right)
            let t = (x - ah.x0) / width, top = Line.at(ah.upper,t), height = max(0,Line.at(ah.lower,t) - top)
            // (A steep lip's stroke is that much taller.)
            func rim(_ lip: [Double]) -> Double { min(mouth.lineWidth * RigOwnMouth.rim * RigOwnMouth.upright(slope: Line.slope(lip,width,t)),height / 3) }
            let over = rim(ah.upper), under = rim(ah.lower)
            for row in 0...rows {
                let down = Double(row - 1), up = Double(rows - 1 - row), y: Double
                if row == 0 { y = s.y } else if row == rows { y = bottom } else if down <= rims { y = top + over * down / rims } else if up <= rims { y = top + height - under * up / rims }
                else { y = top + over + (height - over - under) * (down - rims) / Double(rows - 2 - 2 * Self.rimRows) }
                let i = row * (cols + 1) + col, at = Float(Line.clamp(y,s.y,bottom))
                rest[i] = .init(Float(x),at)
                atlasUvs[i] = .init(Float(s.atlas.x + (x - s.x) / s.w * s.atlas.w),Float(s.atlas.y + (Double(at) - s.y) / s.h * s.atlas.h))
            }
        }
    }
}
