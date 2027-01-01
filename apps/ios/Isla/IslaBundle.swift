import ActivityKit
import SwiftUI
import WidgetKit

@main struct IslaBundle:WidgetBundle { var body:some Widget {
    BruhIsland()
    PullsWidget()
    IssuesWidget()
    AgentsWidget()
} }

/// Who is at work, with the marks of each, the time and a row for each one; what waits or has ended, on a card with its button; and
/// with none of them, he on one side and, on the other, the wave of the song or the sign of a task, as in the notch of the computer.
struct BruhIsland:Widget {
    /// What the system leaves between a region and the edge of the open island.
    private static let margin:CGFloat = 24
    var body:some WidgetConfiguration {
        ActivityConfiguration(for:BruhAttributes.self) { it in
            Group {
                if let crew = it.state.crew { Working(crew:crew,step:it.state.step,stale:it.isStale).padding(.horizontal,18).padding(.vertical,14).modifier(Night()) }
                else if let errand = it.state.errand, errand.button != nil { Ask(errand:errand).padding(16).modifier(Night()) }
                else if let errand = it.state.errand { Notice(state:it.state,errand:errand,computer:it.attributes.computer,stale:it.isStale).modifier(Night()) }
                else { Banner(state:it.state,computer:it.attributes.computer,stale:it.isStale).modifier(Night()) }
            }
            // The grain of the notch melts into black, so all of them are read in white, day and night.
            .background { Woven(cloth:cloth(it.state),step:it.state.step,end:52).opacity(it.isStale ? 0.5 : 1) }
            .activityBackgroundTint(Color.black.opacity(0.74)).widgetURL(link(it.state))
        } dynamicIsland:{ it in
            let state = it.state, errand = state.errand, crew = state.crew, card = errand?.button == nil ? nil : errand
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    if let crew { Count(crew:crew,stale:it.isStale).padding(.leading,4).padding(.trailing,4).padding(.top,2) }
                    else if card == nil { Dancer(state:state,size:46).padding(.leading,2) }
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Group {
                        if let crew { Clock(crew:crew,step:state.step,stale:it.isStale).padding(.top,2) }
                        else if card != nil { EmptyView() }
                        else if let errand { Sign(errand:errand,stale:it.isStale,size:22) }
                        else { Bars(state:state,count:7,stale:it.isStale).frame(width:46,height:32) }
                    }
                    .padding(.trailing,4).frame(maxHeight:crew == nil && card == nil ? .infinity : nil)
                    // Behind the whole island: it goes past its region to the edge, where the system cuts it with its shape.
                    .background(alignment:.topTrailing) {
                        Woven(cloth:cloth(state),step:state.step,end:60).frame(width:188,height:196).offset(x:Self.margin,y:-Self.margin).opacity(it.isStale ? 0.5 : 1)
                    }
                }
                DynamicIslandExpandedRegion(.center) {
                    if crew != nil || card != nil { EmptyView() }
                    else if let errand { Heading(errand:errand,stale:it.isStale,center:true) }
                    else { Names(state:state,center:true) }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    if let crew { Rows(crew:crew,step:state.step,stale:it.isStale).padding(.horizontal,6).padding(.top,4) }
                    else if let card { Ask(errand:card).padding(.horizontal,6) }
                    else if let errand { Place(errand:errand,stale:it.isStale).padding(.horizontal,6).padding(.top,6) }
                    else { Way(state:state,stale:it.isStale).padding(.horizontal,6).padding(.top,4) }
                }
            } compactLeading:{
                  if let crew { Pair(crew:crew) }
                  else if let client = card?.client { Mark(client:client,size:19) }
                  else { Dancer(state:state,size:23) }
              }
              compactTrailing:{
                  Group {
                      if let crew { Clock(crew:crew,step:state.step,stale:it.isStale,small:true) }
                      else if let errand { Sign(errand:errand,stale:it.isStale,size:14) }
                      else { Bars(state:state,count:5,stale:it.isStale).frame(width:24,height:16) }
                  }
                  .background(alignment:.trailing) { Woven(cloth:cloth(state),step:state.step,end:200,strength:0.68).frame(width:84,height:36).modifier(Glow()).offset(x:4).opacity(it.isStale ? 0.5 : 1) }
              }
              minimal:{
                  if let crew { Ring(stages:crew.stages,size:18) }
                  else if let errand, errand.kind != .working { Sign(errand:errand,stale:it.isStale,size:14) }
                  else { Dancer(state:state,size:22) }
              }
              .widgetURL(link(state))
              .keylineTint(tone(state,0))
        }
    }
}

