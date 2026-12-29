import CoreTransferable
import Photos
import SwiftUI
import UniformTypeIdentifiers

/// The pictures of a message, whole and over black: pinched or touched twice they come closer, and dragging down puts them away.
struct PictureViewer:View {
    let names:[String]
    @State var shown:Int
    let load:(Int) async -> Data?
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var loaded = [Int:Data]()
    /// Touched once, only the picture is left.
    @State private var bare = false
    @State private var saved = false
    @State private var refused = false
    private var name:String { names.indices.contains(shown) ? names[shown] : "" }
    var body:some View {
        ZStack {
            Color.black.ignoresSafeArea()
            TabView(selection:$shown) {
                ForEach(names.indices,id:\.self) { index in
                    Group {
                        if let data = loaded[index] { Zoomed(data:data) { withAnimation(.easeOut(duration:0.2)) { bare.toggle() } }.accessibilityLabel("Imagen \(names[index])") }
                        else { ProgressView().tint(.white) }
                    }
                    .ignoresSafeArea().tag(index)
                    .task { if loaded[index] == nil, let data = await load(index) { loaded[index] = data } }
                }
            }
            .tabViewStyle(.page(indexDisplayMode:.never)).ignoresSafeArea()
            VStack {
                HStack(spacing:12) {
                    Orbit(symbol:"xmark",name:"Cerrar") { dismiss() }
                    VStack(spacing:1) {
                        Text(name).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
                        if names.count > 1 { Text("\(shown+1) de \(names.count)").font(.caption.monospacedDigit()).foregroundStyle(.white.opacity(0.7)) }
                    }
                    .frame(maxWidth:.infinity)
                    // As wide as the button across, so that the name stays in the middle.
                    Color.clear.frame(width:46,height:46)
                }
                Spacer()
                if let data = loaded[shown] {
                    HStack(spacing:14) {
                        ShareLink(item:PictureFile(data:data,name:name),preview:SharePreview(name)) { sign("square.and.arrow.up") }.buttonStyle(Press()).floating(.circle).accessibilityLabel("Compartir")
                        Orbit(symbol:saved ? "checkmark" : "square.and.arrow.down",name:saved ? "Guardada" : "Guardar en Fotos") { save(data) }.disabled(saved)
                    }
                }
            }
            .padding(.horizontal,16).padding(.vertical,6).foregroundStyle(.white).opacity(bare ? 0 : 1).allowsHitTesting(!bare)
        }
        .environment(\.colorScheme,.dark).statusBarHidden(bare)
        .onChange(of:shown) { saved = false }
        .alert("Permite guardar en Fotos",isPresented:$refused) {
            Button("Abrir Ajustes") { if let url = URL(string:UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } }
            Button("Cancelar",role:.cancel) {}
        }
    }
    private func sign(_ symbol:String) -> some View { Image(systemName:symbol).font(.system(size:18,weight:.medium)).frame(width:46,height:46).contentShape(.circle) }
    /// As it came: a GIF goes on moving in the photos.
    private func save(_ data:Data) {
        Task {
            guard await PHPhotoLibrary.requestAuthorization(for:.addOnly) == .authorized else { refused = true; return }
            do {
                try await Self.keep(data)
                withAnimation(.snap) { saved = true }
                Haptics.play(.arrive)
            } catch { store.notice = error.localizedDescription }
        }
    }
    /// Photos runs its block on a thread of its own.
    private nonisolated static func keep(_ data:Data) async throws {
        try await PHPhotoLibrary.shared().performChanges { PHAssetCreationRequest.forAsset().addResource(with:.photo,data:data,options:nil) }
    }
}

/// The very bytes of a picture, with its name.
private nonisolated struct PictureFile:Transferable, Sendable {
    let data:Data, name:String
    static var transferRepresentation:some TransferRepresentation {
        FileRepresentation(exportedContentType:.image) { one in
            let folder = FileManager.default.temporaryDirectory.appending(path:"compartir",directoryHint:.isDirectory)
            // Only the last one is kept.
            try? FileManager.default.removeItem(at:folder)
            try FileManager.default.createDirectory(at:folder,withIntermediateDirectories:true)
            let file = folder.appending(path:one.name.replacing("/",with:"-"))
            try one.data.write(to:file)
            return SentTransferredFile(file)
        }
    }
}

/// A picture inside a scroll view that comes closer: the system's own pinch, with its edges and its bounce.
private struct Zoomed:UIViewRepresentable {
    let data:Data, tapped:() -> Void
    @Environment(\.accessibilityReduceMotion) private var reduced
    func makeCoordinator() -> Hand { Hand() }
    func makeUIView(context:Context) -> Lens {
        let lens = Lens()
        lens.delegate = context.coordinator
        let twice = UITapGestureRecognizer(target:context.coordinator,action:#selector(Hand.closer)), once = UITapGestureRecognizer(target:context.coordinator,action:#selector(Hand.touched))
        twice.numberOfTapsRequired = 2
        once.require(toFail:twice)
        lens.addGestureRecognizer(twice); lens.addGestureRecognizer(once)
        return lens
    }
    func updateUIView(_ lens:Lens,context:Context) {
        context.coordinator.tapped = tapped
        lens.film.show(data,moving:!reduced)
    }
    static func dismantleUIView(_ lens:Lens,coordinator:Hand) { lens.film.stop() }

    final class Lens:UIScrollView {
        let film = Film()
        private var before = CGSize.zero
        override init(frame:CGRect) {
            super.init(frame:frame)
            maximumZoomScale = 6; showsVerticalScrollIndicator = false; showsHorizontalScrollIndicator = false
            contentInsetAdjustmentBehavior = .never
            addSubview(film)
        }
        required init?(coder:NSCoder) { fatalError() }
        override func layoutSubviews() {
            super.layoutSubviews()
            // Turning the phone starts again from the whole picture.
            if before != bounds.size { before = bounds.size; zoomScale = 1; film.frame = CGRect(origin:.zero,size:bounds.size); contentSize = bounds.size }
        }
    }
    final class Hand:NSObject, UIScrollViewDelegate {
        var tapped:() -> Void = {}
        func viewForZooming(in lens:UIScrollView) -> UIView? { (lens as? Lens)?.film }
        @objc func touched() { tapped() }
        @objc func closer(_ tap:UITapGestureRecognizer) {
            guard let lens = tap.view as? Lens else { return }
            if lens.zoomScale > 1.01 { return lens.setZoomScale(1,animated:true) }
            let at = tap.location(in:lens.film), wide = lens.bounds.width/2.5, high = lens.bounds.height/2.5
            lens.zoom(to:CGRect(x:at.x-wide/2,y:at.y-high/2,width:wide,height:high),animated:true)
        }
    }
}
