import CoreImage.CIFilterBuiltins
import SwiftUI

struct FriendsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var query = ""
    @State private var people: [FriendPerson] = []

    var body: some View {
        let list = app.friends.list
        let live = list.friends.filter { $0.activity?.now == true }
        let rest = list.friends.filter { $0.activity?.now != true }.sorted { $0.activity?.at ?? "" > $1.activity?.at ?? "" }
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ScreenHeader(title: t("friends.title")) {
                    // Без своего стиля: кнопку с ним система не ставит в столбец под часами
                    Button { app.router.sheet = .invite } label: { Image(systemName: "person.badge.plus") }.accessibilityLabel(t("pages.friends.index.invite"))
                }
                if app.privacy?.privateSession == true { PrivateNote() }
                ForEach(list.incoming, id: \.person.id) { r in
                    PersonLine(person: r.person, text: t("pages.friends.index.wants")) { AnswerButtons(id: r.person.id) }
                }
                SharedNote()
                if !live.isEmpty {
                    head(t("friends.activity"))
                    if width != .compact {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 20, alignment: .top), count: 3), alignment: .leading, spacing: 24) {
                            ForEach(live, id: \.person.id) { f in if let a = f.activity { LiveCard(friend: f, activity: a) } }
                        }
                        .screenPadding()
                    } else if let f = live.first, let a = f.activity { Featured(friend: f, activity: a).screenPadding().padding(.bottom, 10) }
                    if width == .compact { ForEach(live.dropFirst(), id: \.person.id) { ActivityLine(friend: $0) } }
                }
                if !rest.isEmpty {
                    head(t("pages.friends.recent"))
                    ForEach(rest, id: \.person.id) { ActivityLine(friend: $0) }
                }
                if let outside = list.outside.nonEmpty {
                    head(t("pages.friends.index.outside"))
                    ForEach(outside, id: \.person.id) { f in
                        PersonLine(person: f.person, text: f.relation == .incoming ? t("pages.friends.index.wants") : f.relation == .outgoing ? t("components.friends.PersonRow.sent") : nil) {
                            if f.relation == .incoming { AnswerButtons(id: f.person.id) }
                            else if f.relation == .outgoing { Button(t("common.cancel")) { app.act("DELETE", "/api/friends/requests/\(f.person.id)") }.buttonStyle(.soft) }
                        }
                        .contextMenu { Button(t("pages.friends.index.remove"), systemImage: "person.badge.minus", role: .destructive) { app.router.confirm = .removeFriend(f.person) } }
                    }
                }
                if list.friends.isEmpty, app.friends.loaded { EmptyState(symbol: "person.2", title: t("friends.empty"), text: t("pages.friends.index.emptyText")) { Button(t("pages.friends.index.invite")) { app.router.sheet = .invite }.buttonStyle(.soft) } }
                else if !app.friends.loaded { if let e = app.friends.error { ErrorView(error: e) { await app.friends.load() } } else { Spinner().frame(maxWidth: .infinity).padding(40) } }
                if !list.outgoing.isEmpty {
                    head(t("pages.friends.index.outgoing"))
                    ForEach(list.outgoing, id: \.person.id) { r in
                        PersonLine(person: r.person, text: t("components.friends.PersonRow.sent")) { Button(t("common.cancel")) { app.act("DELETE", "/api/friends/requests/\(r.person.id)") }.buttonStyle(.soft).accessibilityLabel(t("components.friends.PersonRow.cancel")) }
                    }
                }
            }
            .padding(.bottom, 24)
        }
        .background(Ink.ink1).hiddenBar().refreshable { await app.friends.load() }
        .task {
            // Живое приходит событиями; раз в минуту сверяем время «20 минут назад»
            while !Task.isCancelled { await app.friends.load(); try? await Task.sleep(for: .seconds(60)) }
        }
    }
    private func head(_ s: String) -> some View { SectionTitle(s).screenPadding().padding(.top, 26).padding(.bottom, 10) }
}

extension Array { var nonEmpty: Self? { isEmpty ? nil : self } }

private struct PersonLine<End: View>: View {
    var person: PersonRef
    var text: String?
    @ViewBuilder var end: End
    var body: some View {
        HStack(spacing: 12) {
            NavigationLink(value: Route.friend(person.id)) {
                HStack(spacing: 12) {
                    Avatar(name: person.name, url: person.avatarUrl, size: 40)
                    VStack(alignment: .leading, spacing: 2) { Text(person.name).font(.rowTitle).foregroundStyle(Ink.text1); if let text { Text(text).font(.caption2).foregroundStyle(Ink.text3) } }.lineLimit(1)
                    Spacer(minLength: 0)
                }
                .contentShape(.rect)
            }
            .buttonStyle(.quiet)
            end
        }
        .frame(minHeight: 62).screenPadding()
    }
}

