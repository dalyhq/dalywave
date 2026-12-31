#if DEBUG
import Foundation

/// Только в отладочной сборке: скрипт пишет в файл `DW_DRIVE`, какой экран открыть, — для снимков.
/// Строка: путь (`/album/…`), `player`, `lyrics`, `queue`, `sheet <имя>`, `find <что>`, `call <имя> <json>`.
@MainActor
enum Drive {
    static func start(_ app: AppModel) {
        guard let path = ProcessInfo.processInfo.environment["DW_DRIVE"] else { return }
        try? FileManager.default.removeItem(atPath: path)
        Task {
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(150))
                guard let text = try? String(contentsOfFile: path, encoding: .utf8) else { continue }
                try? FileManager.default.removeItem(atPath: path)
                for line in text.split(separator: "\n") { run(String(line), app) }
            }
        }
    }

    private static func run(_ line: String, _ app: AppModel) {
        let words = line.split(separator: " ", maxSplits: 1).map(String.init), rest = words.count > 1 ? words[1] : ""
        switch words[0] {
        case "player", "lyrics", "queue":
            app.router.sheet = nil
            app.router.pane = words[0] == "lyrics" ? .lyrics : words[0] == "queue" ? .queue : .cover
            app.router.player = true
        case "find": (app.router.tab, app.router.query, app.router.player) = (.search, rest, false)
        case "sheet":
            let sheets: [String: Sheet] = ["devices": .devices, "wave": .waveSettings, "playlist": .newPlaylist, "invite": .invite, "jam": .jam, "sleep": .sleep, "recognize": .recognize, "tv": .tv(""), "problem": .problem]
            app.router.sheet = rest == "add" ? app.player.track.map { .addToPlaylist([$0]) } : rest == "why" ? app.player.track.map { .why($0) } : rest == "story" ? app.player.track.map { .story($0) } : rest == "report" ? app.player.track.map { .report($0) } : rest == "credits" ? app.player.track.map { .credits($0) } : sheets[rest]
        case "settings": let pages: [String: SettingsPage] = ["signIn": .signIn, "privacy": .privacy, "playback": .playback, "equalizer": .equalizer, "quality": .quality, "downloads": .downloads, "wave": .wave, "appearance": .appearance, "notifications": .notifications, "library": .library, "about": .about, "computer": .computer]; if let p = pages[rest] { app.router.paths = [:]; app.router.go(.settingsPage(p)) }
        case "mac": app.onHostEvent?("drive", Data(rest.utf8))
        case "slide": NotificationCenter.default.post(name: .init("dw.slide"), object: Int(rest))
        case "found": app.recognizer.show(Recognition(artist: "Paper Lanterns", id: "1", title: "Slow Morning", track: rest == "none" ? nil : app.player.track)); app.router.sheet = .recognize
        case "begin": Task { let url: String? = try? await app.core.call("auth.begin", ["redirect": "dalywave://auth", "demo": true]); print("begin", url ?? "-"); fflush(stdout) }
        case "url": URL(string: rest).map(app.open)
        case "state": print("state", app.phase, app.user == nil ? "без входа" : "вошёл", app.library.offline.usage.files, app.library.offline.settings.forceOffline, app.router.tab, app.router.player, app.router.pane, app.player.isPlaying, app.player.now.volume); fflush(stdout)
        case "link": app.router.sheet = .link(rest)
        case "call":
            let parts = rest.split(separator: " ", maxSplits: 1).map(String.init)
            app.core.send(parts[0], parts.count > 1 ? (try? JSONDecoder().decode(JSON.self, from: Data(parts[1].utf8))) ?? .null : .null)
        default: app.router.paths = [:]; app.router.open(path: words[0])
        }
    }
}
#endif
