import SwiftUI

/// Текст песни сценой: текущая строка яркая, слова загораются по очереди, нажатие перематывает.
struct LyricsView: View {
    /// Кегль для сцены вечеринки: читают с дивана.
    var size: CGFloat?
    @Environment(AppModel.self) private var app
    @State private var remote = Remote<TrackLyrics>()
    @State private var items: [LyricItem] = []

    var body: some View {
        let id = app.player.track?.id ?? ""
        ZStack {
            if let l = remote.value {
                switch l.kind {
                case .synced where !items.isEmpty: SyncedLyrics(items: items, big: size)
                case .instrumental: EmptyState(symbol: "waveform", title: t("components.music.LyricsView.instrumental"))
                case .plain, .synced: if let plain = l.plain, !plain.isEmpty { PlainLyrics(text: plain) } else { none }
                default: none
                }
            } else if remote.error != nil {
                EmptyState(symbol: "exclamationmark.circle", title: t("components.music.LyricsView.failed")) {
                    Button(t("common.retry")) { Task { await load(id) } }.buttonStyle(.soft)
                }
            } else { Spinner() }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: id) { await load(id) }
        .accessibilityLabel(t("components.music.LyricsView.region"))
    }

    private var none: some View { EmptyState(symbol: "quote.bubble", title: t("components.music.LyricsView.none")) }

    private func load(_ id: String) async {
        guard !id.isEmpty else { return }
        items = []
        await remote.load("/api/tracks/\(id)/lyrics", app.core)
        items = LyricItem.build(remote.value?.lines ?? [], durationMs: app.player.duration)
    }
}

private struct SyncedLyrics: View {
    var items: [LyricItem]
    var big: CGFloat?
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.accessibilityReduceMotion) private var still
    /// Человек листает сам: лента стоит до этого момента.
    @State private var handsOff = Date.distantPast
    @State private var current: Int?

    var body: some View {
        let size: CGFloat = big ?? (width == .compact ? 27 : 31)
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: size * 0.8) {
                    ForEach(items) { item in
                        Line(item: item, size: size, distance: current.map { item.id - $0 }, free: free).id(item.id)
                            .onTapGesture { handsOff = .distantPast; app.player.seek(to: Int(item.start)) }
                    }
                }
                .padding(.horizontal, 24).padding(.vertical, 90)
            }
            .scrollIndicators(.never)
            .onScrollPhaseChange { if $1 == .interacting { handsOff = .now.addingTimeInterval(LyricItem.resume) } }
            .mask { LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.1), .init(color: .black, location: 0.85), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom) }
            .task(id: items) {
                follow(scroll, animated: false)
                while !Task.isCancelled {
                    try? await Task.sleep(for: .milliseconds(80))
                    follow(scroll, animated: true)
                }
            }
            .overlay(alignment: .bottom) {
                if free, current != nil {
                    Button(t("components.music.LyricsView.back")) { handsOff = .distantPast; current = nil; follow(scroll, animated: true) }.buttonStyle(.soft).padding(.bottom, 10).transition(.opacity)
                }
            }
        }
    }

    private var free: Bool { handsOff > .now }

    private func follow(_ scroll: ScrollViewProxy, animated: Bool) {
        let next = LyricItem.current(items, Double(app.player.positionMs()))
        let returned = handsOff != .distantPast && handsOff <= .now
        guard next != current || returned else { return }
        if returned { handsOff = .distantPast }
        withAnimation(animated && !still ? .spring(duration: 0.7, bounce: 0.12) : nil) {
            current = next
            if !free { scroll.scrollTo(next ?? 0, anchor: UnitPoint(x: 0.5, y: 0.32)) }
        }
    }

    private struct Line: View {
        var item: LyricItem
        var size: CGFloat
        var distance: Int?
        var free: Bool
        @Environment(AppModel.self) private var app

        var body: some View {
            let on = distance == 0
            Group {
                switch item.kind {
                case .line:
                    VStack(alignment: .leading, spacing: 6) {
                        if on, !item.words.isEmpty {
                            TimelineView(.animation(minimumInterval: 1 / 30, paused: !app.player.position.moving)) { c in
                                let ms = Double(app.player.positionMs(at: c.date))
                                item.words.enumerated().reduce(Text("")) { text, w in
                                    text + Text((w.offset == 0 ? "" : " ") + w.element.text).foregroundStyle(.white.opacity(0.38 + 0.62 * w.element.progress(ms)))
                                }
                            }
                        } else { Text(item.main).foregroundStyle(.white.opacity(on ? 1 : 0.34)) }
                        if !item.backing.isEmpty { Text(item.backing).font(.onest(size * 0.68, .semibold)).foregroundStyle(.white.opacity(on ? 0.7 : 0.24)) }
                    }
                    .font(.onest(size, .bold, relativeTo: .title)).tracking(-0.4).multilineTextAlignment(.leading)
                case .pause: Dots(item: item, on: on)
                case .end: Color.clear.frame(height: 1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
            // Дальние строки размыты: взгляд остаётся на текущей
            .blur(radius: free || distance == nil ? 0 : min(4, CGFloat(max(0, abs(distance!) - 1)) * 1.1))
            .scaleEffect(on ? 1 : 0.97, anchor: .leading)
            .accessibilityAddTraits(.isButton)
        }
    }

    /// Проигрыш: три точки наполняются до следующей строки.
    private struct Dots: View {
        var item: LyricItem
        var on: Bool
        @Environment(AppModel.self) private var app
        var body: some View {
            TimelineView(.animation(minimumInterval: 1 / 20, paused: !on || !app.player.position.moving)) { c in
                let part = on ? min(1, max(0, (Double(app.player.positionMs(at: c.date)) - item.start) / max(1, item.end - item.start))) : 0
                HStack(spacing: 9) {
                    ForEach(0..<3) { i in Circle().fill(.white.opacity(0.25 + 0.75 * min(1, max(0, part * 3 - Double(i))))).frame(width: 11, height: 11) }
                }
            }
            .frame(height: 26).opacity(on ? 1 : 0.35).accessibilityLabel(t("components.music.LyricsView.break"))
        }
    }
}

private struct PlainLyrics: View {
    var text: String
    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 26) {
                ForEach(LyricStanza.build(text)) { s in
                    if s.repeated { Text(t("components.music.LyricsView.chorus")).font(.onest(15, .medium)).foregroundStyle(Ink.text3) }
                    else { Text(s.lines.joined(separator: "\n")).font(.onest(21, .semibold)).lineSpacing(6).foregroundStyle(.white.opacity(0.88)) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.vertical, 24)
        }
        .scrollIndicators(.never)
    }
}
