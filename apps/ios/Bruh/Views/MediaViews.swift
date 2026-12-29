import AVFoundation
import AVKit
import CoreTransferable
import Photos
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

/// Activates `.playback` while a video or audio plays so it is heard even with the silent switch on,
/// and hands the session back to `.ambient` afterwards.
enum MediaSession {
    private static var holders = 0
    static func begin(movie:Bool) {
        holders += 1
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback,mode:movie ? .moviePlayback : .default)
        try? session.setActive(true)
    }
    static func end() {
        holders = max(0,holders-1)
        guard holders == 0 else { return }
        let session = AVAudioSession.sharedInstance()
        try? session.setActive(false,options:.notifyOthersOnDeactivation)
        try? session.setCategory(.ambient)
    }
}

/// Ensures only one inline audio player runs at a time inside the chat.
@Observable final class AudioDeck {
    static let shared = AudioDeck()
    var active:String?
    private var stopper:(() -> Void)?
    func claim(_ id:String,stop:@escaping () -> Void) {
        if active != id { stopper?() }
        active = id
        stopper = stop
    }
    func release(_ id:String) {
        guard active == id else { return }
        active = nil
        stopper = nil
    }
    func stopAll() {
        stopper?()
        active = nil
        stopper = nil
    }
}

/// Safe local temporary storage for fetched chat attachments.
nonisolated enum MediaStore {
    static var folder:URL { URL.temporaryDirectory.appending(path:"adjuntos",directoryHint:.isDirectory) }
    static func write(_ data:Data,talk:String,item:String,index:Int,name:String) -> URL? {
        let safe = (name as NSString).lastPathComponent
        guard !safe.isEmpty, safe != ".", safe != ".." else { return nil }
        let key = "\(talk)-\(item)-\(index)".replacing("/",with:"-").replacing(":",with:"-")
        let inside = folder.appending(path:key,directoryHint:.isDirectory)
        do {
            try FileManager.default.createDirectory(at:inside,withIntermediateDirectories:true)
            let url = inside.appending(path:safe)
            try data.write(to:url,options:[.atomic,.completeFileProtection])
            return url
        } catch { return nil }
    }
    static func thumbnail(of url:URL) async -> UIImage? {
        let asset = AVURLAsset(url:url)
        let generator = AVAssetImageGenerator(asset:asset)
        generator.appliesPreferredTrackTransform = true
        generator.maximumSize = CGSize(width:640,height:640)
        return await withCheckedContinuation { done in
            generator.generateCGImageAsynchronously(for:.zero) { image,_,_ in
                done.resume(returning:image.map(UIImage.init(cgImage:)))
            }
        }
    }
    static func duration(of url:URL) async -> Double {
        let asset = AVURLAsset(url:url)
        guard let time = try? await asset.load(.duration), time.seconds.isFinite, time.seconds > 0 else { return 0 }
        return time.seconds
    }
    static func clock(_ seconds:Double) -> String {
        let total = seconds.isFinite && seconds > 0 ? Int(seconds) : 0
        if total >= 3600 { return String(format:"%d:%02d:%02d",total/3600,(total/60)%60,total%60) }
        return String(format:"%d:%02d",total/60,total%60)
    }
}

/// Shares a local attachment with its original extension and content type.
nonisolated struct SharedMedia:Transferable, Sendable {
    let url:URL
    static var transferRepresentation:some TransferRepresentation {
        FileRepresentation(exportedContentType:.data) { SentTransferredFile($0.url) }
    }
}

/// Non-image attachments of a message: inline audio players, playable video cards, and Quick Look file cards.
struct MessageFiles:View {
    let talk:String
    let item:Item
    @Environment(Store.self) private var store
    @State private var video:LocalVideo?
    @State private var preview:URL?
    struct LocalVideo:Identifiable { let id:String, url:URL, name:String }

    var body:some View {
        VStack(alignment:item.mine ? .trailing : .leading,spacing:8) {
            ForEach(item.files) { file in
                if file.isVideo {
                    VideoCard(talk:talk,item:item.id,file:file,mine:item.mine) { url in
                        video = LocalVideo(id:"\(item.id)/\(file.index)",url:url,name:file.name)
                    } openQuickLook: { url in
                        MediaSession.begin(movie:true)
                        preview = url
                    }
                } else if file.isAudio {
                    AudioCard(talk:talk,item:item.id,file:file,mine:item.mine) { url in
                        MediaSession.begin(movie:false)
                        preview = url
                    }
                } else {
                    FileCard(talk:talk,item:item.id,file:file,mine:item.mine) { url in
                        preview = url
                    }
                }
            }
        }
        .fullScreenCover(item:$video) { one in
            VideoViewer(url:one.url,name:one.name)
        }
        .quickLookPreview($preview)
        .onChange(of:preview) { old,new in
            if old != nil, new == nil, let ext = old?.pathExtension.lowercased(), ["mp4","mov","m4v","avi","mkv","webm","mpg","mpeg","wmv","mp3","m4a","wav","aac","flac","aif","aiff","caf","ogg","opus","wma"].contains(ext) {
                MediaSession.end()
            }
        }
    }
}

