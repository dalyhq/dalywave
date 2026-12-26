import SwiftUI

struct SearchScreen: View {
    enum Kind: Hashable { case all, tracks, albums, artists, lyrics, sound }
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.sections) private var sections
    @State private var kind = Kind.all
    @State private var found: SearchResults?
    @State private var lyrics: [LyricsHit] = []
    @State private var sound: SoundSearchResults?
    @State private var asked = ""
    @State private var error: CoreError?
    @State private var recent = RecentSearches.shared

    private struct Key: Hashable { var q: String; var kind: Kind }
    private var q: String { app.router.query.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                #if os(macOS)
                // Поле поиска — в верхней полосе окна
                Color.clear.frame(height: 72)
                #else
                ScreenHeader(title: t("nav.search")) { EmptyView() }
                #endif
                if sections.side != nil || sections.sidebar && !Sidebar.mac { SearchLine(text: Bindable(app.router).query, prompt: t("search.placeholder"), recognize: app.canRecognize ? { app.router.sheet = .recognize } : nil).frame(maxWidth: 560).screenPadding().padding(.bottom, 14) }
                if q.isEmpty { SearchStart(recent: recent) } else {
                    TextTabs(items: [(.all, t("components.search.Filters.type.all")), (.tracks, t("pages.search.tracks")), (.albums, t("components.search.Filters.type.albums")), (.artists, t("pages.search.artists")), (.lyrics, t("components.search.Filters.type.lyrics")), (.sound, t("components.search.SoundResults.kicker"))], selection: $kind).padding(.bottom, 14)
                    results
                }
            }
            .padding(.bottom, 24)
        }
        .background(Ink.ink1).hiddenBar().scrollDismissesKeyboard(.immediately)
        .task(id: Key(q: q, kind: kind)) { await search() }
        // Вставили ссылку из другого сервиса — найти эту песню, а не слова из адреса
        .onChange(of: app.router.query) { if let link = $1.firstMatch(of: /^\s*(https?:\/\/\S+)\s*$/) { app.router.query = ""; app.router.sheet = .link(String(link.1)) } }
    }

    private func search() async {
        let q = q
        guard !q.isEmpty else { (found, sound, lyrics, asked, error) = (nil, nil, [], "", nil); return }
        try? await Task.sleep(for: .milliseconds(220))
        guard !Task.isCancelled else { return }
        do {
            switch kind {
            case .lyrics: lyrics = (try await app.core.get("/api/lyrics/search?q=\(q.query)&limit=30", as: LyricsSearchResults.self)).items
            case .sound: sound = try await app.core.api("POST", "/api/search/sound", ["text": .string(q), "limit": 24])
            default: found = try await app.core.get("/api/search?q=\(q.query)&limit=\(kind == .all ? 24 : 50)")
            }
            if !Task.isCancelled { (asked, error) = (q, nil) }
        } catch { if !Task.isCancelled { self.error = error as? CoreError ?? CoreError() } }
    }

    @ViewBuilder private var results: some View {
        let source = PlayFrom(type: .search, title: t("pages.search.resultsFor", ["q": q]))
        if let error { ErrorView(error: error) { await search() } }
        else {
            switch kind {
            case .all: if let f = found { everything(f, source) } else { Spinner().frame(maxWidth: .infinity).padding(40) }
            case .tracks: if let f = found { TrackLines(tracks: f.tracks, source: source); none(f.tracks.isEmpty, "tracks") }
            case .albums: if let f = found { ForEach(f.albums, id: \.id) { a in CoverRow(title: a.title, subtitle: "\(t("record.\(a.recordType.rawValue)")) · \(a.artist.name)", route: .album(a.id)) { Cover(image: a.image, size: 56) } }; none(f.albums.isEmpty, "albums") }
            case .artists: if let f = found { ForEach(f.artists, id: \.id) { a in CoverRow(title: a.name, subtitle: t("record.artist"), route: .artist(a.id)) { Cover(image: a.image, size: 56, radius: 28) } }; none(f.artists.isEmpty, "artists") }
            case .lyrics:
                let tracks = lyrics.map(\.track)
                ForEach(Array(lyrics.enumerated()), id: \.offset) { i, hit in
                    TrackRow(track: hit.track, subtitle: "«\(hit.line)»") { app.player.play(tracks, from: source, at: i) }.screenPadding()
                }
                none(lyrics.isEmpty, "tracks")
            case .sound:
                if let s = sound {
                    group(t("components.search.SoundResults.catalog"), s.catalog); group(t("components.search.SoundResults.library"), s.library)
                    if s.catalog.isEmpty, s.library.isEmpty, asked == q { EmptyState(symbol: "waveform", title: t("components.search.SoundResults.none"), text: t("components.search.SoundResults.noneText")) }
                } else { Spinner().frame(maxWidth: .infinity).padding(40) }
            }
        }
    }

    @ViewBuilder private func none(_ empty: Bool, _ key: String) -> some View {
        if empty, asked == q { EmptyState(symbol: "magnifyingglass", title: t("pages.search.noneOf.\(key)")) }
    }
    @ViewBuilder private func group(_ title: String, _ tracks: [Track]) -> some View {
        if !tracks.isEmpty {
            SectionTitle(title).screenPadding().padding(.top, 10)
            TrackLines(tracks: tracks, source: PlayFrom(type: .search, title: t("components.search.SoundResults.ctx", ["q": q])))
        }
    }

    @ViewBuilder private func everything(_ f: SearchResults, _ source: PlayFrom) -> some View {
        let playlists = app.library.playlists.items.filter { fold($0.name).contains(fold(q)) }
        if let hint = f.suggestion {
            Button { app.router.query = hint } label: { (Text(t("pages.search.didYouMean") + " ").foregroundStyle(Ink.text3) + Text(hint).foregroundStyle(Ink.text1)).font(.onest(15)) }.buttonStyle(.quiet).screenPadding().padding(.bottom, 8)
        }
        if width == .regular, let best = best(f), !f.tracks.isEmpty {
            HStack(alignment: .top, spacing: 4) {
                VStack(alignment: .leading, spacing: 14) { SectionTitle(t("pages.search.best")); BestRow(best: best, card: true) }.frame(minWidth: 250, maxWidth: 320).padding(.leading, 32)
                VStack(alignment: .leading, spacing: 4) { SectionTitle(t("pages.search.tracks")).screenPadding(); TrackLines(tracks: Array(f.tracks.prefix(5)), source: source) }.frame(maxWidth: .infinity).layoutPriority(1)
            }
        } else {
            if let best = best(f) { BestRow(best: best) }
            TrackLines(tracks: Array(f.tracks.prefix(6)), source: source)
        }
        if !f.albums.isEmpty { ShelfRow(title: t("components.search.Filters.type.albums")) { ForEach(f.albums, id: \.id) { AlbumCard(album: $0, size: width == .compact ? 148 : 164) } }.padding(.top, 28) }
        if f.artists.count > 1 { ShelfRow(title: t("pages.search.artists")) { ForEach(f.artists, id: \.id) { ArtistCard(artist: $0, size: width == .compact ? 120 : 148) } }.padding(.top, 28) }
        if !playlists.isEmpty {
            SectionTitle(t("pages.search.playlists")).screenPadding().padding(.top, 28)
            ForEach(playlists, id: \.id) { p in CoverRow(title: p.name, subtitle: p.line, route: .playlist(p.id)) { PlaylistCover(playlist: p, size: 56) } }
        }
        if q.contains(" ") {
            Button { app.router.go(.describe(app.router.query)) } label: { Label(t("components.search.DescribeRow.build"), systemImage: "sparkles").font(.onest(16, .medium)).foregroundStyle(Ink.text1).frame(minHeight: 52) }.buttonStyle(.quiet).screenPadding().padding(.top, 16)
        }
        if f.tracks.isEmpty, f.albums.isEmpty, f.artists.isEmpty, playlists.isEmpty, asked == q { EmptyState(symbol: "magnifyingglass", title: t("pages.search.nothing"), text: t("pages.search.nothingFor", ["q": q])) }
    }

    enum Best { case artist(ArtistSummary), album(AlbumSummary) }
    /// Что искали: слово сервера, потом точное совпадение имени или альбома.
    private func best(_ f: SearchResults) -> Best? {
        if let top = f.top {
            if let a = f.artists.first(where: { $0.id == top.id }) { return .artist(a) }
            if let a = f.albums.first(where: { $0.id == top.id }) { return .album(a) }
        }
        if let a = f.artists.first(where: { fold($0.name) == fold(q) }) { return .artist(a) }
        return f.albums.first { fold($0.title) == fold(q) }.map(Best.album)
    }

    private struct BestRow: View {
        var best: Best
        /// Широкому экрану — карточкой в своей колонке.
        var card = false
        @Environment(AppModel.self) private var app
        var body: some View {
            switch best {
            case .artist(let a):
                let on = app.library.isOn(.artist, a.id, a.followed)
                row(.artist(a.id), a.name, on ? "\(t("record.artist")) · \(t("pages.artist._id.following").lowercased())" : t("record.artist"), a.image, round: true, from: PlayFrom(type: .artist, id: a.id, title: a.name)) {
                    try? await app.core.get("/api/artists/\(a.id)", as: ArtistDetail.self).topTracks
                }
            case .album(let a):
                row(.album(a.id), a.title, "\(t("record.\(a.recordType.rawValue)")) · \(a.artist.name)", a.image, round: false, from: PlayFrom(type: .album, id: a.id, title: a.title)) {
                    try? await app.core.get("/api/albums/\(a.id)", as: AlbumDetail.self).tracks
                }
            }
        }

        private func row(_ route: Route, _ title: String, _ subtitle: String, _ image: ImageSet?, round: Bool, from: PlayFrom, tracks: @escaping () async -> [Track]?) -> some View {
            let art: CGFloat = card ? 130 : 68
            let layout = card ? AnyLayout(VStackLayout(alignment: .leading, spacing: 26)) : AnyLayout(HStackLayout(spacing: 14))
            let link = NavigationLink(value: route) {
                layout {
                    Cover(image: image, size: art, radius: round ? art / 2 : 12)
                    VStack(alignment: .leading, spacing: card ? 8 : 4) { Text(title).font(.onest(card ? 26 : 19, card ? .bold : .semibold)).foregroundStyle(Ink.text1); Text(subtitle).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
                    if !card { Spacer(minLength: 0) }
                }
                .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
            }
            .buttonStyle(.quiet).simultaneousGesture(TapGesture().onEnded { RecentSearches.shared.add(app.router.query) })
            let play = PlayButton(playing: app.player.isSource(from.type, from.id ?? "") && app.player.isPlaying, size: card ? 44 : 42) {
                if app.player.isSource(from.type, from.id ?? "") { app.player.toggle(); return }
                Task { if let list = await tracks() { app.player.play(list, from: from) } }
            }
            return Group {
                if card {
                    link.padding(22).frame(height: 288, alignment: .top).background(Ink.fill1, in: .rect(cornerRadius: 16)).overlay(alignment: .bottomTrailing) { play.padding(20) }
                } else { HStack(spacing: 14) { link; play }.screenPadding().padding(.bottom, 12) }
            }
        }
    }
}

