import Foundation

// What the computer says, as in crates/link/src/words.rs. All of it comes from the computer: the phone keeps nothing.

nonisolated enum Status:String, Codable, Sendable { case working, needs, ready, idle }

/// A computer from before leaves out what it does not know: every field that came later is read with what it was then.
nonisolated extension KeyedDecodingContainer {
    func or<Value:Decodable>(_ key:Key,_ usual:Value) throws -> Value { try decodeIfPresent(Value.self,forKey:key) ?? usual }
}

nonisolated struct Changes:Codable, Hashable, Sendable { var files = 0, added = 0, removed = 0 }

nonisolated struct Talk:Codable, Hashable, Identifiable, Sendable {
    let id:String, title:String, project:String, model:String, status:Status, line:String, at:Double
    let changes:Changes?
    var news = false
    /// Who was chosen to answer in it; a computer from before does not say it.
    var engine:Engine? = nil
    /// In «Hechas», by the rule of the computer.
    var done = false
    /// An automation opened it, and not the user.
    var auto = false
    /// It ended badly and nobody has looked; its status says no more than that it ended.
    var failed = false
    init(id:String,title:String,project:String,model:String,status:Status,line:String,at:Double,changes:Changes?,news:Bool = false,engine:Engine? = nil,done:Bool = false,auto:Bool = false,failed:Bool = false) {
        (self.id,self.title,self.project,self.model,self.status,self.line,self.at,self.changes,self.news,self.engine,self.done,self.auto,self.failed) = (id,title,project,model,status,line,at,changes,news,engine,done,auto,failed)
    }
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        try self.init(id:box.decode(String.self,forKey:.id),title:box.or(.title,""),project:box.or(.project,""),model:box.or(.model,""),status:box.or(.status,.idle),
                      line:box.or(.line,""),at:box.or(.at,0),changes:box.decodeIfPresent(Changes.self,forKey:.changes),news:box.or(.news,false),
                      engine:box.decodeIfPresent(Engine.self,forKey:.engine),done:box.or(.done,false),auto:box.or(.auto,false),failed:box.or(.failed,false))
    }
    var date:Date { Date(timeIntervalSince1970:at) }
    /// Something in it that has not been looked at. A computer from before only says it with its status.
    var unread:Bool { news || status == .ready }
}

/// A conversation that was put away: it is not in the list, and it is whole again when it is brought back.
nonisolated struct Stored:Codable, Hashable, Identifiable, Sendable {
    let id:String, title:String, project:String, client:String, line:String, at:Double, messages:Int
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.decode(String.self,forKey:.id); title = try box.or(.title,""); project = try box.or(.project,""); client = try box.or(.client,"")
        line = try box.or(.line,""); at = try box.or(.at,0); messages = try box.or(.messages,0)
    }
    var date:Date { Date(timeIntervalSince1970:at) }
    /// For the questions that are asked about any conversation.
    var talk:Talk { Talk(id:id,title:title,project:project,model:"",status:.idle,line:line,at:at,changes:nil) }
}
/// A task that starts by itself on the computer. Here it is only looked at: it is made and changed there.
nonisolated struct Automation:Codable, Hashable, Identifiable, Sendable {
    let id:String, name:String
    /// «De lunes a viernes a las 9:00», in the words of the computer, and the agent that does it, if any.
    let when:String, agent:String
    /// When it starts again; nil when paused, or when it waits for something to happen.
    let next:Double?
    let on:Bool, failed:Bool, cloud:Bool
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.or(.id,""); name = try box.or(.name,""); when = try box.or(.when,""); agent = try box.or(.agent,""); next = try box.decodeIfPresent(Double.self,forKey:.next)
        on = try box.or(.on,false); failed = try box.or(.failed,false); cloud = try box.or(.cloud,false)
    }
}
/// The last put away first, and how many are not listed.
nonisolated struct Archive:Codable, Hashable, Sendable {
    var talks = [Stored](), more = 0
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        talks = try box.or(.talks,[]); more = try box.or(.more,0)
    }
}
/// A short question answered apart while a task works, without a turn of its own.
nonisolated struct Quick:Codable, Hashable, Identifiable, Sendable {
    let id:String
    /// Without a question it only says that the message it goes with was heard.
    var question = "", answer = ""
    /// Who answered; nobody when the computer did by itself.
    var model = "", client = ""
    var pending = false
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.or(.id,""); question = try box.or(.question,""); answer = try box.or(.answer,"")
        model = try box.or(.model,""); client = try box.or(.client,""); pending = try box.or(.pending,false)
    }
}

