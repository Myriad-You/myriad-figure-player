import Foundation

/// hiddenNeck.ts, hiddenSkin.ts and hiddenHair.ts: what a turning head uncovers, repainted at bind
/// time on the CPU as a rigger paints it. Each returns nil when it has nothing to change.
enum RigHiddenMaterial {
    typealias Cover = (layer: RigLayerBounds, image: RigContactRaster)

    /// The neck goes on up behind the face as a neck: its two sides, read where it shows whole below
    /// the chin, carried straight up; the rest of the field the face hides is cleared.
    static func trimNeck(neck: RigLayerBounds, image: RigContactRaster, face: RigLayerBounds, faceImage: RigContactRaster) -> RigContactRaster? {
        let width = image.width, height = image.height, pixels = image.pixels
        guard width >= 2, height >= 2, pixels.count == width * height * 4, faceImage.pixels.count == faceImage.width * faceImage.height * 4 else { return nil }
        func canvasX(_ column: Int) -> Double { neck.x + (Double(column) + 0.5) * neck.w / Double(width) }
        func canvasY(_ line: Int) -> Double { neck.y + (Double(line) + 0.5) * neck.h / Double(height) }
        func faceCovers(_ x: Double, _ y: Double) -> Bool {
            guard let fx = RigPixelMasks.index((x - face.x) / face.w * Double(faceImage.width)), let fy = RigPixelMasks.index((y - face.y) / face.h * Double(faceImage.height)),
                  fx >= 0, fy >= 0, fx < faceImage.width, fy < faceImage.height else { return false }
            return faceImage.pixels[(fy * faceImage.width + fx) * 4 + 3] >= 128
        }
        var spans = [(y: Double, left: Double, right: Double)](), hidden = false
        for line in 0..<height {
            let y = canvasY(line)
            var left = Double.infinity, right = -Double.infinity
            for column in 0..<width where pixels[(line * width + column) * 4 + 3] >= 128 {
                let x = canvasX(column)
                if faceCovers(x,y) { hidden = true; continue }
                left = min(left,x); right = max(right,x)
            }
            if right - left > 2 { spans.append((y,left,right)) }
        }
        guard hidden, spans.count >= 3 else { return nil }
        // Beside the jaw a sliver of neck can show rows before the chin ends; those are not its sides.
        let widths = spans.map { $0.right - $0.left }.sorted(), typical = widths[widths.count / 2]
        let whole = spans.filter { $0.right - $0.left >= 0.7 * typical }
        guard whole.count >= 3 else { return nil }
        let read = Array(whole.prefix(max(3,RigHeadTurn.jsRound(Double(whole.count) * 0.3))))
        let leftSide = fitLine(read.map { ($0.y,$0.left) }), rightSide = fitLine(read.map { ($0.y,$0.right) })
        let topY = read[0].y, readWidth = read[0].right - read[0].left
        var out = pixels
        for line in 0..<height {
            let y = canvasY(line), rise = min(y,topY)
            var left = leftSide(rise), right = rightSide(rise)
            let middle = (left + right) / 2, half = min((right - left) / 2,readWidth * 1.3 / 2)
            left = middle - half; right = middle + half
            for column in 0..<width {
                let at = (line * width + column) * 4 + 3
                if out[at] == 0 { continue }
                let x = canvasX(column)
                if !faceCovers(x,y) { continue }
                let outside = max(left - x,x - right)
                if outside > 0 { out[at] = RigPixelMasks.byte(Double(out[at]) * max(0,1 - outside / 2)) }
            }
        }
        return .init(width: width,height: height,pixels: out)
    }
    /// Least-squares line through (t, value) pairs.
    private static func fitLine(_ points: [(Double, Double)]) -> (Double) -> Double {
        let n = Double(points.count)
        var st = 0.0, sv = 0.0, stt = 0.0, stv = 0.0
        for (t,v) in points { st += t; sv += v; stt += t * t; stv += t * v }
        let denominator = n * stt - st * st, slope = abs(denominator) > 1e-9 ? (n * stv - st * sv) / denominator : 0
        let intercept = (sv - slope * st) / n
        return { intercept + slope * $0 }
    }

