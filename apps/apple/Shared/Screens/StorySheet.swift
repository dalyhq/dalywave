import AVKit
import SwiftUI

/// «История»: выбрать момент песни и собрать вертикальное видео.
struct StorySheet: View {
    var track: Track
    private enum Phase: Equatable { case pick, work(Double?), ready(URL), failed(String) }
    @Environment(AppModel.self) private var app
    @State private var phase = Phase.pick
    @State private var hook: TrackHook?
    @State private var lyrics: [LyricsLine] = []
    @State private var bars: [Double] = []
    @State private var start = 0
    @State private var length = 15_000
    @State private var grab: Double?
    @State private var listening = false
    @State private var stopper: Task<Void, Never>?
    @State private var work: Task<Void, Never>?
    @State private var movie: AVPlayer?
    private let key = "components.music.StoryShare."

    /// Без звука на сервере выбирать можно только внутри 30-секундного отрывка.
    private var total: Int { hook?.ready == true ? track.durationMs : 30_000 }

    var body: some View {
        SheetPage(title: t(key + "title"), detents: [.large]) {
            switch phase {
            case .pick: pick
            case .work(let share):
                VStack(spacing: 16) {
                    Cover(image: track.album?.image, size: 180, radius: 18)
                    ProgressView(value: share).tint(Ink.text1).frame(maxWidth: 240)
                    Text(share.map { t(key + "render", ["n": "\(Int($0 * 100))"]) } ?? t(key + "prepare")).font(.onest(15)).monospacedDigit().foregroundStyle(Ink.text2)
                }
                .frame(maxWidth: .infinity).padding(.vertical, 60)
            case .ready(let url):
                VideoPlayer(player: movie).aspectRatio(9 / 16, contentMode: .fit).clipShape(.rect(cornerRadius: 22)).frame(maxHeight: 480).frame(maxWidth: .infinity)
                ShareLink(item: url) { Label(t(key + "share"), systemImage: "square.and.arrow.up").frame(maxWidth: .infinity) }.buttonStyle(.solid)
                Button(t(key + "repick")) { movie?.pause(); movie = nil; phase = .pick }.buttonStyle(.soft).frame(maxWidth: .infinity)
            case .failed(let text):
                Text(text).font(.onest(16)).foregroundStyle(Ink.text2)
                Button(t(key + "retry")) { phase = .pick; Task { await load() } }.buttonStyle(.soft)
            }
        }
        .task { await load() }
        .onDisappear { work?.cancel(); stop(); movie?.pause() }
        .interactiveDismissDisabled({ if case .work = phase { true } else { false } }())
    }

    @ViewBuilder private var pick: some View {
        let m = "components.music.StoryMoment."
        HStack(spacing: 14) {
            Cover(image: track.album?.image, size: 64, radius: 12)
            VStack(alignment: .leading, spacing: 2) { Text(track.title).font(.onest(18, .semibold)).foregroundStyle(Ink.text1); Text(track.artistLine).font(.onest(14)).foregroundStyle(Ink.text3) }.lineLimit(1)
        }
        Picker(t(m + "length"), selection: $length) { ForEach(Story.lengths, id: \.self) { Text(t(m + "sec", ["n": "\($0 / 1000)"])).tag($0) } }.pickerStyle(.segmented)
            .onChange(of: length) { stop(); move(start) }
        moment.frame(height: 72)
        HStack {
            Text("\(Format.clock(start)) – \(Format.clock(min(total, start + length)))").font(.onest(14)).monospacedDigit().foregroundStyle(Ink.text2)
            Spacer()
            if hook?.ready == true, let h = hook, abs(h.startMs - start) > 400 { Button(t(m + "chorus")) { stop(); withAnimation(.snappy) { move(h.startMs) } }.buttonStyle(.soft) }
            Button { listening ? stop() : listen() } label: { Image(systemName: listening ? "stop.fill" : "play.fill").frame(width: 24) }.buttonStyle(.soft).accessibilityLabel(t(m + (listening ? "stop" : "play")))
        }
        if let line = lines.first?.1 { Text(line).font(.onest(17, .medium)).foregroundStyle(Ink.text1).lineLimit(2) }
        Button { make() } label: { Text(t(key + "make")).frame(maxWidth: .infinity) }.buttonStyle(.solid).disabled(hook == nil).padding(.top, 4)
    }

