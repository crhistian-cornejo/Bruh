import CoreGraphics

/// A diagram of Mermaid with every box and line in its place, as `bruh_diagram::Drawing` leaves it: here it is only painted.
nonisolated struct Drawing:Decodable, Hashable, Sendable {
    nonisolated enum Shape:String, Decodable, Sendable { case box, round, pill, circle, diamond, hexagon, slant, store, note, bar }
    nonisolated enum Tip:String, Decodable, Sendable { case none, arrow, open, cross, dot }
    nonisolated struct Node:Decodable, Hashable, Sendable { let x:Double, y:Double, w:Double, h:Double, shape:Shape, lines:[String] }
    nonisolated struct Edge:Decodable, Hashable, Sendable {
        let points:[[Double]], dashed:Bool, thick:Bool, curved:Bool, start:Tip, end:Tip, label:[String], at:[Double]
        var path:[CGPoint] { points.filter { $0.count == 2 }.map { CGPoint(x:$0[0],y:$0[1]) } }
        var spot:CGPoint { at.count == 2 ? CGPoint(x:at[0],y:at[1]) : .zero }
    }
    nonisolated struct Group:Decodable, Hashable, Sendable { let x:Double, y:Double, w:Double, h:Double, title:String }
    let title:String?, width:Double, height:Double, groups:[Group], edges:[Edge], nodes:[Node]
    /// What it says, for who cannot see it.
    var words:String { nodes.map { $0.lines.joined(separator:" ") }.filter { !$0.isEmpty }.joined(separator:", ") }
}
