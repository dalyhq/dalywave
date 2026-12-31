import PhotosUI
import SwiftUI

/// Окна поверх: одни и те же над вкладками и над плеером — показывает тот, кто сейчас сверху.
extension View {
    func sheets(_ on: Bool) -> some View { modifier(Sheets(on: on)) }
    func confirms() -> some View { modifier(Confirms()) }
}
private struct Sheets: ViewModifier {
    var on: Bool
    @Environment(AppModel.self) private var app
    func body(content: Content) -> some View {
        content
        #if os(iOS)
        .fullScreenCover(isPresented: Binding { on && app.router.party } set: { if on { app.router.party = $0 } }) { PartyScreen().environment(app) }
        #endif
        .sheet(item: Binding { on ? app.router.sheet : nil } set: { if on { app.router.sheet = $0 } }) { sheet in
            Group {
                switch sheet {
                case .devices: DevicesSheet()
                case .tv(let code): TvSheet(code: code)
                case .waveSettings: WaveSettingsSheet()
                case .addToPlaylist(let tracks): AddToPlaylist(tracks: tracks)
                case .newPlaylist: NameSheet(title: t("pl.new"), prompt: t("pl.newName"), button: t("pl.create")) { name in
                    let p = try await app.library.create(name)
                    app.router.go(.playlist(p.id))
                }
                case .newFolder: NameSheet(title: t("folder.new"), prompt: t("folder.newName"), button: t("folder.create")) { name in
                    try await app.core.run("POST", "/api/playlist-folders", ["title": .string(name)])
                    await app.library.load()
                }
                case .credits(let x): CreditsSheet(track: x)
                case .share(let url): ShareSheet(url: url)
                case .people(let p): PeopleSheet(playlist: p)
                case .buildSet(let p): SetSheet(playlist: p)
                case .invite: InviteSheet()
                case .jam: JamSheet()
                case .why(let x): WhySheet(track: x)
                case .recognize: RecognizeSheet()
                case .report(let x): ReportSheet(track: x)
                case .problem: ProblemSheet()
                case .story(let x): StorySheet(track: x)
                case .link(let url): LinkSheet(url: url)
                case .sleep: SleepSheet()
                default: EmptyView()
                }
            }
            #if os(macOS)
            .modifier(MacSheet(sheet: sheet))
            #endif
            .environment(app).tint(Accent.of(app.player.now.wave.settings.mood))
        }
    }
}

private struct Confirms: ViewModifier {
    @Environment(AppModel.self) private var app
    func body(content: Content) -> some View {
        let c = app.router.confirm
        let (title, text, button): (String, String, String) = switch c {
        case .deletePlaylist(let p): (t("pl.deleteTitle", ["title": p.name]), t("pl.deleteText"), t("pl.delete"))
        case .leavePlaylist(let p): (t("pl.leaveTitle", ["title": p.name]), t("pl.leaveText"), t("pl.leave"))
        case .removeFriend(let p): (t("pages.friends._id.removeTitle", ["name": p.name]), t("pages.friends._id.removeText"), t("pl.delete"))
        case .deleteFolder(let f): (t("folder.deleteTitle", ["title": f.title]), t("folder.deleteText"), t("folder.delete"))
        case nil: ("", "", "")
        }
        content.alert(title, isPresented: Binding { c != nil } set: { if !$0 { app.router.confirm = nil } }, presenting: c) { c in
            Button(button, role: .destructive) { run(c) }
            Button(t("common.cancel"), role: .cancel) {}
        } message: { _ in Text(text) }
        .modifier(RenameFolder())
    }
    private func run(_ c: Confirm) {
        if case .removeFriend(let p) = c { app.act("DELETE", "/api/friends/\(p.id)"); return }
        if case .deleteFolder(let f) = c { app.changeFolder(f, "DELETE"); return }
        let (path, id, key, name): (String, String, String, String) = switch c {
        case .deletePlaylist(let p): ("/api/playlists/\(p.id)", p.id, "pl.deleted", p.name)
        case .leavePlaylist(let p): ("/api/playlists/\(p.id)/members/\(app.user?.id ?? "")", p.id, "pl.left", p.name)
        case .removeFriend, .deleteFolder: ("", "", "", "")
        }
        if app.router.paths[app.router.tab]?.last == .playlist(id) { app.router.back() }
        if app.router.tab == .playlist(id) { app.router.tab = .library }
        Task { do { try await app.core.run("DELETE", path); await app.library.load(); app.show(key, ["title": name], icon: "check") } catch { app.show("pl.failed", error: true) } }
    }
}

