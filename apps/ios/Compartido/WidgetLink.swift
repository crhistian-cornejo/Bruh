import Foundation

/// Where a touch on a widget leads: a conversation, or a page of GitHub, and no other place of the web.
nonisolated enum WidgetLink {
    enum Kind:String, Sendable { case pulls, issues }

    static func talk(_ id:String) -> URL? {
        guard !id.isEmpty else { return nil }
        var made = URLComponents()
        made.scheme = "bruh"; made.host = "abrir"; made.queryItems = [URLQueryItem(name:"talk",value:id)]
        return made.url
    }
    /// One of them or, without a number, the list. Nil when what the computer said is not the name of a repository.
    static func github(_ repo:String,_ kind:Kind,number:Int? = nil) -> URL? {
        guard named(repo) else { return nil }
        guard let number else { return URL(string:"https://github.com/\(repo)/\(kind.rawValue)") }
        return number > 0 ? URL(string:"https://github.com/\(repo)/\(kind == .pulls ? "pull" : "issues")/\(number)") : nil
    }
    /// The same page, when it is one of those above. A widget hands its links to the app, which opens only these.
    static func page(_ url:URL) -> URL? {
        let parts = url.path().split(separator:"/",omittingEmptySubsequences:false).map(String.init)
        guard parts.count == 4 || parts.count == 5, parts[0].isEmpty, let kind:Kind = ["pulls":.pulls,"pull":.pulls,"issues":.issues][parts[3]] else { return nil }
        let number = parts.count == 5 ? Int(parts[4]) : nil
        guard (parts.count == 5) == (number != nil), let made = github("\(parts[1])/\(parts[2])",kind,number:number), made.absoluteString == url.absoluteString else { return nil }
        return made
    }
    /// «owner/name», with the letters GitHub allows in each.
    static func named(_ repo:String) -> Bool {
        repo.wholeMatch(of:/[A-Za-z0-9][A-Za-z0-9_\-]{0,99}\/[A-Za-z0-9._\-]{1,100}/) != nil && !repo.hasSuffix("/.") && !repo.hasSuffix("/..")
    }
}