/// The piece of another message that one answers, as the computer cut it.
nonisolated struct Quote:Codable, Hashable, Sendable { let to:String, author:String, text:String }
/// An emoji on a message. Without a name it is the user's.
nonisolated struct Reaction:Codable, Hashable, Sendable { let by:String, emoji:String }

/// The tokens of an agent's last tasks, the newest at the end; with `now` the last one is the task at work.
nonisolated struct Spending:Codable, Hashable, Sendable { var bars = [Int](), tasks = 0, total = 0, now = false }

/// The colours of the computer's backdrop, as 0xRRGGBB; nothing keeps the phone's own.
nonisolated struct Tone:Codable, Hashable, Sendable { var accent:UInt32? = nil, ground:UInt32? = nil }
nonisolated struct RoomTheme:Codable, Hashable, Sendable {
    var light = Tone(), dark = Tone()
}

/// One of the agents of the user. Its `id` is the name of its conversation, which is used as any other.
nonisolated struct Agent:Codable, Hashable, Identifiable, Sendable {
    let id:String, name:String, tone:Int, colors:[UInt32], role:String, model:String, status:Status, line:String, at:Double
    /// Who it answers with, `claude`, `codex`…; a computer from before does not say it.
    var client:String? = nil
    /// What it is set to answer with; a computer from before does not say it.
    var engine:Engine? = nil
    /// The sound chosen for it (empty is its colour's) and what its tasks spent; a computer from before says neither.
    var sound:String? = nil
    var spent:Spending? = nil
    var changes:Changes? = nil
    /// Its conversation, for the screen that shows conversations.
    var talk:Talk { Talk(id:id,title:name,project:"",model:model,status:status,line:line,at:at,changes:nil,engine:engine) }
}