/// Одно поле и одна кнопка.
struct NameSheet: View {
    var title: String
    var prompt: String
    var button: String
    var act: (String) async throws -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var busy = false
    @FocusState private var focused: Bool
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(title).font(.section).foregroundStyle(Ink.text1)
            TextField(prompt, text: $name).textFieldStyle(.plain).font(.onest(17)).padding(.horizontal, 18).frame(height: 52).background(Ink.fill2, in: .capsule).focused($focused).submitLabel(.done).onSubmit(run)
            Button(button, action: run).buttonStyle(.solid).disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
        }
        .padding(20).padding(.top, 8).presentationDetents([.height(230)]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid).onAppear { focused = true }
    }
    private func run() {
        let v = name.trimmingCharacters(in: .whitespaces)
        guard !v.isEmpty, !busy else { return }
        busy = true
        Task { do { try await act(v); dismiss() } catch { app.show("pl.failed", error: true); busy = false } }
    }
}

struct AddToPlaylist: View {
    var tracks: [Track]
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var creating = false
    @State private var name = ""
    var body: some View {
        let lists = app.library.editable.filter { query.isEmpty || fold($0.name).contains(fold(query)) }
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                Text(t("pl.add")).font(.section).foregroundStyle(Ink.text1).padding(.bottom, 12)
                if app.library.editable.count > 6 { SearchLine(text: $query, prompt: t("pl.pickSearch")).padding(.bottom, 8) }
                Button { name = tracks.count == 1 ? "" : query; creating = true } label: { row(t("pl.new"), nil) { TileCover(symbol: "plus", size: 52) } }
                ForEach(lists, id: \.id) { p in Button { add(p) } label: { row(p.name, p.line) { PlaylistCover(playlist: p, size: 52) } } }
            }
            .buttonStyle(.quiet).padding(20)
        }
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
        .alert(t("pl.new"), isPresented: $creating) {
            TextField(t("pl.newName"), text: $name)
            Button(t("pl.create")) { Task { do { add(try await app.library.create(name.isEmpty ? tracks[0].title : name)) } catch { app.show("pl.addFailed", error: true) } } }
            Button(t("common.cancel"), role: .cancel) {}
        }
    }
    private func row(_ title: String, _ subtitle: String?, @ViewBuilder _ art: () -> some View) -> some View {
        HStack(spacing: 14) {
            art()
            VStack(alignment: .leading, spacing: 2) { Text(title).font(.rowTitle).foregroundStyle(Ink.text1); if let subtitle { Text(subtitle).font(.caption2).foregroundStyle(Ink.text3) } }.lineLimit(1)
            Spacer(minLength: 0)
        }
        .frame(minHeight: 64).contentShape(.rect)
    }
    private func add(_ p: PlaylistSummary) {
        dismiss()
        Task {
            do {
                try await app.library.add(tracks, to: p)
                if tracks.count == 1 { app.show("pl.added", ["title": tracks[0].title, "playlist": p.name], icon: "check") }
                else { app.show("pl.addedMany", ["n": Format.count(tracks.count, "track"), "playlist": p.name], icon: "check") }
            } catch { app.show("pl.addFailed", error: true) }
        }
    }
}

