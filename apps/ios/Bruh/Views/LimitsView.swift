import SwiftUI

/// What is left of each plan, and whether it is being spent faster than it comes back.
struct LimitsView:View {
    @Environment(Store.self) private var store
    var body:some View {
        let usage = store.room?.usage ?? []
        Screen {
            TitleBar(title:"Límites")
        } content: {
            if store.room == nil { Waiting() }
            else if usage.isEmpty { Empty(mood:.unsure,title:String(localized:"Sin datos todavía"),text:String(localized:"Cuando tu ordenador sepa cuánto queda de tus planes, lo verás aquí.")).padding(.top,90) }
            else {
                let pools = usage.map(\.pool).reduce(into:[String]()) { if !$0.contains($1) { $0.append($1) } }
                VStack(spacing:10) { ForEach(pools,id:\.self) { pool in PlanCard(pool:pool,all:usage.filter { $0.pool == pool }) } }
            }
        }
    }
}

/// The mark of who provides the plan, the computer's own.
private struct Logo:View {
    let name:String
    var body:some View {
        let low = name.lowercased()
        // ChatGPT's plan is what Codex spends.
        let client = low.contains("chatgpt") || low.contains("openai") ? "codex" : ["claude","codex","devin","cursor","grok","antigravity","opencode"].first { low.contains($0) }
        if let client, Marks.image(client) != nil { ClientMark(client:client,size:26) }
        else { AgentFace(seed:name,size:26) }
    }
}

/// A plan in one look: a ring for each of its terms, the first one outside, and beside them the same in figures.
private struct PlanCard:View {
    let pool:String, all:[Usage]
    @State private var shown = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var name:String { all.first?.name ?? "" }
    /// Two pools of the same client say whose they are instead of the subscription.
    private var plan:String { all.first { !$0.plan.isEmpty }?.plan ?? (pool == name ? "" : name) }
    var body:some View {
        HStack(spacing:18) {
            ZStack {
                ForEach(Array(all.prefix(3).enumerated()),id:\.offset) { at,one in
                    Ring(left:shown ? one.left : 0,even:one.even(),ink:one.tone(at)).padding(CGFloat(at)*10)
                }
                Logo(name:name)
            }
            .frame(width:104,height:104).accessibilityHidden(true)
            VStack(alignment:.leading,spacing:6) {
                HStack(alignment:.firstTextBaseline,spacing:6) {
                    Text(pool).font(.headline)
                    if !plan.isEmpty { Text(plan).font(.footnote).foregroundStyle(Color.ink2) }
                }
                .lineLimit(1).accessibilityElement(children:.combine).accessibilityAddTraits(.isHeader)
                ForEach(Array(all.enumerated()),id:\.offset) { at,one in line(one,at) }
            }
            .frame(maxWidth:.infinity,alignment:.leading)
        }
        .padding(16).surface().dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .onAppear { if reduced { shown = true } else { withAnimation(.smooth(duration:0.9).delay(0.05)) { shown = true } } }
    }
    private func line(_ one:Usage,_ at:Int) -> some View {
        HStack(alignment:.firstTextBaseline,spacing:8) {
            // Which ring it is.
            Circle().fill(one.tone(at)).frame(width:8,height:8).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
            Text(shown ? one.left : 0,format:.percent.precision(.fractionLength(0))).font(.figure(20)).foregroundStyle(one.fast ? Color.rose : .ink).contentTransition(.numericText(value:shown ? one.left : 0)).fixedSize()
            Text(one.term).font(.footnote).foregroundStyle(Color.ink2).lineLimit(1).minimumScaleFactor(0.75)
            Spacer(minLength:4)
            if let wait = one.wait {
                HStack(spacing:3) { Image(systemName:"arrow.clockwise").imageScale(.small); Text(wait) }.font(.footnote.monospacedDigit()).foregroundStyle(Color.ink2).fixedSize()
            }
        }
        .accessibilityElement(children:.ignore).accessibilityLabel(one.term)
        .accessibilityValue([one.left.formatted(.percent.precision(.fractionLength(0))),one.even() == nil ? nil : one.fast ? String(localized:"vas deprisa") : String(localized:"buen ritmo"),one.wait].compactMap(\.self).joined(separator:", "))
    }
}

private extension Usage {
    /// What it counts for, when it is not for all the models: what comes after the dot.
    private var some:String? { span.range(of:" · ").map { String(span[$0.upperBound...]) } }
    /// Antigravity gives two that have nothing to do with each other: that of Gemini and that of the models of others.
    var pool:String { name != "Antigravity" ? name : some == nil ? "Gemini" : String(localized:"\("Claude") y \("GPT")") }
    /// How long it lasts, in the language of the phone.
    var term:String {
        let long = minutes == 0 ? span.components(separatedBy:" · ")[0] : minutes == 10_080 ? String(localized:"Semana") : Duration.seconds(minutes*60).formatted(.units(allowed:[.days,.hours,.minutes],width:.wide,maximumUnitCount:1))
        return name == "Antigravity" || some == nil ? long : "\(long) · \(some ?? "")"
    }
    /// Spent sooner than it comes back.
    var fast:Bool { even().map { left+0.02 < $0 } ?? false }
    /// Until it is whole again, in its largest unit.
    var wait:String? {
        guard let resets else { return nil }
        return Duration.seconds(max(60,resets-Date.now.timeIntervalSince1970)).formatted(.units(allowed:[.days,.hours,.minutes],width:.narrow,maximumUnitCount:1))
    }
    /// The ink, paler ring by ring; rose for the one that runs out too soon.
    func tone(_ at:Int) -> Color { fast ? .rose : .ink.opacity([0.9,0.58,0.38][min(at,2)]) }
}

/// What is left, round; a notch says where it would be if it were spent evenly.
private struct Ring:View {
    let left:Double, even:Double?, ink:Color
    var body:some View {
        ZStack {
            Circle().inset(by:3.5).stroke(Color.primary.opacity(0.1),lineWidth:7)
            Circle().inset(by:3.5).trim(from:0,to:max(0.001,left)).stroke(ink,style:StrokeStyle(lineWidth:7,lineCap:.round)).rotationEffect(.degrees(-90))
            if let even {
                GeometryReader { box in
                    Capsule().fill(Color.ink).frame(width:2.5,height:9).padding(.horizontal,1.5).background(Color.slab).position(x:box.size.width/2,y:3.5)
                }
                .rotationEffect(.degrees(360*even))
            }
        }
    }
}
