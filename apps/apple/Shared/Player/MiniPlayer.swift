import SwiftUI

/// Мини-плеер на телефоне: одна строка, нажать — раскрыть.
struct MiniPlayer: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        if let x = app.player.track {
            let now = app.player.now
            HStack(spacing: 12) {
                Button { app.router.player = true } label: {
                    HStack(spacing: 12) {
                        Cover(image: x.album?.image, size: 38, radius: 19)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(x.fullTitle).font(.onest(15, .medium)).foregroundStyle(Ink.text1)
                            Text(line(x)).font(.onest(12)).foregroundStyle(now.device.mirrored ? Accent.of(now.wave.settings.mood) : Ink.text3)
                        }
                        .lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .contentShape(.rect)
                }
                .accessibilityLabel(t("player.expand")).accessibilityValue("\(x.fullTitle), \(x.artistLine)")
                Button { app.player.toggle() } label: { Image(systemName: now.playing ? "pause.fill" : "play.fill").font(.system(size: 20)).contentTransition(.symbolEffect(.replace)).frame(width: 40, height: 44) }
                    .accessibilityLabel(t(now.playing ? "common.pause" : "common.play"))
                Button { WaveEngine.shared.skip(); app.player.next() } label: { Image(systemName: "forward.end.fill").font(.system(size: 18)).frame(width: 40, height: 44) }.accessibilityLabel(t("player.next"))
            }
            .buttonStyle(.quiet).foregroundStyle(Ink.text1).padding(.leading, 7).padding(.trailing, 8)
        }
    }
    private func line(_ x: Track) -> String { app.player.status(short: true) ?? x.artistLine }
}

extension Player {
    /// Одна строка состояния по важности: ждём файл, пропал звук, играет не здесь.
    func status(short: Bool = false) -> String? {
        if let p = now.pending { return short ? t("player.acquiring") : t(p.status == "acquiring" ? "player.acquiringLong" : "player.waitingDownloaderLong") }
        if now.soundLost { return t(short ? "player.soundRetrying" : "player.soundRetryingLong") }
        if !short { return now.device.orphaned ? t("connect.lostHint", ["name": now.device.name]) : nil }
        return now.device.mirrored ? t("connect.playingOn", ["name": now.device.name]) : nil
    }
}

/// Панель плеера на широком экране. Тесно — первой уходит полоса перемотки, потом боковые кнопки.
struct PlayerBar: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        if app.player.track != nil {
            ViewThatFits(in: .horizontal) {
                // «⋯» — где есть место; в узком окне то же меню по правому щелчку на названии
                bar(scrubber: true, sides: true, more: true); bar(scrubber: true, sides: true); bar(scrubber: false, sides: true, more: true)
                bar(scrubber: false, sides: true); bar(scrubber: false, sides: false)
            }
            .buttonStyle(.quiet).font(.system(size: 19)).padding(.leading, 10).padding(.trailing, 16).frame(height: 64)
            .glassBar().frame(maxWidth: 960).padding(.horizontal, 24)
        }
    }

    /// Правый щелчок по панели — то же меню.
    @ViewBuilder private func bar(scrubber: Bool, sides: Bool, more: Bool = false) -> some View {
        let now = app.player.now, liked = app.player.track.map(app.library.isLiked) ?? false, title: CGFloat = Sidebar.mac ? 168 : 210
        HStack(spacing: 20) {
            Button { app.router.player = true } label: {
                HStack(spacing: 12) {
                    Cover(image: app.player.track?.album?.image, size: 44, round: true)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(app.player.track?.fullTitle ?? "").font(.onest(15, .medium)).foregroundStyle(Ink.text1)
                        let status = app.player.status(short: true)
                        Text(status ?? app.player.track?.artistLine ?? "").font(.onest(13)).foregroundStyle(status == nil ? Ink.text3 : Accent.of(now.wave.settings.mood))
                    }
                    .lineLimit(1)
                }
                .frame(minWidth: 150, idealWidth: scrubber ? title : 150, maxWidth: scrubber ? title : .infinity, alignment: .leading).contentShape(.rect)
            }
            .accessibilityLabel(t("player.expand")).contextMenu { PlayerMenu() }
            Button { app.player.like() } label: { Image(systemName: liked ? "heart.fill" : "heart").foregroundStyle(liked ? Accent.of(now.wave.settings.mood) : Ink.text2) }.accessibilityLabel(t(liked ? "player.liked" : "player.like"))
            HStack(spacing: 18) {
                Button { app.player.previous() } label: { Image(systemName: "backward.end.fill") }.accessibilityLabel(t("player.prev"))
                Button { app.player.toggle() } label: { Image(systemName: now.playing ? "pause.fill" : "play.fill").font(.system(size: 24)).frame(width: 30) }.accessibilityLabel(t(now.playing ? "common.pause" : "common.play"))
                Button { app.player.next() } label: { Image(systemName: "forward.end.fill") }.accessibilityLabel(t("player.next"))
            }
            .foregroundStyle(Ink.text1)
            if scrubber { LineScrubber().frame(minWidth: 200, idealWidth: 200, maxWidth: .infinity) }
            if sides {
                HStack(spacing: 2) {
                    side(.lyrics, "music.microphone", "player.lyrics")
                    side(.queue, "text.line.first.and.arrowtriangle.forward", "player.queue")
                    DeviceButton(compact: true)
                    #if os(macOS)
                    VolumeSlider()
                    #endif
                    if more { PlayerMore(size: 18).foregroundStyle(Ink.text2) }
                }
            }
        }
    }
    private func side(_ pane: PlayerPane, _ symbol: String, _ label: String) -> some View {
        Button { app.router.pane = pane; app.router.player = true } label: { Image(systemName: symbol).font(.system(size: 18)).foregroundStyle(Ink.text2).frame(width: 40, height: 44).contentShape(.rect) }.accessibilityLabel(t(label))
    }
}