/// A compact video card in the chat; tapping plays it full screen with audio.
private struct VideoCard:View {
    let talk:String, item:String, file:Attachment, mine:Bool
    let play:(URL) -> Void
    let openQuickLook:(URL) -> Void
    @Environment(Store.self) private var store
    @State private var thumb:UIImage?
    @State private var length:Double = 0
    @State private var local:URL?
    @State private var loading = false

    var body:some View {
        let wide:CGFloat = mine ? 220 : 280
        Button { Task { await open() } } label: {
            ZStack {
                if let thumb {
                    Image(uiImage:thumb).resizable().scaledToFill()
                } else {
                    Color.soft
                }
                if thumb != nil { Color.black.opacity(0.28) }
                VStack(spacing:6) {
                    ZStack {
                        Circle().fill(thumb != nil ? Color.black.opacity(0.55) : Color.ink.opacity(0.1)).frame(width:48,height:48)
                        if loading {
                            ProgressView().tint(thumb != nil ? .white : Color.ink)
                        } else {
                            Image(systemName:"play.fill").font(.system(size:18,weight:.semibold))
                                .foregroundStyle(thumb != nil ? Color.white : Color.ink)
                                .offset(x:1.5)
                        }
                    }
                    if thumb == nil {
                        Text(verbatim:file.name).font(.caption.weight(.medium)).foregroundStyle(Color.ink).lineLimit(1).truncationMode(.middle).padding(.horizontal,14)
                    }
                }
            }
            .frame(width:wide,height:round(wide*9/16))
            .overlay(alignment:.bottomLeading) {
                HStack(spacing:6) {
                    if thumb != nil {
                        Text(verbatim:file.name).lineLimit(1).truncationMode(.middle)
                    }
                    Spacer(minLength:4)
                    Text(length > 0 ? MediaStore.clock(length) : ByteCountFormatter.string(fromByteCount:Int64(file.size),countStyle:.file))
                        .monospacedDigit().fixedSize()
                }
                .font(.caption2.weight(.medium))
                .foregroundStyle(thumb != nil ? Color.white : Color.ink2)
                .padding(.horizontal,10).padding(.vertical,7)
                .background {
                    if thumb != nil {
                        LinearGradient(colors:[.clear,.black.opacity(0.55)],startPoint:.top,endPoint:.bottom)
                    }
                }
            }
            .clipShape(.rect(cornerRadius:Radius.inner,style:.continuous))
            .contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.97))
        .accessibilityLabel("Vídeo \(file.name)")
        .task(id:"\(talk)/\(item)/\(file.index)") {
            guard local == nil, file.size <= 12 << 20 else { return }
            guard let data = await store.attachment(talk:talk,item:item,index:file.index,quiet:true),
                  let url = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return }
            local = url
            async let preview = MediaStore.thumbnail(of:url)
            async let secs = MediaStore.duration(of:url)
            let (image,duration) = await (preview,secs)
            if let image { withAnimation(.calm) { thumb = image } }
            length = duration
        }
    }
    private func open() async {
        if let local { Haptics.play(.tap); play(local); return }
        loading = true
        defer { loading = false }
        guard let data = await store.attachment(talk:talk,item:item,index:file.index),
              let url = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return }
        local = url
        Haptics.play(.tap)
        play(url)
    }
}

/// Full-screen video player with native controls, sound (`.playback`), share, save to Photos, and Quick Look fallback.
struct VideoViewer:View {
    let url:URL
    let name:String
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var player:AVPlayer?
    @State private var failed = false
    @State private var saved = false
    @State private var refused = false
    @State private var preview:URL?

