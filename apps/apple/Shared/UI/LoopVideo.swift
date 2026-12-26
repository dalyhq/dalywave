import AVFoundation
import SwiftUI

/// Видео без звука по кругу: живая обложка или кусок клипа. Место на экране занимает только готовая картинка.
struct LoopVideo {
    var url: URL
    var playing = true
    /// Где видео должно быть сейчас: клип идёт под музыку, а не сам по себе.
    var position: (() -> Double?)?

    @MainActor final class Coordinator {
        let player = AVQueuePlayer()
        var looper: AVPlayerLooper?
        var url: URL?
        var position: (() -> Double?)?
        var ticker: Task<Void, Never>?

        func show(_ v: LoopVideo) {
            position = v.position
            if url != v.url {
                url = v.url
                player.removeAllItems()
                player.isMuted = true
                player.preventsDisplaySleepDuringVideoPlayback = false
                let item = AVPlayerItem(url: v.url)
                looper = v.position == nil ? AVPlayerLooper(player: player, templateItem: item) : nil
                if v.position != nil { player.insert(item, after: nil) }
                ticker?.cancel()
                if v.position != nil {
                    ticker = Task { [weak self] in
                        while !Task.isCancelled { self?.follow(); try? await Task.sleep(for: .milliseconds(500)) }
                    }
                }
            }
            v.playing ? player.play() : player.pause()
        }
        /// Разошлись с музыкой заметно — догнать.
        private func follow() {
            guard let want = position?(), player.currentItem?.status == .readyToPlay, abs(player.currentTime().seconds - want) > 0.35 else { return }
            player.seek(to: CMTime(seconds: want + 0.05, preferredTimescale: 600), toleranceBefore: .init(value: 1, timescale: 20), toleranceAfter: .init(value: 1, timescale: 20))
        }
        func stop() { ticker?.cancel(); looper = nil; player.pause(); player.removeAllItems() }
    }
    @MainActor func makeCoordinator() -> Coordinator { Coordinator() }
}

#if os(iOS)
extension LoopVideo: UIViewRepresentable {
    final class Screen: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
        var video: AVPlayerLayer { layer as! AVPlayerLayer }
    }
    func makeUIView(context: Context) -> Screen {
        let v = Screen()
        v.video.videoGravity = .resizeAspectFill
        v.video.player = context.coordinator.player
        return v
    }
    func updateUIView(_ v: Screen, context: Context) { context.coordinator.show(self) }
    static func dismantleUIView(_ v: Screen, coordinator: Coordinator) { coordinator.stop() }
}
#else
extension LoopVideo: NSViewRepresentable {
    final class Screen: NSView {
        let video = AVPlayerLayer()
        override func makeBackingLayer() -> CALayer { video }
    }
    func makeNSView(context: Context) -> Screen {
        let v = Screen()
        v.wantsLayer = true
        v.video.videoGravity = .resizeAspectFill
        v.video.player = context.coordinator.player
        return v
    }
    func updateNSView(_ v: Screen, context: Context) { context.coordinator.show(self) }
    static func dismantleNSView(_ v: Screen, coordinator: Coordinator) { coordinator.stop() }
}
#endif