/// A capture or a picture an agent saw while it worked; its size comes with it, to make its room before it arrives.
nonisolated struct Sight:Codable, Hashable, Identifiable, Sendable { let id:String, wide:Int, high:Int, step:Int }
/// Something a step brought: «286 líneas», «+12». `tone` is `good`, `bad` or nothing.
nonisolated struct Remark:Codable, Hashable, Sendable {
    let text:String, tone:String
    init(from decoder:Decoder) throws { let box = try decoder.container(keyedBy:CodingKeys.self); text = try box.or(.text,""); tone = try box.or(.tone,"") }
}
/// A step as the computer tells it in its row.
nonisolated struct Stride:Codable, Hashable, Identifiable, Sendable {
    let id:String, kind:String, name:String, meta:[Remark]
    /// Its name is a command as it was typed.
    let typed:Bool, running:Bool, failed:Bool
    /// The sites it found or read, and the `id` of each thing it saw.
    let sites:[String], sights:[String]
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.or(.id,""); kind = try box.or(.kind,""); name = try box.or(.name,""); meta = try box.or(.meta,[])
        typed = try box.or(.typed,false); running = try box.or(.running,false); failed = try box.or(.failed,false)
        sites = try box.or(.sites,[]); sights = try box.or(.sights,[])
    }
}
/// A piece of an answer, in order: something said (`words`), or what was done until something else was said.
nonisolated struct Stretch:Codable, Hashable, Identifiable, Sendable {
    let id:String, words:String, told:String, count:Int, more:Int, strides:[Stride]
    /// It is what is being done now; `whole` when the computer shows every step and not only what is seen.
    let live:Bool, whole:Bool, since:Double, took:Int, errors:String, added:Int, removed:Int
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.or(.id,""); words = try box.or(.words,""); told = try box.or(.told,""); count = try box.or(.count,0); more = try box.or(.more,0); strides = try box.or(.strides,[])
        live = try box.or(.live,false); whole = try box.or(.whole,false); since = try box.or(.since,0); took = try box.or(.took,0)
        errors = try box.or(.errors,""); added = try box.or(.added,0); removed = try box.or(.removed,0)
    }
}
nonisolated struct Item:Codable, Hashable, Identifiable, Sendable {
    let id:String, mine:Bool, text:String, model:String, at:Double, steps:[String], changes:Changes?, failed:Bool
    var agent = ""
    /// The client that said it; empty for what the user says.
    var client = ""
    var reply:Quote? = nil
    var reactions = [Reaction]()
    /// The names of the pictures that go with it, each asked for by its place.
    var pictures = [String]()
    /// Videos, audio and documents that go with it, each asked for by its `index` with `Ask.file`.
    var files = [Attachment]()
    /// Said while it works, and not read yet.
    var waiting = false
    /// In an answer, what was asked apart while it was made; in one that waits, that it was heard.
    var quick = [Quick]()
    /// What was seen to answer, in the order it came. A computer from before says none.
    var sights = [Sight]()
    /// What was said and done to answer, and the words that close it when some of `text` is already there. A computer from before says neither.
    var parts = [Stretch](), rest:String? = nil
    /// The words under its work.
    var close:String { rest ?? text }
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        waiting = try box.or(.waiting,false); quick = try box.or(.quick,[]); sights = try box.or(.sights,[]); parts = try box.or(.parts,[]); rest = try box.decodeIfPresent(String.self,forKey:.rest)
        id = try box.decode(String.self,forKey:.id); mine = try box.or(.mine,false); text = try box.or(.text,""); model = try box.or(.model,""); at = try box.or(.at,0)
        steps = try box.or(.steps,[]); changes = try box.decodeIfPresent(Changes.self,forKey:.changes); failed = try box.or(.failed,false)
        agent = try box.or(.agent,""); client = try box.or(.client,""); reply = try box.decodeIfPresent(Quote.self,forKey:.reply); reactions = try box.or(.reactions,[]); pictures = try box.or(.pictures,[]); files = try box.or(.files,[])
    }
}
/// One file an answer changed; the path is inside its project.
nonisolated struct ChangedFile:Codable, Hashable, Identifiable, Sendable {
    let path:String, added:Int, removed:Int, kind:String
    var id:String { path }
}
nonisolated struct ChangedFiles:Codable, Hashable, Sendable { let files:[ChangedFile], more:Int, undone:Bool }
/// One line of a changed file: 0 the same, 1 added, 2 removed, 3 where lines are left out.
nonisolated struct DiffRow:Decodable, Hashable, Sendable {
    let kind:Int, old:Int, new:Int, text:String
    /// The piece that changed, in bytes of `text`.
    let mark:[Int]
}
nonisolated struct Diff:Decodable, Hashable, Sendable { let rows:[DiffRow], longer:Bool, note:String }
nonisolated struct Todo:Codable, Hashable, Sendable { let text:String, done:Bool, now:Bool }
nonisolated struct Page:Codable, Hashable, Sendable {
    let id:String, items:[Item], todos:[Todo], draft:String
    /// What is asked and answered apart while it works; a computer from before says none.
    var quick:[Quick]? = nil
    /// The part of the draft that its turn has not said yet; nil when that is all of it.
    var rest:String? = nil
    var writing:String { rest ?? draft }
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.decode(String.self,forKey:.id); rest = try box.decodeIfPresent(String.self,forKey:.rest)
        items = try box.or(.items,[]); todos = try box.or(.todos,[])
        draft = try box.or(.draft,""); quick = try box.or(.quick,[])
    }
}

