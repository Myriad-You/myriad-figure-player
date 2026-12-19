import Foundation

/// Numbers as the TypeScript player computes and writes them, so both players agree to the last bit.
public enum RigJS {
    /// Math.hypot as V8 computes it: scaled by the largest, Kahan-summed.
    public static func hypot(_ values: Double...) -> Double { hypot(values) }
    public static func hypot(_ values: [Double]) -> Double {
        let magnitudes = values.map(abs), maximum = magnitudes.max() ?? 0
        if maximum == .infinity { return .infinity }
        if values.contains(where: \.isNaN) { return .nan }
        if maximum == 0 { return 0 }
        var sum = 0.0, compensation = 0.0
        for m in magnitudes {
            let n = m / maximum, summand = n * n - compensation, preliminary = sum + summand
            compensation = (preliminary - sum) - summand; sum = preliminary
        }
        return sqrt(sum) * maximum
    }
    /// A number as JavaScript's `String(n)` writes it.
    public static func number(_ value: Double) -> String {
        if value.isNaN { return "NaN" }; if value == .infinity { return "Infinity" }; if value == -.infinity { return "-Infinity" }; if value == 0 { return "0" }
        let negative = value < 0, raw = String(abs(value)), parts = raw.split(separator: "e"), mantissa = String(parts[0])
        guard parts.count == 2, let exponent = Int(parts[1]) else { return (negative ? "-" : "") + (mantissa.hasSuffix(".0") ? String(mantissa.dropLast(2)) : mantissa) }
        let coefficient = mantissa.hasSuffix(".0") ? String(mantissa.dropLast(2)) : mantissa
        if exponent < -6 || exponent >= 21 { return (negative ? "-" : "") + coefficient + "e" + (exponent >= 0 ? "+" : "") + String(exponent) }
        let digits = coefficient.replacingOccurrences(of: ".",with: ""), point = exponent + 1, text: String
        if point <= 0 { text = "0." + String(repeating: "0",count: -point) + digits }
        else if point >= digits.count { text = digits + String(repeating: "0",count: point - digits.count) }
        else { let index = digits.index(digits.startIndex,offsetBy: point); text = String(digits[..<index]) + "." + String(digits[index...]) }
        return (negative ? "-" : "") + text
    }
    /// String.prototype.trim: JavaScript's whitespace and line terminators off both ends.
    public static func trim(_ text: String) -> String {
        let scalars = text.unicodeScalars.drop(while: isWhitespace).reversed().drop(while: isWhitespace).reversed()
        return String(String.UnicodeScalarView(scalars))
    }
    public static func isWhitespace(_ scalar: Unicode.Scalar) -> Bool {
        let n = scalar.value
        return (9...13).contains(n) || [0x20,0xa0,0x1680,0x2028,0x2029,0x202f,0x205f,0x3000,0xfeff].contains(n) || (0x2000...0x200a).contains(n)
    }
}
