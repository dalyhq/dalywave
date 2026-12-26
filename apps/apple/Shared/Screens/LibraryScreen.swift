import SwiftUI

struct LibraryScreen: View {
    enum Filter: Hashable { case playlists, albums, artists, downloaded }
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.sections) private var sections
    /// Плейлисты уже есть сбоку — открываются альбомы.
    @State private var chosen: Filter?
    @State private var albums: [AlbumSummary] = []
    @State private var artists: [ArtistSummary] = []
    @State private var soon: [UpcomingRelease] = []
    @State private var loaded = false
    @State private var error: CoreError?
    @AppStorage("library.grid") private var phoneGrid = false
    @AppStorage("library.grid.wide") private var wideGrid = true
    private var filter: Filter { chosen ?? (sections.sidebar || Sidebar.mac ? .albums : .playlists) }
    private var grid: Bool { width == .compact ? phoneGrid : wideGrid }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ScreenHeader(title: t("nav.library")) {
                    Menu {
                        LibrarySort()
                        Toggle(t("pages.library.asGrid"), systemImage: "square.grid.2x2", isOn: width == .compact ? $phoneGrid : $wideGrid)
                    } label: { Image(systemName: "arrow.up.arrow.down") }.accessibilityLabel(t("plSort.options"))
                    Menu { LibraryAdd() } label: { Image(systemName: "plus") }.accessibilityLabel(t("pages.library.create"))
                }
                TextTabs(items: [(.playlists, t("pages.library.filter.playlists")), (.albums, t("pages.library.filter.albums")), (.artists, t("pages.library.filter.artists")), (.downloaded, t("pages.library.filter.downloaded"))], selection: Binding { filter } set: { chosen = $0 })
                    .padding(.bottom, 14)
                LazyVStack(alignment: .leading, spacing: 0) { content }
            }
            .padding(.bottom, 24)
        }
        .background(Ink.ink1).hiddenBar()
        .task(id: app.library.version) { await load() }
        .refreshable { await app.library.load(); await load() }
    }

    @ViewBuilder private var content: some View {
        switch filter {
        case .playlists:
            CoverRow(title: t("nav.liked"), subtitle: Format.count(app.library.likedCount ?? 0, "track"), route: .liked) { LikedCover(size: 56) }
            PlaylistRows(folder: nil)
            CoverRow(title: t("pages.library.recent"), subtitle: t("pages.library.kind.playlist"), route: .recent) { TileCover(symbol: "clock") }
            if app.library.playlists.items.isEmpty, app.library.loaded { EmptyState(symbol: "music.note.list", title: t("pages.library.empty.playlists"), text: t("pages.library.empty.playlistsText")) { Button(t("pages.library.newPlaylist")) { app.router.sheet = .newPlaylist }.buttonStyle(.soft) } }
        case .albums:
            if !soon.isEmpty { UpcomingShelf(items: soon, title: t("pages.library.soon")).padding(.bottom, 24) }
            if grid { CardGrid { ForEach(albums, id: \.id) { AlbumCard(album: $0) } } } else { ForEach(albums, id: \.id) { row($0) } }
            fallback(empty: albums.isEmpty, "square.stack", "albums")
        case .artists:
            if grid { CardGrid { ForEach(artists, id: \.id) { ArtistCard(artist: $0) } } } else { ForEach(artists, id: \.id) { row($0) } }
            fallback(empty: artists.isEmpty, "person.2", "artists")
        case .downloaded: DownloadedList()
        }
    }

    private func row(_ a: AlbumSummary) -> some View {
        CoverRow(title: a.title, subtitle: "\(t("record.\(a.recordType.rawValue)")) · \(a.artist.name)", route: .album(a.id)) { Cover(image: a.image, size: 56) }.contextMenu { AlbumMenu(album: a) }
    }
    private func row(_ a: ArtistSummary) -> some View {
        CoverRow(title: a.name, subtitle: t("record.artist"), route: .artist(a.id)) { Cover(image: a.image, size: 56, radius: 28) }.contextMenu {
            Button(t("pages.library.unfollow"), systemImage: "minus.circle") { app.library.mark(.artist, a.id, title: a.name, false) }
        }
    }
    @ViewBuilder private func fallback(empty: Bool, _ symbol: String, _ key: String) -> some View {
        if empty {
            if let error { ErrorView(error: error) { await load() } }
            else if loaded { EmptyState(symbol: symbol, title: t("pages.library.empty.\(key)"), text: t("pages.library.empty.\(key)Text")) }
            else { Spinner().frame(maxWidth: .infinity).padding(40) }
        }
    }

    private func load() async {
        do {
            async let a = app.core.pages("/api/library/albums") { (p: SavedAlbumPage) in (p.items.map(\.album), p.nextCursor) }
            async let f = app.core.pages("/api/library/artists") { (p: FollowedArtistPage) in (p.items.map(\.artist), p.nextCursor) }
            async let u = try? app.core.get("/api/library/upcoming", as: UpcomingList.self)
            (albums, artists) = try await (a, f)
            soon = await u?.items ?? []
            (loaded, error) = (true, nil)
        } catch { if !Task.isCancelled { self.error = error as? CoreError ?? CoreError() } }
    }
}