/// Добавить треки в открытый плейлист: подходящие, а с запросом — поиск.
struct AddTracks: View {
    var playlist: PlaylistSummary
    var tracks: [Track]
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var items: [Track] = []
    @State private var added: Set<String> = []
    var body: some View {
        NavigationStack {
            ScrollView {
                LazyVStack(spacing: 0) {
                    SearchLine(text: $query, prompt: t("pl.searchTracks")).padding(.bottom, 10)
                    ForEach(items, id: \.id) { x in
                        let there = added.contains(x.id) || tracks.contains { $0.id == x.id }
                        HStack(spacing: 12) {
                            Cover(image: x.album?.image, size: 48, radius: 8)
                            VStack(alignment: .leading, spacing: 2) { Text(x.fullTitle).font(.rowTitle).foregroundStyle(Ink.text1); Text(x.artistLine).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
                            Spacer(minLength: 0)
                            Button {
                                added.insert(x.id)
                                Task { do { try await app.library.add([x], to: playlist) } catch { added.remove(x.id); app.show("pl.addFailed", error: true) } }
                            } label: { Image(systemName: there ? "checkmark" : "plus").foregroundStyle(there ? Ink.text3 : Ink.text1).frame(width: 44, height: 44) }.buttonStyle(.quiet).disabled(there).accessibilityLabel(t(there ? "pl.inPlaylist" : "pl.addTrack"))
                        }
                        .frame(minHeight: 60)
                    }
                }
                .padding(20)
            }
            .navigationTitle(t("pl.addTracks"))
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("pl.done")) { dismiss() } } }
        }
        .task(id: query) {
            if query.isEmpty {
                if !tracks.isEmpty, let r: JSON = try? await app.core.api("POST", "/api/tracks/suggest", ["trackIds": .array(tracks.map { .string($0.id) }), "exclude": .array(tracks.map { .string($0.id) }), "limit": 20]) { items = r["items"].decode() ?? [] }
                if items.isEmpty { items = (try? await app.core.get("/api/library/tracks?limit=30", as: LikedTrackPage.self))?.items.map(\.track) ?? [] }
            } else {
                try? await Task.sleep(for: .milliseconds(220))
                guard !Task.isCancelled else { return }
                if let r: SearchResults = try? await app.core.get("/api/search?q=\(query.query)&limit=30") { items = r.tracks }
            }
        }
    }
}

/// Обложка плейлиста: своя картинка или мозаика.
struct CoverEditor: View {
    var playlist: PlaylistSummary
    var changed: () async -> Void
    @Environment(AppModel.self) private var app
    @State private var picked: PhotosPickerItem?
    @State private var busy = false
    var body: some View {
        HStack(spacing: 16) {
            PlaylistCover(playlist: playlist, size: 72).overlay { if busy { ProgressView() } }
            VStack(alignment: .leading, spacing: 10) {
                PhotosPicker(t("pl.coverChoose"), selection: $picked, matching: .images)
                if playlist.image != nil { Button(t("pl.coverMosaic")) { Task { busy = true; try? await app.core.run("DELETE", "/api/playlists/\(playlist.id)/cover"); await changed(); busy = false } } }
            }
            .buttonStyle(.borderless).font(.onest(15, .medium))
        }
        .task(id: picked) {
            guard let picked else { return }
            busy = true
            defer { busy = false }
            do {
                guard let data = try await picked.loadTransferable(type: Data.self), let jpeg = Images.jpeg(data, side: 1200) else { throw CoreError() }
                let file = URL.temporaryDirectory.appending(path: "cover-\(playlist.id).jpg")
                try jpeg.write(to: file)
                _ = try await app.core.data("upload", ["path": .string("/api/playlists/\(playlist.id)/cover"), "file": .string(file.path(percentEncoded: false)), "method": "PUT", "id": .string("cover-\(playlist.id)"), "mime": "image/jpeg"])
                await changed()
            } catch { app.show("pl.coverFailed", error: true) }
        }
    }
}

struct CreditsSheet: View {
    var track: Track
    var body: some View {
        TrackAbout(track: track, head: true).presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }
}

