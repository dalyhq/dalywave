import Foundation

/// Команда извне экрана: Siri, «Команды», виджеты, фокусирование. JSON — общий с расширениями.
struct VoiceCommand: Codable, Sendable {
    var action: String
    var mood, activity, character, language: String?
    var kind, id, title, query: String?
    /// С какого трека альбома или плейлиста начать.
    var track: String?
    var shuffle: Bool?

    var wave: WaveSettings {
        WaveSettings(activity: activity.flatMap(WaveActivity.init) ?? .any, character: character.flatMap(WaveCharacter.init) ?? .mix, language: language.flatMap(WaveLanguage.init) ?? .any, mood: mood.flatMap(WaveMood.init) ?? .any)
    }
}

/// Плейлист, альбом, артист или трек, найденный по словам.
struct FoundMusic: Codable, Hashable, Sendable { var kind: String; var id: String; var title: String; var subtitle: String }

extension AppModel {
    /// Приложение могла только что запустить система: вход и связь поднимаются мгновение.
    func whenReady() async -> Bool {
        for _ in 0..<200 {
            switch phase {
            case .ready: return true
            case .starting: try? await Task.sleep(for: .milliseconds(50))
            default: return false
            }
        }
        return false
    }

    func perform(_ c: VoiceCommand) async throws {
        guard await whenReady() else { throw CoreError() }
        switch c.action {
        case "pause": player.pause()
        case "resume": if player.track == nil { player.startWave() } else { player.play() }
        case "next": player.next()
        case "previous": player.previous()
        case "like": if let x = player.track, !library.isLiked(x) { player.like(x) }
        case "wave": player.startWave([c.mood, c.activity, c.character, c.language].contains { $0 != nil } ? c.wave : nil)
        case "search":
            if let f = try await find(c.query ?? "", kind: c.kind).first { try await start(f.kind, f.id, f.title, c.shuffle ?? false) }
        case "play": try await start(c.kind ?? "", c.id ?? "", c.title, c.shuffle ?? false, at: c.track)
        default: break
        }
    }

    private func start(_ kind: String, _ id: String, _ title: String?, _ shuffle: Bool, at track: String? = nil) async throws {
        let tracks: [Track], name: String
        switch kind {
        case "album": let d: AlbumDetail = try await core.get("/api/albums/\(id)"); (tracks, name) = (d.tracks, d.album.title)
        case "artist": let d: ArtistDetail = try await core.get("/api/artists/\(id)"); (tracks, name) = (d.topTracks, d.artist.name)
        case "playlist": let d: PlaylistDetail = try await core.get("/api/playlists/\(id)"); (tracks, name) = (d.items.map(\.track), d.playlist.name)
        case "track": let x: Track = try await core.get("/api/tracks/\(id)"); (tracks, name) = ([x], x.title)
        case "liked": tracks = try await core.get("/api/library/tracks?limit=200", as: LikedTrackPage.self).items.map(\.track); name = t("pages.liked.title")
        default: return
        }
        player.play(tracks, from: PlayFrom(type: ContextType(rawValue: kind) ?? .library, id: kind == "track" ? nil : id, title: name), at: track.flatMap { id in tracks.firstIndex { $0.id == id } }, shuffle: shuffle ? true : nil)
    }

    /// Свои плейлисты, затем каталог; лучшее совпадение — первым.
    func find(_ query: String, kind: String? = nil) async throws -> [FoundMusic] {
        if kind == "liked" { return [FoundMusic(kind: "liked", id: "liked", title: t("pages.liked.title"), subtitle: "")] }
        let q = Self.plain(query)
        guard !q.isEmpty else { return [] }
        func close(_ title: String) -> Int { let x = Self.plain(title); return x == q ? 3 : x.isEmpty ? 0 : x.hasPrefix(q) || q.hasPrefix(x) ? 2 : x.contains(q) ? 1 : 0 }
        var out: [(Int, FoundMusic)] = []
        if kind == nil || kind == "playlist" {
            if !library.loaded { await library.load() }
            out += library.playlists.items.compactMap { p in let c = close(p.name); return c == 0 ? nil : (c + 1, FoundMusic(kind: "playlist", id: p.id, title: p.name, subtitle: "")) }
        }
        if kind != "playlist" {
            let r: SearchResults = try await core.get("/api/search?q=\(query.query)&limit=5")
            if kind == nil || kind == "artist" { out += r.artists.map { (close($0.name), FoundMusic(kind: "artist", id: $0.id, title: $0.name, subtitle: "")) } }
            if kind == nil || kind == "album" { out += r.albums.map { (close($0.title), FoundMusic(kind: "album", id: $0.id, title: $0.title, subtitle: $0.artist.name)) } }
            if kind == nil || kind == "track" { out += r.tracks.map { (close($0.title), FoundMusic(kind: "track", id: $0.id, title: $0.title, subtitle: $0.artistLine)) } }
        }
        return out.enumerated().sorted { ($0.element.0, -$0.offset) > ($1.element.0, -$1.offset) }.map(\.element.1)
    }

    /// Подсказки «Команд»: плейлисты, альбомы и артисты медиатеки.
    func suggestions() async -> [FoundMusic] {
        guard await whenReady() else { return [] }
        async let a = try? core.get("/api/library/albums?limit=50", as: SavedAlbumPage.self)
        async let r = try? core.get("/api/library/artists?limit=50", as: FollowedArtistPage.self)
        if !library.loaded { await library.load() }
        return library.playlists.items.map { FoundMusic(kind: "playlist", id: $0.id, title: $0.name, subtitle: "") }
            + (await a?.items ?? []).map { FoundMusic(kind: "album", id: $0.album.id, title: $0.album.title, subtitle: $0.album.artist.name) }
            + (await r?.items ?? []).map { FoundMusic(kind: "artist", id: $0.artist.id, title: $0.artist.name, subtitle: "") }
    }

    private static func plain(_ s: String) -> String { s.lowercased().replacing("ё", with: "е").split { !$0.isLetter && !$0.isNumber }.joined(separator: " ") }
}
