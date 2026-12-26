import Foundation
import Observation

/// Медиатека: списки, сердца и загрузки. Свежие правки важнее того, что прислал сервер.
@MainActor @Observable
final class Library {
    enum Kind: String { case track, album, artist, playlist, liked }

    private(set) var playlists = PlaylistList()
    private(set) var loaded = false
    private(set) var likedCount: Int?
    private var marks: [String: Bool] = [:]
    private var status: [String: AudioStatus] = [:]
    private(set) var downloads: [String: TrackDownload] = [:]
    var offline = OfflineStatus()
    /// Меняется, когда медиатеку поменяли: экраны перечитывают себя.
    private(set) var version = 0

    @ObservationIgnored private var reload: Task<Void, Never>?
    private let core: Core
    /// Полный адрес картинки сервера.
    @ObservationIgnored var url: ((String) -> URL?)?
    init(core: Core) { self.core = core }

    func load() async {
        async let lists = try? core.get("/api/playlists", as: PlaylistList.self)
        async let settings = try? core.get("/api/settings", as: UserSettings.self)
        async let summary = try? core.get("/api/library", as: JSON.self)
        // Ход загрузок ядро присылает само, а что уже скачано — только по вопросу
        async let saved: [TrackDownload]? = try? core.call("offline.downloads")
        if let p = await lists { playlists = p; loaded = true }
        sort = await settings?.playlistSort ?? sort
        likedCount = await summary?["counts"]["likedTracks"].int ?? likedCount
        for d in await saved ?? [] where downloads[d.trackId] == nil { downloads[d.trackId] = d }
    }

    func reset() {
        reload?.cancel()
        (playlists, loaded, likedCount, marks, status, downloads) = (PlaylistList(), false, nil, [:], [:], [:])
        version += 1
    }

    /// Несколько событий подряд — одно перечитывание.
    func reloadSoon() {
        reload?.cancel()
        reload = Task {
            try? await Task.sleep(for: .milliseconds(400))
            guard !Task.isCancelled else { return }
            await load()
            marks = [:]
            version += 1
        }
    }

    func event(_ name: String, _ data: Data) -> Bool {
        let json = { try? JSONDecoder().decode(JSON.self, from: data) }
        switch name {
        case "library.mark":
            guard let j = json(), let kind = j["kind"].string, let id = j["id"].string, let on = j["on"].bool else { return true }
            marks["\(kind):\(id)"] = on
        case "track.status":
            guard let j = json(), let id = j["trackId"].string, let s = j["audioStatus"].string else { return true }
            status[id] = AudioStatus(rawValue: s) ?? .unknown
        case "offline.state": if let s = try? JSONDecoder().decode(OfflineStatus.self, from: data) { offline = s }
        case "offline.progress":
            guard let d = try? JSONDecoder().decode(TrackDownload.self, from: data) else { return true }
            downloads[d.trackId] = d
            if d.state == "ready" { Task { await keepCover(d.trackId) } }
        case "offline.synced": reloadSoon()
        default: return false
        }
        return true
    }

    /// Скачан трек — рядом и его обложка: без сети список и плеер не пустые.
    private func keepCover(_ id: String) async {
        guard let t = try? await core.get("/api/tracks/\(id)", as: Track.self), let path = t.album?.image?.medium, let url = url?(path) else { return }
        await Images.shared.keep(url)
    }

    func isOn(_ kind: Kind, _ id: String, _ was: Bool) -> Bool { marks["\(kind.rawValue):\(id)"] ?? was }
    func isLiked(_ t: Track) -> Bool { isOn(.track, t.id, t.liked) }
    func status(_ t: Track) -> AudioStatus { status[t.id] ?? t.audioStatus }

    func mark(_ kind: Kind, _ id: String, title: String, _ on: Bool) {
        marks["\(kind.rawValue):\(id)"] = on
        core.send("library.mark", ["kind": .string(kind.rawValue), "id": .string(id), "title": .string(title), "on": .bool(on)])
    }

    // MARK: загрузки

    func pin(_ kind: Kind, _ id: String) -> OfflineStatus.Pin? { offline.pins.first { $0.kind == kind.rawValue && (kind == .liked || $0.refId == id) } }
    func pin(_ kind: Kind, _ id: String, _ on: Bool) {
        core.send("offline.pin", ["kind": .string(kind.rawValue), "id": kind == .liked ? .null : .string(id), "on": .bool(on)])
    }
    func setOffline(_ patch: JSON) { core.send("offline.settings", patch) }

    // MARK: плейлисты

    private(set) var sort = PlaylistSort.recent
    func setSort(_ v: PlaylistSort) {
        sort = v
        Task { try? await core.run("PATCH", "/api/settings", ["playlistSort": .string(v.rawValue)]); await load() }
    }