/// Длительность, темп, авторы и лейбл. В окне — с обложкой, в плеере шире телефона — отдельной вкладкой.
struct TrackAbout: View {
    var track: Track
    var head = false
    @Environment(AppModel.self) private var app
    @State private var credits: TrackCredits?
    @State private var analysis: TrackAnalysis?
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if head {
                    HStack(spacing: 14) {
                        Cover(image: track.album?.image, size: 60)
                        VStack(alignment: .leading, spacing: 3) { Text(track.fullTitle).font(.section).foregroundStyle(Ink.text1); Text(track.artistLine).font(.onest(15)).foregroundStyle(Ink.text2) }
                    }
                    .padding(.bottom, 8)
                }
                line(t("about.duration"), Format.clock(track.durationMs))
                if let n = track.trackPosition { line(t("about.position"), "\(n)") }
                if let bpm = analysis?.bpm { line(t("about.tempo"), "\(Int(bpm.rounded())) BPM") }
                if let c = credits {
                    ForEach(c.writing + c.production, id: \.id) { p in line(p.roles.map { t("components.music.TrackCredits.role.\($0.rawValue)", n: 1) }.joined(separator: ", "), p.name, p.artistId) }
                    if let v = c.label { line(t("components.music.TrackCredits.label"), v) }
                    if let v = c.year { line(t("components.music.TrackCredits.year"), "\(v)") }
                }
            }
            .padding(.horizontal, head ? 20 : 0).padding(.vertical, 20)
        }
        .scrollIndicators(.never)
        .task(id: track.id) {
            (credits, analysis) = (nil, nil)
            if let d = try? await app.core.data("analysis", ["trackId": .string(track.id)]) { analysis = try? JSONDecoder().decode(TrackAnalysis?.self, from: d) }
            // Авторов сервер ищет сам: пока ищет — переспросим
            for _ in 0..<4 {
                credits = (try? await app.core.get("/api/tracks/\(track.id)/credits")) ?? credits
                guard credits?.resolving == true, !Task.isCancelled else { return }
                try? await Task.sleep(for: .seconds(5))
            }
        }
    }
    private func line(_ name: String, _ value: String, _ artist: String? = nil) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(name).foregroundStyle(Ink.text3)
            Spacer()
            if let artist { Button(value) { app.router.go(.artist(artist)) }.buttonStyle(.quiet) } else { Text(value) }
        }
        .font(.onest(15)).foregroundStyle(Ink.text1).multilineTextAlignment(.trailing)
    }
}

/// Участники совместного плейлиста.
struct PeopleSheet: View {
    var playlist: PlaylistSummary
    @Environment(AppModel.self) private var app
    @State private var link: URL?
    @State private var current: PlaylistSummary?
    var body: some View {
        let p = current ?? playlist, owner = (p.access ?? .owner) == .owner, key = "components.music.PlaylistPeople."
        let members = p.members ?? []
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text(t(key + "title")).font(.section).foregroundStyle(Ink.text1)
                if owner {
                    toggle(t(key + "collab"), t(key + "collabDesc"), p.collaborative == true) { await run($0 ? "PUT" : "DELETE", "/collaborative") }
                    toggle(t(key + "visible"), t(key + "visibleDesc"), p.friendsCanSee == true) { await run("PUT", "/visibility", ["friendsCanSee": .bool($0)]) }
                }
                if p.collaborative == true {
                    if let link { ShareLink(item: link) { Label(t(key + "byLink"), systemImage: "link") }.buttonStyle(.solid); Text(t(key + "linkHint")).font(.caption2).foregroundStyle(Ink.text3) }
                    Text(t(key + "people")).font(.onest(15, .semibold)).foregroundStyle(Ink.text2)
                    if let o = p.owner { person(o, t(key + "owner")) { EmptyView() } }
                    ForEach(members.filter { $0.id != p.owner?.id }, id: \.id) { m in
                        person(m, nil) { if owner { Button { Task { await run("DELETE", "/members/\(m.id)") } } label: { Image(systemName: "xmark").foregroundStyle(Ink.text3).frame(width: 44, height: 44) }.buttonStyle(.quiet).accessibilityLabel(t(key + "remove", ["name": m.name])) } }
                    }
                    let rest = app.friends.list.friends.map(\.person).filter { f in !members.contains { $0.id == f.id } }
                    if !rest.isEmpty {
                        Text(t(key + "invite")).font(.onest(15, .semibold)).foregroundStyle(Ink.text2)
                        ForEach(rest, id: \.id) { f in person(f, nil) { Button(t(key + "add")) { Task { await run("POST", "/members", ["userIds": [.string(f.id)]]); app.show(key + "invited", ["name": f.name]) } }.buttonStyle(.soft) } }
                    }
                }
            }
            .padding(20)
        }
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
        .task(id: p.collaborative) {
            guard p.collaborative == true, let l: InviteLink = try? await app.core.get("/api/playlists/\(p.id)/invite") else { return }
            link = app.url("/playlist/join/\(l.code)")
        }
    }
    private func toggle(_ title: String, _ text: String, _ on: Bool, _ set: @escaping (Bool) async -> Void) -> some View {
        Toggle(isOn: Binding { on } set: { v in Task { await set(v) } }) { VStack(alignment: .leading, spacing: 2) { Text(title).font(.onest(16, .medium)).foregroundStyle(Ink.text1); Text(text).font(.caption2).foregroundStyle(Ink.text3) } }
    }
    private func person(_ p: PersonRef, _ note: String?, @ViewBuilder _ end: () -> some View) -> some View {
        HStack(spacing: 12) { Avatar(name: p.name, url: p.avatarUrl, size: 40); Text(p.name).font(.rowTitle).foregroundStyle(Ink.text1); if let note { Text(note).font(.caption2).foregroundStyle(Ink.text3) }; Spacer(); end() }.frame(minHeight: 48)
    }
    private func run(_ method: String, _ path: String, _ body: JSON = .null) async {
        do {
            try await app.core.run(method, "/api/playlists/\(playlist.id)\(path)", body)
            await app.library.load()
            current = app.library.playlists.items.first { $0.id == playlist.id }
        } catch { app.show("pl.failed", error: true) }
    }
}

