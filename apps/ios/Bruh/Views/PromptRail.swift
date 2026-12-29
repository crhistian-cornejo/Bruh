import SwiftUI

/// The rail of what one has asked, as on the computer (`app/src/room/guide.rs`): a short line for each prompt, seven in sight and
/// the rest sliding, the one being read longer. A finger runs along it, reads each, and goes there on letting go.
struct PromptRail:View {
    let prompts:[Item]
    /// The one the screen is at.
    let current:Int
    let jump:(String) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduced
    /// Under the finger, and the one it started on.
    @State private var held:Int?
    @State private var from:Int?
    private let seen = 7, step = 12.0, rim = 10.0

    private var shown:Int { min(prompts.count,seen) }
    private func start(_ at:Int) -> Int { min(max(at-seen/2,0),max(prompts.count-seen,0)) }

    var body:some View {
        let at = min(max(held ?? current,0),prompts.count-1), first = start(at)
        VStack(alignment:.trailing,spacing:0) {
            ForEach(first..<first+shown,id:\.self) { place in
                Capsule().fill(place == at ? Color.ink : .ink3).frame(width:place == at ? 14 : 8,height:2.5)
                    .frame(height:step).transition(.opacity)
            }
        }
        .padding(.vertical,rim).padding(.trailing,4).frame(width:28,alignment:.trailing).contentShape(.rect)
        .gesture(DragGesture(minimumDistance:0)
            .onChanged { drag in
                // The line under the finger when it lands; from there, a step for each line it travels, past the seven too.
                let base = from ?? min(max(first+Int((drag.startLocation.y-rim)/step),first),first+shown-1)
                from = base
                held = min(max(base+Int((drag.translation.height/step).rounded()),0),prompts.count-1)
            }
            .onEnded { _ in
                if let held { jump(prompts[min(held,prompts.count-1)].id) }
                held = nil; from = nil
            })
        .overlay(alignment:.trailing) {
            if held != nil {
                card(at).frame(width:250).fixedSize(horizontal:false,vertical:true).padding(.trailing,32)
                    .transition(.scale(scale:0.94,anchor:.trailing).combined(with:.opacity))
            }
        }
        .animation(reduced ? nil : .snap,value:at).animation(reduced ? nil : .snap,value:held == nil)
        .onChange(of:held) { _,now in if now != nil { Haptics.play(.select) } }
        #if DEBUG
        .task { if Demo.open("rail") { try? await Task.sleep(for:.seconds(2)); held = prompts.count-3 } }
        #endif
        .accessibilityElement(children:.ignore).accessibilityLabel("Tus mensajes").accessibilityValue("\(at+1) de \(prompts.count): \(Self.brief(prompts[at].text))")
        .accessibilityAdjustableAction { way in
            let next = min(max(at+(way == .increment ? 1 : -1),0),prompts.count-1)
            jump(prompts[next].id)
        }
    }
    private func card(_ at:Int) -> some View {
        VStack(alignment:.leading,spacing:4) {
            Text(Self.brief(prompts[at].text)).font(.subheadline).lineLimit(5)
            Text("\(at+1) de \(prompts.count)").font(.caption).foregroundStyle(Color.ink2).monospacedDigit().contentTransition(.numericText(value:Double(at)))
        }
        .frame(maxWidth:.infinity,alignment:.leading).padding(14).surface(radius:18).allowsHitTesting(false)
    }
    /// On one line's worth of spaces, and no longer than a glance.
    static func brief(_ text:String) -> String {
        let flat = text.split(whereSeparator:\.isWhitespace).joined(separator:" ")
        return flat.isEmpty ? "Un archivo" : flat.count > 150 ? String(flat.prefix(149))+"…" : flat
    }
}
