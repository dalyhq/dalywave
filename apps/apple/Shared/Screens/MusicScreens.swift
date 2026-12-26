import SwiftUI

struct AlbumScreen: View {
    let id: String
    @Environment(AppModel.self) private var app
    var body: some View {
        RemoteView(path: "/api/albums/\(id)", version: 0) { (d: AlbumDetail, _) in
            let discs = Dictionary(grouping: d.tracks, by: \.discNumber).sorted { $0.key < $1.key }
            let source = PlayFrom(type: .album, id: d.album.id, title: d.album.title)
            ScrollView {
                LazyVStack(spacing: 0) {
                    CollectionHeader(
                        title: d.album.title,
                        meta: [t("record.\(d.album.recordType.rawValue)"), d.album.releaseDate.map { String($0.prefix(4)) }, Format.count(d.tracks.count, "track"), Format.length(d.totalDurationMs)].compactMap(\.self).joined(separator: " · "),
                        source: source, tracks: d.tracks, pin: (.album, d.album.id)
                    ) {
                        NavigationLink(d.album.artist.name, value: Route.artist(d.album.artist.id)).buttonStyle(.quiet)
                    } art: { Cover(image: d.album.image, size: $0, radius: 14) } menu: { AlbumMenu(album: d.album) }
                    if d.tracks.isEmpty { Text(t("pages.album._id.noTracks")).font(.onest(15)).foregroundStyle(Ink.text3).padding(30) }
                    ForEach(discs, id: \.key) { disc, tracks in
                        if discs.count > 1 { Text(t("pages.album._id.disc", ["n": "\(disc)"])).font(.onest(14, .semibold)).foregroundStyle(Ink.text3).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 18).screenPadding() }
                        ForEach(tracks, id: \.id) { x in
                            if let i = d.tracks.firstIndex(where: { $0.id == x.id }) { TrackLine(tracks: d.tracks, index: i, source: source, number: x.trackPosition ?? i + 1) }
                        }
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        if let day = d.album.releaseDate.flatMap(Format.date) { Text(t(day > .now ? "pages.album._id.upcoming" : "pages.album._id.released", ["date": Format.day(day)])) }
                        if let label = d.label { Text("℗ \(label)") }
                        if !d.genres.isEmpty { Text(d.genres.map(genre).joined(separator: ", ")) }
                    }
                    .font(.caption2).foregroundStyle(Ink.text3).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 24).screenPadding()
                }
            }
        }
        .screenBar(t("pages.album._id.title"))
    }
}

/// Жанр — на языке интерфейса, если он нам известен.
func genre(_ name: String) -> String {
    let key = "genres.\(name)", s = t(key)
    return s == key ? name : s
}

struct ArtistScreen: View {
    let id: String
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var all = false