/// Whose colours the grain has: who works, who waits or has ended, or the cover of the song.
private func cloth(_ state:BruhAttributes.ContentState) -> Cloth {
    if let crew = state.crew {
        let busy = crew.rows.filter { $0.stage == .working || $0.stage == .asking }
        return .crew((busy.isEmpty ? crew.rows : busy).map(\.client))
    }
    if let errand = state.errand { return .crew([errand.client].compactMap { $0 }) }
    return .cover(state.colors)
}
private func tone(_ state:BruhAttributes.ContentState,_ i:Int) -> Color { state.colors.indices.contains(i) ? Color(hex:state.colors[i]) : .white }
/// The conversation of the task; with only a song, the app as it was.
private func link(_ state:BruhAttributes.ContentState) -> URL? {
    guard let talk = state.errand?.talk ?? state.crew?.rows.first(where:{ $0.stage == .asking })?.talk ?? state.crew?.rows.first?.talk else { return nil }
    return open(talk)
}
private func open(_ talk:String) -> URL? {
    var made = URLComponents()
    made.scheme = "bruh"; made.host = "abrir"; made.queryItems = [URLQueryItem(name:"talk",value:talk)]
    return made.url
}

/// White over a dark ground, whatever the hour.
private struct Night:ViewModifier {
    func body(content:Content) -> some View { content.foregroundStyle(.white).environment(\.colorScheme,.dark).activitySystemActionForegroundColor(.white) }
}
/// The mark of a client as a single white shape. The app keeps them; the island lives inside it and reads them from there.
private struct Mark:View {
    let client:String, size:CGFloat
    private static let folder = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent().appending(path:"Marks")
    /// These carry more air than the others around the drawing.
    private var drawn:CGFloat { size*(["claude","codex","cursor"].contains(client) ? 1.22 : 0.96) }
    var body:some View {
        Group {
            if !client.contains("/"), let picture = UIImage(contentsOfFile:Self.folder.appending(path:"ink-\(client).png").path) {
                Image(uiImage:picture).renderingMode(.template).resizable().interpolation(.high).scaledToFit().frame(width:drawn,height:drawn)
            } else { Image(systemName:"sparkles").font(.system(size:size*0.72)) }
        }
        .frame(width:size,height:size).accessibilityHidden(true)
    }
}
/// The closed island: the first two marks that are not alike, and how many more work.
private struct Pair:View {
    let crew:BruhAttributes.Crew
    var body:some View {
        let busy = crew.rows.filter { $0.stage == .working || $0.stage == .asking }
        let marks = busy.reduce(into:[String]()) { all,row in if all.count < 2, !all.contains(row.client) { all.append(row.client) } }
        let more = crew.stages.count-crew.done-marks.count
        HStack(spacing:2) {
            ForEach(marks,id:\.self) { Mark(client:$0,size:18) }
            if more > 0 { Text("+\(more)").font(.system(size:13,weight:.semibold)).contentTransition(.numericText()) }
        }
        .foregroundStyle(.white).padding(.leading,2).accessibilityElement(children:.ignore).accessibilityLabel(crew.heading)
    }
}
/// Three bars that change each time Bruh can tell, and the time, which the system moves by itself.
private struct Clock:View {
    let crew:BruhAttributes.Crew, step:Int, stale:Bool
    var small = false
    var body:some View {
        // Past an hour it takes two figures more.
        let long = Date.now.timeIntervalSince(crew.from) > 3500
        HStack(spacing:small ? 4 : 6) {
            if stale { Image(systemName:"moon.zzz.fill").font(.system(size:12,weight:.semibold)).foregroundStyle(.secondary) }
            else {
                HStack(spacing:2) {
                    ForEach(0..<3,id:\.self) { i in Capsule().frame(width:2.5,height:4.5+8*(0.5+0.5*sin(Double(step)*1.3+Double(i)*2.1))) }
                }
                .frame(height:13).animation(.smooth(duration:0.6),value:step).accessibilityHidden(true)
                // It takes all the room it is given: this is what its figures need.
                Text(timerInterval:crew.from...crew.from.addingTimeInterval(86_400),countsDown:false)
                    .font(.system(size:small ? 14 : 15,weight:.semibold).monospacedDigit()).multilineTextAlignment(.trailing).frame(width:long ? 58 : 41,alignment:.trailing)
            }
        }
        .foregroundStyle(.white)
    }
}
private struct Count:View {
    let crew:BruhAttributes.Crew, stale:Bool
    var body:some View {
        HStack(spacing:9) {
            if crew.stages.count > 1 { Ring(stages:crew.stages,size:17) }
            Text(stale ? crew.old : crew.heading).font(.system(size:15,weight:.semibold)).lineLimit(1).minimumScaleFactor(0.7).contentTransition(.numericText())
        }
        .foregroundStyle(.white)
    }
}
/// A piece for each row, lit when that one ends.
private struct Ring:View {
    let stages:[BruhAttributes.Crew.Stage], size:CGFloat
    var body:some View {
        let line = size*0.15, count = Double(stages.count), gap = stages.count > 1 ? min(0.4/count,0.045+Double(line/(.pi*(size-line)))) : 0
        ZStack {
            ForEach(Array(stages.enumerated()),id:\.offset) { i,stage in
                Circle().inset(by:line/2).trim(from:Double(i)/count+gap/2,to:Double(i+1)/count-gap/2)
                    .stroke(.white.opacity(stage == .done || stage == .failed ? 1 : 0.28),style:.init(lineWidth:line,lineCap:.round))
            }
        }
        .rotationEffect(.degrees(-90)).frame(width:size,height:size).accessibilityHidden(true)
    }
}
private struct Rows:View {
    let crew:BruhAttributes.Crew, step:Int, stale:Bool
    var body:some View {
        VStack(alignment:.leading,spacing:7) {
            ForEach(crew.rows) { row in
                let over = row.stage == .done || row.stage == .failed
                let line = HStack(spacing:10) {
                    Mark(client:row.client,size:17).opacity(over ? 0.5 : 1)
                    Text(row.title).privacySensitive().font(.system(size:14.5,weight:.medium)).opacity(over ? 0.5 : 1).lineLimit(1).layoutPriority(1)
                    Whereabouts(text:row.place).frame(maxWidth:.infinity,alignment:.trailing)
                    if row.stage == .working, let share = row.share, !stale {
                        Text(min(1,max(0,share)),format:.percent.precision(.fractionLength(0))).font(.caption.monospacedDigit()).fixedSize()
                    }
                    Progress(row:row,step:step,stale:stale)
                }
                .foregroundStyle(.white).frame(height:19)
                if let url = open(row.talk) { Link(destination:url) { line } } else { line }
            }
            if !crew.more.isEmpty { Text(crew.more).font(.system(size:12)).foregroundStyle(.white.opacity(0.55)).padding(.leading,27) }
        }
    }
}
/// Who and where, as much of it as fits in whole words: beside a long title a cut name says nothing.
private struct Whereabouts:View {
    let text:String
    var body:some View {
        ViewThatFits(in:.horizontal) {
            Text(text)
            Text(text.components(separatedBy:" · ").first ?? text)
            Text(text.components(separatedBy:" ").first ?? text)
            Color.clear.frame(width:0,height:1)
        }
        .font(.system(size:13.5)).opacity(0.6).lineLimit(1)
    }
}
/// The share of its list, or a piece of ring that goes round each time Bruh can tell; a hand while it waits, and the tick.
private struct Progress:View {
    let row:BruhAttributes.Crew.Row, step:Int, stale:Bool
    var body:some View {
        ZStack {
            switch row.stage {
            case .done: Image(systemName:"checkmark").font(.system(size:12,weight:.semibold)).opacity(0.85).transition(.opacity.combined(with:.scale(scale:0.7)))
            case .failed: Image(systemName:"exclamationmark.circle").font(.system(size:14,weight:.medium)).transition(.opacity)
            case .asking: Image(systemName:"hand.raised.fill").font(.system(size:12.5)).transition(.opacity)
            case .working:
                Circle().inset(by:1.2).stroke(.white.opacity(0.26),lineWidth:2.4)
                Circle().inset(by:1.2).trim(from:0,to:row.share.map { max(0.001,min(1,$0)) } ?? 0.28).stroke(.white.opacity(stale ? 0.5 : 1),style:.init(lineWidth:2.4,lineCap:.round))
                    .rotationEffect(.degrees(-90+(row.share == nil ? Double(step)*70 : 0))).animation(.smooth(duration:0.8),value:step)
            }
        }
        .frame(width:15,height:15).accessibilityHidden(true)
    }
}
private struct Working:View {
    let crew:BruhAttributes.Crew, step:Int, stale:Bool
    var body:some View {
        VStack(spacing:9) {
            HStack { Count(crew:crew,stale:stale); Spacer(minLength:8); Clock(crew:crew,step:step,stale:stale) }
            Rows(crew:crew,step:step,stale:stale)
        }
    }
}
/// What waits for an answer or has just ended: whose it is, in large, and the button that goes there.
private struct Ask:View {
    let errand:BruhAttributes.Errand
    var body:some View {
        VStack(spacing:11) {
            HStack(spacing:11) {
                if errand.failed == true { Image(systemName:"exclamationmark.triangle.fill").font(.title2) }
                else if let client = errand.client { Mark(client:client,size:32) }
                VStack(alignment:.leading,spacing:1) {
                    Text(errand.title).privacySensitive().font(.system(size:16,weight:.semibold)).lineLimit(1)
                    Text([errand.heading,errand.place].filter { !$0.isEmpty }.joined(separator:" · ")).font(.system(size:13.5)).opacity(0.65).lineLimit(1)
                }
                Spacer(minLength:0)
                if errand.more > 0 { Text("+\(errand.more)").font(.system(size:13,weight:.semibold).monospacedDigit()).opacity(0.65) }
            }
            let face = Text(errand.button ?? "").font(.system(size:15,weight:.semibold)).foregroundStyle(.black).frame(maxWidth:.infinity).frame(height:38).background(.white,in:.capsule)
            if let url = open(errand.talk) { Link(destination:url) { face } } else { face }
        }
        .foregroundStyle(.white)
    }
}