nonisolated struct Choice:Codable, Hashable, Sendable { let label:String, detail:String }
nonisolated struct Question:Codable, Hashable, Sendable { let text:String, choices:[Choice], several:Bool }
nonisolated struct Approval:Codable, Hashable, Identifiable, Sendable {
    let id:String, talk:String, title:String, who:String, detail:String, delicate:Bool, questions:[Question]
    /// The app it is about, as its logo is named.
    var app:String? = nil
    /// What the button of the yes says when allowing is not the word, «Eliminar».
    var yes:String? = nil
}

nonisolated struct Usage:Codable, Hashable, Sendable {
    let name:String, span:String, used:Double, resets:Double?
    var plan = "", minutes = 0
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        name = try box.or(.name,""); span = try box.or(.span,""); used = try box.or(.used,0); resets = try box.decodeIfPresent(Double.self,forKey:.resets)
        plan = try box.or(.plan,""); minutes = try box.or(.minutes,0)
    }
}
nonisolated struct Project:Codable, Hashable, Identifiable, Sendable { let id:String, name:String }

/// One thing done to answer: what was run or read, and what came back.
nonisolated struct WorkStep:Codable, Hashable, Sendable {
    var kind = "tool", title = "", detail = "", output = ""
    var running = false, failed = false
    /// It touches a file that usually holds keys: the computer keeps what it was and what it said.
    var hidden = false
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        kind = try box.or(.kind,"tool"); title = try box.or(.title,""); detail = try box.or(.detail,""); output = try box.or(.output,"")
        running = try box.or(.running,false); failed = try box.or(.failed,false); hidden = try box.or(.hidden,false)
    }
}
/// A file an answer handed over, asked for by its message and its place.
nonisolated struct Made:Codable, Hashable, Identifiable, Sendable {
    let item:String, index:Int, name:String, size:Int
    var id:String { "\(item)/\(index)" }
}
/// A non-image file attached to a message (video, audio or document), fetched with `Ask.file`.
nonisolated struct Attachment:Codable, Hashable, Identifiable, Sendable {
    let index:Int, name:String, size:Int, kind:String
    var id:String { "\(index)/\(name)" }
    var isVideo:Bool { kind == "video" }
    var isAudio:Bool { kind == "audio" }
    init(index:Int,name:String,size:Int,kind:String) { (self.index,self.name,self.size,self.kind) = (index,name,size,kind) }
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        index = try box.or(.index,0); name = try box.or(.name,""); size = try box.or(.size,0); kind = try box.or(.kind,"file")
    }
}
/// What was done to answer. Only for a computer of level 7.
nonisolated struct Work:Codable, Hashable, Sendable {
    var item = "", steps = [WorkStep](), more = 0, changed = "", files = [Made]()
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        item = try box.or(.item,""); steps = try box.or(.steps,[]); more = try box.or(.more,0); changed = try box.or(.changed,""); files = try box.or(.files,[])
    }
}
/// What the user sent today, in a few figures.
nonisolated struct Day:Codable, Hashable, Sendable {
    var sent = 0, talks = 0, project = "", model = "", client = "", seconds = 0
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        sent = try box.or(.sent,0); talks = try box.or(.talks,0); project = try box.or(.project,"")
        model = try box.or(.model,""); client = try box.or(.client,""); seconds = try box.or(.seconds,0)
    }
}

/// The computer needs to know where the user is, for a task of that conversation. It says it until somebody answers.
nonisolated struct Locate:Codable, Hashable, Sendable { let id:String, talk:String }

