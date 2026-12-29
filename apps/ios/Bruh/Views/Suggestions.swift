import SwiftUI

/// What «/» and «@» offer, as on the computer: the skills of the computer, or its agents, the connected apps and the files of
/// the project.
struct Suggestion:Identifiable, Equatable {
    enum Sign:Equatable { case symbol(String), agent([UInt32],client:String?), app(String) }
    let sign:Sign, title:String, detail:String
    /// What takes the place of the word being written.
    let insert:String
    var id:String { insert+detail }
}

/// The word that is being written, up to the cursor, when it starts with «/» or «@».
struct Token:Equatable {
    let kind:Character, query:String
    /// In UTF-16.
    let range:NSRange

    init?(_ text:String,cursor:Int) {
        let words = text as NSString
        let end = min(max(cursor,0),words.length)
        let space = words.rangeOfCharacter(from:.whitespacesAndNewlines,options:.backwards,range:NSRange(location:0,length:end))
        let start = space.location == NSNotFound ? 0 : space.location+space.length
        guard start < end else { return nil }
        let word = words.substring(with:NSRange(location:start,length:end-start))
        guard let first = word.first, first == "/" || first == "@" else { return nil }
        let rest = String(word.dropFirst())
        // A path is not a skill.
        if first == "/" && rest.contains(where:{ "/#@".contains($0) }) { return nil }
        kind = first; query = rest; range = NSRange(location:start,length:end-start)
    }
}

/// How close a name is to what is written: nil when it is not.
nonisolated func closeness(_ name:String,_ query:String) -> Int? {
    if query.isEmpty { return 1 }
    let options:String.CompareOptions = [.caseInsensitive,.diacriticInsensitive]
    if name.compare(query,options:options) == .orderedSame { return 0 }
    if name.range(of:query,options:options.union(.anchored)) != nil { return 1 }
    if name.split(whereSeparator:{ "-_ :".contains($0) }).contains(where:{ $0.range(of:query,options:options.union(.anchored)) != nil }) { return 2 }
    return name.range(of:query,options:options) != nil ? 3 : nil
}

struct SuggestionList:View {
    let title:String
    let found:[Suggestion]
    var loading = false
    let pick:(Suggestion) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        VStack(alignment:.leading,spacing:0) {
            Text(title).font(.footnote.weight(.semibold)).foregroundStyle(Color.ink2).padding(.horizontal,18).padding(.top,12).padding(.bottom,4)
            if found.isEmpty {
                HStack(spacing:10) {
                    if loading { Spinner(size:14) }
                    Text(loading ? "Buscando…" : "Sin coincidencias").font(.subheadline).foregroundStyle(Color.ink2)
                }
                .padding(.horizontal,18).frame(minHeight:44)
            } else {
                ScrollView {
                    VStack(spacing:0) {
                        ForEach(found) { one in
                            Button { pick(one) } label: { row(one) }.buttonStyle(RowPress()).transition(.opacity)
                        }
                    }
                    .padding(.horizontal,6)
                }
                // Half a row peeking out says there is more below.
                .frame(height:min(CGFloat(found.count),5.5)*46).scrollBounceBehavior(.basedOnSize)
            }
            Rectangle().fill(Color.line).frame(height:1).padding(.horizontal,14).padding(.top,4)
        }
        .animation(reduced ? nil : .snap,value:found.map(\.id))
    }
    private func row(_ one:Suggestion) -> some View {
        HStack(spacing:12) {
            Group {
                switch one.sign {
                case .symbol(let name): Image(systemName:name).font(.system(size:17))
                case .agent(let colors,let client): AgentHead(colors:colors,size:24).client(client,size:24)
                case .app(let name): AppMark(name:name,size:26)
                }
            }
            .frame(width:28)
            Text(one.title).font(.body.weight(.medium)).lineLimit(1).truncationMode(.middle).layoutPriority(1)
            Spacer(minLength:6)
            Text(one.detail).font(.footnote).foregroundStyle(Color.ink2).lineLimit(1).truncationMode(.tail)
        }
        .padding(.horizontal,10).frame(height:46).contentShape(.rect)
    }
}
