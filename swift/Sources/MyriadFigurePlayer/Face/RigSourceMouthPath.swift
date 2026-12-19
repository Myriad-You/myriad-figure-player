import Foundation

extension RigSourceMouth {
    public static func path(_ kind: Kind) -> [Point] {
        switch kind {
        case .open, .narrow: return [.init(-0.2,-0.82),.init(0.22,-0.8),.init(0.54,-0.62),.init(0.7,-0.27),.init(0.67,0.2),.init(0.48,0.58),.init(0.15,0.78),.init(-0.2,0.76),.init(-0.5,0.56),.init(-0.67,0.19),.init(-0.68,-0.28),.init(-0.51,-0.63)]
        case .wide: return [.init(-0.93,-0.06),.init(-0.76,-0.36),.init(-0.4,-0.53),.init(0,-0.55),.init(0.4,-0.53),.init(0.76,-0.36),.init(0.93,-0.06),.init(0.8,0.26),.init(0.4,0.46),.init(0,0.5),.init(-0.4,0.46),.init(-0.8,0.26)]
        case .round: return [.init(-0.4,-0.77),.init(-0.08,-0.91),.init(0.28,-0.79),.init(0.53,-0.51),.init(0.62,-0.08),.init(0.55,0.38),.init(0.3,0.72),.init(-0.04,0.86),.init(-0.36,0.72),.init(-0.58,0.39),.init(-0.62,-0.06),.init(-0.57,-0.46)]
        case .cry: return [.init(-0.88,-0.18),.init(-0.78,-0.48),.init(-0.51,-0.61),.init(-0.25,-0.45),.init(0,-0.23),.init(0.24,-0.46),.init(0.53,-0.59),.init(0.8,-0.46),.init(0.9,-0.14),.init(0.84,0.25),.init(0.61,0.54),.init(0.26,0.66),.init(-0.08,0.69),.init(-0.43,0.63),.init(-0.73,0.48),.init(-0.89,0.18)]
        case .maniac:
            var output: [Point] = []
            cubic(&output,[-0.82,-0.62],[-0.5,-0.79],[0.5,-0.79],[0.82,-0.62])
            cubic(&output,[0.82,-0.62],[0.85,-0.18],[0.75,0.45],[0.5,0.72])
            cubic(&output,[0.5,0.72],[0.31,1.05],[-0.31,1.05],[-0.5,0.72])
            cubic(&output,[-0.5,0.72],[-0.75,0.45],[-0.85,-0.18],[-0.82,-0.62])
            return output
        case .silly:
            var output: [Point] = []
            cubic(&output,[-0.72,-0.36],[-0.5,-0.58],[-0.2,-0.48],[0,-0.38])
            cubic(&output,[0,-0.38],[0.2,-0.5],[0.5,-0.58],[0.72,-0.34])
            cubic(&output,[0.72,-0.34],[0.68,0.2],[0.42,0.68],[0,0.79])
            cubic(&output,[0,0.79],[-0.42,0.67],[-0.68,0.2],[-0.72,-0.36])
            return output
        }
    }
    private static func cubic(_ output: inout [Point], _ from: Point, _ a: Point, _ b: Point, _ to: Point) {
        if output.isEmpty { output.append(from) }
        for step in 1...7 {
            let t = Double(step) / 7, inverse = 1 - t
            let fw = inverse * inverse * inverse, aw = 3 * inverse * inverse * t, bw = 3 * inverse * t * t, tw = t * t * t
            output.append(.init(from.x * fw + a.x * aw + b.x * bw + to.x * tw,from.y * fw + a.y * aw + b.y * bw + to.y * tw))
        }
    }
}
