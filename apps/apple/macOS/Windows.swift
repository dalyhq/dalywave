import AppKit
import SwiftUI

/// Главное окно и мини-плеер. Закрыли окно — музыка играет дальше, приложение остаётся в строке меню.
@MainActor
final class Windows: NSObject, NSWindowDelegate {
    private let app: Result<AppModel, any Error>
    private var model: AppModel? { try? app.get() }
    private(set) var main: MainWindow!
    private(set) var mini: MiniWindow?
    var miniOpen: Bool { mini?.isVisible == true }

    init(_ app: Result<AppModel, any Error>) {
        self.app = app
        super.init()
        main = MainWindow()
        main.delegate = self
        let root: AnyView = switch app {
        case .success(let model): AnyView(RootView().environment(model).modifier(MacEnvironment(app: model, window: main)))
        case .failure(let e): AnyView(EmptyState(symbol: "exclamationmark.triangle", title: t("common.crashed"), text: e.localizedDescription))
        }
        main.contentView = hosted(root.environment(\.horizontalSizeClass, .regular))
        if !main.setFrameUsingName("main") { main.setContentSize(NSSize(width: 1280, height: 820)); main.center() }
        main.setFrameAutosaveName("main")
    }

    /// Щелчок по значку в Dock: открыт мини-плеер — он, иначе главное окно.
    func show() { if miniOpen { mini?.makeKeyAndOrderFront(nil) } else { showMain() } }

    func showMain() {
        if main.isMiniaturized { main.deminiaturize(nil) }
        NSApp.activate()
        main.makeKeyAndOrderFront(nil)
    }

    /// Открытый лист не мешает выйти: иначе и ⌘Q, и перезапуск после обновления молча не срабатывают.
    func window(_ window: NSWindow, willPositionSheet sheet: NSWindow, using rect: NSRect) -> NSRect {
        sheet.preventsApplicationTerminationWhenModal = false
        return rect
    }

    func hideAll() { main.orderOut(nil); mini?.orderOut(nil) }
    func toggleMini() { miniOpen ? closeMini() : openMini() }

    func openMini() {
        guard let model else { return }
        if mini == nil {
            let w = MiniWindow()
            w.delegate = self
            w.contentView = hosted(MiniScreen(back: { [weak self] in self?.closeMini() }).environment(model).environment(\.horizontalSizeClass, .regular))
            if !w.setFrameUsingName("mini"), let area = (main.screen ?? .main)?.visibleFrame {
                w.setFrameOrigin(NSPoint(x: area.maxX - w.frame.width - 24, y: area.maxY - w.frame.height - 24))
            }
            w.setFrameAutosaveName("mini")
            mini = w
        }
        NSApp.activate()
        mini?.makeKeyAndOrderFront(nil)
        main.orderOut(nil)
    }

    func closeMini() {
        mini?.orderOut(nil)
        showMain()
    }

    // MARK: окно

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        if sender === mini { closeMini() }
        else if main.styleMask.contains(.fullScreen) { hideAfterFullScreen = true; main.toggleFullScreen(nil) }
        else { main.orderOut(nil) }
        return false
    }
    private var hideAfterFullScreen = false
    func windowDidExitFullScreen(_ n: Notification) {
        main.placeLights()
        if hideAfterFullScreen { hideAfterFullScreen = false; main.orderOut(nil) }
    }
    func windowDidEnterFullScreen(_ n: Notification) { WindowState.shared.fullScreen = true }
    func windowWillExitFullScreen(_ n: Notification) { WindowState.shared.fullScreen = false }
    func windowDidResize(_ n: Notification) { main.placeLights() }
    func windowDidBecomeKey(_ n: Notification) { main.placeLights(); model?.core.signal("touched") }
    func windowDidChangeOcclusionState(_ n: Notification) {
        let on = main.occlusionState.contains(.visible) || miniOpen
        WindowState.shared.visible = main.occlusionState.contains(.visible)
        model?.core.signal("visible", .bool(on))
        model?.core.signal("levels", .bool(main.occlusionState.contains(.visible)))
    }
}

