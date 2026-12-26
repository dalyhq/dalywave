import SwiftUI

/// Низ телефона по макету: мини-плеер, под ним капсула с тремя вкладками и отдельный круг поиска.
/// На экране поиска вкладки сворачиваются в круг «Главная», а круг поиска раскрывается в поле.
struct Dock: View {
    var zoom: Namespace.ID
    @Environment(AppModel.self) private var app
    @FocusState private var typing: Bool
    @Namespace private var glass

    static let bar: CGFloat = 62
    /// От края экрана снизу столько же, сколько с боков; без полоски «домой» — чуть над краем.
    static func drop(_ safe: CGFloat) -> CGFloat { safe > 0 ? safe - 21 : -12 }
    /// Сколько места нижняя панель занимает над безопасной зоной, с просветом до последней строки.
    static func height(player: Bool, safe: CGFloat) -> CGFloat { bar + 16 + (player ? 62 : 0) - drop(safe) }
    /// Безопасная зона окна снизу, без клавиатуры.
    var safe: CGFloat

    var body: some View {
        @Bindable var router = app.router
        let search = router.tab == .search
        VStack(spacing: 10) {
            // Пока печатают, место нужнее результатам
            if app.player.track != nil, !typing {
                MiniPlayer().frame(height: 52).glassBar().matchedTransitionSource(id: "player", in: zoom).transition(.opacity.combined(with: .move(edge: .bottom)))
            }
            GlassGroup {
                HStack(spacing: 10) {
                    if search {
                        if !typing {
                            Button { go(.home) } label: { circle("house") }.accessibilityLabel(t("nav.home")).glassPiece("tabs", glass)
                        }
                        field.glassPiece("search", glass)
                        if typing {
                            Button { typing = false; router.query = "" } label: { circle("xmark") }.accessibilityLabel(t("pages.search.cancel")).glassPiece("tabs", glass)
                        }
                    } else {
                        tabs.glassPiece("tabs", glass)
                        Button { go(.search) } label: { circle("magnifyingglass") }.accessibilityLabel(t("nav.search")).glassPiece("search", glass)
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .frame(maxWidth: 460).padding(.horizontal, 21).frame(maxWidth: .infinity).padding(.bottom, typing ? 10 : -Self.drop(safe))
        .background(alignment: .bottom) {
            LinearGradient(stops: [.init(color: Ink.ink1.opacity(0), location: 0), .init(color: Ink.ink1.opacity(0.94), location: 0.42), .init(color: Ink.ink1, location: 0.7)], startPoint: .top, endPoint: .bottom)
                .padding(.top, -50).padding(.bottom, -60).ignoresSafeArea(edges: .horizontal).allowsHitTesting(false)
        }
        .animation(.spring(duration: 0.38, bounce: 0.16), value: router.tab).animation(.snappy(duration: 0.28), value: typing)
        .animation(.snappy, value: app.player.track == nil)
        .onChange(of: router.focusSearch) { typing = true }
    }

    private func circle(_ symbol: String) -> some View {
        Image(systemName: symbol).font(.system(size: 21, weight: .medium)).foregroundStyle(Ink.text1).frame(width: Self.bar, height: Self.bar).contentShape(.circle)
    }

    private var tabs: some View {
        HStack(spacing: 0) {
            item(.home, t("nav.home"), "house")
            item(.library, t("nav.library"), "books.vertical")
            item(.friends, t("friends.title"), "person.2", badge: app.friends.list.incoming.count)
        }
        .padding(4).frame(height: Self.bar).accessibilityElement(children: .contain).accessibilityLabel(t("nav.main"))
    }

    private func item(_ tab: Tab, _ title: String, _ symbol: String, badge: Int = 0) -> some View {
        let on = app.router.tab == tab
        return Button { go(tab) } label: {
            VStack(spacing: 3) {
                Image(systemName: on ? "\(symbol).fill" : symbol).font(.system(size: 20, weight: .medium)).frame(height: 24)
                    .overlay(alignment: .topTrailing) { if badge > 0 { Circle().fill(Accent.of(app.player.now.wave.settings.mood)).frame(width: 8, height: 8).offset(x: 5, y: -1) } }
                Text(title).font(.onest(10.5, .medium, relativeTo: .caption2)).lineLimit(1).minimumScaleFactor(0.8)
            }
            .foregroundStyle(Ink.text1).frame(maxWidth: .infinity, maxHeight: .infinity)
            .background { if on { Capsule().fill(Ink.fill3).matchedGeometryEffect(id: "on", in: glass) } }
            .contentShape(.capsule)
        }
        .accessibilityAddTraits(on ? [.isSelected] : []).accessibilityValue(badge > 0 ? "\(badge)" : "")
    }

    private var field: some View {
        @Bindable var router = app.router
        return HStack(spacing: 10) {
            Image(systemName: "magnifyingglass").foregroundStyle(Ink.text2)
            TextField(t("search.placeholder"), text: $router.query).textFieldStyle(.plain).focused($typing).autocorrectionDisabled().submitLabel(.search)
                #if os(iOS)
                .textInputAutocapitalization(.never)
                #endif
                .tint(Accent.of(app.player.now.wave.settings.mood))
            if !router.query.isEmpty {
                Button { router.query = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Ink.text3) }.accessibilityLabel(t("pages.describe.clear"))
            } else if app.canRecognize {
                Button { router.sheet = .recognize } label: { Image(systemName: "waveform") }.accessibilityLabel(t("components.recognize.Button.label"))
            }
        }
        .font(.onest(17)).foregroundStyle(Ink.text1).padding(.horizontal, 20).frame(maxWidth: .infinity).frame(height: Self.bar).contentShape(.capsule).onTapGesture { typing = true }
    }

    /// Нажали на открытую вкладку — к её началу.
    private func go(_ tab: Tab) {
        if app.router.tab == tab { app.router.paths[tab] = [] } else { app.router.tab = tab }
    }
}

/// Полоса сбоку, где система держит часы и камеру: на iPhone Duo закрытом и открытом на боку.
/// Вкладки стоят в ней, как в «Музыке» Apple, а низ остаётся песням и плееру.
struct SideDock: View {
    @Environment(AppModel.self) private var app
    @Namespace private var space
    static let width: CGFloat = 56
    /// Середина столбца — под камерой и часами.
    static let margin: CGFloat = 20

    var body: some View {
        VStack(spacing: 0) {
            item(.home, t("nav.home"), "house")
            item(.library, t("nav.library"), "books.vertical")
            item(.friends, t("friends.title"), "person.2", badge: app.friends.list.incoming.count)
            item(.search, t("nav.search"), "magnifyingglass")
        }
        .padding(4).frame(width: Self.width).glassBar().buttonStyle(.plain)
        .animation(.spring(duration: 0.38, bounce: 0.16), value: app.router.tab)
        .accessibilityElement(children: .contain).accessibilityLabel(t("nav.main"))
    }

    private func item(_ tab: Tab, _ title: String, _ symbol: String, badge: Int = 0) -> some View {
        let on = app.router.tab == tab
        return Button { if on { app.router.paths[tab] = [] } else { app.router.tab = tab } } label: {
            Image(systemName: on && tab != .search ? "\(symbol).fill" : symbol).font(.system(size: 19, weight: .medium)).foregroundStyle(Ink.text1)
                .overlay(alignment: .topTrailing) { if badge > 0 { Circle().fill(Accent.of(app.player.now.wave.settings.mood)).frame(width: 8, height: 8).offset(x: 5, y: -2) } }
                .frame(width: Self.width - 8, height: Self.width - 8)
                .background { if on { Circle().fill(Ink.fill3).matchedGeometryEffect(id: "on", in: space) } }
                .contentShape(.rect)
        }
        .accessibilityLabel(title).accessibilityAddTraits(on ? [.isSelected] : []).accessibilityValue(badge > 0 ? "\(badge)" : "")
    }
}

/// Где у приложения разделы: слева списком, сбоку под часами или внизу.
enum Sections { case sidebar, side(HorizontalEdge), dock }
extension EnvironmentValues { @Entry var sections = Sections.dock }
extension Sections {
    var sidebar: Bool { if case .sidebar = self { true } else { false } }
    var side: HorizontalEdge? { if case .side(let e) = self { e } else { nil } }
}

/// Соседние стёкла перетекают друг в друга (iOS 26 и новее).
private struct GlassGroup<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        if #available(iOS 26, macOS 26, *) { GlassEffectContainer(spacing: 10) { content } } else { content }
    }
}
private extension View {
    @ViewBuilder func glassPiece(_ id: String, _ space: Namespace.ID) -> some View {
        if #available(iOS 26, macOS 26, *) { glassEffect(.regular.interactive(), in: .capsule).glassEffectID(id, in: space) }
        else { glassBar() }
    }
}