    var body:some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if failed {
                VStack(spacing:16) {
                    Image(systemName:"film").font(.system(size:40)).foregroundStyle(.white.opacity(0.6))
                    Text("No se pudo reproducir aquí. Puedes abrirlo en Vista rápida.").font(.subheadline).foregroundStyle(.white.opacity(0.85)).multilineTextAlignment(.center).padding(.horizontal,32)
                    Button("Vista rápida") { preview = url }.buttonStyle(Pill(filled:true))
                }
            } else if let player {
                VideoPlayer(player:player).ignoresSafeArea()
            } else {
                ProgressView().tint(.white)
            }
            VStack {
                HStack(spacing:12) {
                    Orbit(symbol:"xmark",name:"Cerrar") { dismiss() }
                    Text(verbatim:name).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle).frame(maxWidth:.infinity)
                    Orbit(symbol:"eye",name:"Vista rápida") { player?.pause(); preview = url }
                }
                Spacer()
                HStack(spacing:14) {
                    ShareLink(item:SharedMedia(url:url),preview:SharePreview(name)) {
                        Image(systemName:"square.and.arrow.up").font(.system(size:18,weight:.medium)).frame(width:46,height:46).contentShape(.circle)
                    }
                    .buttonStyle(Press()).floating(.circle).accessibilityLabel("Compartir")
                    Orbit(symbol:saved ? "checkmark" : "square.and.arrow.down",name:saved ? "Guardado" : "Guardar en Fotos") { save() }.disabled(saved)
                }
                .padding(.bottom,56)
            }
            .padding(.horizontal,16).padding(.vertical,6).foregroundStyle(.white)
        }
        .environment(\.colorScheme,.dark)
        .quickLookPreview($preview)
        .onAppear { start() }
        .onDisappear {
            player?.pause()
            player = nil
            MediaSession.end()
        }
        .alert("Permite guardar en Fotos",isPresented:$refused) {
            Button("Abrir Ajustes") { if let settings = URL(string:UIApplication.openSettingsURLString) { UIApplication.shared.open(settings) } }
            Button("Cancelar",role:.cancel) {}
        }
    }
    private func start() {
        MediaSession.begin(movie:true)
        let item = AVPlayerItem(url:url)
        let made = AVPlayer(playerItem:item)
        player = made
        made.play()
        Task {
            // Check whether AVPlayer can decode this codec; if not, offer Quick Look cleanly.
            for _ in 0..<25 {
                if item.status == .failed { failed = true; return }
                if item.status == .readyToPlay { return }
                try? await Task.sleep(for:.milliseconds(100))
                if Task.isCancelled { return }
            }
        }
    }
    private func save() {
        Task {
            guard await PHPhotoLibrary.requestAuthorization(for:.addOnly) == .authorized else { refused = true; return }
            do {
                let target = url
                try await PHPhotoLibrary.shared().performChanges {
                    PHAssetCreationRequest.forAsset().addResource(with:.video,fileURL:target,options:nil)
                }
                withAnimation(.snap) { saved = true }
                Haptics.play(.arrive)
            } catch { store.notice = error.localizedDescription }
        }
    }
}

/// Compact inline audio player inside the chat, with scrubbing, time and Quick Look/share fallback.
private struct AudioCard:View {
    let talk:String, item:String, file:Attachment, mine:Bool
    let openQuickLook:(URL) -> Void
    @Environment(Store.self) private var store
    @State private var player:AVPlayer?
    @State private var local:URL?
    @State private var playing = false
    @State private var loading = false
    @State private var elapsed:Double = 0
    @State private var duration:Double = 0
    @State private var observer:Any?
    @State private var endNote:NSObjectProtocol?
    private var key:String { "\(talk)/\(item)/\(file.index)" }