/// Что искали недавно — только на этом устройстве.
@MainActor @Observable
final class RecentSearches {
    static let shared = RecentSearches()
    private(set) var items: [String] = UserDefaults.standard.stringArray(forKey: "search.recent") ?? []
    func add(_ q: String) {
        let q = q.trimmingCharacters(in: .whitespaces)
        guard q.count > 1 else { return }
        save(Array(([q] + items.filter { fold($0) != fold(q) }).prefix(12)))
    }
    func remove(_ q: String) { save(items.filter { $0 != q }) }
    func clear() { save([]) }
    private func save(_ v: [String]) { items = v; UserDefaults.standard.set(v, forKey: "search.recent") }
}

/// Поиск, пока ничего не ввели: недавнее, настроения и чарты.
private struct SearchStart: View {
    var recent: RecentSearches
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var charts: [ChartSummary] = []
    @State private var home: [ArtistSummary] = []
    var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            if !recent.items.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    HStack { SectionTitle(t("components.search.Recent.title")); Button(t("components.search.Recent.clear")) { recent.clear() }.buttonStyle(.quiet).font(.caption2).foregroundStyle(Ink.text3) }
                    ForEach(recent.items.prefix(width == .compact ? 4 : 6), id: \.self) { q in
                        HStack {
                            Button { app.router.query = q } label: { Label(q, systemImage: "clock.arrow.circlepath").font(.onest(16)).foregroundStyle(Ink.text1).frame(maxWidth: .infinity, minHeight: 46, alignment: .leading).contentShape(.rect) }
                            Button { recent.remove(q) } label: { Image(systemName: "xmark").font(.system(size: 13)).foregroundStyle(Ink.text3).frame(width: 40, height: 44) }.accessibilityLabel(t("components.search.Recent.remove"))
                        }
                        .buttonStyle(.quiet)
                    }
                }
                .screenPadding()
            }
            Button { app.router.go(.discover) } label: {
                HStack(spacing: 14) {
                    Image(systemName: "sparkles.rectangle.stack").font(.system(size: 20)).foregroundStyle(Ink.text1).frame(width: 48, height: 48).background(Ink.fill2, in: .rect(cornerRadius: 12))
                    VStack(alignment: .leading, spacing: 2) { Text(t("components.music.DiscoverTile.title")).font(.rowTitle).foregroundStyle(Ink.text1); Text(t("components.music.DiscoverTile.sub")).font(.caption2).foregroundStyle(Ink.text3) }
                    Spacer()
                }
                .contentShape(.rect)
            }
            .buttonStyle(.quiet).screenPadding()
            RecognizeHistory()
            if !charts.isEmpty {
                ShelfRow(title: t("charts.title")) {
                    ForEach(charts, id: \.id) { c in Card(title: c.name, subtitle: t("charts.kicker"), route: .chart(c.id), size: width == .compact ? 148 : 164) { Cover(image: c.image, size: width == .compact ? 148 : 164) } }
                }
            }
            Browse()
            if !home.isEmpty { ShelfRow(title: t("pages.search.yourArtists")) { ForEach(home, id: \.id) { ArtistCard(artist: $0, size: width == .compact ? 120 : 148) } } }
        }
        .task {
            charts = (try? await app.core.get("/api/charts", as: ChartList.self))?.items ?? []
            home = (try? await app.core.get("/api/library/artists?limit=20", as: FollowedArtistPage.self))?.items.map(\.artist) ?? []
        }
    }
}
extension ChartSummary {
    var name: String { let key = "charts.name.\(id)", s = t(key); return s == key ? title : s }
}

