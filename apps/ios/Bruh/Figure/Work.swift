import QuartzCore
import SwiftUI

/// A face at work, as a loop with no seam: it reads two lines, looks up to think it over, blinks and goes back to the page. The same
/// path as on the computer (`figure/src/work.rs`), and only arithmetic of where it is in the turn, so that it is drawn once.
nonisolated enum AtWork {
    /// Seconds of a whole turn, and its frames.
    static let turn = 4.0, frames = 80

    private static func ease(_ t:Float) -> Float { let t = min(1,max(0,t)); return t*t*(3-2*t) }
    /// When it gets to each place, how long it takes to go there, and the place: across, down and how far the head leans.
    private static let path:[(start:Float,long:Float,goal:SIMD3<Float>)] = [
        (0.00,0.050,.init(-0.62,0.20,-0.030)),(0.09,0.035,.init(-0.08,0.20,-0.005)),(0.17,0.035,.init(0.52,0.22,0.030)),
        (0.27,0.050,.init(-0.62,0.46,-0.030)),(0.36,0.035,.init(-0.08,0.46,-0.005)),(0.44,0.035,.init(0.52,0.48,0.030)),
        // What it has read, thought over.
        (0.55,0.080,.init(0.42,-0.62,0.095)),(0.74,0.070,.init(-0.30,-0.56,0.060)),(0.93,0.070,.init(-0.62,0.20,-0.030))]
    /// Where it looks, from 0 to 1 of the turn.
    static func gaze(_ t:Float) -> SIMD3<Float> {
        path.dropFirst().reduce(path[0].goal) { at,leg in at+(leg.goal-at)*ease((t-leg.start)/leg.long) }
    }
    /// How open the eyes are: they close as it goes up, and as it comes back to the page.
    static func open(_ t:Float) -> Float { max(0.07,min(1,abs(t-0.575)/0.026,abs(t-0.955)/0.026)) }
}

/// The frames of a turn as pictures, for the layer that plays them.
nonisolated final class WorkReel:Sendable {
    let frames:[CGImage]
    init(_ frames:[CGImage]) { self.frames = frames }
}

/// Plays a turn over and over. The render server changes the picture, so the app is not asked for a single frame, and all the
/// faces keep the same time: two agents at work move together, and one that is drawn again does not start over.
struct WorkReelView:UIViewRepresentable {
    let reel:WorkReel
    func makeUIView(context:Context) -> UIView {
        let view = UIView()
        view.isUserInteractionEnabled = false
        view.layer.contentsGravity = .resizeAspect
        return view
    }
    func updateUIView(_ view:UIView,context:Context) {
        guard context.coordinator.playing !== reel else { return }
        context.coordinator.playing = reel
        view.layer.contents = reel.frames.first
        let film = CAKeyframeAnimation(keyPath:"contents")
        film.values = reel.frames
        film.calculationMode = .discrete
        film.duration = AtWork.turn
        film.repeatCount = .infinity
        film.beginTime = (CACurrentMediaTime()/AtWork.turn).rounded(.down)*AtWork.turn
        // It goes on where it was when the app comes back.
        film.isRemovedOnCompletion = false
        view.layer.add(film,forKey:"work")
    }
    func makeCoordinator() -> Playing { Playing() }
    final class Playing { var playing:WorkReel? }
}