private struct AnswerButtons: View {
    var id: String
    @Environment(AppModel.self) private var app
    var body: some View {
        Button(t("components.friends.PersonRow.accept")) { app.act("POST", "/api/friends/requests/\(id)/accept") }.buttonStyle(.soft)
        Button { app.act("POST", "/api/friends/requests/\(id)/decline") } label: { Image(systemName: "xmark").font(.system(size: 15, weight: .medium)).foregroundStyle(Ink.text1).frame(width: 36, height: 44) }.buttonStyle(.quiet).accessibilityLabel(t("components.friends.PersonRow.decline"))
    }
}

/// Кто слушает сейчас — карточкой, три в ряд (iPad и Mac).
private struct LiveCard: View {
    var friend: Friend
    var activity: FriendActivity
    @Environment(AppModel.self) private var app
    var body: some View {
        let x = activity.track
        VStack(alignment: .leading, spacing: 0) {
            Button { app.player.play([x], from: PlayFrom(type: .library, title: x.title)) } label: {
                Color.clear.aspectRatio(1.15, contentMode: .fit).overlay { Cover(image: x.album?.image, radius: 0).aspectRatio(1, contentMode: .fill) }.clipShape(.rect(cornerRadius: 12)).contentShape(.rect)
            }
            .accessibilityLabel(t("common.play"))
            NavigationLink(value: Route.friend(friend.person.id)) {
                HStack(spacing: 8) { Avatar(name: friend.person.name, url: friend.person.avatarUrl, size: 24); Text(friend.person.name).font(.onest(15, .medium)).lineLimit(1); Spacer(); PlayingBars(playing: true, color: Accent.of(app.player.now.wave.settings.mood)) }.contentShape(.rect)
            }
            .padding(.top, 12).padding(.bottom, 8)
            Text(x.fullTitle).font(.onest(18, .semibold)).lineLimit(1)
            Text(x.artistLine).font(.caption2).foregroundStyle(Ink.text3).lineLimit(1).padding(.top, 2)
            if let code = activity.jamCode { JamJoinButton(code: code).padding(.top, 12) }
        }
        .foregroundStyle(Ink.text1).buttonStyle(.quiet)
    }
}

/// Первый из тех, кто слушает сейчас, — крупно.
private struct Featured: View {
    var friend: Friend
    var activity: FriendActivity
    @Environment(AppModel.self) private var app
    var body: some View {
        HStack(alignment: .top, spacing: 16) {
            Button { app.player.play([activity.track], from: PlayFrom(type: .library, title: activity.track.title)) } label: { Cover(image: activity.track.album?.image, size: 112) }.buttonStyle(.quiet).accessibilityLabel(t("common.play"))
            VStack(alignment: .leading, spacing: 3) {
                NavigationLink(value: Route.friend(friend.person.id)) {
                    HStack(spacing: 8) { Avatar(name: friend.person.name, url: friend.person.avatarUrl, size: 24); Text(friend.person.name).font(.onest(15, .medium)); Spacer(); PlayingBars(playing: true, color: Accent.of(app.player.now.wave.settings.mood)) }
                }
                .padding(.bottom, 4)
                Text(activity.track.fullTitle).font(.onest(18, .semibold)).lineLimit(1)
                Text(activity.track.artistLine).font(.caption2).foregroundStyle(Ink.text3).lineLimit(1)
                if let code = activity.jamCode { JamJoinButton(code: code).padding(.top, 6) }
            }
            .foregroundStyle(Ink.text1).buttonStyle(.quiet)
        }
    }
}

/// К другу заходят гостем: его очередь, свои треки, «Слушать у себя».
struct JamJoinButton: View {
    var code: String
    @Environment(AppModel.self) private var app
    var body: some View {
        Button { app.router.go(.jam(code)) } label: { Label(t("friends.listenTogether"), systemImage: "headphones") }.buttonStyle(.soft)
    }
}