struct ChartScreen: View {
    let id: String
    @Environment(\.horizontalSizeClass) private var width
    @State private var all = false
    var body: some View {
        RemoteView(path: "/api/charts/\(id)") { (d: ChartDetail, _) in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ScreenHeader(title: d.chart.name) { EmptyView() }
                    let source = PlayFrom(type: .search, id: "chart:\(id)", title: d.chart.name)
                    ForEach(Array(d.tracks.prefix(all ? 200 : 20).enumerated()), id: \.offset) { i, _ in TrackLine(tracks: d.tracks, index: i, source: source, number: i + 1) }
                    if !all, d.tracks.count > 20 { Button(t("charts.more", ["n": "\(d.tracks.count)"])) { all = true }.buttonStyle(.soft).screenPadding().padding(.vertical, 12) }
                    if d.tracks.isEmpty { EmptyState(symbol: "chart.bar", title: t("charts.empty")) }
                    if !d.albums.isEmpty { ShelfRow(title: t("charts.albums")) { ForEach(d.albums, id: \.id) { AlbumCard(album: $0, size: width == .compact ? 148 : 164) } }.padding(.top, 24) }
                    if !d.artists.isEmpty { ShelfRow(title: t("charts.artists")) { ForEach(d.artists, id: \.id) { ArtistCard(artist: $0, size: width == .compact ? 120 : 148) } }.padding(.top, 24) }
                }
                .padding(.bottom, 24)
            }
        }
        .screenBar(t("charts.kicker"))
    }
}