extension Core {
    /// Все страницы списка подряд.
    func pages<P: Decodable & Sendable, T: Sendable>(_ path: String, _ take: @Sendable (P) -> ([T], String?)) async throws -> [T] {
        var (all, cursor): ([T], String?) = ([], nil)
        repeat {
            let page: P = try await get("\(path)?limit=200" + (cursor.map { "&cursor=\($0.query)" } ?? ""))
            let (items, next) = take(page)
            all += items
            cursor = next
        } while cursor != nil
        return all
    }
}

/// Плитка вместо обложки: «Недавно добавленные», папка.
struct TileCover: View {
    var symbol: String
    var size: CGFloat = 56
    var body: some View { Image(systemName: symbol).font(.system(size: size * 0.38)).foregroundStyle(Ink.text2).frame(width: size, height: size).background(Ink.fill2, in: .rect(cornerRadius: 10)) }
}

/// Плейлисты и папки: закреплённые первыми, дальше порядок, который выбрал человек.
struct PlaylistRows: View {
    var folder: String?
    @Environment(AppModel.self) private var app
    var body: some View {
        ForEach(folder.map { app.library.inside($0).map(Library.Node.list) } ?? app.library.tree) { node in
            switch node {
            case .folder(let f):
                CoverRow(title: f.title, subtitle: "\(t("folder.kind")) · \(Format.count(app.library.inside(f.id).count, "playlist"))", route: .folder(f.id)) { TileCover(symbol: "folder") }.contextMenu { FolderMenu(folder: f) }.libraryDrag(node)
            case .list(let p):
                CoverRow(title: p.name, subtitle: p.line, route: .playlist(p.id), pinned: p.pinned) { PlaylistCover(playlist: p, size: 56) }.contextMenu { PlaylistMenu(playlist: p) }.libraryDrag(node)
            }
        }
    }
}

struct FolderScreen: View {
    let id: String
    @Environment(AppModel.self) private var app
    var body: some View {
        let folder = app.library.playlists.folders?.first { $0.id == id }
        ScrollView {
            LazyVStack(spacing: 0) {
                PlaylistRows(folder: id)
                if !app.library.playlists.items.contains(where: { $0.folderId == id }) { EmptyState(symbol: "folder", title: t("folder.empty"), text: t("pages.library.empty.folderText")) }
            }
        }
        .screenBar(folder?.title ?? "") {
            Menu { if let folder { FolderMenu(folder: folder) } } label: { Image(systemName: "ellipsis") }.accessibilityLabel(t("common.more"))
        }
        .onChange(of: folder == nil) { if $1 { app.router.back() } }
    }
}

struct FolderMenu: View {
    var folder: PlaylistFolder
    @Environment(AppModel.self) private var app
    var body: some View {
        Button(t("folder.rename"), systemImage: "pencil") { app.router.renaming = folder }
        Button(t("folder.delete"), systemImage: "trash", role: .destructive) { app.router.confirm = .deleteFolder(folder) }
    }
}

struct RecentScreen: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        RemoteView(path: "/api/library/albums?limit=40") { (p: SavedAlbumPage, _) in
            ScrollView { CardGrid { ForEach(p.items, id: \.album.id) { AlbumCard(album: $0.album) } }.padding(.vertical, 12) }
        }
        .screenBar(t("pages.library.recent"))
    }
}

