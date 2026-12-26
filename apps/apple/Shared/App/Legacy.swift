import Foundation
import SQLite3

/// Настройки прежнего приложения: оно держало их в localStorage своего WebView. Читаются один раз, при первом
/// запуске нового приложения; громкость, волну и очередь прослушиваний разбирает ядро, вид — `Prefs`.
@MainActor
enum Legacy {
    private static let key = "legacy.read"

    static func read() -> JSON? {
        guard !UserDefaults.standard.bool(forKey: key) else { return nil }
        UserDefaults.standard.set(true, forKey: key)
        let library = URL.libraryDirectory.appending(path: "WebKit")
        var roots = [library.appending(path: "WebsiteData"), library.appending(path: "\(Bundle.main.bundleIdentifier ?? "")/WebsiteData")]
        #if DEBUG
        if let dir = ProcessInfo.processInfo.environment["DW_LEGACY_DIR"] { roots = [URL(filePath: dir)] }
        #endif
        let items = roots.lazy.compactMap(storage).first(where: { $0["dw.connect.device"] != nil || $0["dw.volume"] != nil })
        guard let items else { return nil }
        adopt(items)
        return .object(items.mapValues(JSON.string))
    }

    /// Вид и недавние запросы живут в самом приложении.
    private static func adopt(_ items: [String: String]) {
        func json(_ k: String) -> JSON { items[k].flatMap { try? JSONDecoder().decode(JSON.self, from: Data($0.utf8)) } ?? .null }
        let old = json("dw.prefs"), prefs = Prefs.shared
        if let v = old["theme"].string.flatMap(Prefs.Theme.init) { prefs.theme = v }
        if let v = old["scrubber"].string.flatMap(Prefs.ScrubberKind.init) { prefs.scrubber = v }
        if let v = old["clipStyle"].string.flatMap(Prefs.ClipStyle.init) { prefs.clip = v }
        if let v = old["motion"].bool { prefs.motion = v }
        if let v = old["motionWifiOnly"].bool { prefs.motionWifi = v }
        for q in json("dw.search.history").array.reversed() where q["kind"].string == "query" { if let s = q["title"].string { RecentSearches.shared.add(s) } }
    }

    private static func storage(_ root: URL) -> [String: String]? {
        guard let files = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil) else { return nil }
        for case let file as URL in files where file.lastPathComponent == "localstorage.sqlite3" {
            let found = rows(file)
            if !found.isEmpty { return found }
        }
        return nil
    }

    /// Читается копия вместе с журналом: файл прежнего приложения не меняется.
    private static func rows(_ file: URL) -> [String: String] {
        let fm = FileManager.default, dir = fm.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? fm.removeItem(at: dir) }
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        let copy = dir.appending(path: "storage.sqlite3")
        for tail in ["", "-wal"] { try? fm.copyItem(atPath: file.path(percentEncoded: false) + tail, toPath: copy.path(percentEncoded: false) + tail) }
        var db: OpaquePointer?, query: OpaquePointer?, out: [String: String] = [:]
        defer { sqlite3_finalize(query); sqlite3_close(db) }
        guard sqlite3_open(copy.path(percentEncoded: false), &db) == SQLITE_OK,
              sqlite3_prepare_v2(db, "SELECT key, value FROM ItemTable WHERE key LIKE 'dw.%'", -1, &query, nil) == SQLITE_OK else { return [:] }
        while sqlite3_step(query) == SQLITE_ROW {
            guard let k = sqlite3_column_text(query, 0), let v = sqlite3_column_blob(query, 1) else { continue }
            // WebKit хранит строки в UTF-16
            out[String(cString: k)] = String(data: Data(bytes: v, count: Int(sqlite3_column_bytes(query, 1))), encoding: .utf16LittleEndian)
        }
        return out
    }
}