    /// Свёрнутое только что, пока сервер не ответил.
    private(set) var folded: [String: Bool] = [:]
    func fold(_ f: PlaylistFolder, _ on: Bool) {
        folded[f.id] = on
        Task { try? await core.run("PATCH", "/api/playlist-folders/\(f.id)", ["collapsed": .bool(on)]) }
    }

    /// Папки и плейлисты одной лентой — в порядке, который выбрал человек; закреплённые первыми.
    enum Node: Identifiable, Hashable {
        case folder(PlaylistFolder), list(PlaylistSummary)
        var id: String { switch self { case .folder(let f): f.id; case .list(let p): p.id } }
    }
    var tree: [Node] {
        let folders = playlists.folders ?? [], known = Set(folders.map(\.id))
        let loose = playlists.items.filter { $0.folderId.map(known.contains) != true }
        return (folders.map(Node.folder) + loose.map(Node.list)).sorted { before(key($0), key($1)) }
    }
    func inside(_ folder: String) -> [PlaylistSummary] {
        playlists.items.filter { $0.folderId == folder }.sorted { before(key(.list($0)), key(.list($1))) }
    }
    private struct Key { var pinned: Bool; var title: String; var position: Double; var recent: String }
    private func recent(_ p: PlaylistSummary) -> String { max(p.playedAt ?? "", p.updatedAt) }
    private func key(_ n: Node) -> Key {
        switch n {
        case .list(let p): Key(pinned: p.pinned, title: p.name, position: p.position ?? 0, recent: recent(p))
        case .folder(let f): Key(pinned: false, title: f.title, position: f.position, recent: playlists.items.filter { $0.folderId == f.id }.map(recent).max().map { max($0, f.updatedAt) } ?? f.updatedAt)
        }
    }
    private func before(_ a: Key, _ b: Key) -> Bool {
        if a.pinned != b.pinned { return a.pinned }
        return switch sort {
        case .title: a.title.localizedStandardCompare(b.title) == .orderedAscending
        case .custom: a.position < b.position
        default: a.recent > b.recent
        }
    }
    /// Перенести в папку, из папки или на место перед соседом (`next`) в «Своём порядке».
    func move(_ id: String, folder: String? = nil, before next: Node? = nil) async throws {
        let isFolder = playlists.folders?.contains { $0.id == id } == true
        var body: [String: JSON] = isFolder ? [:] : ["folderId": JSON(folder)]
        if let next, sort == .custom {
            let level = (folder.map { inside($0).map(Node.list) } ?? tree).filter { $0.id != id }.sorted { key($0).position < key($1).position }
            if let i = level.firstIndex(where: { $0.id == next.id }), i > 0 { body["afterId"] = .string(level[i - 1].id) } else { body["atStart"] = true }
        }
        try await core.run("POST", "/api/\(isFolder ? "playlist-folders" : "playlists")/\(id)/move", .object(body))
        await load()
    }

    /// Плейлисты, куда можно добавлять.
    var editable: [PlaylistSummary] { playlists.items.filter { $0.kind == .user && $0.access != .viewer } }

    func create(_ title: String) async throws -> PlaylistSummary {
        let d: PlaylistDetail = try await core.api("POST", "/api/playlists", ["title": .string(title)])
        await load()
        return d.playlist
    }
    func add(_ tracks: [Track], to playlist: PlaylistSummary) async throws {
        try await core.run("POST", "/api/playlists/\(playlist.id)/items", ["trackIds": .array(tracks.map { .string($0.id) })])
        reloadSoon()
    }
}

// Состояние офлайна, как его присылает ядро (crates/client/app/src/offline.rs).

struct OfflineStatus: Codable, Hashable, Sendable {
    struct Settings: Codable, Hashable, Sendable { var limitBytes = 0; var wifiOnly = true; var reserveEnabled = false; var forceOffline = false }
    struct Usage: Codable, Hashable, Sendable { var pinnedBytes = 0; var reserveBytes = 0; var cacheBytes = 0; var totalBytes = 0; var files = 0 }
    struct Downloads: Codable, Hashable, Sendable { var active = 0; var queued = 0; var failed = 0; var overLimit = 0; var waitingForWifi = false }
    struct Pin: Codable, Hashable, Sendable { var kind = ""; var refId: String?; var tracksTotal = 0; var tracksReady = 0; var bytes = 0 }
    struct Reserve: Codable, Hashable, Sendable { var tracks = 0; var ready = 0; var builtAt: String? }
    var online = true
    var network = "unknown"
    var synced = false
    var syncedAt: String?
    var syncing = false
    var settings = Settings()
    var usage = Usage()
    var downloads = Downloads()
    var pins: [Pin] = []
    var reserve = Reserve()
}

struct TrackDownload: Codable, Hashable, Sendable { var trackId: String; var state: String; var received: Int; var total: Int }
