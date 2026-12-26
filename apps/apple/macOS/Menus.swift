import AppKit
import SwiftUI

/// Пункт меню с действием-замыканием: заголовок, галочка и доступность считаются при каждом открытии.
final class Item: NSMenuItem {
    private let act: () -> Void
    private let refresh: (Item) -> Void
    init(_ title: String, _ key: String = "", _ mods: NSEvent.ModifierFlags = .command, symbol: String? = nil, refresh: @escaping (Item) -> Void = { _ in }, _ act: @escaping () -> Void) {
        (self.act, self.refresh) = (act, refresh)
        super.init(title: title, action: #selector(run), keyEquivalent: key)
        (keyEquivalentModifierMask, target) = (mods, self)
        if let symbol { image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil) }
        refresh(self)
    }
    required init(coder: NSCoder) { fatalError() }
    @objc private func run() { act() }
    func update() { refresh(self) }
}
extension Item: NSMenuItemValidation {
    func validateMenuItem(_ i: NSMenuItem) -> Bool { isEnabled = true; update(); return isEnabled }
}

private func submenu(_ title: String, _ items: [NSMenuItem]) -> NSMenuItem {
    let i = NSMenuItem(title: title, action: nil, keyEquivalent: ""), m = NSMenu(title: title)
    m.items = items
    i.submenu = m
    return i
}
private func system(_ title: String, _ action: Selector, _ key: String = "", _ mods: NSEvent.ModifierFlags = .command) -> NSMenuItem {
    let i = NSMenuItem(title: title, action: action, keyEquivalent: key)
    i.keyEquivalentModifierMask = mods
    return i
}
private func key(_ code: Int) -> String { String(UnicodeScalar(UInt32(code))!) }

/// Меню приложения и клавиши без ⌘: пробел, ⇧←, ⇧→, L, S, R.
@MainActor
final class MainMenu {
    private var monitor: Any?