    var body: some View {
        RemoteView(path: "/api/artists/\(id)") { (d: ArtistDetail, _) in
            let a = d.artist, source = PlayFrom(type: .artist, id: a.id, title: a.name)
            let followed = app.library.isOn(.artist, a.id, a.followed)
            ScrollView {
                LazyVStack(spacing: 30) {
                    header(d, followed, source)
                    if !d.topTracks.isEmpty {
                        VStack(spacing: 0) {
                            SectionTitle(t("pages.artist._id.popular")).screenPadding().padding(.bottom, 6)
                            TrackLines(tracks: Array(d.topTracks.prefix(all ? 10 : 5)), source: source)
                            if d.topTracks.count > 5 {
                                Button(t(all ? "pages.artist._id.less" : "pages.artist._id.more")) { withAnimation { all.toggle() } }.buttonStyle(.quiet).font(.onest(15, .medium)).foregroundStyle(Ink.text2).frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).screenPadding()
                            }
                        }
                    }
                    if let soon = d.upcoming, !soon.isEmpty { UpcomingShelf(items: soon) }
                    shelf("albumsTitle", d.releases.albums)
                    shelf("epsTitle", (d.releases.eps + d.releases.singles).sorted { $0.releaseDate ?? "" > $1.releaseDate ?? "" })
                    shelf("compilationsTitle", d.releases.compilations)
                    ArtistAboutBlock(id: id)
                    if !d.related.isEmpty { ShelfRow(title: t("pages.artist._id.related")) { ForEach(d.related, id: \.id) { ArtistCard(artist: $0, size: width == .compact ? 120 : 148) } } }
                }
                .padding(.bottom, 30)
            }
        }
        .screenBar(t("pages.artist._id.title"))
    }

    private func header(_ d: ArtistDetail, _ followed: Bool, _ source: PlayFrom) -> some View {
        VStack(spacing: 16) {
            Cover(image: d.artist.image, size: width == .compact ? 180 : 210, radius: 200)
            Text(d.artist.name).font(.screenTitle).foregroundStyle(Ink.text1).multilineTextAlignment(.center)
            HStack(spacing: 10) {
                let mine = app.player.isSource(.artist, d.artist.id), playing = mine && app.player.isPlaying
                Button { mine ? app.player.toggle() : app.player.play(d.topTracks, from: source) } label: { Label(t(playing ? "common.pause" : "common.play"), systemImage: playing ? "pause.fill" : "play.fill") }.buttonStyle(CapsuleButtonStyle(solid: true)).disabled(d.topTracks.isEmpty)
                Button { app.library.mark(.artist, d.artist.id, title: d.artist.name, !followed) } label: { Label(t(followed ? "pages.artist._id.following" : "pages.artist._id.follow"), systemImage: followed ? "checkmark" : "plus") }.buttonStyle(CapsuleButtonStyle(solid: false))
                if followed { DownloadButton(kind: .artist, id: d.artist.id) }
                Menu {
                    Button(t("common.shuffle"), systemImage: "shuffle") { app.player.play(d.topTracks, from: source, shuffle: true) }
                    Button(t("track.radio"), systemImage: "dot.radiowaves.left.and.right") { app.player.startWave(seed: ["type": "artist", "id": .string(d.artist.id)], title: d.artist.name) }
                    if let url = app.url("/artist/\(d.artist.id)") { ShareLink(item: url) { Label(t("share.action"), systemImage: "square.and.arrow.up") } }
                } label: { Image(systemName: "ellipsis").font(.system(size: 18)).foregroundStyle(Ink.text1).frame(width: 46, height: 46).background(Ink.fill2, in: .circle) }
                    .accessibilityLabel(t("common.more"))
            }
            .frame(maxWidth: 480)
        }
        .frame(maxWidth: .infinity).screenPadding().padding(.top, 8)
    }

    @ViewBuilder private func shelf(_ key: String, _ albums: [AlbumSummary]) -> some View {
        if !albums.isEmpty {
            ShelfRow(title: t("pages.artist._id.kinds.\(key)")) {
                ForEach(albums, id: \.id) { AlbumCard(album: $0, size: width == .compact ? 148 : 164, subtitle: $0.releaseDate.map { String($0.prefix(4)) }) }
            }
        }
    }
}

/// «Скоро выйдет»: предзаказ одним нажатием.
struct UpcomingShelf: View {
    var items: [UpcomingRelease]
    var title = t("pages.artist._id.soon")
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        ShelfRow(title: title) {
            ForEach(items, id: \.album.id) { UpcomingCard(item: $0, size: width == .compact ? 148 : 164) }
        }
    }
}
struct UpcomingCard: View {
    @State var item: UpcomingRelease
    var size: CGFloat = 148
    @Environment(AppModel.self) private var app
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            AlbumCard(album: item.album, size: size, subtitle: item.album.releaseDate.flatMap(Format.date).map(Format.day))
            Button {
                item.presaved.toggle()
                let on = item.presaved, id = item.album.id
                Task { do { try await app.core.run(on ? "PUT" : "DELETE", "/api/library/presaves/\(id)") } catch { item.presaved = !on } }
            } label: { Label(t(item.presaved ? "components.music.UpcomingRelease.saved" : "components.music.UpcomingRelease.save"), systemImage: item.presaved ? "checkmark" : "bell") }
                .buttonStyle(.soft).font(.onest(13, .medium))
        }
    }
}

struct ArtistAboutBlock: View {
    var id: String
    @Environment(AppModel.self) private var app
    @State private var about: ArtistAbout?
    @State private var open = false
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let about, !about.summary.isEmpty {
                SectionTitle(t("components.music.ArtistAbout.title"))
                Text(about.summary).font(.onest(15)).foregroundStyle(Ink.text2).lineSpacing(4).lineLimit(open ? nil : 4).onTapGesture { withAnimation { open.toggle() } }
                Text(([about.origin].compactMap(\.self) + about.genres.map(genre)).joined(separator: " · ")).font(.caption2).foregroundStyle(Ink.text3)
            }
        }
        .frame(maxWidth: 720, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading).screenPadding()
        .task(id: id) { about = try? await app.core.get("/api/artists/\(id)/about") }
    }
}

struct LikedScreen: View {
    @Environment(AppModel.self) private var app
    @State private var query = ""
    @State private var tracks: [Track] = []
    @State private var loaded = false
    @State private var error: CoreError?

