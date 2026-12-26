import SwiftUI

/// Меню трека: одно и то же в строке, в плеере и по долгому нажатию.
struct TrackMenu: View {
    var track: Track
    /// В плеере нет «играть следующим» и «в очередь».
    var inPlayer = false
    @Environment(AppModel.self) private var app
    @Environment(\.playerExtras) private var extras
    @Environment(\.takeOut) private var takeOut

    var body: some View {
        let liked = app.library.isLiked(track)
        if !inPlayer {
            Section {
                Button(t("track.playNext"), systemImage: "text.line.first.and.arrowtriangle.forward") { app.player.playNext(track) }
                Button(t("track.enqueue"), systemImage: "text.append") { app.player.enqueue([track], title: track.title) }
                if app.player.track?.id != track.id { Button(t("hook.listen"), systemImage: "ear") { app.hook.start(track, app) } }
            }
        }
        Section {
            Button(t(liked ? "player.unlike" : "player.like"), systemImage: liked ? "heart.slash" : "heart") { app.player.like(track) }
            Button(t("track.toPlaylist"), systemImage: "text.badge.plus") { app.router.sheet = .addToPlaylist([track]) }
            Button(t("track.radio"), systemImage: "dot.radiowaves.left.and.right") { app.player.startWave(seed: ["type": "track", "id": .string(track.id)], title: track.title) }
            if inPlayer {
                Button(t("jam.title"), systemImage: "person.2.wave.2") { app.router.sheet = .jam }
                Button(t("sound.sleep"), systemImage: "moon.zzz") { app.router.sheet = .sleep }
                extras
            }
            if let takeOut { Button(t("pl.removeFrom"), systemImage: "minus.circle", role: .destructive, action: takeOut.run) }
            let pinned = app.library.pin(.track, track.id) != nil
            Button(t(pinned ? "offline.remove" : "track.download"), systemImage: pinned ? "trash" : "arrow.down.circle") { app.library.pin(.track, track.id, !pinned) }
        }
        Section {
            if track.artists.count > 1 { Menu(t("track.goArtist"), systemImage: "person.2") { ForEach(track.artists, id: \.id) { a in Button(a.name) { app.router.go(.artist(a.id)) } } } }
            else if let a = track.artists.first { Button(t("track.goArtist"), systemImage: "person") { app.router.go(.artist(a.id)) } }
            if let a = track.album { Button(t("track.goAlbum"), systemImage: "square.stack") { app.router.go(.album(a.id)) } }
            Button(t("track.about"), systemImage: "info.circle") { app.router.sheet = .credits(track) }
            Button(t("track.why"), systemImage: "questionmark.circle") { app.router.sheet = .why(track) }
            Button(t("components.music.StoryShare.title"), systemImage: "video.badge.waveform") { app.router.sheet = .story(track) }
            if app.motion.hasClip(track) { Button(t("track.hideClip"), systemImage: "eye.slash") { app.motion.hide(track, app) } }
            if let url = app.url("/track/\(track.id)") { ShareLink(item: url) { Label(t("share.action"), systemImage: "square.and.arrow.up") } }
        }
        Section {
            Menu(t("track.block"), systemImage: "hand.raised.slash") {
                Button(track.title) { block("track", track.id, "track.blocked", ["title": track.title]) }
                ForEach(track.artists, id: \.id) { a in Button(a.name) { block("artist", a.id, "track.blockedArtist", ["name": a.name]) } }
            }
            Button(t("track.wrongRecording"), systemImage: "exclamationmark.bubble") { app.router.sheet = .report(track) }
        }
    }
    private func block(_ kind: String, _ id: String, _ key: String, _ args: [String: String]) {
        let path = "/api/library/blocked/\(kind)/\(id)"
        Task {
            do { try await app.core.run("PUT", path); app.show(key, args, icon: "check") { Task { try? await app.core.run("DELETE", path) } } }
            catch { app.show("track.blockFailed", error: true) }
        }
    }
}

struct AlbumMenu: View {
    var album: AlbumSummary
    @Environment(AppModel.self) private var app
    var body: some View {
        let saved = app.library.isOn(.album, album.id, album.saved)
        PlayMenu(source: PlayFrom(type: .album, id: album.id, title: album.title))
        Button(t(saved ? "pages.album._id.unsave" : "pages.album._id.save"), systemImage: saved ? "minus.circle" : "plus.circle") {
            app.library.mark(.album, album.id, title: album.title, !saved)
        }
        let pinned = app.library.pin(.album, album.id) != nil
        Button(t(pinned ? "offline.remove" : "offline.downloadAll"), systemImage: pinned ? "trash" : "arrow.down.circle") { app.library.pin(.album, album.id, !pinned) }
        Button(t("pages.album._id.toArtist"), systemImage: "person") { app.router.go(.artist(album.artist.id)) }
        if let url = app.url("/album/\(album.id)") { ShareLink(item: url) { Label(t("share.action"), systemImage: "square.and.arrow.up") } }
    }
}

extension EnvironmentValues {
    /// Убрать этот трек из открытого плейлиста — если он свой.
    @Entry var takeOut: TakeOut? = nil
}
struct TakeOut: Equatable {
    var item: String
    var run: () -> Void
    static func == (a: Self, b: Self) -> Bool { a.item == b.item }
}

/// «Слушать» и «Перемешать» прямо с карточки, не открывая страницу.
struct PlayMenu: View {
    var source: PlayFrom
    @Environment(AppModel.self) private var app
    var body: some View {
        Button(t("common.play"), systemImage: "play") { play(false) }
        Button(t("common.shuffle"), systemImage: "shuffle") { play(true) }
    }
    private func play(_ shuffle: Bool) {
        guard let id = source.id else { return }
        Task {
            do {
                let tracks: [Track] = switch source.type {
                case .album: try await app.core.get("/api/albums/\(id)", as: AlbumDetail.self).tracks
                case .artist: try await app.core.get("/api/artists/\(id)", as: ArtistDetail.self).topTracks
                default: try await app.core.get("/api/playlists/\(id)", as: PlaylistDetail.self).items.map(\.track)
                }
                app.player.play(tracks, from: source, shuffle: shuffle)
            } catch { app.show("pl.failed", error: true) }
        }
    }
}
struct ArtistMenu: View {
    var artist: ArtistSummary
    @Environment(AppModel.self) private var app
    var body: some View {
        PlayMenu(source: PlayFrom(type: .artist, id: artist.id, title: artist.name))
        Button(t("track.radio"), systemImage: "dot.radiowaves.left.and.right") { app.player.startWave(seed: ["type": "artist", "id": .string(artist.id)], title: artist.name) }
        if let url = app.url("/artist/\(artist.id)") { ShareLink(item: url) { Label(t("share.action"), systemImage: "square.and.arrow.up") } }
    }
}