private struct ActivityLine: View {
    var friend: Friend
    @Environment(AppModel.self) private var app
    var body: some View {
        let a = friend.activity
        PersonLine(person: friend.person, text: a.map { "\($0.track.title) — \($0.track.artistLine)" } ?? t("components.friends.ActivityRow.nothing")) {
            if let a {
                if a.now {
                    PlayingBars(playing: true, color: Accent.of(app.player.now.wave.settings.mood))
                    Button { app.player.play([a.track], from: PlayFrom(type: .library, title: a.track.title)) } label: { Cover(image: a.track.album?.image, size: 40, radius: 8) }.buttonStyle(.quiet).accessibilityLabel(t("common.play"))
                } else { Text(Format.ago(a.at)).font(.caption2).foregroundStyle(Ink.text3) }
            }
        }
        .contextMenu {
            if let code = a?.jamCode { JamJoinButton(code: code) }
            Button(t("pages.friends.index.open"), systemImage: "person") { app.router.go(.friend(friend.person.id)) }
            Button(t("pages.friends.index.remove"), systemImage: "person.badge.minus", role: .destructive) { app.router.confirm = .removeFriend(friend.person) }
        }
    }
}

/// Общий список daly.rest: предложить подключить или сказать, что он молчит.
private struct SharedNote: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openSignIn) private var signIn
    var body: some View {
        let s = app.friends.list.shared
        if let p = s.provider {
            switch s.state {
            case .login:
                HStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 3) { Text(t("pages.friends.index.connectTitle", ["provider": p.title])).font(.rowTitle).foregroundStyle(Ink.text1); Text(t("pages.friends.index.connectText")).font(.caption2).foregroundStyle(Ink.text3) }
                    Spacer(minLength: 0)
                    Button(t("pages.friends.index.connect")) { Task { await app.connect(provider: p.id, purpose: "friends") { try await signIn.run($0) } } }.buttonStyle(.soft)
                }
                .padding(.vertical, 12).screenPadding()
            case .down: Text(t("pages.friends.index.sharedDown", ["provider": p.title])).font(.caption2).foregroundStyle(Ink.text3).padding(.vertical, 10).screenPadding()
            default: EmptyView()
            }
        }
    }
}