/// The song of the computer: when its first second was, or the one it stopped at.
nonisolated struct Tune:Codable, Hashable, Sendable {
    let title:String, artist:String, playing:Bool, began:Double, at:Double, duration:Double, tempo:Int, colors:[UInt32]
    func time(_ now:Double) -> Double { max(0,playing ? now-began : at) }
    /// It may have ended with nobody to say so.
    func over(_ now:Double) -> Bool { playing && duration > 0 && time(now) > duration+4 }
}
/// Who is at work on the computer, from the first that began until the last one ends.
nonisolated struct Round:Codable, Hashable, Sendable {
    struct Job:Codable, Hashable, Sendable {
        let id:String, talk:String, title:String, place:String, client:String, status:Status
        var failed = false
        var share:Double? = nil
    }
    let jobs:[Job], began:Double, over:Double
}
nonisolated struct ReviewItem:Codable, Hashable, Sendable {
    let number:Int, title:String, asked:Bool
}
nonisolated struct Github:Codable, Hashable, Sendable {
    let repo:String, at:Double, pulls:[ReviewItem], issues:[ReviewItem]
}
nonisolated struct AutomationRun:Codable, Hashable, Sendable {
    let id:String, routine:String, talk:String, at:Double, working:Bool, failed:Bool
}

nonisolated struct Room:Codable, Hashable, Sendable {
    let name:String, version:String, talks:[Talk], approvals:[Approval], usage:[Usage], projects:[Project], addresses:[String]
    var agents = [Agent]()
    /// What the computer understands: from 1, replies, reactions and agents; from 2, skills, files, models and editing agents.
    var level = 0
    /// What a new conversation starts with, and the client that answers when nothing is chosen. From level 3.
    var engine = Engine(), auto = ""
    /// Nobody has touched the computer for a while.
    var away = false
    /// What the phone is painted with; none keeps its own look.
    var theme:RoomTheme? = nil
    var locate:Locate? = nil
    /// What plays on the computer.
    var tune:Tune? = nil
    /// Nil when nobody is at work, and from a computer of before.
    var round:Round? = nil
    /// Nil when nothing was sent since midnight, and from a computer of before.
    var today:Day? = nil
    var automations = [Automation]()
    var runs = [AutomationRun]()
    var github:Github?
    var capabilities = LinkCapabilities()
    var permit:LinkPermit? = nil
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        name = try box.or(.name,""); version = try box.or(.version,""); talks = try box.or(.talks,[]); approvals = try box.or(.approvals,[])
        usage = try box.or(.usage,[]); projects = try box.or(.projects,[]); addresses = try box.or(.addresses,[])
        agents = try box.or(.agents,[]); level = try box.or(.level,0); away = try box.or(.away,false)
        engine = try box.or(.engine,Engine()); auto = try box.or(.auto,"")
        theme = try box.decodeIfPresent(RoomTheme.self,forKey:.theme)
        locate = try box.decodeIfPresent(Locate.self,forKey:.locate)
        tune = try? box.decodeIfPresent(Tune.self,forKey:.tune)
        round = try? box.decodeIfPresent(Round.self,forKey:.round)
        today = try box.decodeIfPresent(Day.self,forKey:.today)
        automations = try box.or(.automations,[])
        runs = try box.or(.runs,[])
        github = try? box.decodeIfPresent(Github.self,forKey:.github)
        capabilities = (try? box.decodeIfPresent(LinkCapabilities.self,forKey:.capabilities)) ?? LinkCapabilities()
        permit = try? box.decodeIfPresent(LinkPermit.self,forKey:.permit)
    }
}

nonisolated struct LinkCapabilities:Codable, Hashable, Sendable {
    var typedErrors = false, accessRequest = false, linkHealth = false
    private enum CodingKeys:String, CodingKey { case typedErrors = "typed_errors", accessRequest = "access_request", linkHealth = "link_health" }
    init() {}
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        typedErrors = try box.or(.typedErrors,false)
        accessRequest = try box.or(.accessRequest,false)
        linkHealth = try box.or(.linkHealth,false)
    }
}
nonisolated struct LinkPermit:Codable, Hashable, Sendable {
    let access:String, until:UInt64?, days:Int, health:String
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        access = try box.or(.access,"all")
        until = try? box.decodeIfPresent(UInt64.self,forKey:.until)
        days = try box.or(.days,0)
        health = try box.or(.health,"idle")
    }
}