/// The hand that waits, the dots of work or the tick of what ended; with more like it, how many in all.
private struct Sign:View {
    let errand:BruhAttributes.Errand
    let stale:Bool, size:CGFloat
    private var symbol:String {
        switch errand.kind { case .asking: "hand.raised.fill"; case .working: stale ? "moon.zzz.fill" : "ellipsis"; case .done: errand.failed == true ? "exclamationmark.triangle.fill" : "checkmark" }
    }
    var body:some View {
        HStack(spacing:3) {
            Image(systemName:symbol).font(.system(size:size,weight:.semibold))
            if errand.more > 0 { Text("\(errand.more+1)").font(.system(size:size,weight:.semibold).monospacedDigit()) }
        }
        .foregroundStyle(errand.kind == .working ? Color.secondary : .primary)
        .accessibilityElement(children:.ignore).accessibilityLabel(errand.heading)
    }
}
private struct Heading:View {
    let errand:BruhAttributes.Errand
    let stale:Bool
    var center = false
    var body:some View {
        VStack(alignment:center ? .center : .leading,spacing:1) {
            Text(stale && !errand.old.isEmpty ? errand.old : errand.heading).font(.subheadline.weight(.semibold)).lineLimit(1)
            Text(errand.title).privacySensitive().font(.caption).foregroundStyle(.secondary).lineLimit(1)
        }
        .frame(maxWidth:.infinity,alignment:center ? .center : .leading)
    }
}
/// Where it happens, or what to do about old news.
private struct Place:View {
    let errand:BruhAttributes.Errand
    let stale:Bool
    var body:some View {
        let text = stale && !errand.ask.isEmpty ? errand.ask : errand.place
        if !text.isEmpty { Text(text).font(.caption).foregroundStyle(.secondary).lineLimit(1).frame(maxWidth:.infinity) }
    }
}
/// The lock screen, with a task to tell of.
private struct Notice:View {
    let state:BruhAttributes.ContentState, errand:BruhAttributes.Errand, computer:String, stale:Bool
    var body:some View {
        VStack(spacing:8) {
            HStack(spacing:12) {
                Dancer(state:state,size:42)
                Heading(errand:errand,stale:stale)
                Sign(errand:errand,stale:stale,size:20)
            }
            HStack {
                Text(stale && !errand.ask.isEmpty ? errand.ask : errand.place).lineLimit(1)
                Spacer(minLength:8)
                Text(computer).lineLimit(1)
            }
            .font(.caption2).foregroundStyle(.secondary)
        }
        .padding(16)
    }
}

