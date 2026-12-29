@preconcurrency import AVFoundation
import SwiftUI

/// The camera, only to find one of Bruh's codes.
struct ScanView:View {
    let found:(String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var ready:Bool?
    var body:some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if ready == true {
                Camera(found:found).ignoresSafeArea()
                RoundedRectangle(cornerRadius:34,style:.continuous).strokeBorder(.white.opacity(0.9),lineWidth:3).frame(width:250,height:250)
            } else if ready == false {
                ContentUnavailableView { Label("Sin cámara",systemImage:"camera") } description: { Text("Permite la cámara en Ajustes, o vuelve y pega el código.") } actions: {
                    Button("Abrir Ajustes") { if let url = URL(string:UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } }.buttonStyle(Pill())
                }
                .environment(\.colorScheme,.dark)
            }
        }
        .overlay(alignment:.topTrailing) { Orbit(symbol:"xmark",name:"Cerrar") { dismiss() }.environment(\.colorScheme,.dark).padding(20) }
        .overlay(alignment:.bottom) { if ready == true { Text("Apunta al código del ordenador").font(.subheadline.weight(.medium)).padding(.horizontal,18).padding(.vertical,12).floating(.capsule,interactive:false).environment(\.colorScheme,.dark).padding(.bottom,48) } }
        .task {
            let allowed = await AVCaptureDevice.requestAccess(for:.video)
            ready = allowed && AVCaptureDevice.default(for:.video) != nil
        }
    }

    private struct Camera:UIViewRepresentable {
        let found:(String) -> Void
        func makeUIView(context:Context) -> Screen { Screen(found:found) }
        func updateUIView(_ view:Screen,context:Context) {}
        static func dismantleUIView(_ view:Screen,coordinator:()) { view.stop() }
    }
    private final class Screen:UIView, @preconcurrency AVCaptureMetadataOutputObjectsDelegate {
        private nonisolated(unsafe) let session = AVCaptureSession()
        private var found:((String) -> Void)?
        override class var layerClass:AnyClass { AVCaptureVideoPreviewLayer.self }
        init(found:@escaping (String) -> Void) {
            self.found = found
            super.init(frame:.zero)
            guard let camera = AVCaptureDevice.default(for:.video), let input = try? AVCaptureDeviceInput(device:camera), session.canAddInput(input) else { return }
            session.addInput(input)
            let output = AVCaptureMetadataOutput()
            guard session.canAddOutput(output) else { return }
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self,queue:.main)
            output.metadataObjectTypes = [.qr]
            let preview = layer as! AVCaptureVideoPreviewLayer
            preview.session = session; preview.videoGravity = .resizeAspectFill
            // It blocks until the camera is on.
            DispatchQueue.global(qos:.userInitiated).async { [session] in session.startRunning() }
        }
        required init?(coder:NSCoder) { fatalError() }
        func stop() { DispatchQueue.global().async { [session] in session.stopRunning() } }
        func metadataOutput(_ output:AVCaptureMetadataOutput,didOutput objects:[AVMetadataObject],from connection:AVCaptureConnection) {
            guard let text = objects.lazy.compactMap({ ($0 as? AVMetadataMachineReadableCodeObject)?.stringValue }).first(where:{ $0.hasPrefix("bruh:") }), let found else { return }
            self.found = nil
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            found(text)
        }
    }
}
