import Foundation

/// partSplit.ts (upstream 340aaf38e, 188649d47): a hanging piece drawn into a layer it shares (a pendant on the
/// choker, a charm on a garter, an earring in the hair), cut out to swing on its own as a rigger would give it a
/// layer. The import's vision inventory says where it is; its pixels are told from what is around it by its form
/// (hanging in the open on both sides, drawn out downward, strung by a thin string), moved to a layer of their own
/// just over the host, and the hole is filled from the host around it. A piece that cannot be told apart stays.
public enum RigPartSplit {
    /// One piece cut out (SplitPart): its own layer (cutFrom = its host's name), its pixels, and the host's with it out.
    public struct Cut: Sendable {
        public let source: RigPlaybackDocument.Layer, pixels: RigContactRaster
        public let hostID: Int
        public var hostPixels: RigContactRaster
    }
    static let maxAreaShare = 0.03, pieceDistance = 72, pieceShare = (0.01,0.85), overlap = 4, clothGap = 4, outline = 2
    static let sideOpen = 0.75, minFree = 0.4, againstRows = 4, string = 16, strungShare = 0.2, hangGap = 0.08
    static let hangAspect = 0.8, seedAspect = 0.5, boxSlack = 0.75, aboveAnchor = 0.15, anchorDrops = [0,0.08,0.16,0.24,0.32], reachOut = 12
    /// Layers a piece may be drawn into, and those that go with the head (HOST_ROLES, HEAD_ROLES).
    static let hostRoles: Set<String> = ["front-hair","back-hair","headwear","neckwear","neck","topwear","bottomwear","legwear","footwear","handwear","objects"]
    static let headRoles: Set<String> = ["front-hair","back-hair","headwear"]
    public static let neighbours = [(-1,0),(1,0),(0,-1),(0,1)]

    /// splitLayerName: the name of a piece's own layer, which says which part of the inventory it is.
    public static func layerName(_ index: Int, _ part: RigPlaybackDocument.Part) -> String { "part:\(index):\(part.name)" }
    /// The inventory index in `part:<n>:`, as `/^part:(\d+):/` reads it.
    static func cutIndex(_ name: String) -> Int? {
        guard name.hasPrefix("part:") else { return nil }
        let rest = name.dropFirst(5), digits = rest.prefix { $0.isASCII && $0.isNumber }
        guard !digits.isEmpty, rest.dropFirst(digits.count).first == ":" else { return nil }
        return Int(digits) ?? Int.max
    }
    /// partOfLayer: the part a layer is, by its name: drawn alone in it, or cut out to it.
    public static func partOfLayer(_ profile: RigPlaybackDocument.PartProfile?, name: String) -> RigPlaybackDocument.Part? {
        if let index = cutIndex(name) { return profile.flatMap { $0.parts.indices.contains(index) ? $0.parts[index] : nil } }
        return profile?.parts.first { $0.layer == name }
    }
    /// cutsOut: a dangling part not alone in its layer and no bigger than 3% of the canvas.
    public static func cutsOut(_ part: RigPlaybackDocument.Part, canvas: RigPlaybackDocument.Size) -> Bool {
        let b = part.box
        return !part.separate && part.motion == .dangle && (b[2] - b[0]) * (b[3] - b[1]) <= maxAreaShare * canvas.width * canvas.height
    }
    /// hostOf: the layer the inventory named, or the topmost one opaque at the piece's middle. A layer that is a piece
    /// already is not cut again (docs/format.md §5.14.5): nothing is cut where one is drawn on top.
    public static func host(_ part: RigPlaybackDocument.Part, layers: [(id: Int, layer: RigPlaybackDocument.Layer)], read: (Int) -> RigContactRaster?) -> (id: Int, layer: RigPlaybackDocument.Layer)? {
        if let name = part.layer { return layers.first { $0.layer.name == name && hostRoles.contains($0.layer.role) }.flatMap { RigPieces.isSplit($0.layer) ? nil : $0 } }
        let cx = (part.box[0] + part.box[2]) / 2, cy = (part.box[1] + part.box[3]) / 2
        for entry in layers.reversed() {
            let l = entry.layer
            guard hostRoles.contains(l.role), (l.fade ?? "").isEmpty, cx >= l.x, cx < l.x + l.w, cy >= l.y, cy < l.y + l.h, let art = read(entry.id) else { continue }
            let px = Int(floor((cx - l.x) / l.w * Double(art.width))), py = Int(floor((cy - l.y) / l.h * Double(art.height)))
            if art.pixels[(py * art.width + px) * 4 + 3] > 128 { return RigPieces.isSplit(l) ? nil : entry }
        }
        return nil
    }
    public struct Mask { public var mask: [UInt8]; let x0, y0, w, h: Int; let size: Int }

