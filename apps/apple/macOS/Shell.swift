import AppKit
import SwiftUI

/// Окно Mac после входа: разделы слева, экран справа, поверх — стрелки, поиск и плеер.
struct Shell: View {
    static let bar: CGFloat = 62
    @Environment(AppModel.self) private var app
    @State private var window = WindowState.shared
    /// Открытые разделы живут, пока окно открыто: вернулись — место и результаты на месте.
    @State private var seen: [Tab] = [.home]

    var body: some View {
        let router = app.router
        ZStack {
            HStack(spacing: 0) {
                if window.sidebar, !router.immersive { Sidebar().padding(.leading, 8).padding(.vertical, 8).transition(.move(edge: .leading)) }
                ZStack {
                    ForEach(seen, id: \.self) { tab in
                        let on = tab == router.tab
                        stack(tab).opacity(on ? 1 : 0).allowsHitTesting(on).accessibilityHidden(!on).disabled(!on)
                    }
                }
                .overlay(alignment: .top) { if !router.immersive { ToolBar() } }
                .overlay(alignment: .bottom) {
                    VStack(spacing: 12) {
                        Toasts()
                        if app.player.track != nil, !router.immersive { PlayerBar() }
                    }
                    .padding(.bottom, 18)
                }
            }
            if router.player {
                FullPlayer().overlay(alignment: .bottom) { Toasts().padding(.bottom, 90) }.environment(\.outputName, app.player.output?.name).background(WindowDrag())
                    .transition(.move(edge: .bottom).combined(with: .opacity)).zIndex(1)
            }
            if router.party { PartyScreen().background(WindowDrag()).transition(.opacity).zIndex(2) }
        }
        .animation(.smooth(duration: 0.4), value: router.player).animation(.smooth(duration: 0.3), value: router.party).animation(.smooth(duration: 0.3), value: window.sidebar)
        .sheets(true).confirms().macMenus()
        .onChange(of: router.tab, initial: true) { visit($1) }
        .onChange(of: router.place) { router.trail.moved(from: $0, to: $1) }
        .onChange(of: router.focusSearch) { router.player = false }
    }

    private func visit(_ tab: Tab) {
        seen.removeAll { $0 == tab }
        seen.append(tab)
        // Плейлистов может быть много — держим последние
        if seen.count > 8 { seen.removeFirst() }
    }

    private func stack(_ tab: Tab) -> some View {
        NavigationStack(path: app.router.path(tab)) {
            Group {
                switch tab {
                case .home: HomeScreen()
                case .library: LibraryScreen()
                case .friends: FriendsScreen()
                case .search: SearchScreen()
                case .playlist("liked"): LikedScreen()
                case .playlist(let id): PlaylistScreen(id: id)
                }
            }
            // «Назад» — наша, в верхней полосе: системная сдвигала бы кнопки окна
            .toolbarVisibility(.hidden, for: .windowToolbar).modifier(DockSpace())
            .navigationDestination(for: Route.self) { RouteView(route: $0).modifier(DockSpace()).navigationBarBackButtonHidden().toolbarVisibility(.hidden, for: .windowToolbar) }
        }
        .environment(\.dockSpace, app.player.track == nil ? 0 : 92)
    }
}

/// Назад, вперёд и поле поиска — висят над экраном без своей полосы.
private struct ToolBar: View {
    @Environment(AppModel.self) private var app
    @FocusState private var typing: Bool
    @State private var window = WindowState.shared

    var body: some View {
        let router = app.router, text = text
        HStack {
            HStack(spacing: 0) {
                arrow("chevron.left", t("nav.back"), router.trail.canBack) { router.trail.back(router) }
                arrow("chevron.right", t("nav.forward"), router.trail.canForward) { router.trail.forward(router) }
            }
            .buttonStyle(.quiet).padding(.horizontal, 4).frame(height: 34).glassBar()
            // Без панели слева в углу стоят кнопки окна
            .padding(.leading, window.sidebar || window.fullScreen ? 0 : 76)
            Spacer()
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").font(.system(size: 14)).foregroundStyle(Ink.text3)
                TextField(t("nav.search"), text: text).textFieldStyle(.plain).focused($typing).foregroundStyle(Ink.text1)
                    .onSubmit { RecentSearches.shared.add(router.query) }
                if !text.wrappedValue.isEmpty {
                    Button { router.query = "" } label: { Image(systemName: "xmark.circle.fill").font(.system(size: 13)).foregroundStyle(Ink.text3) }.buttonStyle(.quiet).accessibilityLabel(t("pages.describe.clear"))
                }
            }
            .font(.onest(14)).tint(Accent.of(app.player.now.wave.settings.mood)).padding(.horizontal, 12).frame(width: 240, height: 34).glassBar().contentShape(.capsule).onTapGesture { typing = true }
        }
        .padding(.horizontal, 20).padding(.top, 14).frame(height: Shell.bar, alignment: .top).background(WindowDrag())
        .onChange(of: typing) { if $1 { search() } }
        .onChange(of: router.query) { if !$1.isEmpty { search() } }
        .onChange(of: router.focusSearch) { typing = true }
        .onChange(of: router.tab) { if $1 != .search { typing = false } }
        .onExitCommand { typing = false }
    }
    /// Запрос виден только на экране поиска: на остальных поле снова пустое.
    private var text: Binding<String> { Binding { app.router.tab == .search ? app.router.query : "" } set: { if app.router.tab == .search || !$0.isEmpty { app.router.query = $0 } } }
    private func search() { if app.router.tab != .search { app.router.tab = .search }; app.router.paths[.search] = [] }
    private func arrow(_ symbol: String, _ label: String, _ on: Bool, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Image(systemName: symbol).font(.system(size: 13, weight: .semibold)).foregroundStyle(on ? Ink.text1 : Ink.text3).frame(width: 33, height: 34).contentShape(.rect) }
            .disabled(!on).accessibilityLabel(label).help(label)
    }
}

/// Пустое место сверху двигает окно, двойной щелчок разворачивает — как у любого окна Mac.
struct WindowDrag: NSViewRepresentable {
    final class Handle: NSView {
        override func mouseDown(with e: NSEvent) {
            guard e.clickCount == 2 else { window?.performDrag(with: e); return }
            switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") {
            case "Minimize": window?.performMiniaturize(nil)
            case "None": break
            default: window?.performZoom(nil)
            }
        }
    }
    func makeNSView(context: Context) -> Handle { Handle() }
    func updateNSView(_ v: Handle, context: Context) {}
}

/// Где человек был: стрелки ходят и между разделами, как в браузере.
@MainActor @Observable
final class Trail {
    struct Place: Equatable { var tab: Tab; var path: [Route] }
    private var past: [Place] = []
    private var future: [Place] = []
    @ObservationIgnored private var jumping = false
    var canBack: Bool { !past.isEmpty }
    var canForward: Bool { !future.isEmpty }

    func moved(from old: Place, to new: Place) {
        if jumping { jumping = false; return }
        past.append(old)
        if past.count > 50 { past.removeFirst() }
        future = []
    }
    func back(_ r: Router) { if let p = past.popLast() { future.append(r.place); jump(p, r) } }
    func forward(_ r: Router) { if let p = future.popLast() { past.append(r.place); jump(p, r) } }
    func clear() { (past, future) = ([], []) }
    private func jump(_ p: Place, _ r: Router) {
        jumping = true
        r.paths[p.tab] = p.path
        r.tab = p.tab
    }
}