/// Что экранам нужно знать об окне.
@MainActor @Observable
final class WindowState {
    static let shared = WindowState()
    var fullScreen = false
    var visible = true
    var sidebar = !UserDefaults.standard.bool(forKey: "dw.sidebarHidden") { didSet { UserDefaults.standard.set(!sidebar, forKey: "dw.sidebarHidden") } }
}

/// SwiftUI внутри обычного вида: стоя содержимым окна сам, он при показе обнуляет наименьший размер.
@MainActor private func hosted(_ root: some View) -> NSView {
    let box = NSView(), view = Hosting(rootView: root)
    view.autoresizingMask = [.width, .height]
    box.addSubview(view)
    return box
}

/// Содержимое занимает всё окно, под «светофор» тоже.
private final class Hosting<Content: View>: NSHostingView<Content> {
    required init(rootView: Content) { super.init(rootView: rootView); safeAreaRegions = []; sizingOptions = [] }
    @MainActor required dynamic init?(coder: NSCoder) { fatalError() }
    override var mouseDownCanMoveWindow: Bool { false }
}

final class MainWindow: NSWindow {
    /// Левый верхний угол первой кнопки по горизонтали и середина ряда по вертикали.
    var lights = CGPoint(x: 30, y: 37) { didSet { if lights != oldValue { placeLights() } } }

    init() {
        super.init(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 820), styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        title = "DalyWave"
        (titlebarAppearsTransparent, titleVisibility, isReleasedWhenClosed) = (true, .hidden, false)
        minSize = NSSize(width: 960, height: 600)
        collectionBehavior = [.fullScreenPrimary]
        backgroundColor = NSColor(Ink.ink1)
        placeLights()
    }

    /// Кнопки окна стоят внутри боковой панели; система при каждой перерисовке возвращает их на место.
    func placeLights() {
        guard !styleMask.contains(.fullScreen), let close = standardWindowButton(.closeButton), let mini = standardWindowButton(.miniaturizeButton), let zoom = standardWindowButton(.zoomButton),
              let bar = close.superview?.superview else { return }
        let height = lights.y * 2, step = mini.frame.minX - close.frame.minX
        bar.frame = NSRect(x: 0, y: frame.height - height, width: frame.width, height: height)
        for (i, b) in [close, mini, zoom].enumerated() { b.setFrameOrigin(NSPoint(x: lights.x + CGFloat(i) * step, y: (height - b.frame.height) / 2)) }
    }
}

/// Мини-плеер: маленькое окно поверх всех.
final class MiniWindow: NSPanel {
    init() {
        super.init(contentRect: NSRect(x: 0, y: 0, width: 360, height: 136), styleMask: [.titled, .closable, .fullSizeContentView, .nonactivatingPanel], backing: .buffered, defer: false)
        title = "DalyWave"
        (titlebarAppearsTransparent, titleVisibility, isReleasedWhenClosed) = (true, .hidden, false)
        (level, isFloatingPanel, hidesOnDeactivate, isMovableByWindowBackground) = (.floating, true, false, true)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        backgroundColor = NSColor(Ink.ink2)
        for b in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] { standardWindowButton(b)?.isHidden = true }
    }
    override var canBecomeKey: Bool { true }
}

/// То, что есть только у Mac: окно входа, вывод звука, тема окна.
private struct MacEnvironment: ViewModifier {
    let app: AppModel
    unowned let window: MainWindow
    func body(content: Content) -> some View {
        content
            .environment(\.openSignIn, OpenSignIn { try await WebSignIn.run($0) })
            .environment(\.outputName, app.player.output?.name)
            .onChange(of: Prefs.shared.theme, initial: true) { window.appearance = $1 == .system ? nil : NSAppearance(named: $1 == .light ? .aqua : .darkAqua) }
            .onChange(of: lights, initial: true) { window.lights = $1 }
            .onChange(of: app.unread, initial: true) { NSApp.dockTile.badgeLabel = $1 > 0 ? "\($1)" : nil }
    }
    /// В панели разделов кнопки окна стоят с отступом, а без неё — в самом углу.
    private var lights: CGPoint {
        let side = app.phase == .ready && !app.router.player && !app.router.party && !app.router.immersive && WindowState.shared.sidebar
        return side ? CGPoint(x: 30, y: 37) : CGPoint(x: 20, y: 27)
    }
}