    /// The face under the hair is skin and only skin: a colour plane fitted on the skin that shows near
    /// it, its darkest tenth left out, fills what the fringe and headwear cover, feathered at the edge where
    /// that is lighter; the shadow there goes at once.
    static func fillSkin(face: RigLayerBounds, image: RigContactRaster, covers: [Cover]) -> RigContactRaster? {
        let width = image.width, height = image.height, pixels = image.pixels
        guard width >= 4, height >= 4, pixels.count == width * height * 4 else { return nil }
        let pixelX = face.w / Double(width), count = width * height
        let covered = RigPixelMasks.covered(face,width: width,height: height,by: covers,threshold: 230)
        var hidden = [UInt8](repeating: 0,count: count), hiddenCount = 0
        for p in 0..<count where covered[p] != 0 && pixels[p * 4 + 3] > 64 { hidden[p] = 1; hiddenCount += 1 }
        guard hiddenCount > 0 else { return nil }
        let reach = max(1,RigHeadTurn.jsRound(0.2 * face.w / pixelX)), nearHidden = RigPixelMasks.dilate(hidden,width: width,height: height,radius: reach)
        let edge = max(1,RigHeadTurn.jsRound(4 / pixelX))
        let inner = RigPixelMasks.erode(pixels.indices.filter { $0 % 4 == 3 }.map { pixels[$0] > 250 ? 1 : 0 },width: width,height: height,radius: edge)
        var samples = [Int](), lightness = [Double]()
        for p in 0..<count where inner[p] != 0 && covered[p] == 0 && nearHidden[p] != 0 { samples.append(p); lightness.append(RigPixelMasks.lightness(pixels,p)) }
        guard samples.count >= 200 else { return nil }
        let shadow = quantile(lightness,0.1), skin = samples.indices.filter { lightness[$0] >= shadow }.map { samples[$0] }
        let field = (0..<3).map { fitPlane(skin,pixels,$0,width,height) }
        let distance = RigPixelMasks.insideDistance(hidden,width: width,height: height), feather = max(1,6 / pixelX)
        var out = pixels
        for p in 0..<count where hidden[p] != 0 {
            let x = p % width, y = (p - x) / width
            let value = field.map { max($0.low,min($0.high,$0.a + $0.b * Double(x) + $0.c * Double(y))) }
            // hiddenSkin.ts:93 at 8bcdba129 (3f8a878d9): the edge of what is hidden is where the hair's shadow is darkest, so a
            // pixel darker than the fitted skin goes all at once instead of feathering.
            let darker = Double(pixels[p * 4]) * 0.299 + Double(pixels[p * 4 + 1]) * 0.587 + Double(pixels[p * 4 + 2]) * 0.114 < value[0] * 0.299 + value[1] * 0.587 + value[2] * 0.114
            let weight = darker ? 1 : min(1,Double(distance[p]) / feather)
            for channel in 0..<3 {
                out[p * 4 + channel] = RigPixelMasks.byte(Double(pixels[p * 4 + channel]) * (1 - weight) + value[channel] * weight)
            }
        }
        return .init(width: width,height: height,pixels: out)
    }
    /// clearHiddenTemples: beside the eyes and above them the head is hair, down to the eyes' height. What the hair
    /// covers there is cleared, outline and all, so the back hair behind the face shows; a column where skin shows at
    /// rest keeps its skin from that height down. Nothing that shows at rest changes. Nil when nothing is cleared.
    static func clearTemples(face: RigLayerBounds, image: RigContactRaster, covers: [Cover], eyeL: RigEyeAnchor, eyeR: RigEyeAnchor) -> RigContactRaster? {
        let width = image.width, height = image.height, pixels = image.pixels
        guard width >= 4, height >= 4, pixels.count == width * height * 4 else { return nil }
        let pixelX = face.w / Double(width), pixelY = face.h / Double(height), count = width * height
        let covered = RigPixelMasks.covered(face,width: width,height: height,by: covers,threshold: 230)
        // The highest skin that shows in each column.
        let seen = (0..<width).map { x in (0..<height).first { y in covered[y * width + x] == 0 && pixels[(y * width + x) * 4 + 3] > 192 } ?? height }
        let reach = max(0,RigHeadTurn.jsRound(8 / pixelX))
        var temple = [UInt8](repeating: 0,count: count), any = false
        for x in 0..<width {
            let canvasX = face.x + (Double(x) + 0.5) * pixelX
            guard let eyeY = canvasX < eyeL.x0 ? eyeL.y0 : canvasX > eyeR.x1 ? eyeR.y0 : nil else { continue }
            let rows = ((eyeY - face.y) / pixelY).rounded(.down)
            var limit = rows < Double(height) ? (rows.isFinite ? Int(rows) : 0) : height
            for k in max(0,x - reach)...min(width - 1,x + reach) { limit = min(limit,seen[k]) }
            for y in 0..<max(0,limit) {
                let p = y * width + x
                if covered[p] != 0 && pixels[p * 4 + 3] > 0 { temple[p] = 1; any = true }
            }
        }
        guard any else { return nil }
        // It fades in from the skin that stays, and goes all at once out to the drawing's edge.
        let cleared = (0..<count).map { temple[$0] != 0 || pixels[$0 * 4 + 3] == 0 ? UInt8(1) : 0 }
        let distance = RigPixelMasks.insideDistance(cleared,width: width,height: height), feather = max(1,6 / pixelX)
        var out = pixels
        for p in 0..<count where temple[p] != 0 { out[p * 4 + 3] = RigPixelMasks.byte(Double(pixels[p * 4 + 3]) * (1 - min(1,Double(distance[p]) / feather))) }
        return .init(width: width,height: height,pixels: out)
    }
    private static func fitPlane(_ samples: [Int], _ pixels: [UInt8], _ channel: Int, _ width: Int, _ height: Int) -> (a: Double, b: Double, c: Double, low: Double, high: Double) {
        // Normal equations for value ≈ a + b·x + c·y, coordinates centred and scaled.
        var n = 0.0, sx = 0.0, sy = 0.0, sxx = 0.0, syy = 0.0, sxy = 0.0, sv = 0.0, sxv = 0.0, syv = 0.0, values = [Double]()
        for p in samples {
            let x = Double(p % width) / Double(width) - 0.5, y = Double(p / width) / Double(height) - 0.5, v = Double(pixels[p * 4 + channel])
            values.append(v)
            n += 1; sx += x; sy += y; sxx += x * x; syy += y * y; sxy += x * y; sv += v; sxv += x * v; syv += y * v
        }
        let s = solve3([[n,sx,sy],[sx,sxx,sxy],[sy,sxy,syy]],[sv,sxv,syv])
        return (s.0 - s.1 * 0.5 - s.2 * 0.5,s.1 / Double(width),s.2 / Double(height),quantile(values,0.05),quantile(values,0.95))
    }
    static func solve3(_ m: [[Double]], _ v: [Double]) -> (Double, Double, Double) {
        func det(_ q: [[Double]]) -> Double {
            q[0][0] * (q[1][1] * q[2][2] - q[1][2] * q[2][1]) - q[0][1] * (q[1][0] * q[2][2] - q[1][2] * q[2][0]) + q[0][2] * (q[1][0] * q[2][1] - q[1][1] * q[2][0])
        }
        let d = det(m)
        if abs(d) < 1e-9 { return (v[0] / max(1,m[0][0]),0,0) }
        func replace(_ column: Int) -> [[Double]] { m.enumerated().map { r,row in row.enumerated().map { k,cell in k == column ? v[r] : cell } } }
        return (det(replace(0)) / d,det(replace(1)) / d,det(replace(2)) / d)
    }
    public static func quantile(_ values: [Double], _ share: Double) -> Double {
        let sorted = values.sorted()
        return sorted[min(sorted.count - 1,max(0,Int(floor(share * Double(sorted.count)))))]
    }

