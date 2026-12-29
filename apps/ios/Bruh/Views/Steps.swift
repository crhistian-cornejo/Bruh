import SwiftUI

/// The list of things he set himself to do: one line with what he is at and how far, and the whole list when it is touched. Over the
/// field while he works, and among the messages once he is done.
struct Steps:View {
    let todos:[Todo]
    /// The height of the screen: open, the list takes a part of it and scrolls.
    let tall:CGFloat
    /// It floats, so it is made of glass.
    var over = false
    var writing = false
    @State private var open = false
    @State private var long:CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var done:Int { todos.count(where:\.done) }
    private var line:String { (todos.first(where:\.now) ?? todos.first { !$0.done })?.text ?? String(localized:"Todo hecho") }
    var body:some View {
        VStack(spacing:0) {
            if open && over { list; head } else { head; if open { list } }
        }
        .modifier(Ground(over:over))
        .animation(reduced ? nil : .snap,value:open).animation(reduced ? nil : .calm,value:todos)
        // The keyboard leaves no room for both.
        .onChange(of:writing) { _,now in if now { open = false } }
        #if DEBUG
        .task { if Demo.open("steps") { try? await Task.sleep(for:.seconds(2)); open = true } }
        #endif
    }
    private var head:some View {
        Button { open.toggle(); Haptics.play(.select) } label: {
            HStack(spacing:11) {
                Circle().stroke(Color.ink.opacity(0.13),lineWidth:3)
                    .overlay { Circle().trim(from:0,to:todos.isEmpty ? 0 : CGFloat(done)/CGFloat(todos.count)).stroke(Color.ink,style:StrokeStyle(lineWidth:3,lineCap:.round)).rotationEffect(.degrees(-90)) }
                    .frame(width:18,height:18).accessibilityHidden(true)
                Text(line).font(.subheadline.weight(.medium)).lineLimit(1).contentTransition(.opacity)
                Spacer(minLength:6)
                Text("\(done) de \(todos.count)").font(.subheadline.monospacedDigit()).foregroundStyle(Color.ink2).contentTransition(.numericText(value:Double(done))).layoutPriority(1)
                Image(systemName:"chevron.up").font(.caption.weight(.semibold)).foregroundStyle(Color.ink2).rotationEffect(.degrees(open == over ? 180 : 0)).accessibilityHidden(true)
            }
            .padding(.horizontal,16).frame(minHeight:46).contentShape(.rect)
        }
        .buttonStyle(.plain).accessibilityElement(children:.combine).accessibilityValue(open ? "abierta" : "plegada")
    }
    private var list:some View {
        ScrollView {
            VStack(alignment:.leading,spacing:11) {
                ForEach(Array(todos.enumerated()),id:\.offset) { _,todo in
                    HStack(alignment:.firstTextBaseline,spacing:10) {
                        Image(systemName:todo.done ? "checkmark.circle.fill" : todo.now ? "circle.dotted.circle" : "circle").font(.subheadline).contentTransition(.symbolEffect(.replace)).foregroundStyle(todo.done || todo.now ? Color.ink : .ink3)
                        Text(todo.text).font(.subheadline.weight(todo.now ? .semibold : .regular)).foregroundStyle(todo.done ? Color.ink2 : .ink)
                        Spacer(minLength:0)
                    }
                    .accessibilityElement(children:.combine).accessibilityValue(todo.done ? String(localized:"hecho") : todo.now ? String(localized:"en curso") : String(localized:"pendiente"))
                }
            }
            .padding(.horizontal,16).padding(.top,over ? 16 : 4).padding(.bottom,over ? 6 : 16)
            .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { long = $0 }
        }
        .scrollBounceBehavior(.basedOnSize).frame(height:min(long,max(140,tall*0.36))).transition(.opacity)
    }
    private struct Ground:ViewModifier {
        let over:Bool
        func body(content:Content) -> some View {
            if over { content.clipShape(.rect(cornerRadius:23,style:.continuous)).floating(RoundedRectangle(cornerRadius:23,style:.continuous),interactive:false) }
            else { content.surface(radius:23) }
        }
    }
}