/// «Собрать как сет»: порядок по энергии и тональности.
struct SetSheet: View {
    var playlist: PlaylistSummary
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var curve = SetCurve.rise
    @State private var preview: SetPreview?
    @State private var busy = false
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(t("pl.set.title")).font(.section).foregroundStyle(Ink.text1)
            TextTabs(items: [SetCurve.rise, .wave, .flat].map { ($0, t("pl.set.\($0.rawValue)")) }, selection: $curve).padding(.horizontal, -20)
            Text(t("pl.set.\(curve.rawValue)Desc")).font(.onest(14)).foregroundStyle(Ink.text3)
            HStack(alignment: .bottom, spacing: 2) {
                ForEach(Array((preview?.entries ?? []).enumerated()), id: \.offset) { _, e in Capsule().fill(e.placed ? Ink.text1 : Ink.fill3).frame(maxWidth: .infinity).frame(height: 8 + 82 * CGFloat(e.energy ?? 0.1)) }
            }
            .frame(height: 90, alignment: .bottom).frame(maxWidth: .infinity).animation(.snappy, value: preview).accessibilityLabel(t("pl.set.energy"))
            if let p = preview {
                Text(p.changed ? t("pl.set.smooth", ["after": "\(p.smoothAfter)", "total": "\(max(0, p.entries.count - 1))", "before": "\(p.smoothBefore)"]) : t("pl.set.same")).font(.caption2).foregroundStyle(Ink.text3)
            }
            Button(t(preview?.readOnly == true ? "pl.set.applyCopy" : "pl.set.apply")) {
                busy = true
                Task {
                    do { try await app.core.run("POST", "/api/playlists/\(playlist.id)/set", ask); app.library.reloadSoon(); app.show("pl.set.applied", icon: "check"); dismiss() }
                    catch { app.show("pl.failed", error: true); busy = false }
                }
            }
            .buttonStyle(.solid).disabled(busy || preview?.changed != true)
        }
        .padding(20).padding(.top, 8).presentationDetents([.height(400)]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
        .task(id: curve) { preview = try? await app.core.api("POST", "/api/playlists/\(playlist.id)/set/preview", ask) }
    }
    private var ask: JSON { ["curve": .string(curve.rawValue)] }
}

private struct RenameFolder: ViewModifier {
    @Environment(AppModel.self) private var app
    @State private var name = ""
    func body(content: Content) -> some View {
        let folder = app.router.renaming
        content.alert(t("folder.renameTitle"), isPresented: Binding { folder != nil } set: { if !$0 { app.router.renaming = nil } }, presenting: folder) { f in
            TextField(t("folder.newName"), text: $name)
            Button(t("folder.save")) { app.changeFolder(f, "PATCH", ["title": .string(name)]) }.disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
            Button(t("common.cancel"), role: .cancel) {}
        }
        .onChange(of: folder) { if let f = $1 { name = f.title } }
    }
}
extension AppModel {
    func changeFolder(_ f: PlaylistFolder, _ method: String, _ body: JSON = .null) {
        Task { do { try await core.run(method, "/api/playlist-folders/\(f.id)", body); await library.load() } catch { show("folder.failed", error: true) } }
    }
}
