import SwiftUI

extension EnvironmentValues {
    /// Сколько снизу занимает плеер с разделами.
    @Entry var dockSpace: CGFloat = 0
}
/// Место под панелью даёт себе каждый экран: отступ, заданный стопке, до вложенных экранов не доходит.
struct DockSpace: ViewModifier {
    @Environment(\.dockSpace) private var space
    func body(content: Content) -> some View { content.safeAreaPadding(.bottom, space) }
}

struct RootView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var open
    var body: some View {
        ZStack {
            Ink.ink1.ignoresSafeArea()
            switch app.phase {
            case .starting: Mark().fill(Ink.text1).frame(width: 64, height: 64)
            case .server: ServerScreen()
            case .login: LoginScreen()
            case .waiting: WaitingScreen()
            case .ready: Shell()
            case .broken(let why): EmptyState(symbol: "exclamationmark.triangle", title: t("common.crashed"), text: why)
            }
        }
        .animation(.easeInOut(duration: 0.3), value: app.phase)
        .onAppear { app.openSite = { open($0) } }
        .tint(Accent.of(app.player.now.wave.settings.mood)).preferredColorScheme(Prefs.shared.scheme)
        .onChange(of: app.player.isPlaying, initial: true) { WaveEngine.shared.setPlaying($1) }
        .task(id: app.player.track?.id) { await rhythm() }
    }

    /// Доли играющего трека — волна бьётся в такт, а не только на громкое.
    private func rhythm() async {
        WaveEngine.shared.grid = nil
        guard let id = app.player.track?.id, let data = try? await app.core.data("analysis", ["trackId": .string(id)]),
              let a = try? JSONDecoder().decode(TrackAnalysis?.self, from: data), let bpm = a.bpm, !Task.isCancelled else { return }
        let player = app.player
        WaveEngine.shared.grid = (bpm, Double(a.downbeatsMs.first ?? a.beatsMs.first ?? 0), { player.positionMs() })
    }
}

