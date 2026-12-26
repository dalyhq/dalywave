import SwiftUI

/// «Открытия»: лента незнакомых треков — смахнул, послушал припев, забрал в любимые.
@MainActor @Observable
final class Discoveries {
    struct Card: Identifiable { var track: Track; var clip: TrackClip?; var asked = 0; var id: String { track.id } }
    private(set) var cards: [Card] = []
    // Порознь: за парой в одной строке @Observable не следит
    private(set) var loading = false
    private(set) var failed = false
    var current: String?
    private let app: AppModel
    @ObservationIgnored private var session: String?
    @ObservationIgnored private var settings = WaveSettings()
    @ObservationIgnored private var more: Task<Void, Never>?
    @ObservationIgnored private var videos: Task<Void, Never>?
    @ObservationIgnored private var sound: Task<Void, Never>?
    @ObservationIgnored private var entered = Date.now
    @ObservationIgnored private var hooks: [String: TrackHook] = [:]

    init(app: AppModel) { self.app = app }

    func start() async {
        guard cards.isEmpty, !loading else { return }
        (loading, failed) = (true, false)
        do {
            // «Незнакомое» могло кончиться — тогда лента идёт из «Знакомого и нового»
            for character in [WaveCharacter.new, .mix] where cards.count < 5 {
                settings.character = character
                let s: WaveSession = try await app.core.api("POST", "/api/wave/sessions", ["settings": .init(model: settings)])
                session = s.id
                add(s.queue)
                if cards.count < 10 { await load() }
            }
            current = cards.first?.id
        } catch { failed = cards.isEmpty }
        loading = false
        moved()
    }
    private func add(_ items: [WaveItem]) {
        for i in items where !cards.contains(where: { $0.id == i.track.id }) && !app.library.isLiked(i.track) { cards.append(Card(track: i.track)) }
    }
    private func load() async {
        guard let session else { return }
        if let p: WaveItems = try? await app.core.get("/api/wave/sessions/\(session)/next?count=12") { add(p.items) }
    }

    /// Карточка сменилась: звук новой, видео соседей, добавка в конец ленты.
    func moved(from old: String? = nil) {
        if let old, let x = cards.first(where: { $0.id == old })?.track, Date.now.timeIntervalSince(entered) < 4 { feedback("skip", x) }
        entered = .now
        guard let i = cards.firstIndex(where: { $0.id == current }) else { return }
        play(cards[i].track)
        if i > cards.count - 5, more == nil { more = Task { await load(); more = nil } }
        videos?.cancel()
        videos = Task { await askVideos(around: i) }
    }
    private func askVideos(around i: Int) async {
        guard app.motion.allowed else { return }
        while !Task.isCancelled {
            let near = cards[max(0, i - 1)..<min(cards.count, i + 8)].filter { ($0.clip == nil || $0.clip?.state == .pending) && $0.asked < 6 }.map(\.id)
            guard !near.isEmpty else { return }
            let got: ClipList? = try? await app.core.api("POST", "/api/clips", ["trackIds": .array(near.map(JSON.string))])
            for id in near { if let c = cards.firstIndex(where: { $0.id == id }) { cards[c].asked += 1; cards[c].clip = got?.items.first { $0.trackId == id } ?? cards[c].clip } }
            try? await Task.sleep(for: .seconds(7))
        }
    }

    /// Припев по кругу: нарастает и затихает, очередь и история не трогаются.
    private func play(_ x: Track) {
        sound?.cancel()
        sound = Task {
            var hook = hooks[x.id]
            if hook == nil { hook = try? await app.core.get("/api/tracks/\(x.id)/hook"); hooks[x.id] = hook }
            guard let hook, !Task.isCancelled else { return }
            while !Task.isCancelled {
                guard await app.player.preview(x, startMs: hook.startMs), !Task.isCancelled else { return }
                await fade(0, 1, 300)
                try? await Task.sleep(for: .milliseconds(max(2000, hook.lengthMs - 1200)))
                await fade(1, 0, 900)
            }
        }
    }
    private func fade(_ from: Double, _ to: Double, _ ms: Int) async {
        for k in 0...10 where !Task.isCancelled {
            app.core.send("player.previewControl", ["gain": .number(from + (to - from) * Double(k) / 10)])
            try? await Task.sleep(for: .milliseconds(ms / 10))
        }
    }
    func feedback(_ kind: String, _ x: Track) {
        guard let session else { return }
        app.core.send("api", ["method": "POST", "path": .string("/api/wave/sessions/\(session)/feedback"), "body": ["trackId": .string(x.id), "kind": .string(kind), "positionMs": .number(Double(hooks[x.id]?.startMs ?? 0))]])
    }
    func step(_ by: Int) {
        guard let i = cards.firstIndex(where: { $0.id == current }), cards.indices.contains(i + by) else { return }
        withAnimation(.snappy(duration: 0.35)) { current = cards[i + by].id }
    }
    func hush() { sound?.cancel() }
    /// Уходим: прежняя музыка продолжается с того же места.
    func stop(resume: Bool? = nil) { sound?.cancel(); videos?.cancel(); app.player.stopPreview(resume: resume) }

    /// Трек целиком — с места, где он сейчас звучит.
    func openWhole(_ x: Track) {
        stop(resume: false)
        app.player.play([x], from: PlayFrom(type: .library, title: x.title))
        if let at = hooks[x.id]?.startMs { app.player.seek(to: at) }
        app.router.player = true
    }
}