    init(_ app: AppModel?, _ windows: Windows) {
        build(app, windows)
        // Сменили язык — меню тоже
        follow(app, windows)
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak app, weak windows] e in
            nonisolated(unsafe) let e = e
            let used = MainActor.assumeIsolated { Self.press(e, app, windows) }
            return used ? nil : e
        }
    }

    private func follow(_ app: AppModel?, _ windows: Windows) {
        withObservationTracking { _ = Words.shared.code } onChange: { [weak self] in Task { @MainActor in self?.build(app, windows); self?.follow(app, windows) } }
    }

    private static func press(_ e: NSEvent, _ app: AppModel?, _ windows: Windows?) -> Bool {
        guard let app, app.phase == .ready, app.router.sheet == nil, app.router.confirm == nil, !(e.window?.firstResponder is NSText), e.window === windows?.main || e.window === windows?.mini else { return false }
        let mods = e.modifierFlags.intersection([.command, .option, .control, .shift]), player = app.player
        // По месту клавиши: в русской раскладке L — это «д»
        switch (e.keyCode, mods) {
        case (49, []): player.toggle()
        case (124, .shift): player.next()
        case (123, .shift): player.previous()
        case (37, []) where player.track != nil && !app.router.immersive: player.like()
        case (1, []) where player.track != nil && !player.now.wave.active: player.shuffle()
        case (15, []) where player.track != nil: player.loop()
        default: return false
        }
        return true
    }

    private func build(_ app: AppModel?, _ windows: Windows) {
        let ready: (Item) -> Void = { [weak app] in $0.isEnabled = app?.phase == .ready }
        let playing: (Item) -> Void = { [weak app] in $0.isEnabled = app?.phase == .ready && app?.player.track != nil }
        func go(_ f: @escaping (AppModel) -> Void) -> () -> Void { { [weak app, weak windows] in if let app { windows?.showMain(); f(app) } } }
        func play(_ f: @escaping (Player) -> Void) -> () -> Void { { [weak app] in if let app { f(app.player) } } }
        func tab(_ title: String, _ n: String, _ tab: Tab) -> Item { Item(title, n, refresh: ready, go { $0.router.player = false; $0.router.paths[tab] = []; $0.router.tab = tab }) }

        let services = NSMenu()
        NSApp.servicesMenu = services
        let servicesItem = NSMenuItem(title: t("mac.services"), action: nil, keyEquivalent: "")
        servicesItem.submenu = services
        let windowMenu = submenu(t("mac.window"), [
            system(t("window.minimize"), #selector(NSWindow.performMiniaturize), "m"), system(t("mac.zoom"), #selector(NSWindow.performZoom)), .separator(),
            Item(t("mac.show"), "0") { [weak windows] in windows?.show() },
            Item(t("mac.mini"), "m", [.command, .shift], refresh: { [weak windows, weak app] in $0.title = t(windows?.miniOpen == true ? "mac.miniClose" : "mac.mini"); $0.isEnabled = app?.phase == .ready }) { [weak windows] in windows?.toggleMini() },
        ])
        let menu = NSMenu()
        menu.items = [
            submenu("DalyWave", [
                system(t("mac.about"), #selector(NSApplication.orderFrontStandardAboutPanel(_:))), .separator(),
                Item(t("mac.settings"), ",", refresh: ready, go { $0.router.go(.settings) }), .separator(), servicesItem, .separator(),
                system(t("mac.hide"), #selector(NSApplication.hide), "h"), system(t("mac.hideOthers"), #selector(NSApplication.hideOtherApplications), "h", [.command, .option]), system(t("mac.showAll"), #selector(NSApplication.unhideAllApplications)), .separator(),
                system(t("mac.quit"), #selector(NSApplication.terminate), "q"),
            ]),
            submenu(t("mac.file"), [
                Item(t("nav.newPlaylist"), "n", refresh: ready, go { $0.router.closePlayer(); $0.router.sheet = .newPlaylist }),
                Item(t("folder.new"), "n", [.command, .shift], refresh: ready, go { $0.router.closePlayer(); $0.router.sheet = .newFolder }), .separator(),
                system(t("window.close"), #selector(NSWindow.performClose), "w"),
            ]),
            submenu(t("mac.edit"), [
                system(t("mac.undo"), Selector(("undo:")), "z"), system(t("mac.redo"), Selector(("redo:")), "z", [.command, .shift]), .separator(),
                system(t("mac.cut"), #selector(NSText.cut), "x"), system(t("mac.copy"), #selector(NSText.copy(_:)), "c"), system(t("mac.paste"), #selector(NSText.paste), "v"), system(t("mac.selectAll"), #selector(NSText.selectAll), "a"), .separator(),
                Item(t("mac.find"), "f", refresh: ready, go { $0.router.focusSearch += 1 }),
                hidden(Item("", "k", refresh: ready, go { $0.router.focusSearch += 1 })),
            ]),
            submenu(t("mac.view"), [
                tab(t("nav.home"), "1", .home), tab(t("nav.library"), "2", .library), tab(t("friends.title"), "3", .friends), .separator(),
                Item(t("nav.back"), "[", refresh: { [weak app] in $0.isEnabled = app?.router.trail.canBack == true }, go { $0.router.player = false; $0.router.trail.back($0.router) }),
                Item(t("nav.forward"), "]", refresh: { [weak app] in $0.isEnabled = app?.router.trail.canForward == true }, go { $0.router.player = false; $0.router.trail.forward($0.router) }), .separator(),
                Item(t("player.expand"), "\r", refresh: playing, go { $0.router.player.toggle() }),
                Item(t("player.lyrics"), "l", [.command, .option], refresh: playing, go { ($0.router.pane, $0.router.player) = (.lyrics, true) }),
                Item(t("player.queue"), "u", [.command, .option], refresh: playing, go { ($0.router.pane, $0.router.player) = (.queue, true) }), .separator(),
                Item(t("mac.sidebar"), "b", [.command, .option], refresh: { [weak app] in $0.isEnabled = app?.phase == .ready; $0.state = WindowState.shared.sidebar ? .on : .off }) { WindowState.shared.sidebar.toggle() },
                system(t("mac.fullScreen"), #selector(NSWindow.toggleFullScreen), "f", [.command, .control]),
            ]),
            submenu(t("mac.playback"), [
                Item(t("common.play"), refresh: { [weak app] in $0.title = t(app?.player.isPlaying == true ? "common.pause" : "common.play"); $0.isEnabled = app?.phase == .ready }) { [weak app] in app?.playPause() },
                Item(t("mac.next"), key(NSRightArrowFunctionKey), refresh: playing, play { $0.next() }), Item(t("mac.previous"), key(NSLeftArrowFunctionKey), refresh: playing, play { $0.previous() }), .separator(),
                Item(t("mac.louder"), key(NSUpArrowFunctionKey), .command, play { $0.volume(min(1, $0.now.volume + 0.1)) }), Item(t("mac.quieter"), key(NSDownArrowFunctionKey), .command, play { $0.volume(max(0, $0.now.volume - 0.1)) }), .separator(),
                Item(t("common.shuffle"), refresh: { [weak app] in $0.state = app?.player.now.shuffle == .off ? .off : .on; $0.isEnabled = app?.player.track != nil && app?.player.now.wave.active == false }, play { $0.shuffle() }),
                Item(t("player.repeatAll"), refresh: { [weak app] in let r = app?.player.now.repeat ?? .off; $0.title = t(r == .one ? "player.repeatOne" : "player.repeatAll"); $0.state = r == .off ? .off : .on; playing($0) }, play { $0.loop() }), .separator(),
                Item(t("player.like"), refresh: { [weak app] in let on = app?.player.track.map { app!.library.isLiked($0) } ?? false; $0.title = t(on ? "player.unlike" : "player.like"); playing($0) }, play { $0.like() }),
                Item(t("mac.recognize"), refresh: { [weak app] in $0.isEnabled = app?.phase == .ready && app?.canRecognize == true }, go { $0.recognize() }), .separator(),
                Item(t("jam.title"), refresh: ready, go { $0.router.sheet = .jam }), Item(t("party.title"), refresh: ready, go { $0.router.openParty() }),
            ]),
            windowMenu,
        ]
        NSApp.mainMenu = menu
        NSApp.windowsMenu = windowMenu.submenu
    }
    private func hidden(_ i: Item) -> Item { i.isHidden = true; i.allowsKeyEquivalentWhenHidden = true; return i }
}

extension AppModel {
    func recognize() { recognizer.stop(); router.closePlayer(); router.sheet = .recognize }
}

/// Значок в строке меню: что играет, кнопки плеера, загрузчик, мини-плеер, выход.
@MainActor
final class Tray: NSObject, NSMenuDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private unowned let app: AppModel
    private unowned let windows: Windows

    init(_ app: AppModel, _ windows: Windows) {
        (self.app, self.windows) = (app, windows)
        super.init()
        let icon = NSImage(named: "tray-template")
        icon?.size = NSSize(width: 26, height: 18)
        icon?.isTemplate = true
        item.button?.image = icon
        item.button?.setAccessibilityLabel("DalyWave")
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
    }

    #if DEBUG
    func open() { item.button?.performClick(nil) }
    #endif

    func menuNeedsUpdate(_ menu: NSMenu) {
        let player = app.player, ready = app.phase == .ready, x = player.track
        func on(_ v: Bool) -> (Item) -> Void { { $0.isEnabled = v } }
        let now = NSMenuItem(title: x.map { "\($0.fullTitle) — \($0.artistLine)" } ?? t("pages.mini.nothing"), action: nil, keyEquivalent: "")
        now.isEnabled = false
        let computer = Computer.shared
        menu.items = (computer.updateReady ? [Item(t("mac.updateReady")) { computer.install() }, .separator()] : []) + [
            now, .separator(),
            Item(t(player.isPlaying ? "common.pause" : "common.play"), refresh: on(ready)) { [app] in app.playPause() },
            Item(t("mac.next"), refresh: on(x != nil)) { player.next() }, Item(t("mac.previous"), refresh: on(x != nil)) { player.previous() }, .separator(),
            Item(t("mac.show")) { [windows] in windows.miniOpen ? windows.closeMini() : windows.showMain() },
            Item(t(windows.miniOpen ? "mac.miniClose" : "mac.mini"), refresh: on(ready)) { [windows] in windows.toggleMini() },
            Item(t("mac.recognize"), refresh: on(ready && app.canRecognize)) { [app, windows] in windows.showMain(); app.recognize() }, .separator(),
        ] + downloader() + [
            Item(t("mac.quit")) { NSApp.terminate(nil) },
        ]
    }

    /// Загрузчик виден, только когда включён: состояние и пауза.
    private func downloader() -> [NSMenuItem] {
        let c = Computer.shared, d = c.downloader, key = "components.shell.DownloaderSettings."
        guard d["enabled"].bool == true else { return [] }
        let state = NSMenuItem(title: c.downloaderLine, action: nil, keyEquivalent: "")
        state.isEnabled = false
        var items = [state]
        if d["canPause"].bool == true { items.append(Item(t(key + (d["paused"].bool == true ? "resume" : "pause"))) { c.call("downloader.setPaused", ["paused": .bool(d["paused"].bool != true)], into: \.downloader, failed: key + "failed") }) }
        items.append(Item(t(key + "log")) { c.call("downloader.openLog", failed: key + "failed") })
        return [submenu(t("components.shell.DownloaderIndicator.titleMac"), items), .separator()]
    }
}
