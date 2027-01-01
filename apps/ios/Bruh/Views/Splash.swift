import SwiftUI

/// The start. iOS shows it by itself while the app opens (`LaunchScreen.storyboard`), at no cost; this is the same picture in the
/// same places, that goes as soon as there is something under it. It takes no touches: nobody has to wait for it.
struct Splash:ViewModifier {
    @State private var up = true
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    /// The list of the computer, or a screen that does not need it.
    private var ready:Bool { store.room != nil || store.pairing == nil || store.reach.lost }

    func body(content:Content) -> some View {
        content
            .scaleEffect(up && !reduced ? 1.05 : 1)
            .overlay { if up { picture.transition(reduced ? .opacity : .scale(scale:1.12).combined(with:.opacity)) } }
            // With no word from the computer it goes too, and the screen says that it is looking for it.
            .task(id:ready) {
                guard up else { return }
                try? await Task.sleep(for:.milliseconds(ready ? 80 : 700))
                if !Task.isCancelled { withAnimation(.smooth(duration:reduced ? 0.2 : 0.38)) { up = false } }
            }
    }
    private var picture:some View {
        GeometryReader { space in
            Image("SplashSilk").resizable().scaledToFill().frame(width:space.size.width,height:space.size.height).clipped()
                .overlay { Image("SplashFace") }
                .overlay { Image("SplashName").offset(y:117) }
        }
        .ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
}