struct FriendScreen: View {
    let id: String
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        RemoteView(path: "/api/friends/\(id)", version: app.friends.version) { (p: FriendProfile, _) in
            ScrollView {
                LazyVStack(spacing: 28) {
                    VStack(spacing: 12) {
                        Avatar(name: p.person.name, url: p.person.avatarUrl, size: 112)
                        Text(p.person.name).font(.onest(28, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
                        if let m = p.tasteMatch { Text("\(t("pages.friends._id.match")) · \(m.percent)%").font(.onest(15)).foregroundStyle(Ink.text2) }
                        action(p)
                    }
                    .padding(.top, 8).screenPadding()
                    if p.relation == .friend {
                        if let a = p.activity {
                            VStack(alignment: .leading, spacing: 6) {
                                SectionTitle(a.now ? t("pages.friends._id.nowPlaying") : t("pages.friends._id.lastPlayed", ["when": Format.ago(a.at)])).screenPadding()
                                TrackLines(tracks: [a.track], source: PlayFrom(type: .library, title: a.track.title))
                            }
                        } else { EmptyState(symbol: "moon.zzz", title: t("pages.friends._id.quietTitle"), text: t("pages.friends._id.quietText")) }
                        artists("pages.friends._id.common", p.commonArtists)
                        artists("pages.friends._id.top", p.topArtists.map(\.artist))
                        if !p.playlists.isEmpty { ShelfRow(title: t("pages.friends._id.playlists")) { ForEach(p.playlists, id: \.id) { PlaylistCard(playlist: $0, size: width == .compact ? 148 : 164) } } }
                    } else if p.relation != .me { EmptyState(symbol: "lock", title: t("pages.friends._id.closedTitle"), text: t("pages.friends._id.closedText")) }
                }
                .padding(.bottom, 24)
            }
        }
        .screenBar(t("pages.friends._id.person"))
    }
    @ViewBuilder private func artists(_ key: String, _ items: [ArtistSummary]) -> some View {
        if !items.isEmpty { ShelfRow(title: t(key)) { ForEach(items, id: \.id) { ArtistCard(artist: $0, size: width == .compact ? 120 : 148) } } }
    }
    @ViewBuilder private func action(_ p: FriendProfile) -> some View {
        switch p.relation {
        case .none: Button(t("friends.add")) { app.act("POST", "/api/friends/requests", ["userId": .string(p.person.id)], done: "friends.sent") }.buttonStyle(.soft)
        case .outgoing: Button(t("components.friends.PersonRow.cancel")) { app.act("DELETE", "/api/friends/requests/\(p.person.id)") }.buttonStyle(.soft)
        case .incoming: HStack { AnswerButtons(id: p.person.id) }
        case .friend:
            HStack(spacing: 10) {
                if let code = p.activity?.jamCode { JamJoinButton(code: code) }
                Menu(t("pages.friends._id.friend")) { Button(t("pages.friends._id.remove"), systemImage: "person.badge.minus", role: .destructive) { app.router.confirm = .removeFriend(p.person) } }.menuStyle(.button).buttonStyle(.soft)
            }
        default: EmptyView()
        }
    }
}

/// Позвать в друзья: поиск по имени, QR и ссылка.
struct InviteSheet: View {
    @Environment(AppModel.self) private var app
    @State private var query = ""
    @State private var people: [FriendPerson] = []
    @State private var link: URL?
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text(t("friends.add")).font(.section).foregroundStyle(Ink.text1)
                SearchLine(text: $query, prompt: t("pages.friends.index.search"))
                if query.isEmpty, let link {
                    VStack(spacing: 14) {
                        QRCode(text: link.absoluteString).frame(width: 180, height: 180)
                        ShareLink(item: link, message: Text(t("pages.friends.index.shareTitle"))) { Label(t("components.friends.InviteLink.share"), systemImage: "square.and.arrow.up") }.buttonStyle(.solid)
                        Text(t("pages.friends.index.inviteHint")).font(.caption2).foregroundStyle(Ink.text3)
                        Button(t("components.friends.InviteLink.reset")) { Task { await load("POST") } }.buttonStyle(.quiet).font(.onest(14, .medium)).foregroundStyle(Ink.text2)
                    }
                    .frame(maxWidth: .infinity)
                }
                let shown = people.filter { $0.relation != .me && (!query.isEmpty || $0.relation == .none) }
                if !shown.isEmpty {
                    if query.isEmpty { Text(t("pages.friends.index.people")).font(.onest(15, .semibold)).foregroundStyle(Ink.text2) }
                    ForEach(shown, id: \.person.id) { p in
                        HStack(spacing: 12) {
                            Avatar(name: p.person.name, url: p.person.avatarUrl, size: 40)
                            Text(p.person.name).font(.rowTitle).foregroundStyle(Ink.text1).lineLimit(1)
                            Spacer()
                            switch p.relation {
                            case .none: Button(t("components.friends.PersonRow.add")) { act(p, "POST", "/api/friends/requests", ["userId": .string(p.person.id)]) }.buttonStyle(.soft)
                            case .outgoing: Text(t("components.friends.PersonRow.sent")).font(.caption2).foregroundStyle(Ink.text3)
                            case .incoming: Button(t("components.friends.PersonRow.accept")) { act(p, "POST", "/api/friends/requests/\(p.person.id)/accept") }.buttonStyle(.soft)
                            default: Image(systemName: "checkmark").foregroundStyle(Ink.text3)
                            }
                        }
                        .frame(minHeight: 48)
                    }
                } else if !query.isEmpty { Text(t("pages.friends.index.noOne")).font(.onest(15)).foregroundStyle(Ink.text3) }
            }
            .padding(20)
        }
        .presentationDetents([.large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
        .task { await load("GET") }
        .task(id: query) {
            if !query.isEmpty { try? await Task.sleep(for: .milliseconds(200)) }
            guard !Task.isCancelled else { return }
            await find()
        }
    }
    private func find() async { people = (try? await app.core.get("/api/friends/people" + (query.isEmpty ? "" : "?q=\(query.query)"), as: FriendPeople.self))?.items ?? people }
    private func load(_ method: String) async { if let l: InviteLink = try? await app.core.api(method, "/api/friends/invite") { link = URL(string: l.url) } }
    private func act(_ p: FriendPerson, _ method: String, _ path: String, _ body: JSON = .null) {
        Task { do { try await app.core.run(method, path, body); await find(); await app.friends.load() } catch { app.show("friends.failed", error: true) } }
    }
}
struct FriendPerson: Codable, Hashable, Sendable { var person: PersonRef; var relation: Relation }
struct FriendPeople: Codable, Hashable, Sendable { var items: [FriendPerson] }

struct QRCode: View {
    var text: String
    var body: some View {
        let f = CIFilter.qrCodeGenerator()
        f.message = Data(text.utf8)
        let image = f.outputImage.flatMap { CIContext().createCGImage($0, from: $0.extent) }
        return ZStack { if let image { Image(decorative: image, scale: 1).resizable().interpolation(.none).padding(12) } }
            .background(.white, in: .rect(cornerRadius: 16)).accessibilityLabel(t("components.friends.InviteLink.qr"))
    }
}