/// Bruh. The system draws the island and lets nothing move by itself there: he changes of pose each time Bruh can tell.
private struct Dancer:View {
    let state:BruhAttributes.ContentState, size:CGFloat
    var body:some View {
        // With a task to tell of he keeps still, and only smiles when it ended well.
        let side = state.step % 2 == 0 ? 1.0 : -1.0, dancing = state.errand == nil && state.playing
        Image(dancing || state.errand?.kind == .done ? "Baila" : "Quieto").resizable().scaledToFit().frame(width:size,height:size)
            .rotationEffect(.degrees(dancing ? 9*side : 0)).offset(y:dancing ? -side*size*0.03 : 0)
            .animation(.spring(duration:0.45,bounce:0.35),value:state.step).accessibilityHidden(true)
    }
}
private struct Names:View {
    let state:BruhAttributes.ContentState
    var center = false
    var body:some View {
        VStack(alignment:center ? .center : .leading,spacing:1) {
            Text(state.title).font(.subheadline.weight(.semibold)).lineLimit(1)
            if !state.artist.isEmpty { Text(state.artist).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
        }
        .frame(maxWidth:.infinity,alignment:center ? .center : .leading)
    }
}
/// The bars, lit up to where the song is. A bar of progress is the one thing the system moves alone: seen through the bars, the wave
/// fills up as the song goes, with Bruh closed too.
private struct Bars:View {
    let state:BruhAttributes.ContentState, count:Int
    var stale = false
    private var t:Double { Double(state.step)*0.37 }
    var body:some View {
        GeometryReader { box in
            let shape = HStack(alignment:.center,spacing:box.size.width/CGFloat(count)*0.36) {
                ForEach(0..<count,id:\.self) { i in Capsule().frame(height:max(3,box.size.height*(state.playing ? Wave.height(i,t,tempo:104) : 0.16))) }
            }
            .frame(width:box.size.width,height:box.size.height)
            let ink = LinearGradient(colors:[tone(state,0),tone(state,1)],startPoint:.leading,endPoint:.trailing)
            shape.foregroundStyle(ink).opacity(state.endless || !state.playing && state.share == 0 ? 1 : 0.38)
                .overlay {
                    if !state.endless {
                        shape.foregroundStyle(ink).mask { Filled(state:state,stale:stale,tall:box.size.height) }
                    }
                }
                .animation(.spring(duration:0.5,bounce:0.2),value:state.step)
        }
        .accessibilityHidden(true)
    }
}
private struct Filled:View {
    let state:BruhAttributes.ContentState, stale:Bool, tall:CGFloat
    var body:some View {
        Group {
            if state.playing && !stale { ProgressView(timerInterval:state.from...state.to,countsDown:false,label:{ EmptyView() },currentValueLabel:{ EmptyView() }) }
            else { ProgressView(value:stale ? 1 : min(1,max(0,state.share))) }
        }
        .progressViewStyle(.linear).tint(.white).labelsHidden().scaleEffect(x:1,y:tall/4+2,anchor:.center).frame(height:tall)
    }
}
/// The way through the song, with its times.
private struct Way:View {
    let state:BruhAttributes.ContentState
    var stale = false
    var body:some View {
        HStack(spacing:10) {
            if !state.endless {
                Group {
                    if state.playing && !stale { Text(timerInterval:state.from...state.to,countsDown:false) } else { Text(clock(stale ? long : long*state.share)) }
                }
                .frame(width:40,alignment:.leading)
            }
            Bars(state:state,count:34,stale:stale).frame(height:20)
            if !state.endless { Text(clock(long)).frame(width:40,alignment:.trailing) }
        }
        .font(.caption2.monospacedDigit()).foregroundStyle(.secondary)
    }
    private var long:Double { state.to.timeIntervalSince(state.from) }
    private func clock(_ s:Double) -> String { String(format:"%d:%02d",Int(s)/60,Int(s) % 60) }
}
/// The lock screen, and the banner of the phones without an island.
private struct Banner:View {
    let state:BruhAttributes.ContentState, computer:String, stale:Bool
    var body:some View {
        VStack(spacing:10) {
            HStack(spacing:12) {
                Dancer(state:state,size:42)
                Names(state:state)
                Text(computer).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
            }
            Way(state:state,stale:stale)
        }
        .padding(16)
    }
}

/// The closed island keeps a black rim that nothing can cross: the grain dies before it, or its cut would be seen as a pill in a pill.
private struct Glow:ViewModifier {
    func body(content:Content) -> some View {
        content
            .mask { LinearGradient(stops:[.init(color:.black,location:0),.init(color:.black,location:0.66),.init(color:.clear,location:1)],startPoint:.leading,endPoint:.trailing) }
            .mask { LinearGradient(stops:[.init(color:.clear,location:0.12),.init(color:.black,location:0.5),.init(color:.clear,location:0.88)],startPoint:.top,endPoint:.bottom) }
    }
}