/// A thing to pick: what travels back and what is read.
/// A colour an agent can be given, with the seven of its face.
nonisolated struct Skin:Codable, Hashable, Identifiable, Sendable { let id:String, name:String, colors:[UInt32] }
nonisolated struct Named:Codable, Hashable, Identifiable, Sendable { let id:String, name:String }
nonisolated struct ModelChoice:Codable, Hashable, Identifiable, Sendable {
    let id:String, name:String
    var levels = [Named]()
    /// What it is for, and the effort it starts with when the one there was is not among its own.
    var about:String? = nil, preferred:String? = nil
    /// The effort it answers with if it is chosen now, by the rule of the computer: the one there was when it has it, else
    /// high, else its own.
    func keep(_ effort:String) -> String {
        for wanted in [effort,"high",preferred ?? ""] where levels.contains(where:{ $0.id == wanted }) { return wanted }
        return levels.first?.id ?? ""
    }
}
nonisolated struct Family:Codable, Hashable, Identifiable, Sendable { let id:String, name:String; var models = [ModelChoice]() }
/// Who answers and how hard it thinks; all empty is what the computer chooses by itself.
nonisolated struct Engine:Codable, Hashable, Sendable {
    var client = "", model = "", effort = ""
    /// Nothing chosen; «auto» is how that is asked for when the computer has a model of its own for new conversations.
    var automatic:Bool { client.isEmpty || client == "auto" }
}
/// What a new conversation and an agent can be set with.
nonisolated struct Setup:Codable, Hashable, Sendable {
    var families = [Family](), engine = Engine(), connectors = [String](), sounds = [Named]()
    /// The logo of an app that goes by another name, and the icons of the apps the computer brings none of (PNG in base64).
    var keys:[String:String]? = nil, icons:[String:String]? = nil
    /// The silhouettes and the colours an agent can be given; a computer from before offers none.
    var shapes:[Named]? = nil, skins:[Skin]? = nil
    func key(_ app:String) -> String { keys?[app] ?? app.lowercased() }
    func family(_ id:String) -> Family? { families.first { $0.id == id } }
    /// By any of the names the computer takes for one: Claude's long ones, and Gemini's with their effort.
    func model(_ engine:Engine) -> ModelChoice? {
        guard let models = family(engine.client)?.models, !engine.model.isEmpty else { return nil }
        func stem(_ id:String) -> Substring { id.lastIndex(of:"-").map { id[..<$0] } ?? id[...] }
        return models.first { $0.id == engine.model }
            ?? models.first { engine.client == "claude" && engine.model.hasPrefix("claude-"+$0.id) }
            ?? models.first { (engine.client == "antigravity" || engine.client == "devin") && stem($0.id) == stem(engine.model) }
    }
}

/// An agent as its editor shows it.
nonisolated struct Sheet:Codable, Hashable, Sendable {
    var id = "", name = "", role = "", soul = "", client = "claude", model = "", effort = ""
    /// The place of a project; empty for the one of the chat, `*` for a folder only the computer can choose.
    var folder = "", folderName = ""
    var canEdit = true
    var sound = ""
    var apps:[String]? = nil
    var allApps = false
    var tone = 0
    var colors = [UInt32]()
    /// The silhouette and the colour chosen for it; empty are the ones of its tone, and a computer from before says nothing.
    var shape:String? = nil, skin:String? = nil
    private enum CodingKeys:String, CodingKey { case id, name, role, soul, client, model, effort, folder, folderName = "folder_name", canEdit = "can_edit", sound, apps, allApps = "all_apps", tone, colors, shape, skin }
    init() {}
    init(from decoder:Decoder) throws {
        let box = try decoder.container(keyedBy:CodingKeys.self)
        id = try box.or(.id,""); name = try box.or(.name,""); role = try box.or(.role,""); soul = try box.or(.soul,""); client = try box.or(.client,"claude")
        model = try box.or(.model,""); effort = try box.or(.effort,""); folder = try box.or(.folder,""); folderName = try box.or(.folderName,"")
        canEdit = try box.or(.canEdit,true); sound = try box.or(.sound,""); apps = try box.decodeIfPresent([String].self,forKey:.apps); allApps = try box.or(.allApps,false)
        tone = try box.or(.tone,0); colors = try box.or(.colors,[])
        shape = try box.decodeIfPresent(String.self,forKey:.shape); skin = try box.decodeIfPresent(String.self,forKey:.skin)
    }
}
/// A skill that «/» offers, with where it comes from.
nonisolated struct Skill:Codable, Hashable, Identifiable, Sendable {
    let name:String, detail:String
    var id:String { name+"/"+detail }
}