/// «Слушать вместе»: ссылка для гостей, их треки и права.
struct JamSheet: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let key = "components.music.JamPanel."
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text(t("jam.title")).font(.section).foregroundStyle(Ink.text1)
                if let jam = app.jam.jam {
                    if let url = URL(string: jam.url) {
                        VStack(spacing: 14) {
                            QRCode(text: jam.url).frame(width: 180, height: 180)
                            ShareLink(item: url, message: Text(t(key + "shareTitle"))) { Label(t(key + "share"), systemImage: "square.and.arrow.up") }.buttonStyle(.solid)
                            Text(t(key + "scan")).font(.caption2).foregroundStyle(Ink.text3)
                        }
                        .frame(maxWidth: .infinity)
                    }
                    let waiting = jam.requests.filter { $0.status == .pending }
                    if !waiting.isEmpty {
                        Text(t(key + "pending")).font(.onest(15, .semibold)).foregroundStyle(Ink.text2)
                        ForEach(waiting, id: \.id) { r in
                            HStack(spacing: 12) {
                                Cover(image: r.track.image, size: 44, radius: 8)
                                VStack(alignment: .leading, spacing: 2) { Text(r.track.title).font(.rowTitle).foregroundStyle(Ink.text1); Text("\(r.track.artists.joined(separator: ", ")) · \(r.guestName)").font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
                                Spacer(minLength: 0)
                                Button { app.jam.answer(r, true) } label: { Image(systemName: "checkmark").frame(width: 40, height: 44) }.accessibilityLabel(t(key + "approve"))
                                Button { app.jam.answer(r, false) } label: { Image(systemName: "xmark").frame(width: 40, height: 44) }.accessibilityLabel(t(key + "decline"))
                            }
                            .buttonStyle(.quiet).foregroundStyle(Ink.text1)
                        }
                    }
                    Text(jam.guests.isEmpty ? t(key + "noGuests") : t(key + "listening")).font(.onest(15, .semibold)).foregroundStyle(Ink.text2)
                    ForEach(jam.guests, id: \.id) { g in
                        HStack(spacing: 12) {
                            Avatar(name: g.name, size: 36); Text(g.name).font(.rowTitle).foregroundStyle(Ink.text1)
                            Text(t(key + (g.online ? "here" : "away"))).font(.caption2).foregroundStyle(Ink.text3)
                            Spacer()
                            Button { app.jam.remove(g) } label: { Image(systemName: "xmark").foregroundStyle(Ink.text3).frame(width: 40, height: 44) }.buttonStyle(.quiet).accessibilityLabel(t(key + "remove", ["name": g.name]))
                        }
                    }
                    VStack(spacing: 12) {
                        toggle("canAdd", jam.settings.guestsCanAdd, "guestsCanAdd"); toggle("approval", jam.settings.approval, "approval"); toggle("canListen", jam.settings.guestsCanListen, "guestsCanListen")
                    }
                    Button(t(key + "end"), role: .destructive) { app.jam.end(); app.router.sheet = nil }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.danger).frame(maxWidth: .infinity, minHeight: 44)
                } else {
                    Text(t(key + "intro")).font(.onest(15)).foregroundStyle(Ink.text2)
                    Button(t(key + "start")) { app.jam.start() }.buttonStyle(.solid).disabled(app.jam.busy)
                }
            }
            .padding(20)
        }
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }
    private func toggle(_ name: String, _ on: Bool, _ field: String) -> some View {
        Toggle(t("components.music.JamPanel.\(name)"), isOn: Binding { on } set: { app.jam.update(.object([field: .bool($0)])) }).font(.onest(16)).foregroundStyle(Ink.text1)
    }
}

/// Приватная сессия идёт — напоминание там, где о ней и вспоминают.
struct PrivateNote: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "eye.slash").foregroundStyle(Ink.text2)
            VStack(alignment: .leading, spacing: 2) { Text(t("friends.private")).font(.rowTitle).foregroundStyle(Ink.text1); Text(t("friends.privateHint")).font(.caption2).foregroundStyle(Ink.text3) }
            Spacer(minLength: 0)
            Button(t("friends.privateStop")) { app.setPrivate("off") }.buttonStyle(.soft)
        }
        .frame(minHeight: 60).screenPadding()
    }
}
extension AppModel {
    /// `hours6`, `until_off`, `off`.
    func setPrivate(_ mode: String) {
        Task {
            do { privacy = try await core.api("PATCH", "/api/friends/privacy", ["privateSession": .string(mode)]); show(mode == "off" ? "friends.privateOff" : "friends.privateOn", icon: "check") }
            catch { show("friends.failed", error: true) }
        }
    }
}