/// Скачанное: играет и без сети.
struct DownloadedList: View {
    @Environment(AppModel.self) private var app
    @State private var tracks: [Track] = []
    @State private var albums: [AlbumSummary] = []
    var body: some View {
        let s = app.library.offline
        let pins = s.pins
        VStack(alignment: .leading, spacing: 0) {
            NavigationLink(value: Route.settingsPage(.downloads)) {
                HStack {
                    Text(t("pages.library.deviceSize", ["size": Format.bytes(s.usage.totalBytes)]))
                    if s.downloads.active + s.downloads.queued > 0 { ProgressView().controlSize(.mini) }
                    Spacer()
                    Image(systemName: "gearshape")
                }
                .font(.caption2).foregroundStyle(Ink.text3).frame(minHeight: 44).contentShape(.rect)
            }
            .buttonStyle(.quiet).accessibilityHint(t("pages.library.downloadSettings")).screenPadding()
            if pins.isEmpty, s.reserve.ready == 0 { EmptyState(symbol: "arrow.down.circle", title: t("pages.library.empty.downloaded"), text: t("pages.library.empty.downloadedText")) }
            if pins.contains(where: { $0.kind == "liked" }) { CoverRow(title: t("nav.liked"), subtitle: Format.count(app.library.likedCount ?? 0, "track"), route: .liked) { LikedCover(size: 56) } }
            ForEach(app.library.playlists.items.filter { app.library.pin(.playlist, $0.id) != nil }, id: \.id) { p in CoverRow(title: p.name, subtitle: p.line, route: .playlist(p.id)) { PlaylistCover(playlist: p, size: 56) } }
            ForEach(albums, id: \.id) { a in CoverRow(title: a.title, subtitle: a.artist.name, route: .album(a.id)) { Cover(image: a.image, size: 56) } }
            if !tracks.isEmpty {
                SectionTitle(t("pages.library.tracks")).screenPadding().padding(.top, 20).padding(.bottom, 4)
                TrackLines(tracks: tracks, source: PlayFrom(id: "downloaded", title: t("pages.library.filter.downloaded")))
            }
        }
        .task(id: pins) {
            let ids = pins.filter { $0.kind == "track" }.compactMap(\.refId)
            if ids.isEmpty { tracks = [] }
            else if let r: JSON = try? await app.core.api("POST", "/api/tracks/lookup", ["ids": .array(ids.map(JSON.string))]) { tracks = r["items"].decode() ?? tracks }
            var found: [AlbumSummary] = []
            for id in pins.filter({ $0.kind == "album" }).compactMap(\.refId) { if let d: AlbumDetail = try? await app.core.get("/api/albums/\(id)") { found.append(d.album) } }
            if !Task.isCancelled { albums = found }
        }
    }
}

/// Крупный заголовок раздела и тихие кнопки справа.
struct ScreenHeader<Actions: View>: View {
    var title: String
    @ViewBuilder var actions: Actions
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.sections) private var sections
    var body: some View {
        HStack(spacing: 18) {
            Text(title).font(.screenTitle).foregroundStyle(Ink.text1).accessibilityAddTraits(.isHeader)
            Spacer()
            if sections.side == nil { actions.font(.system(size: 21)).foregroundStyle(Ink.text1).frame(minWidth: 34, minHeight: 44) }
        }
        .toolbar { if sections.side != nil { ToolbarItemGroup(placement: .primaryAction) { actions.foregroundStyle(Ink.text1) } } }
        .screenPadding().padding(.top, Sidebar.mac ? 68 : sections.side != nil ? (Actions.self == EmptyView.self ? 24 : 0) : width == .compact ? 8 : 30).padding(.bottom, Sidebar.mac ? 6 : 10)
    }
}

extension View {
    /// `whole` — экран со своим крестиком: системной «назад» нет и сбоку.
    func hiddenBar(whole: Bool = false) -> some View {
        #if os(iOS)
        modifier(HiddenBar(whole: whole))
        #else
        self
        #endif
    }
}

#if os(iOS)
/// Заголовок рисует сам экран. Там, где кнопки стоят сбоку под часами, полосу не прячем: она уже не сверху.
private struct HiddenBar: ViewModifier {
    var whole: Bool
    @Environment(\.sections) private var sections
    func body(content: Content) -> some View { content.toolbarVisibility(whole || sections.side == nil ? .hidden : .automatic, for: .navigationBar).navigationBarTitleDisplayMode(.inline) }
}
#endif
