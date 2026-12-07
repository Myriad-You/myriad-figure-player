import Foundation

/// shoulderSurface.ts: fuse proven painted skin seams in rest space, preserving every alpha byte.
public enum RigShoulderSurface {
    private struct Row { let x, y: Int, donors: [[UInt8]], strong: Bool }
    public static func fuse(torso: RigPlaybackDocument.Layer, body: RigContactRaster, arms: [RigAccessoryArtwork.Target]) -> RigContactRaster? {
        guard body.valid, torso.w.isFinite, torso.h.isFinite, torso.w > 0, torso.h > 0 else { return nil }
        func pixel(_ image: RigContactRaster, _ x: Double, _ y: Double) -> [UInt8]? {
            guard let x = Int(exactly: floor(x)), let y = Int(exactly: floor(y)), x >= 0, y >= 0, x < image.width, y < image.height else { return nil }
            let i = (y * image.width + x) * 4; return Array(image.pixels[i..<(i + 4)])
        }
        func skin(_ p: [UInt8]?) -> Bool { guard let p else { return false }; return p[3] >= 250 && RigShoulder.isSkinTone(Int(p[0]),Int(p[1]),Int(p[2])) }
        var output: [UInt8]?
        for target in arms {
            let arm = target.layer, image = target.image
            guard image.valid, [arm.x,arm.y,arm.w,arm.h].allSatisfy(\.isFinite), arm.w > 0, arm.h > 0,
                  let band = Int(exactly: max(6,floor(Double(body.width) / torso.w * arm.w * 0.055 + 0.5))), band < body.width else { continue }
            let direction = arm.x + arm.w / 2 < torso.x + torso.w / 2 ? 1 : -1
            var rows = [Row]()
            for y in 0..<body.height {
                let wy = torso.y + (Double(y) + 0.5) / Double(body.height) * torso.h
                if wy < arm.y || wy > arm.y + arm.h * 0.65 { continue }
                let startD = floor(((direction == 1 ? arm.x : arm.x + arm.w) - torso.x) / torso.w * Double(body.width))
                let endD = floor(((direction == 1 ? arm.x + arm.w : arm.x) - torso.x) / torso.w * Double(body.width))
                // Out-of-image candidates have no pixel; skip them without unbounded scanning.
                guard let start = Int(exactly: max(0,min(Double(body.width - 1),startD))), let end = Int(exactly: max(-1,min(Double(body.width),endD))),
                      direction == 1 ? startD < Double(body.width) && endD >= 0 : startD >= 0 && endD < Double(body.width) else { continue }
                var x = start
                while direction == 1 ? x <= end : x >= end {
                    defer { x += direction }
                    guard let edge = pixel(body,Double(x),Double(y)), edge[3] >= 16 else { continue }
                    let inside = pixel(body,Double(x + direction * band),Double(y)); if !skin(inside) { break }
                    var donors = [[UInt8]](), strong = true
                    for d in 0...band {
                        let wx = torso.x + (Double(x + direction * d) + 0.5) / Double(body.width) * torso.w
                        let donor = pixel(image,(wx - arm.x) / arm.w * Double(image.width),(wy - arm.y) / arm.h * Double(image.height))
                        let ordinary = skin(donor)
                        let highlight = donor.map { $0[3] >= 250 && $0[2] >= 220 && $0[0] >= $0[1] && $0[1] >= $0[2] && Int($0[0]) - Int($0[2]) >= 4 } ?? false
                        guard (ordinary || highlight), let donor, let inside, (0..<3).map({ abs(Int(donor[$0]) - Int(inside[$0])) }).max()! <= 35 else { break }
                        donors.append(donor); if !ordinary { strong = false }
                    }
                    if donors.count == band + 1 { rows.append(.init(x: x,y: y,donors: donors,strong: strong)) }
                    break
                }
            }
            let seeds = rows.filter(\.strong)
            if Double(seeds.count) < max(12,arm.h / torso.h * Double(body.height) * 0.15) { continue }
            var accepted = Set(seeds.map(\.y))
            for directionY in [1,-1] {
                var distance = Double.infinity, previous = -Double.infinity
                for row in directionY == 1 ? rows : Array(rows.reversed()) {
                    if abs(Double(row.y) - previous) != 1 { distance = .infinity }
                    distance = row.strong ? 0 : distance + 1
                    if distance <= Double(band) * 3 { accepted.insert(row.y) }; previous = Double(row.y)
                }
            }
            for row in rows where accepted.contains(row.y) {
                for d in 0..<band {
                    let i = (row.y * body.width + row.x + direction * d) * 4, t = max(0,Double(d - 2) / Double(band - 2)), mix = t * t * (3 - 2 * t)
                    if output == nil { output = body.pixels }
                    for c in 0..<3 { output![i + c] = UInt8(floor(Double(row.donors[d][c]) * (1 - mix) + Double(body.pixels[i + c]) * mix + 0.5)) }
                }
            }
        }
        return output.map { .init(width: body.width,height: body.height,pixels: $0) }
    }
}