#if os(iOS)
/// Приложение после входа: вкладки, мини-плеер, полный плеер и окна. У Mac своё — macOS/Shell.swift.
struct Shell: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @Namespace private var zoom
    /// Хватает ли места разделам слева: открытому iPhone Duo на боку — да, стоя — уже нет.
    @State private var roomy = true
    @State private var safe: CGFloat = 34
    /// С какой стороны система держит часы и кнопки (iPhone Duo).
    @State private var edge: HorizontalEdge?
    private var sections: Sections { if let edge { .side(edge) } else if width != .compact, roomy { .sidebar } else { .dock } }

    var body: some View {
        @Bindable var router = app.router
        HStack(spacing: 0) {
            // Разделы слева остаются и на карточках: узкому окну их заменяет панель внизу
            if sections.sidebar, !router.immersive { Sidebar().padding(.leading, 8).padding(.vertical, 4) }
            tabs.overlay(alignment: .bottom) {
                VStack(spacing: 12) {
                    Toasts()
                    if router.immersive { EmptyView() }
                    else if case .side = sections { sidePlayer }
                    else if !sections.sidebar { Dock(zoom: zoom, safe: safe) }
                    else if app.player.track != nil { PlayerBar().matchedTransitionSource(id: "player", in: zoom).padding(.bottom, -2) }
                }
                // Над клавиатурой поднимается только строка поиска: под чужим полем ввода панель остаётся на месте
                .ignoresSafeArea(router.tab == .search ? [] : .keyboard, edges: .bottom)
            }
            .overlay {
                if let edge, !router.immersive {
                    SideDock().padding(edge == .leading ? .leading : .trailing, SideDock.margin).padding(.bottom, -9)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: edge == .leading ? .bottomLeading : .bottomTrailing).ignoresSafeArea(edges: .horizontal)
                }
            }
        }
            .environment(\.sections, sections).modifier(EdgeReader(edge: $edge))
            .onGeometryChange(for: Bool.self) { $0.size.width >= 760 } action: { roomy = $0 }
            // Клавиатура тоже поднимает безопасную зону — её не берём
            .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.bottom } action: { if $0 < 60 { safe = $0 } }
            .fullScreenCover(isPresented: $router.player) {
                FullPlayer().overlay(alignment: .bottom) { Toasts().padding(.bottom, 90) }.sheets(router.player)
                    .navigationTransition(.zoom(sourceID: "player", in: zoom))
            }
            .sheets(!router.player).confirms()
    }

    @ViewBuilder private var sidePlayer: some View {
        if app.player.track != nil {
            Group { if width == .compact { MiniPlayer().frame(height: 52).glassBar().padding(.horizontal, 16) } else { PlayerBar() } }
                .matchedTransitionSource(id: "player", in: zoom).padding(.bottom, -9)
        }
    }
    private var bottom: CGFloat {
        let hasTrack = app.player.track != nil
        return switch sections { case .dock: Dock.height(player: hasTrack, safe: safe); case .sidebar: hasTrack ? 84 : 0; case .side: hasTrack ? (width == .compact ? 52 : 64) : 0 }
    }

    private var tabs: some View {
        @Bindable var router = app.router
        return TabView(selection: $router.tab) {
            SwiftUI.Tab(t("nav.home"), systemImage: "house", value: Tab.home) { stack(.home) { HomeScreen() } }
            SwiftUI.Tab(t("nav.library"), systemImage: "books.vertical", value: Tab.library) { stack(.library) { LibraryScreen() } }
            SwiftUI.Tab(t("friends.title"), systemImage: "person.2", value: Tab.friends) { stack(.friends) { FriendsScreen() } }.badge(app.friends.list.incoming.count)
            SwiftUI.Tab(t("nav.search"), systemImage: "magnifyingglass", value: Tab.search) { stack(.search) { SearchScreen() } }
            if width == .regular {
                TabSection(t("pages.library.filter.playlists")) {
                    SwiftUI.Tab(t("nav.liked"), systemImage: "heart.fill", value: Tab.playlist("liked")) { stack(.playlist("liked")) { LikedScreen() } }
                    ForEach(app.library.playlists.items, id: \.id) { p in
                        SwiftUI.Tab(p.name, systemImage: "music.note.list", value: Tab.playlist(p.id)) { stack(.playlist(p.id)) { PlaylistScreen(id: p.id) } }
                    }
                }
            }
        }
    }

    private func stack(_ tab: Tab, @ViewBuilder _ root: () -> some View) -> some View {
        NavigationStack(path: app.router.path(tab)) {
            root().modifier(DockSpace()).navigationDestination(for: Route.self) { RouteView(route: $0).modifier(DockSpace()) }
        }
        .environment(\.dockSpace, bottom)
        .toolbarVisibility(.hidden, for: .tabBar)
    }
}

private struct EdgeReader: ViewModifier {
    @Binding var edge: HorizontalEdge?
    func body(content: Content) -> some View { if #available(iOS 27.1, *) { content.modifier(Reader(edge: $edge)) } else { content } }

    @available(iOS 27.1, *)
    private struct Reader: ViewModifier {
        @Binding var edge: HorizontalEdge?
        @Environment(\.toolbarVerticalEdge) private var now
        func body(content: Content) -> some View { content.onChange(of: now, initial: true) { edge = $1 } }
    }
}
#endif

struct RouteView: View {
    var route: Route
    var body: some View {
        switch route {
        case .album(let id): AlbumScreen(id: id)
        case .artist(let id): ArtistScreen(id: id)
        case .playlist(let id): PlaylistScreen(id: id)
        case .liked: LikedScreen()
        case .friend(let id): FriendScreen(id: id)
        case .recent: RecentScreen()
        case .chart(let id): ChartScreen(id: id)
        case .folder(let id): FolderScreen(id: id)
        case .settings: SettingsScreen()
        case .settingsPage(let p): SettingsPageScreen(page: p)
        case .history: HistoryScreen()
        case .taste: TasteScreen()
        case .notifications: NotificationsScreen()
        case .reserve: ReserveScreen()
        case .imports: ImportScreen()
        case .describe(let text): DescribeScreen(start: text)
        case .discover: DiscoverScreen()
        case .rewind(let year): RewindScreen(year: year)
        case .soon: UpcomingScreen()
        case .joinPlaylist(let code): JoinPlaylistScreen(code: code)
        case .addFriend(let code): AddFriendScreen(code: code)
        case .jam(let code): JamVisitScreen(code: code)
        }
    }
}