/// Громкость: значок выключает звук, полоса ведётся мышью.
struct VolumeSlider: View {
    @Environment(AppModel.self) private var app
    @State private var drag: Double?
    var body: some View {
        let now = app.player.now, v = drag ?? (now.muted ? 0 : now.volume)
        HStack(spacing: 8) {
            Button { app.player.mute(!now.muted) } label: {
                Image(systemName: v == 0 ? "speaker.slash" : v < 0.5 ? "speaker.wave.1" : "speaker.wave.2").font(.system(size: 17)).foregroundStyle(Ink.text2).frame(width: 26, height: 44, alignment: .leading).contentShape(.rect)
            }
            .buttonStyle(.quiet).accessibilityLabel(t(now.muted ? "player.unmute" : "player.mute"))
            GeometryReader { g in
                ZStack(alignment: .leading) { Capsule().fill(Ink.fill3); Capsule().fill(Ink.text1).frame(width: g.size.width * v) }
                    .frame(height: 4).frame(maxHeight: .infinity).contentShape(.rect)
                    .gesture(DragGesture(minimumDistance: 0).onChanged { let x = min(1, max(0, $0.location.x / g.size.width)); drag = x; app.player.volume(x) }.onEnded { _ in if now.muted { app.player.mute(false) }; drag = nil })
            }
            .frame(width: 84, height: 30).accessibilityElement().accessibilityLabel(t("player.volume")).accessibilityValue(v.formatted(.percent.precision(.fractionLength(0))))
            .accessibilityAdjustableAction { app.player.volume(min(1, max(0, now.volume + ($0 == .increment ? 0.1 : -0.1)))) }
        }
        .disabled(!now.device.volume)
    }
}

/// Полоса перемотки линией — для узких мест.
struct LineScrubber: View {
    @Environment(AppModel.self) private var app
    @State private var drag: Double?
    var body: some View {
        TimelineView(.animation(minimumInterval: 0.25, paused: !app.player.position.moving && drag == nil)) { c in
            let total = max(1, app.player.duration)
            let ms = drag.map { Int($0 * Double(total)) } ?? app.player.positionMs(at: c.date)
            HStack(spacing: 10) {
                Text(Format.clock(ms)).frame(minWidth: 36, alignment: .trailing)
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        Capsule().fill(Ink.fill3)
                        Capsule().fill(Ink.text1).frame(width: max(4, g.size.width * CGFloat(ms) / CGFloat(total)))
                    }
                    .frame(height: 4).frame(maxHeight: .infinity).contentShape(.rect)
                    .gesture(DragGesture(minimumDistance: 0).onChanged { drag = min(1, max(0, $0.location.x / g.size.width)) }.onEnded { _ in
                        if let drag { app.player.seek(to: Int(drag * Double(total))) }
                        drag = nil
                    })
                }
                Text(Format.clock(total)).frame(minWidth: 36, alignment: .leading)
            }
            .font(.onest(12)).monospacedDigit().foregroundStyle(Ink.text3)
            .accessibilityElement(children: .ignore).accessibilityLabel(t("player.seek"))
            .accessibilityValue(t("components.music.Scrubber.valueText", ["pos": Format.clock(ms), "dur": Format.clock(total)]))
            .accessibilityAdjustableAction { app.player.seek(to: min(total, max(0, ms + ($0 == .increment ? 10_000 : -10_000)))) }
        }
        .frame(height: 30)
    }
}

extension View {
    /// Стекло системы, а до iOS 26 — размытие с тонкой каймой.
    @ViewBuilder func glassBar(_ shape: some Shape = .capsule) -> some View {
        // Подложка: сквозь одно стекло просвечивают подписи списка под панелью
        if #available(iOS 26, macOS 26, *) { background(Ink.sheetSolid.opacity(0.6), in: AnyShape(shape)).glassEffect(.regular.interactive(), in: AnyShape(shape)) }
        else { background(.ultraThinMaterial, in: AnyShape(shape)).overlay { AnyShape(shape).stroke(Ink.line, lineWidth: 0.5) }.shadow(color: .black.opacity(0.3), radius: 20, y: 10) }
    }
}
