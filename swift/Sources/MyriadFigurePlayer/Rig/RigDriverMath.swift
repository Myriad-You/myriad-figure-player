import Foundation

/// The number guards every driver contributor shares (performanceExpression.ts); how an app mixes its
/// contributors extends this.
public enum RigDriverMath {
    public static func finite(_ value: Double) -> Double { value.isFinite ? value : 0 }
    public static func bounded(_ value: Double, _ lower: Double, _ upper: Double) -> Double { value.isFinite ? min(upper,max(lower,value)) : lower }
    public static func unit(_ value: Double) -> Double { bounded(value,0,1) }
}
