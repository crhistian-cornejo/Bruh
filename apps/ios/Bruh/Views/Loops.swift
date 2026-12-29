import SwiftUI

/// Five by five dots with a soft diagonal sweep every two seconds: something at work, as on the computer.
struct Matrix:View {
    var size:CGFloat = 18
    var color = Color.ink
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(Store.self) private var store:Store?
    /// Without a line to the computer nobody knows whether it still works: the dots stay as they are.
    private var still:Bool { reduced || store?.reach.lost == true }
    var body:some View {
        TimelineView(.animation(minimumInterval:1/20,paused:still)) { time in
            let turn = still ? 0 : (time.date.timeIntervalSinceReferenceDate/2).truncatingRemainder(dividingBy:1)
            Canvas { context,box in
                let cell = box.width/5, dot = cell*0.62
                for band in 0..<5 {
                    var path = Path()
                    for row in 0..<5 { for column in 0..<5 where (row+column) % 5 == band {
                        path.addEllipse(in:CGRect(x:CGFloat(column)*cell+(cell-dot)/2,y:CGFloat(row)*cell+(cell-dot)/2,width:dot,height:dot))
                    } }
                    let wave = 0.5+0.5*cos((turn-Double(band+1)/5)*2 * .pi)
                    context.fill(path,with:.color(color.opacity(0.14+0.72*wave*wave)))
                }
            }
        }
        .frame(width:size,height:size).accessibilityHidden(true)
    }
}

/// Words that shine while something runs: a soft light crosses them every couple of seconds. Moved by the render server.
struct Shimmer:ViewModifier {
    @State private var across = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    func body(content:Content) -> some View {
        content.mask {
            if reduced { Rectangle() }
            else {
                LinearGradient(stops:[.init(color:.black.opacity(0.42),location:0.3),.init(color:.black,location:0.5),.init(color:.black.opacity(0.42),location:0.7)],
                               startPoint:UnitPoint(x:across ? 0.9 : -1.6,y:0.5),endPoint:UnitPoint(x:across ? 2.6 : 0.1,y:0.5))
                    .onAppear { withAnimation(.linear(duration:1.9).repeatForever(autoreverses:false)) { across = true } }
            }
        }
    }
}