    var body:some View {
        HStack(spacing:10) {
            Button { Task { await toggle() } } label: {
                ZStack {
                    Circle().fill(Color.ink.opacity(0.09)).frame(width:36,height:36)
                    if loading {
                        ProgressView().scaleEffect(0.75)
                    } else {
                        Image(systemName:playing ? "pause.fill" : "play.fill")
                            .font(.system(size:14,weight:.semibold))
                            .foregroundStyle(Color.ink)
                            .offset(x:playing ? 0 : 1)
                    }
                }
            }
            .buttonStyle(Press())
            .accessibilityLabel(playing ? String(localized:"Pausar") : String(localized:"Reproducir"))
            VStack(alignment:.leading,spacing:4) {
                Text(verbatim:file.name).font(.footnote.weight(.medium)).foregroundStyle(Color.ink).lineLimit(1).truncationMode(.middle)
                HStack(spacing:8) {
                    GeometryReader { box in
                        let part = duration > 0 ? min(1,max(0,elapsed/duration)) : 0
                        ZStack(alignment:.leading) {
                            Capsule().fill(Color.ink.opacity(0.12)).frame(height:4)
                            Capsule().fill(Color.ink).frame(width:max(4,box.size.width*part),height:4)
                        }
                        .frame(maxHeight:.infinity)
                        .contentShape(.rect)
                        .gesture(DragGesture(minimumDistance:0).onChanged { value in
                            guard let player, duration > 0 else { return }
                            let target = min(1,max(0,value.location.x/max(1,box.size.width)))*duration
                            elapsed = target
                            player.seek(to:CMTime(seconds:target,preferredTimescale:600))
                        })
                    }
                    .frame(height:14)
                    Text(duration > 0 ? "\(MediaStore.clock(elapsed)) / \(MediaStore.clock(duration))" : ByteCountFormatter.string(fromByteCount:Int64(file.size),countStyle:.file))
                        .font(.caption2.monospacedDigit()).foregroundStyle(Color.ink2).fixedSize()
                }
            }
            Button { Task { await fallback() } } label: {
                Image(systemName:"ellipsis").font(.system(size:14,weight:.semibold)).foregroundStyle(Color.ink2)
                    .frame(width:28,height:36).contentShape(.rect)
            }
            .buttonStyle(Press()).accessibilityLabel("Vista rápida")
        }
        .padding(.horizontal,10).padding(.vertical,9)
        .frame(maxWidth:mine ? 260 : 310)
        .background(Color.soft,in:.rect(cornerRadius:Radius.inner,style:.continuous))
        .accessibilityElement(children:.contain)
        .accessibilityLabel("Audio \(file.name)")
        .onDisappear { stop() }
    }
    private func toggle() async {
        if playing { pause(); return }
        if player == nil {
            guard await prepare() else { return }
        }
        guard let player else { return }
        AudioDeck.shared.claim(key) { pause() }
        MediaSession.begin(movie:false)
        if duration > 0, elapsed >= duration-0.1 { _ = await player.seek(to:.zero); elapsed = 0 }
        player.play()
        playing = true
    }
    private func prepare() async -> Bool {
        loading = true
        defer { loading = false }
        let url:URL
        if let local { url = local }
        else {
            guard let data = await store.attachment(talk:talk,item:item,index:file.index),
                  let written = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return false }
            local = written
            url = written
        }
        let item = AVPlayerItem(url:url)
        let made = AVPlayer(playerItem:item)
        let secs = await MediaStore.duration(of:url)
        if item.status == .failed {
            openQuickLook(url)
            return false
        }
        duration = secs
        player = made
        observer = made.addPeriodicTimeObserver(forInterval:CMTime(seconds:0.15,preferredTimescale:600),queue:.main) { time in
            MainActor.assumeIsolated {
                if time.seconds.isFinite { elapsed = time.seconds }
            }
        }
        endNote = NotificationCenter.default.addObserver(forName:.AVPlayerItemDidPlayToEndTime,object:item,queue:.main) { _ in
            MainActor.assumeIsolated {
                playing = false
                elapsed = 0
                made.seek(to:.zero)
                AudioDeck.shared.release(key)
                MediaSession.end()
            }
        }
        return true
    }
    private func pause() {
        guard playing else { return }
        player?.pause()
        playing = false
        AudioDeck.shared.release(key)
        MediaSession.end()
    }
    private func stop() {
        let wasPlaying = playing
        player?.pause()
        if let observer, let player { player.removeTimeObserver(observer) }
        observer = nil
        if let endNote { NotificationCenter.default.removeObserver(endNote) }
        endNote = nil
        player = nil
        playing = false
        AudioDeck.shared.release(key)
        if wasPlaying { MediaSession.end() }
    }
    private func fallback() async {
        if let local { openQuickLook(local); return }
        loading = true
        defer { loading = false }
        guard let data = await store.attachment(talk:talk,item:item,index:file.index),
              let written = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return }
        local = written
        openQuickLook(written)
    }
}

/// Compact document/file card in the chat; tapping downloads and opens in Quick Look.
private struct FileCard:View {
    let talk:String, item:String, file:Attachment, mine:Bool
    let open:(URL) -> Void
    @Environment(Store.self) private var store
    @State private var loading = false

    var body:some View {
        Button { Task { await fetch() } } label: {
            HStack(spacing:10) {
                LanguageMark(path:file.name,size:28)
                VStack(alignment:.leading,spacing:1) {
                    Text(verbatim:file.name).font(.subheadline.weight(.medium)).foregroundStyle(Color.ink).lineLimit(1).truncationMode(.middle)
                    Text(Int64(file.size),format:.byteCount(style:.file)).font(.caption).foregroundStyle(Color.ink2)
                }
                Spacer(minLength:6)
                if loading { Spinner(size:14) }
                else { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink3) }
            }
            .padding(.horizontal,11).padding(.vertical,9)
            .frame(maxWidth:mine ? 260 : 310,minHeight:48)
            .background(Color.soft,in:.rect(cornerRadius:Radius.inner,style:.continuous))
            .contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.97)).disabled(loading)
        .accessibilityLabel("Archivo \(file.name)")
    }
    private func fetch() async {
        loading = true
        defer { loading = false }
        guard let data = await store.attachment(talk:talk,item:item,index:file.index),
              let url = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return }
        Haptics.play(.tap)
        open(url)
    }
}
