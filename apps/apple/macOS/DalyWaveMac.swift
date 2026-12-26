import AppKit
import MediaPlayer
import SwiftUI

@main @MainActor
enum Main {
    static func main() {
        let app = NSApplication.shared, delegate = AppDelegate()
        app.delegate = delegate
        withExtendedLifetime(delegate) { app.run() }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private(set) static var shared: AppDelegate!
    let host = MacHost()
    private(set) var app: Result<AppModel, any Error> = .failure(CoreError())
    private(set) var windows: Windows!
    private var media: NowPlayingCenter?
    private var tray: Tray?
    private var menu: MainMenu?
    var model: AppModel? { try? app.get() }

    func applicationWillFinishLaunching(_ n: Notification) {
        Self.shared = self
        // Вторая копия писала бы в ту же базу
        if let id = Bundle.main.bundleIdentifier, let other = NSRunningApplication.runningApplications(withBundleIdentifier: id).first(where: { $0 != .current }) {
            other.activate()
            exit(0)
        }
        NSWindow.allowsAutomaticWindowTabbing = false
        WaveRenderer.warm()
        app = Result { try AppModel(config: host.config(), host: host) }
        windows = Windows(app)
        if let model {
            host.attach(model)
            media = NowPlayingCenter(model)
            tray = Tray(model, windows)
            Notices.shared.start(model)
            Computer.shared.start(model)
        }
        menu = MainMenu(model, windows)
    }

    #if DEBUG
    /// Проверки без мыши: мини-плеер, меню в строке, полный экран.
    func drive(_ what: String) {
        switch what {
        case "mini": windows.toggleMini()
        case "tray": DispatchQueue.main.async { self.tray?.open() }
        case "full": windows.main.toggleFullScreen(nil)
        case let x where x.hasPrefix("key "):
            // «key cmd+opt+u» — нажатие проходит через меню, как настоящее
            let parts = x.dropFirst(4).split(separator: "+").map(String.init), names: [String: Int] = ["right": NSRightArrowFunctionKey, "left": NSLeftArrowFunctionKey, "up": NSUpArrowFunctionKey, "down": NSDownArrowFunctionKey]
            var mods = NSEvent.ModifierFlags()
            if parts.contains("cmd") { mods.insert(.command) }; if parts.contains("opt") { mods.insert(.option) }; if parts.contains("shift") { mods.insert(.shift) }
            let last = parts.last ?? "", char = names[last].map { String(UnicodeScalar($0)!) } ?? (last == "space" ? " " : last == "return" ? "\r" : last)
            let e = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: mods, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: windows.main.windowNumber, context: nil, characters: char, charactersIgnoringModifiers: char, isARepeat: false, keyCode: 0)
            print("key", x, e.map { NSApp.mainMenu?.performKeyEquivalent(with: $0) ?? false } ?? false); fflush(stdout)
        case "large": NSApp.windows.first { $0.isVisible && $0.styleMask.contains(.resizable) }?.setFrame(NSRect(x: 0, y: 0, width: 1720, height: 1060), display: true)
        case "small": NSApp.windows.first { $0.isVisible && $0.styleMask.contains(.resizable) }.map { $0.setFrame(NSRect(origin: $0.frame.origin, size: $0.minSize), display: true) }
        case "now":
            let c = MPNowPlayingInfoCenter.default(), i = c.nowPlayingInfo ?? [:]
            print("now", c.playbackState.rawValue, i[MPMediaItemPropertyTitle] ?? "-", i[MPMediaItemPropertyArtist] ?? "-", i[MPNowPlayingInfoPropertyElapsedPlaybackTime] ?? "-", i[MPMediaItemPropertyPlaybackDuration] ?? "-", i[MPMediaItemPropertyArtwork] == nil ? "без обложки" : "с обложкой"); fflush(stdout)
        case "quit": NSApp.terminate(nil)
        default: break
        }
    }
    #endif
    func applicationDidFinishLaunching(_ n: Notification) { windows.showMain() }
    func application(_ application: NSApplication, open urls: [URL]) {
        for u in urls { model?.open(u) }
        windows.showMain()
    }
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool { windows.show(); return false }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool { true }

    /// Выход не сразу: ядро досылает прослушанное, возвращает задание загрузчика и ставит готовое обновление.
    private var closed = false
    func quit(relaunch: Bool) {
        if relaunch {
            let path = Bundle.main.bundlePath, p = Process()
            p.executableURL = URL(filePath: "/bin/sh")
            p.arguments = ["-c", "while kill -0 \(ProcessInfo.processInfo.processIdentifier) 2>/dev/null; do sleep 0.2; done; open \"$0\"", path]
            try? p.run()
        }
        NSApp.terminate(nil)
    }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard !closed, let core = model?.core else { return .terminateNow }
        closed = true
        windows.hideAll()
        // Ответ — через цикл событий, а не главную очередь: когда выход начался из неё самой (перезапуск
        // после обновления), она занята до самого ответа.
        // Загрузчик с заданием закрывается не сразу: музыка не ждёт его. Сервер узнаёт о паузе — иначе место уехало бы вперёд
        let playing = model.map { $0.player.isPlaying && !$0.player.now.device.mirrored } ?? false
        if playing { model?.player.pause() }
        Thread.detachNewThread {
            if playing { Thread.sleep(forTimeInterval: 0.7) }
            core.close()
            RunLoop.main.perform(inModes: [.common, .modalPanel]) { MainActor.assumeIsolated { NSApp.reply(toApplicationShouldTerminate: true) } }
        }
        return .terminateLater
    }
}