    /// Behind the head the back hair is the inside of the hair in its own shadow: what the face, ears
    /// and neck cover takes one dark tone read from what shows, blending into the drawn hair at its edge.
    static func shadeBackHair(hair: RigLayerBounds, image: RigContactRaster, head: [Cover]) -> RigContactRaster? {
        let width = image.width, height = image.height, pixels = image.pixels
        guard width >= 4, height >= 4, pixels.count == width * height * 4 else { return nil }
        let pixelX = hair.w / Double(width), count = width * height
        let covered = RigPixelMasks.covered(hair,width: width,height: height,by: head,threshold: 230)
        var shows = [Int](), hidden = 0
        for p in 0..<count where pixels[p * 4 + 3] >= 250 { if covered[p] != 0 { hidden += 1 } else { shows.append(p) } }
        guard hidden > 0, shows.count >= 200 else { return nil }
        // A stable sort, as Array.prototype.sort is: equal tones keep pixel order.
        let tone = shows.map { RigPixelMasks.lightness(pixels,$0) }
        let order = shows.indices.sorted { tone[$0] != tone[$1] ? tone[$0] < tone[$1] : $0 < $1 }.map { shows[$0] }
        let shadow = Array(order[Int(floor(Double(order.count) * 0.05))..<Int(ceil(Double(order.count) * 0.15))])
        let inner = (0..<3).map { channel in shadow.reduce(0.0) { $0 + Double(pixels[$1 * 4 + channel]) } / Double(shadow.count) }
        let distance = RigPixelMasks.insideDistance(covered,width: width,height: height), feather = max(1,8 / pixelX)
        var out = pixels
        for p in 0..<count where covered[p] != 0 && pixels[p * 4 + 3] != 0 {
            let weight = min(1,Double(distance[p]) / feather)
            for channel in 0..<3 { out[p * 4 + channel] = RigPixelMasks.byte(Double(pixels[p * 4 + channel]) * (1 - weight) + inner[channel] * weight) }
        }
        return .init(width: width,height: height,pixels: out)
    }
}
