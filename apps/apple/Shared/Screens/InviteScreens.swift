import SwiftUI

/// Ссылка в совместный плейлист: чей он и «Присоединиться».
struct JoinPlaylistScreen: View {
    var code: String
    @Environment(AppModel.self) private var app
    @State private var data = Remote<PlaylistInvite>()
    @State private var busy = false
    private let key = "pages.playlist.join._code."
    var body: some View {
        InvitePage(error: data.error, expired: key, retry: load) {
            if let d = data.value {
                PlaylistCover(playlist: d.playlist, size: 200)
                Text(t(key + "from", ["name": d.owner.name])).font(.onest(15)).foregroundStyle(Ink.text2)
                Text(d.playlist.name).font(.onest(28, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
                Text(d.playlist.line).font(.onest(15)).foregroundStyle(Ink.text3)
                if !d.joined { Text(t(key + "text")).font(.onest(16)).foregroundStyle(Ink.text2) }
                Button(t(key + (d.joined ? "open" : "join"))) { d.joined ? open(d.playlist.id) : join() }.buttonStyle(.solid).disabled(busy).padding(.top, 8)
            } else { Spinner() }
        }
        .task { await load() }
    }
    private func load() async { await data.load("/api/playlists/join/\(code)", app.core) }
    private func open(_ id: String) { app.router.back(); app.router.go(.playlist(id)) }
    private func join() {
        busy = true
        Task {
            do {
                let p: PlaylistSummary = try await app.core.api("POST", "/api/playlists/join/\(code)")
                await app.library.load()
                app.show(key + "joined", ["title": p.name], icon: "check")
                open(p.id)
            } catch { app.show("friends.failed", error: true) }
            busy = false
        }
    }
}

/// Ссылка «добавь меня в друзья».
struct AddFriendScreen: View {
    var code: String
    @Environment(AppModel.self) private var app
    @State private var data = Remote<PersonCard>()
    @State private var busy = false
    private let key = "pages.friends.add._code."
    var body: some View {
        InvitePage(error: data.error, expired: key, retry: load) {
            if let d = data.value {
                Avatar(name: d.person.name, url: d.person.avatarUrl, size: 112)
                Text(d.person.name).font(.onest(28, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
                Text(t(key + (d.relation == .me ? "mine" : d.relation == .friend ? "already" : "invites"))).font(.onest(16)).foregroundStyle(Ink.text2)
                if d.relation == .friend { Button(t(key + "open")) { app.router.back(); app.router.go(.friend(d.person.id)) }.buttonStyle(.soft).padding(.top, 8) }
                else if d.relation != .me { Button(t("friends.add"), action: add).buttonStyle(.solid).disabled(busy).padding(.top, 8) }
            } else { Spinner() }
        }
        .task { await load() }
    }
    private func load() async { await data.load("/api/friends/invite/\(code)", app.core) }
    private func add() {
        busy = true
        Task {
            do { let c: PersonCard = try await app.core.api("POST", "/api/friends/invite/\(code)"); app.router.back(); app.router.go(.friend(c.person.id)) }
            catch { app.show("friends.failed", error: true) }
            busy = false
        }
    }
}

private struct InvitePage<Content: View>: View {
    var error: CoreError?
    var expired: String
    var retry: () async -> Void
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            Group {
                if error?.code == "invite_expired" { EmptyState(symbol: "link", title: t(expired + "expired"), text: t(expired + "expiredText")) }
                else if let error { ErrorView(error: error) { await retry() } }
                else { VStack(spacing: 14) { content } }
            }
            .multilineTextAlignment(.center).frame(maxWidth: 420).frame(maxWidth: .infinity).padding(.horizontal, 28).padding(.top, 60)
        }
        .screenBar("")
    }
}

/// «Скоро выйдет» целиком.
struct UpcomingScreen: View {
    @Environment(AppModel.self) private var app
    @State private var data = Remote<UpcomingList>()
    var body: some View {
        ScrollView {
            if let items = data.value?.items {
                if items.isEmpty { EmptyState(symbol: "calendar", title: t("pages.library.soon")) }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 148, maximum: 200), spacing: 16, alignment: .top)], alignment: .leading, spacing: 24) { ForEach(items, id: \.album.id) { UpcomingCard(item: $0) } }.screenPadding().padding(.vertical, 12)
            } else if let e = data.error { ErrorView(error: e) { await data.load("/api/library/upcoming", app.core) } } else { Spinner() }
        }
        .screenBar(t("pages.library.soon")).task { await data.load("/api/library/upcoming", app.core) }
    }
}

/// Долгое нажатие на трек: пока меню открыто, звучит припев.
struct HookPreview: View {
    var track: Track
    @Environment(AppModel.self) private var app
    @State private var on = false
    var body: some View {
        HStack(spacing: 14) {
            Cover(image: track.album?.image, size: 72, radius: 12)
            VStack(alignment: .leading, spacing: 3) { Text(track.fullTitle).font(.onest(18, .semibold)).foregroundStyle(Ink.text1); Text(track.artistLine).font(.onest(14)).foregroundStyle(Ink.text3) }.lineLimit(1)
            Spacer(minLength: 0)
            if on { PlayingBars(playing: true, color: Ink.text1) }
        }
        .padding(16).frame(width: 340).background(Ink.sheetSolid)
        .task {
            guard app.player.track?.id != track.id || !app.player.isPlaying else { return }
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled else { return }
            on = await app.player.preview(track)
            if Task.isCancelled { app.player.stopPreview() }
        }
        .onDisappear { app.player.stopPreview() }
    }
}
extension View {
    func trackMenu(_ track: Track, app: AppModel) -> some View { contextMenu { TrackMenu(track: track) } preview: { HookPreview(track: track).environment(app) } }
}
