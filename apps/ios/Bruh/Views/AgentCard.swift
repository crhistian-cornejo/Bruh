import SwiftUI

/// Who an agent is, as the card of the computer says it: what it answers with, what it is for and what its tasks have spent.
struct AgentCard:View {
    let agent:Agent
    /// Over a long press there is no room for the name twice, nor for a finger on the bars.
    var named = false
    @Environment(Store.self) private var store
    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            VStack(alignment:.leading,spacing:5) {
                if named { Text(agent.name).font(.headline) }
                HStack(spacing:6) {
                    if let client = agent.client, Marks.image(client) != nil { ClientMark(client:client,size:14) }
                    Text(model).lineLimit(1)
                }
                .font(.footnote).foregroundStyle(Color.ink2)
            }
            if !agent.role.isEmpty { Text(agent.role).font(.subheadline).lineLimit(3) }
            Rectangle().fill(Color.line).frame(height:1)
            Tokens(spent:agent.spent ?? Spending())
        }
        .frame(maxWidth:.infinity,alignment:.leading).accessibilityElement(children:.contain)
        .task { if store.editable && store.setup == nil { await store.loadSetup() } }
    }
    private var model:String {
        let level = agent.engine.flatMap { engine in store.setup?.model(engine)?.levels.first { $0.id == engine.effort }?.name }
        return level.map { agent.model+" · "+$0 } ?? agent.model
    }
    /// As the computer shortens them.
    static func short(_ n:Int) -> String {
        n < 1000 ? "\(n)" : n < 1_000_000 ? String(localized:"\(n/1000) mil") : (Double(n)/1e6).formatted(.number.precision(.fractionLength(1)))+" M"
    }
}

/// One thin bar for each task, the last one in the theme's colour. A finger over them says what each spent.
private struct Tokens:View {
    let spent:Spending
    @State private var picked:Int?
    private let tall = 56.0
    /// The computer keeps room for this many, so that a new agent's bars stay thin.
    private let room = 16
    var body:some View {
        let bars = spent.bars, most = max(bars.max() ?? 1,1)
        VStack(alignment:.leading,spacing:7) {
            HStack(alignment:.firstTextBaseline) {
                Text("Tokens").foregroundStyle(Color.ink2)
                Spacer()
                if spent.total > 0 { Text(AgentCard.short(spent.total)).fontWeight(.semibold) }
                else { Text(spent.now ? String(localized:"Contando…") : String(localized:"Aún sin gasto")).foregroundStyle(Color.ink3) }
            }
            .font(.footnote)
            if spent.total > 0 {
                GeometryReader { space in
                    let step = space.size.width/Double(room)
                    ZStack(alignment:.bottomLeading) {
                        Rectangle().fill(Color.line).frame(height:1)
                        HStack(alignment:.bottom,spacing:0) {
                            ForEach(Array(bars.enumerated()),id:\.offset) { place,n in
                                UnevenRoundedRectangle(topLeadingRadius:3,topTrailingRadius:3)
                                    .fill(place == (picked ?? bars.count-1) ? Color.accent : Color.ink.opacity(0.18))
                                    .frame(width:max(min(step-3,12),3),height:n <= 0 ? 0 : max(Double(n)/Double(most)*(tall-2),3))
                                    .frame(width:step,alignment:.leading)
                            }
                        }
                        .padding(.bottom,1)
                    }
                    .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.bottomLeading)
                    .contentShape(.rect)
                    // Sideways only: up and down the page goes on scrolling.
                    .gesture(DragGesture(minimumDistance:8).onChanged { pick($0.location.x,step) }.onEnded { _ in picked = nil })
                    .onTapGesture { pick($0.x,step) }
                }
                .frame(height:tall)
                HStack {
                    Text(label).contentTransition(.numericText())
                    Spacer()
                    Text(spent.tasks > 0 ? String(localized:"\(spent.tasks) tareas") : "")
                }
                .font(.caption).foregroundStyle(Color.ink2).monospacedDigit()
            }
        }
        .onChange(of:picked) { _,now in if now != nil { Haptics.play(.select) } }
        .accessibilityElement(children:.ignore).accessibilityLabel("Tokens")
        .accessibilityValue(spent.total == 0 ? String(localized:"Aún sin gasto") : String(localized:"\(AgentCard.short(spent.total)) en total. \(label)"))
    }
    private func pick(_ x:Double,_ step:Double) { picked = min(max(Int(x/step),0),spent.bars.count-1) }
    private var label:String {
        let last = spent.bars.count-1, place = picked ?? last
        guard place >= 0, place <= last else { return "" }
        let back = last-place
        let name = back == 0 ? (spent.now ? String(localized:"Ahora") : String(localized:"Última")) : String(localized:"Hace \(back)")
        return "\(name) · \(AgentCard.short(spent.bars[place]))"
    }
}