/// What this phone keeps, in the keychain: its own key and how to find the computer.
nonisolated struct Pairing:Codable, Sendable {
    nonisolated struct Identity:Codable, Sendable { let certificate:String, key:String }
    nonisolated struct Computer:Codable, Equatable, Sendable { var pin:String, name:String, addresses:[String] }
    let identity:Identity
    var computer:Computer
}

nonisolated enum Ask:Encodable, Sendable {
    case state, seen(talk:String), stop(talk:String)
    case send(talk:String,text:String,reply:String = ""), new(project:String,text:String,engine:Engine = Engine())
    case react(talk:String,item:String,emoji:String)
    /// Only for a computer of level 3: who answers from now on.
    case engine(talk:String,Engine)
    case answer(approval:String,yes:Bool,choices:[[String]])
    // Only for a computer of level 2.
    case setup, skills, files(talk:String,project:String,query:String), sheet(id:String), save(Sheet), remove(id:String)
    // Only for a computer of level 4. Without an item, the last answer of the conversation.
    case changes(talk:String,item:String), diff(talk:String,item:String,path:String,whole:Bool), picture(talk:String,item:String,index:Int)
    /// Only for a computer of level 5, and only to what it asked: where this phone is, or that its user does not want to say it.
    case here(id:String,lat:Double,lon:Double,accuracy:Double), hidden(id:String)
    // Only for a computer of level 6. `force` also loses the work of its copy that is nowhere else.
    case erase(talk:String,force:Bool), rename(talk:String,title:String), close(talk:String,done:Bool), unlink(Project,erase:Bool,force:Bool)
    // Only for a computer of level 7. Without an item, the answer in hand or the last with any step.
    case work(talk:String,item:String), file(talk:String,item:String,index:Int)
    // Only for a computer of level 8. `force` puts away also one whose copy of the project has work that is nowhere else.
    case archived, archive(talk:String,force:Bool), restore(id:String), promote(talk:String,id:String)
    /// Only for a computer of level 9. No side longer than `side` pixels; zero is as it is.
    case sight(talk:String,item:String,id:String,side:Int)
    /// Only for a computer of level 10: the icon of a site it looked at in that conversation.
    case site(talk:String,site:String)
    /// Only for a computer of level 11: asks the computer to show the one-click renewal/elevation card.
    case requestAccess(access:String,reason:String = "")

    private enum Key:String, CodingKey { case lat, lon, accuracy, refused, op, talk, text, project, approval, yes, choices, reply, item, emoji, client, model, effort, query, id, agent, path, whole, index, force, title, done, name, erase, side, site, access, reason }
    func encode(to encoder:Encoder) throws {
        var box = encoder.container(keyedBy:Key.self)
        switch self {
        case .state: try box.encode("state",forKey:.op)
        case .seen(let talk): try box.encode("seen",forKey:.op); try box.encode(talk,forKey:.talk)
        case .stop(let talk): try box.encode("stop",forKey:.op); try box.encode(talk,forKey:.talk)
        case .send(let talk,let text,let reply):
            try box.encode("send",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(text,forKey:.text)
            // Left out when there is none: a computer from before refuses what it does not know.
            if !reply.isEmpty { try box.encode(reply,forKey:.reply) }
        case .react(let talk,let item,let emoji): try box.encode("react",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item); try box.encode(emoji,forKey:.emoji)
        case .engine(let talk,let engine):
            try box.encode("engine",forKey:.op); try box.encode(talk,forKey:.talk)
            if !engine.automatic {
                try box.encode(engine.client,forKey:.client)
                if !engine.model.isEmpty { try box.encode(engine.model,forKey:.model) }
                if !engine.effort.isEmpty { try box.encode(engine.effort,forKey:.effort) }
            }
        case .new(let project,let text,let engine):
            try box.encode("new",forKey:.op); try box.encode(project,forKey:.project); try box.encode(text,forKey:.text)
            if !engine.client.isEmpty {
                try box.encode(engine.client,forKey:.client)
                if !engine.model.isEmpty { try box.encode(engine.model,forKey:.model) }
                if !engine.effort.isEmpty { try box.encode(engine.effort,forKey:.effort) }
            }
        case .changes(let talk,let item): try box.encode("changes",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item)
        case .diff(let talk,let item,let path,let whole):
            try box.encode("diff",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item); try box.encode(path,forKey:.path); try box.encode(whole,forKey:.whole)
        case .picture(let talk,let item,let index): try box.encode("picture",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item); try box.encode(index,forKey:.index)
        case .here(let id,let lat,let lon,let accuracy):
            try box.encode("here",forKey:.op); try box.encode(id,forKey:.id); try box.encode(lat,forKey:.lat); try box.encode(lon,forKey:.lon); try box.encode(accuracy,forKey:.accuracy); try box.encode(false,forKey:.refused)
        case .hidden(let id):
            try box.encode("here",forKey:.op); try box.encode(id,forKey:.id); try box.encode(0.0,forKey:.lat); try box.encode(0.0,forKey:.lon); try box.encode(0.0,forKey:.accuracy); try box.encode(true,forKey:.refused)
        case .erase(let talk,let force): try box.encode("erase",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(force,forKey:.force)
        case .rename(let talk,let title): try box.encode("rename",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(title,forKey:.title)
        case .close(let talk,let done): try box.encode("close",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(done,forKey:.done)
        case .unlink(let project,let erase,let force):
            try box.encode("unlink",forKey:.op); try box.encode(project.id,forKey:.project); try box.encode(project.name,forKey:.name); try box.encode(erase,forKey:.erase); try box.encode(force,forKey:.force)
        case .sight(let talk,let item,let id,let side):
            try box.encode("sight",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item); try box.encode(id,forKey:.id); try box.encode(side,forKey:.side)
        case .site(let talk,let site): try box.encode("site",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(site,forKey:.site)
        case .requestAccess(let access,let reason):
            try box.encode("request_access",forKey:.op); try box.encode(access,forKey:.access)
            if !reason.isEmpty { try box.encode(reason,forKey:.reason) }
        case .work(let talk,let item): try box.encode("work",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item)
        case .file(let talk,let item,let index): try box.encode("file",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(item,forKey:.item); try box.encode(index,forKey:.index)
        case .archived: try box.encode("archived",forKey:.op)
        case .archive(let talk,let force): try box.encode("archive",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(force,forKey:.force)
        case .restore(let id): try box.encode("restore",forKey:.op); try box.encode(id,forKey:.id)
        case .promote(let talk,let id): try box.encode("promote",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(id,forKey:.id)
        case .setup: try box.encode("setup",forKey:.op)
        case .skills: try box.encode("skills",forKey:.op)
        case .files(let talk,let project,let query): try box.encode("files",forKey:.op); try box.encode(talk,forKey:.talk); try box.encode(project,forKey:.project); try box.encode(query,forKey:.query)
        case .sheet(let id): try box.encode("sheet",forKey:.op); try box.encode(id,forKey:.id)
        case .save(let sheet): try box.encode("save",forKey:.op); try box.encode(sheet,forKey:.agent)
        case .remove(let id): try box.encode("remove",forKey:.op); try box.encode(id,forKey:.id)
        case .answer(let approval,let yes,let choices):
            try box.encode("answer",forKey:.op); try box.encode(approval,forKey:.approval); try box.encode(yes,forKey:.yes); try box.encode(choices,forKey:.choices)
        }
    }
}