    /// Окно выбранной длины на форме песни.
    private var moment: some View {
        GeometryReader { g in
            let w = g.size.width, from = Double(start) / Double(total), part = Double(length) / Double(total), n = max(1, Int(w / 5))
            let shape = bars.isEmpty ? Peaks.synthetic(track.id, n) : Peaks.bars(bars, track.id, n)
            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: 14).fill(Ink.fill2).strokeBorder(Ink.text1, lineWidth: 2).frame(width: max(28, w * part)).offset(x: w * from)
                HStack(spacing: 2) {
                    ForEach(shape.indices, id: \.self) { i in
                        let x = (Double(i) + 0.5) / Double(n)
                        Capsule().fill(x >= from && x <= from + part ? Ink.text1 : Ink.text3.opacity(0.5)).frame(height: max(3, shape[i] * 50)).frame(maxWidth: .infinity)
                    }
                }
            }
            .frame(maxHeight: .infinity).contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0).onChanged { d in
                let at = d.location.x / w
                if grab == nil { stop(); let inside = (d.startLocation.x / w - from) / part; grab = (0...1).contains(inside) ? inside : 0.5 }
                move(Int((at - (grab ?? 0.5) * part) * Double(total)) / 500 * 500)
            }.onEnded { _ in grab = nil })
        }
        .accessibilityElement().accessibilityLabel(t("components.music.StoryMoment.moment")).accessibilityValue(Format.clock(start))
        .accessibilityAdjustableAction { stop(); move(start + ($0 == .increment ? 1000 : -1000)) }
    }
    private func move(_ ms: Int) { start = max(0, min(ms, total - length)) }

    /// Строки выбранного куска: та, что звучит в начале, — с нуля.
    private var lines: [(Double, String)] {
        guard hook?.ready == true else { return [] }
        var out: [(Double, String)] = []
        for l in lyrics {
            let at = l.tMs - start
            if at < 0 { out = [(0, l.text)] } else if at < length { out.append((Double(at), l.text)) }
        }
        return out.filter { !$0.1.isEmpty }
    }

    private func load() async {
        do {
            let h: TrackHook = try await app.core.get("/api/tracks/\(track.id)/hook")
            guard h.ready || h.previewUrl != nil else { phase = .failed(t(key + "noAudio")); return }
            hook = h
            move(h.ready ? h.startMs : 0)
            if app.player.track?.id == track.id { bars = app.player.peaks }
            else if let a: TrackAnalysis = try? await app.core.get("/api/tracks/\(track.id)/analysis"), let top = a.energyCurve.max(), top > 0 { bars = a.energyCurve.map { Double($0) / Double(top) } }
            if let l = try? await app.core.get("/api/tracks/\(track.id)/lyrics", as: TrackLyrics.self), l.kind == .synced { lyrics = l.lines }
        } catch { phase = .failed(t(key + "failed")) }
    }
    private func listen() {
        listening = true
        stopper = Task {
            guard await app.player.preview(track, startMs: start) else { listening = false; app.player.stopPreview(); app.show(key + "listenFailed", error: true); return }
            try? await Task.sleep(for: .milliseconds(length))
            if !Task.isCancelled { stop() }
        }
    }
    private func stop() { stopper?.cancel(); if listening { app.player.stopPreview(); listening = false } }

    private func make() {
        stop()
        phase = .work(nil)
        work = Task {
            let wav = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).wav")
            defer { try? FileManager.default.removeItem(at: wav) }
            do {
                _ = try await app.core.data("download", ["path": .string("/api/tracks/\(track.id)/story/audio?startMs=\(start)&lengthMs=\(length)"), "to": .string(wav.path(percentEncoded: false))])
                let art = track.album?.image, cover: CGImage? = if let u = art.flatMap({ app.url($0.large) }) { await Images.shared.load(u) } else { nil }
                let back: CGImage? = if let u = art.flatMap({ app.url($0.small) }) { await Images.shared.backdrop(u) } else { nil }
                let story = Story(audio: wav, ms: length, backdrop: back, cover: layer { StoryArt(cover: cover) }, text: layer { StoryText(track: track) },
                                  lines: lines.compactMap { at, text in layer { StoryLine(text: text) }.map { .init(at: at, image: $0) } })
                let url = try await Task.detached(priority: .userInitiated) { try await story.render { p in Task { @MainActor in if case .work = phase { phase = .work(p) } } } }.value
                guard !Task.isCancelled else { return }
                let player = AVPlayer(url: url)
                movie = player
                phase = .ready(url)
            } catch {
                Core.log.error("история: \(String(describing: error), privacy: .public)")
                if !Task.isCancelled { phase = .failed(t(key + ((error as? CoreError)?.code == "no_audio" ? "noAudio" : "failed"))) }
            }
        }
    }
    private func layer(@ViewBuilder _ view: () -> some View) -> CGImage? {
        let r = ImageRenderer(content: view().frame(width: 360, height: 640))
        r.scale = 3
        return r.cgImage
    }
}

// Слои кадра 360×640 (×3)
private struct StoryArt: View {
    var cover: CGImage?
    var body: some View {
        Group { if let cover { Image(decorative: cover, scale: 1).resizable() } else { Color(white: 0.1) } }
            .frame(width: 240, height: 240).clipShape(.rect(cornerRadius: 12)).shadow(color: .black.opacity(0.55), radius: 26, y: 12).position(x: 180, y: 203)
    }
}
private struct StoryText: View {
    var track: Track
    var body: some View {
        ZStack {
            VStack(spacing: 6) { Text(track.title).font(.onest(21, .bold)).foregroundStyle(.white); Text(track.artistLine).font(.onest(14.5, .medium)).foregroundStyle(.white.opacity(0.7)) }.lineLimit(1).frame(width: 300).position(x: 180, y: 372)
            HStack(spacing: 6) { Mark().fill(.white.opacity(0.6)).frame(width: 13, height: 13); Text(verbatim: "DalyWave").font(.onest(10.5, .semibold)).foregroundStyle(.white.opacity(0.6)) }.position(x: 180, y: 608)
        }
    }
}
private struct StoryLine: View {
    var text: String
    var body: some View { Text(text).font(.onest(18, .semibold)).foregroundStyle(.white).shadow(color: .black.opacity(0.35), radius: 8).multilineTextAlignment(.center).lineLimit(3).frame(width: 300).position(x: 180, y: 460) }
}
