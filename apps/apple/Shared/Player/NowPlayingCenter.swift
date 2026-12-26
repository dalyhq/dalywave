import AVFoundation
import MediaPlayer
#if os(macOS)
import AppKit
#endif

/// Экран блокировки, Пункт управления, наушники и прерывания (звонок, Siri, другое приложение).
@MainActor
final class NowPlayingCenter {
    private let app: AppModel
    private var shown: (id: String, playing: Bool, position: Int, at: Date, art: Bool)?
    private var resume = false
    private var tokens: [any NSObjectProtocol] = []

    init(_ app: AppModel) {
        self.app = app
        app.player.watch { [weak self] in self?.publish() }
        commands()
        #if os(iOS)
        observe()
        #endif
    }

    private func publish() {
        let player = app.player, center = MPNowPlayingInfoCenter.default()
        guard let x = player.track, player.now.device.mirrored == false else {
            if shown != nil { (center.nowPlayingInfo, center.playbackState, shown) = (nil, .stopped, nil) }
            return
        }
        let ms = player.positionMs(), playing = player.isPlaying, url = x.album?.image.flatMap { app.url($0.large) }
        let art = url.flatMap { Images.shared.cached($0) }
        if let s = shown, s.id == x.id, s.playing == playing, s.art == (art != nil) {
            // Позицию система считает сама — поправляем только скачок
            let expected = s.position + (playing ? Int(Date.now.timeIntervalSince(s.at) * 1000) : 0)
            if abs(expected - ms) < 1500 { return }
        }
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: x.fullTitle, MPMediaItemPropertyArtist: x.artistLine, MPMediaItemPropertyAlbumTitle: x.album?.title ?? "",
            MPMediaItemPropertyPlaybackDuration: Double(player.duration) / 1000, MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(ms) / 1000,
            MPNowPlayingInfoPropertyPlaybackRate: playing ? 1.0 : 0.0, MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
        ]
        if let art { info[MPMediaItemPropertyArtwork] = Self.artwork(art) }
        center.nowPlayingInfo = info
        // На Mac состояние берут отсюда; на телефоне — из звуковой сессии, но своему движку надёжнее сказать прямо
        center.playbackState = playing ? .playing : .paused
        if art == nil, let url { Task { if await Images.shared.load(url) != nil { publish() } } }
        shown = (x.id, playing, ms, .now, art != nil)
        let c = MPRemoteCommandCenter.shared()
        c.likeCommand.isActive = app.library.isLiked(x)
        c.changeShuffleModeCommand.currentShuffleType = player.now.shuffle == .off ? .off : .items
        c.changeRepeatModeCommand.currentRepeatType = switch player.now.repeat { case .off: .off; case .all: .all; case .one: .one }
    }

    /// Система просит картинку из своего потока — замыкание не должно держаться главного.
    private nonisolated static func artwork(_ image: CGImage) -> MPMediaItemArtwork {
        let size = CGSize(width: image.width, height: image.height)
        #if os(macOS)
        let picture = NSImage(cgImage: image, size: size)
        #else
        let picture = UIImage(cgImage: image)
        #endif
        return MPMediaItemArtwork(boundsSize: size) { @Sendable _ in picture }
    }

    private func commands() {
        let c = MPRemoteCommandCenter.shared(), p = app.player
        func on(_ command: MPRemoteCommand, _ act: @escaping @MainActor (MPRemoteCommandEvent) -> Void) {
            command.isEnabled = true
            command.addTarget { e in
                nonisolated(unsafe) let e = e
                MainActor.assumeIsolated { act(e) }
                return .success
            }
        }
        on(c.playCommand) { _ in p.play() }
        on(c.pauseCommand) { _ in p.pause() }
        on(c.togglePlayPauseCommand) { _ in p.toggle() }
        on(c.nextTrackCommand) { _ in p.next() }
        on(c.previousTrackCommand) { _ in p.previous() }
        on(c.changePlaybackPositionCommand) { if let e = $0 as? MPChangePlaybackPositionCommandEvent { p.seek(to: Int(e.positionTime * 1000)) } }
        on(c.likeCommand) { _ in p.like() }
        on(c.changeShuffleModeCommand) { if let e = $0 as? MPChangeShuffleModeCommandEvent { p.shuffle(e.shuffleType != .off) } }
        on(c.changeRepeatModeCommand) { if let e = $0 as? MPChangeRepeatModeCommandEvent { p.loop(e.repeatType == .off ? .off : e.repeatType == .one ? .one : .all) } }
        c.likeCommand.localizedTitle = t("player.like")
    }

    #if os(iOS)
    private func observe() {
        let core = app.core
        func on(_ name: Notification.Name, _ act: @escaping @MainActor ([AnyHashable: Any]) -> Void) {
            tokens.append(NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { n in
                nonisolated(unsafe) let info = n.userInfo ?? [:]
                MainActor.assumeIsolated { act(info) }
            })
        }
        on(AVAudioSession.interruptionNotification) { [weak self] info in
            guard let self, let raw = info[AVAudioSessionInterruptionTypeKey] as? UInt else { return }
            if raw == AVAudioSession.InterruptionType.began.rawValue {
                resume = app.player.isPlaying && !app.player.now.device.mirrored
                if resume { core.send("player.pause") }
            } else if resume, AVAudioSession.InterruptionOptions(rawValue: info[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0).contains(.shouldResume) {
                resume = false
                core.send("player.play")
            }
        }
        on(AVAudioSession.routeChangeNotification) { [weak self] info in
            AudioRoute.shared.refresh()
            core.signal("route")
            // Выдернули наушники — тишина, как во всех плеерах
            if info[AVAudioSessionRouteChangeReasonKey] as? UInt == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue, self?.app.player.now.device.mirrored == false {
                core.send("player.pause")
            }
        }
        on(AVAudioSession.mediaServicesWereResetNotification) { _ in core.signal("reopen") }
    }
    #endif
}