    private struct Key: Hashable { var version: Int }
    var body: some View {
        let shown = query.isEmpty ? tracks : tracks.filter { x in fold(x.fullTitle + " " + x.artistLine + " " + (x.album?.title ?? "")).contains(fold(query)) }
        let source = PlayFrom(type: .library, id: "liked", title: t("pages.liked.title"))
        ZStack {
            if !tracks.isEmpty {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        CollectionHeader(title: t("pages.liked.title"), meta: [Format.count(app.library.likedCount ?? tracks.count, "track"), Format.length(tracks.reduce(0) { $0 + $1.durationMs })].joined(separator: " · "), source: source, tracks: shown, pin: (.liked, "liked")) {
                            EmptyView()
                        } art: { LikedCover(size: $0, radius: 14) } menu: { ExportMenu(path: "/api/export/liked", name: t("pages.liked.title")) }
                        SearchLine(text: $query, prompt: t("pages.liked.filter")).screenPadding().padding(.bottom, 8)
                        if shown.isEmpty { EmptyState(symbol: "magnifyingglass", title: t("pages.liked.nothing"), text: t("pages.liked.nothingText", ["q": query])) }
                        TrackLines(tracks: shown, source: source)
                    }
                }
            } else if let error { ErrorView(error: error) { await load() } }
            else if loaded { EmptyState(symbol: "heart", title: t("pages.liked.empty"), text: t("pages.liked.emptyText")) }
            else { Spinner() }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity).screenBar(t("pages.liked.title"))
        .task(id: Key(version: app.library.version)) { await load() }
    }
    private func load() async {
        var (all, cursor): ([Track], String?) = ([], nil)
        do {
            repeat {
                let p: LikedTrackPage = try await app.core.get("/api/library/tracks?limit=200" + (cursor.map { "&cursor=\($0.query)" } ?? ""))
                all += p.items.map(\.track)
                cursor = p.nextCursor
                // Первая страница — сразу на экран, остальные догоняют
                if tracks.count < all.count { tracks = all }
            } while cursor != nil && !Task.isCancelled
            guard !Task.isCancelled else { return }
            (tracks, loaded, error) = (all, true, nil)
        } catch { if !Task.isCancelled { self.error = error as? CoreError ?? CoreError() } }
    }
}

/// Для поиска на устройстве: регистр, ударения и «ё» не важны.
func fold(_ s: String) -> String { s.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil) }

/// Поле «найти здесь».
struct SearchLine: View {
    @Binding var text: String
    var prompt: String
    /// Пока пусто, на месте крестика — распознавание музыки вокруг.
    var recognize: (() -> Void)?
    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(Ink.text3)
            TextField(prompt, text: $text).textFieldStyle(.plain).autocorrectionDisabled().submitLabel(.search)
            if !text.isEmpty { Button { text = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Ink.text3) }.buttonStyle(.quiet).accessibilityLabel(t("pages.describe.clear")) }
            else if let recognize { Button(action: recognize) { Image(systemName: "waveform").foregroundStyle(Ink.text2).frame(width: 36, height: 44).contentShape(.rect) }.buttonStyle(.quiet).accessibilityLabel(t("components.recognize.Button.label")).padding(.trailing, -8) }
        }
        .font(.onest(16)).padding(.horizontal, 14).frame(height: 44).background(Ink.fill2, in: .capsule)
    }
}

/// Выгрузка: файл качает ядро, дальше — системное «Поделиться».
struct ExportMenu: View {
    var path: String
    var name: String
    @Environment(AppModel.self) private var app
    var body: some View {
        Menu(t("export.action"), systemImage: "square.and.arrow.up.on.square") {
            ForEach(["csv", "m3u8", "json"], id: \.self) { f in
                Button(f.uppercased()) {
                    let file = URL.temporaryDirectory.appending(path: "\(name.replacing("/", with: "-")).\(f)")
                    Task {
                        do {
                            _ = try await app.core.data("download", ["path": .string("\(path)?format=\(f)"), "to": .string(file.path(percentEncoded: false))])
                            app.router.sheet = .share(file)
                        } catch { app.show((error as? CoreError)?.status == 429 ? "export.busy" : "export.failed", error: true) }
                    }
                }
            }
        }
    }
}

extension View {
    /// Обычный экран раздела: фон, маленький заголовок сверху.
    func screenBar(_ title: String) -> some View { screenBar(title) { EmptyView() } }
    func screenBar(_ title: String, @ViewBuilder actions: () -> some View) -> some View {
        #if os(iOS)
        background(Ink.ink1).navigationTitle(title).navigationBarTitleDisplayMode(.inline).toolbarTitleDisplayMode(.inline).toolbar(content: actions)
        #else
        // Заголовок стоит в одном ряду со стрелками и полем поиска
        safeAreaInset(edge: .top, spacing: 0) {
            HStack(spacing: 14) {
                Text(title).font(.onest(15, .semibold)).foregroundStyle(Ink.text1).lineLimit(1).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
                actions().font(.system(size: 17)).buttonStyle(.quiet).menuIndicator(.hidden).fixedSize()
            }
            .padding(.leading, 110).padding(.trailing, 280).frame(height: 62)
        }
        .background(Ink.ink1)
        #endif
    }
}