    public static func distance(_ px: [UInt8], _ i: Int, _ colour: [Int]) -> Int {
        abs(Int(px[i]) - colour[0]) + abs(Int(px[i + 1]) - colour[1]) + abs(Int(px[i + 2]) - colour[2])
    }
    /// The mask's median: the sorted value at half its count.
    private static func median(_ values: [Int]) -> Int { values.isEmpty ? 0 : values.sorted()[values.count >> 1] }
    /// searchWindow: where a piece is looked for: around the inventory's box, and above where it hangs only just, since
    /// above that is only what it hangs from.
    static func searchWindow(_ box: [Double], anchorY: Double) -> [Double] {
        let padX = boxSlack * (box[2] - box[0]), padY = boxSlack * (box[3] - box[1])
        return [box[0] - padX,max(box[1] - padY,min(box[1],anchorY) - aboveAnchor * (box[3] - box[1])),box[2] + padX,box[3] + padY]
    }
    /// aroundWindow: a little around a box; the inventory's are loose.
    static func aroundWindow(_ box: [Double]) -> [Double] {
        let margin = max(2,0.1 * max(box[2] - box[0],box[3] - box[1]))
        return [floor(box[0] - margin),floor(box[1] - margin),ceil(box[2] + margin),ceil(box[3] + margin)]
    }
    /// pieceWindow: where on the canvas a piece may lie. It is looked for in its layer's own pixels, a whole one out
    /// either way; drawn at a pixel to the canvas's or finer, that is no further than this. Found further out, it is none
    /// of the part's.
    static func pieceWindow(_ part: RigPlaybackDocument.Part) -> [Double] {
        let w = aroundWindow(searchWindow(part.box,anchorY: part.anchor[1]))
        return [w[0] - 1,w[1] - 1,w[2] + 1,w[3] + 1]
    }
    /// pieceMask (`:146`): which of a box's pixels are a piece hanging from row `anchorY`; nil when none can be told apart.
    static func pieceMask(_ art: RigContactRaster, box: [Double], anchorY: Double, cloth: [Int]?, height: Double, area: Double) -> Mask? {
        let reach = aroundWindow(box)
        // Clamped to the art before integer conversion; past it the window is empty either way.
        func index(_ v: Double, _ limit: Int) -> Int { Int(max(0,min(Double(limit),v.isNaN ? 0 : v))) }
        let x0 = index(reach[0],art.width), y0 = index(reach[1],art.height)
        let x1 = index(reach[2],art.width), y1 = index(reach[3],art.height)
        let w = x1 - x0, h = y1 - y0
        guard w >= 3, h >= 3 else { return nil }
        let px = art.pixels
        func at(_ x: Int, _ y: Int) -> Int { (y * art.width + x) * 4 }
        // The colour around the piece: the median of the opaque pixels on the box's rim.
        var rim: [[Int]] = [[],[],[]]
        for y in y0..<y1 { for x in x0..<x1 {
            if y > y0 + 1 && y < y1 - 2 && x > x0 + 1 && x < x1 - 2 { continue }
            let i = at(x,y); if px[i + 3] < 128 { continue }
            for c in 0..<3 { rim[c].append(Int(px[i + c])) }
        } }
        let around = rim[0].isEmpty ? nil : rim.map(median)
        var mask = [UInt8](repeating: 0,count: w * h), solid = mask, plain = mask, opaque = 0
        for y in 0..<h { for x in 0..<w {
            let i = at(x0 + x,y0 + y); if px[i + 3] < 64 { continue }
            opaque += 1; solid[y * w + x] = 1
            // Hanging over nothing, all of it is the piece; over the host, what differs from it there and from its cloth.
            let differs = (around.map { distance(px,i,$0) > pieceDistance } ?? true) && (cloth.map { distance(px,i,$0) > pieceDistance } ?? true)
            if !differs { plain[y * w + x] = 1 }
            else if Double(y0 + y) >= anchorY { mask[y * w + x] = 1 }
        } }
        // Plain colour is the cloth only where it runs on from the cloth; an island of it below is a facet of the piece.
        let clothBody = plainCloth(plain,w,h,top: max(0,Int(ceil(anchorY - Double(y0)))))
        for k in mask.indices where plain[k] == 1 && clothBody[k] == 0 && Double(y0 + k / w) >= anchorY { mask[k] = 1 }
        // What lies right against the cloth is the cloth's (its lit edge, its seam): it does not tie a piece on.
        let onCloth = morph(clothBody,w,h,clothGap,grow: true)
        let loose = mask.indices.map { mask[$0] & (1 - onCloth[$0]) }
        // A thin outline the piece is drawn across does not carry it off: what is that thin is set aside first.
        var core = morph(morph(loose,w,h,outline,grow: false),w,h,outline,grow: true)
        keepEnclosed(&core,w,h,left: x0 > 0,right: x1 < art.width,bottom: y1 < art.height)
        let from = anchorY - Double(y0)
        guard keepHanging(&core,solid: solid,w,h,from: from,reach: from + max(3,hangGap * height) + Double(clothGap + outline)) > 0 else { return nil }
        // The piece is what is drawn there: out from its core over what is not the cloth, and its own outline with it.
        let piece = spread(core,through: mask,w,h,steps: clothGap + outline + 1), ring = morph(core,w,h,outline + 1,grow: true)
        var count = 0
        for k in mask.indices {
            mask[k] = (piece[k] | (ring[k] & solid[k])) & (Double(y0 + k / w) >= anchorY ? 1 : 0); count += Int(mask[k])
        }
        // All of it differing from what is around it is a misread, unless nothing is around it.
        if opaque == 0 || Double(count) < pieceShare.0 * area || (around != nil && Double(count) > pieceShare.1 * Double(opaque)) { return nil }
        return .init(mask: mask,x0: x0,y0: y0,w: w,h: h,size: count)
    }
    /// cutPiece (`:115`): one piece cut out of its host's pixels, `box` in them; nil when it is not told apart.
    static func cutPiece(_ art: RigContactRaster, box: [Double], anchorY: Double? = nil) -> (piece: RigContactRaster, x: Int, y: Int, size: Int, host: RigContactRaster)? {
        pieceMask(art,box: box,anchorY: anchorY ?? box[1],cloth: colour(art,away: box),height: box[3] - box[1],area: (box[2] - box[0]) * (box[3] - box[1])).map { applyCut(art,$0) }
    }
    /// Uint8ClampedArray's store: round half to even, clamped.
    public static func clamped(_ v: Double) -> UInt8 {
        if !(v > 0) { return 0 }; if v >= 255 { return 255 }
        let f = floor(v), r = v - f
        return UInt8(r < 0.5 ? f : r > 0.5 ? f + 1 : (f.truncatingRemainder(dividingBy: 2) == 0 ? f : f + 1))
    }
    /// applyCut (`:212`): the piece's pixels (as big as it is, with a few rows of what it hangs by over its cut), and
    /// the host's with the hole filled ring by ring from the host around it (left clear where nothing is around).
    static func applyCut(_ art: RigContactRaster, _ found: Mask) -> (piece: RigContactRaster, x: Int, y: Int, size: Int, host: RigContactRaster) {
        let mask = found.mask, x0 = found.x0, y0 = found.y0, w = found.w, h = found.h, px = art.pixels
        func at(_ x: Int, _ y: Int) -> Int { (y * art.width + x) * 4 }
        // Its soft edge too: opaque pixels next to it.
        var grown = mask
        for y in 0..<h { for x in 0..<w {
            if mask[y * w + x] == 1 || px[at(x0 + x,y0 + y) + 3] < 16 { continue }
            if (x > 0 && mask[y * w + x - 1] == 1) || (x < w - 1 && mask[y * w + x + 1] == 1) || (y > 0 && mask[(y - 1) * w + x] == 1) || (y < h - 1 && mask[(y + 1) * w + x] == 1) { grown[y * w + x] = 1 }
        } }
        // Where it was cut from what it hangs by, it takes a few rows of that along: swinging, it covers its cut.
        var lap = [UInt8](repeating: 0,count: w * h)
        for x in 0..<w {
            guard let start = (0..<h).first(where: { grown[$0 * w + x] == 1 }) else { continue }
            // Only as far as it goes on in its own colour: not a line drawn across it.
            let o = at(x0 + x,y0 + start), own = [Int(px[o]),Int(px[o + 1]),Int(px[o + 2])]
            var y = start - 1
            while y >= max(0,start - overlap) {
                let i = at(x0 + x,y0 + y)
                if grown[y * w + x] == 1 || px[i + 3] < 16 || distance(px,i,own) > pieceDistance { break }
                lap[y * w + x] = 1; y -= 1
            }
        }
        // Its own layer is just as big as it is.
        var bounds = [w,h,0,0]
        for k in grown.indices where grown[k] == 1 || lap[k] == 1 {
            let x = k % w, y = k / w
            bounds[0] = min(bounds[0],x); bounds[1] = min(bounds[1],y); bounds[2] = max(bounds[2],x + 1); bounds[3] = max(bounds[3],y + 1)
        }
        let pw = max(1,bounds[2] - bounds[0]), ph = max(1,bounds[3] - bounds[1])
        var piece = [UInt8](repeating: 0,count: pw * ph * 4), host = px, known = [UInt8](repeating: 0,count: w * h)
        for y in 0..<h { for x in 0..<w {
            let i = at(x0 + x,y0 + y)
            if grown[y * w + x] == 1 || lap[y * w + x] == 1 {
                let o = ((y - bounds[1]) * pw + x - bounds[0]) * 4
                for c in 0..<4 { piece[o + c] = px[i + c] }
            }
            if grown[y * w + x] == 1 { continue }
            if px[i + 3] >= 128 { known[y * w + x] = 1 }
        } }
        for _ in 0..<(w + h) {
            var filled = 0
            for y in 0..<h { for x in 0..<w {
                if grown[y * w + x] == 0 || known[y * w + x] != 0 { continue }
                var sum = [0,0,0], n = 0
                for (dx,dy) in neighbours {
                    let nx = x + dx, ny = y + dy
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || known[ny * w + nx] != 1 { continue }
                    let j = at(x0 + nx,y0 + ny); for c in 0..<3 { sum[c] += Int(host[j + c]) }; n += 1
                }
                if n < 2 { continue }
                let i = at(x0 + x,y0 + y)
                for c in 0..<3 { host[i + c] = clamped(Double(sum[c]) / Double(n)) }
                host[i + 3] = 255; known[y * w + x] = 2; filled += 1
            } }
            for k in known.indices where known[k] == 2 { known[k] = 1 }
            if filled == 0 { break }
        }
        for y in 0..<h { for x in 0..<w where grown[y * w + x] == 1 && known[y * w + x] == 0 { host[at(x0 + x,y0 + y) + 3] = 0 } }
        return (.init(width: pw,height: ph,pixels: piece),x0 + bounds[0],y0 + bounds[1],found.size,.init(width: art.width,height: art.height,pixels: host))
    }
    /// colourOf (`:345`): a layer's cloth colour, the median of its opaque pixels sampled away from the piece's box widened by half.
    public static func colour(_ art: RigContactRaster, away: [Double]) -> [Int]? {
        var channels: [[Int]] = [[],[],[]]
        let step = max(1,Int(floor(sqrt(Double(art.width * art.height) / 20000))))
        let padX = (away[2] - away[0]) / 2, padY = (away[3] - away[1]) / 2
        for y in stride(from: 0,to: art.height,by: step) { for x in stride(from: 0,to: art.width,by: step) {
            let fx = Double(x), fy = Double(y)
            if fx > away[0] - padX && fx < away[2] + padX && fy > away[1] - padY && fy < away[3] + padY { continue }
            let i = (y * art.width + x) * 4; if art.pixels[i + 3] < 128 { continue }
            for c in 0..<3 { channels[c].append(Int(art.pixels[i + c])) }
        } }
        if channels[0].count < 50 { return nil }
        return channels.map(median)
    }
    /// keepHanging (`:376`): keeps the connected parts that hang from row `from` in the open, drawn out downward,
    /// and what hangs below a kept part by a thin string; clears the rest. How many parts it kept.
    static func keepHanging(_ mask: inout [UInt8], solid: [UInt8], _ w: Int, _ h: Int, from: Double, reach: Double) -> Int {
        var label = [Int32](repeating: 0,count: mask.count), hanging = Set<Int32>(), free = [Int32:Int](), biggest = 0, next: Int32 = 0
        for start in mask.indices where mask[start] == 1 && label[start] == 0 {
            next += 1; label[start] = next
            var members = [Int](), queue = [start], bounds = [w,h,-1,-1]
            while let k = queue.popLast() {
                members.append(k)
                let x = k % w, y = k / w
                bounds[0] = min(bounds[0],x); bounds[1] = min(bounds[1],y); bounds[2] = max(bounds[2],x); bounds[3] = max(bounds[3],y)
                for (dx,dy) in neighbours {
                    let nx = x + dx, ny = y + dy, n = ny * w + nx
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || mask[n] == 0 || label[n] != 0 { continue }
                    label[n] = next; queue.append(n)
                }
            }
            let freeFrom = hangsFreeFrom(members,solid: solid,w,from: from)
            if freeFrom < 0 { continue }
            // Above where it hangs free it lies against its host, and stays with it.
            bounds[0] = w; bounds[1] = h; bounds[2] = -1
            for k in members {
                let x = k % w, y = k / w
                if y < freeFrom { mask[k] = 0; label[k] = 0; continue }
                bounds[0] = min(bounds[0],x); bounds[1] = min(bounds[1],y); bounds[2] = max(bounds[2],x)
            }
            // What it hangs by hangs too: a clasp spread flat across it is the host's.
            let kept = members.filter { mask[$0] == 1 }.count
            if Double(bounds[3] - bounds[1]) < seedAspect * Double(bounds[2] - bounds[0]) { continue }
            free[next] = kept
            if Double(bounds[1]) <= reach { hanging.insert(next); biggest = max(biggest,kept) }
        }
        // Not a crumb of its host the cut left loose.
        for id in hanging where Double(free[id] ?? 0) < strungShare * Double(biggest) { hanging.remove(id) }
        // What hangs from a kept part by a thin string.
        var hop = 0
        while hop < 3 && !hanging.isEmpty {
            let kept = label.map { hanging.contains($0) ? UInt8(1) : 0 }, near = morph(kept,w,h,string,grow: true), before = hanging.count
            for k in mask.indices where near[k] == 1 && Double(free[label[k]] ?? 0) >= strungShare * Double(biggest) { hanging.insert(label[k]) }
            if hanging.count == before { break }
            hop += 1
        }
        var bounds = [w,h,-1,-1]
        for k in mask.indices {
            mask[k] = hanging.contains(label[k]) ? 1 : 0
            if mask[k] == 0 { continue }
            let x = k % w, y = k / w
            bounds[0] = min(bounds[0],x); bounds[1] = min(bounds[1],y); bounds[2] = max(bounds[2],x); bounds[3] = max(bounds[3],y)
        }
        // Together it is drawn out downward by its weight; a flat run is part of the host.
        if hanging.isEmpty || Double(bounds[3] - bounds[1]) < hangAspect * Double(bounds[2] - bounds[0]) { return 0 }
        return hanging.count
    }
    /// hangsFreeFrom (`:475`): the row from which most rows have open space a little way out on both sides; -1 when
    /// it hangs free for too little of itself (a frill, a stripe or the lit edge of a leg lies on its cloth).
    static func hangsFreeFrom(_ members: [Int], solid: [UInt8], _ w: Int, from: Double) -> Int {
        var left = [Int:Int](), right = [Int:Int]()
        for k in members {
            let x = k % w, y = k / w
            if Double(y) < from { continue }
            left[y] = min(left[y] ?? x,x); right[y] = max(right[y] ?? x,x)
        }
        let rows = left.keys.sorted()
        guard let first = rows.first, let last = rows.last else { return -1 }
        func openAt(_ y: Int, _ x: Int, _ step: Int) -> Bool {
            for d in 1...reachOut {
                let nx = x + step * d
                if nx < 0 || nx >= w { return false }
                if solid[y * w + nx] == 0 { return true }
            }
            return false
        }
        // It hangs free below the last stretch of rows where it lies against its host.
        var start = 0, against = 0
        let isOpen = rows.map { openAt($0,left[$0]!,-1) && openAt($0,right[$0]!,1) }
        for (i,open) in isOpen.enumerated() { against = open ? 0 : against + 1; if against >= againstRows { start = i + 1 } }
        let freeRows = isOpen[start...]
        if freeRows.isEmpty || Double(last - rows[start] + 1) < minFree * Double(last - first + 1) { return -1 }
        return Double(freeRows.filter { $0 }.count) >= sideOpen * Double(freeRows.count) ? rows[start] : -1
    }
    /// morph (`:513`): a w×h mask grown (or shrunk) by a square of radius r, as running counts along rows then
    /// columns; outside the box counts as unset.
    static func morph(_ mask: [UInt8], _ w: Int, _ h: Int, _ r: Int, grow: Bool) -> [UInt8] {
        func pass(_ from: [UInt8], alongX: Bool) -> [UInt8] {
            var to = [UInt8](repeating: 0,count: from.count)
            let lines = alongX ? h : w, length = alongX ? w : h, stride = alongX ? 1 : w, full = 2 * r + 1
            for line in 0..<lines {
                let base = alongX ? line * w : line
                var count = 0
                for i in 0...min(r,length - 1) where from[base + i * stride] != 0 { count += 1 }
                for i in 0..<length {
                    to[base + i * stride] = (grow ? count > 0 : count == full) ? 1 : 0
                    if i - r >= 0 && from[base + (i - r) * stride] != 0 { count -= 1 }
                    if i + r + 1 < length && from[base + (i + r + 1) * stride] != 0 { count += 1 }
                }
            }
            return to
        }
        return pass(pass(mask,alongX: true),alongX: false)
    }
    /// plainCloth (`:540`): the plain pixels of a w×h box that run on from its edges or from above row `top`.
    static func plainCloth(_ plain: [UInt8], _ w: Int, _ h: Int, top: Int) -> [UInt8] {
        var cloth = [UInt8](repeating: 0,count: plain.count), queue = [Int]()
        func reach(_ k: Int) { if plain[k] == 0 || cloth[k] == 1 { return }; cloth[k] = 1; queue.append(k) }
        for k in plain.indices {
            let x = k % w, y = k / w
            if y < top || x == 0 || y == 0 || x == w - 1 || y == h - 1 { reach(k) }
        }
        while let k = queue.popLast() {
            let x = k % w, y = k / w
            for (dx,dy) in neighbours { let nx = x + dx, ny = y + dy; if nx >= 0 && ny >= 0 && nx < w && ny < h { reach(ny * w + nx) } }
        }
        return cloth
    }
    /// spread (`:567`): from `seed`, over `through`, out to `steps` px.
    public static func spread(_ seed: [UInt8], through: [UInt8], _ w: Int, _ h: Int, steps: Int) -> [UInt8] {
        var out = seed, front = seed.indices.filter { seed[$0] == 1 }, step = 0
        while step < steps && !front.isEmpty {
            var next = [Int]()
            for k in front {
                let x = k % w, y = k / w
                for (dx,dy) in neighbours {
                    let nx = x + dx, ny = y + dy, n = ny * w + nx
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || out[n] == 1 || through[n] == 0 { continue }
                    out[n] = 1; next.append(n)
                }
            }
            front = next; step += 1
        }
        return out
    }
    /// keepEnclosed (`:594`): clears the parts of a w×h mask that reach the given edges.
    static func keepEnclosed(_ mask: inout [UInt8], _ w: Int, _ h: Int, left: Bool, right: Bool, bottom: Bool) {
        var queue = [Int]()
        func clear(_ k: Int) { if mask[k] != 1 { return }; mask[k] = 0; queue.append(k) }
        if bottom { for x in 0..<w { clear((h - 1) * w + x) } }
        for y in 0..<h { if left { clear(y * w) }; if right { clear(y * w + w - 1) } }
        while let k = queue.popLast() {
            let x = k % w, y = k / w
            for (dx,dy) in neighbours { let nx = x + dx, ny = y + dy; if nx >= 0 && ny >= 0 && nx < w && ny < h { clear(ny * w + nx) } }
        }
    }
    /// findPiece (`:625`): the piece in a window 0.75× its box around where the inventory put it (its boxes are often
    /// off), trying lower hanging lines too (a knot's loops belong to the host); the line that frees the most wins.
    static func findPiece(_ art: RigContactRaster, part: RigPlaybackDocument.Part, toX: (Double) -> Double, toY: (Double) -> Double) -> (piece: RigContactRaster, x: Int, y: Int, size: Int, host: RigContactRaster)? {
        let x0 = toX(part.box[0]), y0 = toY(part.box[1]), x1 = toX(part.box[2]), y1 = toY(part.box[3])
        let anchorY = toY(part.anchor[1]), window = searchWindow([x0,y0,x1,y1],anchorY: anchorY)
        let cloth = colour(art,away: [x0,y0,x1,y1])
        var best: Mask?
        for drop in anchorDrops {
            if let found = pieceMask(art,box: window,anchorY: anchorY + drop * (y1 - y0),cloth: cloth,height: y1 - y0,area: (x1 - x0) * (y1 - y0)), best == nil || found.size > best!.size { best = found }
        }
        return best.map { applyCut(art,$0) }
    }
    /// splitHangingParts (`:651`): the hanging pieces of a package's inventory, cut out of the layers they share. A host
    /// cut twice keeps both cuts: each later piece reads it with the earlier ones out. `read` gives binding pixels.
    public static func split(layers: [(id: Int, layer: RigPlaybackDocument.Layer)], profile: RigPlaybackDocument.PartProfile?, canvas: RigPlaybackDocument.Size, read: (Int) -> RigContactRaster?) -> [Cut] {
        var cuts = [Cut](), hostPixels = [Int:RigContactRaster]()
        for (index,part) in (profile?.parts ?? []).enumerated() where cutsOut(part,canvas: canvas) {
            // An inventory that hangs it from the head but finds it in the clothes (or the other way) has mistaken what it is.
            guard let (hostID,host) = Self.host(part,layers: layers,read: read), (part.bone == "head") == headRoles.contains(host.role),
                  let art = hostPixels[hostID] ?? read(hostID), art.valid else { continue }
            let sx = Double(art.width) / host.w, sy = Double(art.height) / host.h
            guard let result = findPiece(art,part: part,toX: { ($0 - host.x) * sx },toY: { ($0 - host.y) * sy }) else { continue }
            let x0 = Double(result.x), y0 = Double(result.y), pw = Double(result.piece.width), ph = Double(result.piece.height)
            let order = layers.firstIndex { $0.id == hostID }.map(Double.init) ?? -1
            // Drawn just over its host, with its own pixels.
            let source = host.cutPiece(name: layerName(index,part),z: (host.z ?? order) + 0.5,x: host.x + x0 / sx,y: host.y + y0 / sy,w: pw / sx,h: ph / sy,
                atlas: .init(x: host.atlas.x + x0 / Double(art.width) * host.atlas.w,y: host.atlas.y + y0 / Double(art.height) * host.atlas.h,w: pw / Double(art.width) * host.atlas.w,h: ph / Double(art.height) * host.atlas.h))
            let window = pieceWindow(part)
            if source.x < window[0] || source.y < window[1] || source.x + source.w > window[2] || source.y + source.h > window[3] { continue }
            hostPixels[hostID] = result.host
            cuts.append(.init(source: source,pixels: result.piece,hostID: hostID,hostPixels: result.host))
        }
        for i in cuts.indices { cuts[i].hostPixels = hostPixels[cuts[i].hostID] ?? cuts[i].hostPixels }
        return cuts
    }
}