struct DiscoverScreen: View {
    @Environment(AppModel.self) private var app
    @State private var feed: Discoveries?
    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if let feed {
                if feed.failed { EmptyState(symbol: "wifi.slash", title: t("pages.discover.failed"), text: t("pages.discover.failedText")) { Button(t("pages.discover.retry")) { Task { await feed.start() } }.buttonStyle(.soft) } }
                else if feed.cards.isEmpty { if feed.loading { Spinner() } else { EmptyState(symbol: "sparkles", title: t("pages.discover.empty"), text: t("pages.discover.emptyText")) { EmptyView() } } }
                else { DiscoverFeed(feed: feed) }
            }
        }
        .overlay(alignment: .topTrailing) {
            // Справа: слева на Mac и iPad стоят кнопки окна
            Button { app.router.back() } label: { Image(systemName: "xmark").font(.system(size: 20, weight: .medium)).foregroundStyle(.white).shadow(radius: 6).frame(width: 48, height: 48) }.buttonStyle(.quiet).padding(.trailing, 8).accessibilityLabel(t("pages.discover.close")).keyboardShortcut(.cancelAction)
        }
        .environment(\.colorScheme, .dark).hiddenBar(whole: true)
        .task { if feed == nil { let f = Discoveries(app: app); feed = f; await f.start() } }
        .onDisappear { feed?.stop() }
        // Нажали «играть» на клавиатуре или наушниках — своя музыка, а отрывки молчат
        .onChange(of: app.player.isPlaying) { if $1 { feed?.hush() } }
    }
}

private struct DiscoverFeed: View {
    @Bindable var feed: Discoveries
    @Environment(AppModel.self) private var app
    private var track: Track? { feed.cards.first { $0.id == feed.current }?.track }
    var body: some View {
        ScrollView(.vertical) {
            LazyVStack(spacing: 0) { ForEach(feed.cards) { c in DiscoverCard(card: c, feed: feed).containerRelativeFrame([.horizontal, .vertical]) } }.scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging).scrollIndicators(.never).scrollPosition(id: $feed.current).ignoresSafeArea(edges: .vertical)
        .onChange(of: feed.current) { old, _ in feed.moved(from: old) }
        .background {
            // Стрелки листают, L — в любимые, Return — трек целиком
            Group {
                Button("") { feed.step(1) }.keyboardShortcut(.downArrow, modifiers: [])
                Button("") { feed.step(-1) }.keyboardShortcut(.upArrow, modifiers: [])
                Button("") { if let x = track { app.player.like(x) } }.keyboardShortcut("l", modifiers: [])
                Button("") { if let x = track { feed.openWhole(x) } }.keyboardShortcut(.defaultAction)
            }
            .opacity(0).accessibilityHidden(true)
        }
    }
}

private struct DiscoverCard: View {
    var card: Discoveries.Card
    var feed: Discoveries
    @Environment(AppModel.self) private var app
    @State private var burst = 0

    private var video: URL? {
        if card.clip?.state == .ready, let u = card.clip?.url { return app.url(u) }
        guard let m = card.clip?.motion, m.state == .ready else { return nil }
        return (m.tall ?? m.square).flatMap(app.url)
    }
    var body: some View {
        let x = card.track, liked = app.library.isLiked(x)
        ZStack(alignment: .bottom) {
            Color.black.overlay {
                if let i = x.album?.image { RemoteImage(url: app.url(i.small), backdrop: true).overlay(.black.opacity(0.3)) }
                if let video, feed.current == card.id { LoopVideo(url: video).transition(.opacity) }
                else { Cover(image: x.album?.image, size: 300, radius: 20).shadow(color: .black.opacity(0.5), radius: 40, y: 20).offset(y: -40) }
            }
            .clipped().ignoresSafeArea(edges: .horizontal).contentShape(.rect)
            .onTapGesture(count: 2) { if !liked { app.player.like(x) }; burst += 1 }
            .onTapGesture { feed.openWhole(x) }
            LinearGradient(colors: [.clear, .black.opacity(0.75)], startPoint: .top, endPoint: .bottom).frame(height: 320).ignoresSafeArea(edges: .horizontal).allowsHitTesting(false)
            HStack(alignment: .bottom, spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(x.fullTitle).font(.onest(26, .bold, relativeTo: .title)).lineLimit(2)
                    Button { if let a = x.artists.first { feed.stop(); app.router.go(.artist(a.id)) } } label: { Text(x.artistLine).font(.onest(17)).opacity(0.75).lineLimit(1) }.buttonStyle(.quiet)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(spacing: 14) {
                    round(liked ? "heart.fill" : "heart", t(liked ? "pages.discover.unlike" : "pages.discover.like")) { app.player.like(x) }.foregroundStyle(liked ? Color(hex: "#ff7eb6")! : .white).symbolEffect(.bounce, value: burst)
                    round("plus", t("pages.discover.add")) { app.router.sheet = .addToPlaylist([x]) }
                    round("play.fill", t("pages.discover.listen")) { feed.openWhole(x) }
                }
            }
            .foregroundStyle(.white).padding(.horizontal, 20).padding(.bottom, 44)
        }
        .sensoryFeedback(.impact, trigger: burst)
    }
    private func round(_ symbol: String, _ label: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Image(systemName: symbol).font(.system(size: 23, weight: .medium)).frame(width: 52, height: 52) }.buttonStyle(.quiet).accessibilityLabel(label)
    }
}
