import SwiftUI

struct PlaylistScreen: View {
    let id: String
    @Environment(AppModel.self) private var app
    @State private var editing = false
    @State private var adding = false

    var body: some View {
        RemoteView(path: "/api/playlists/\(id)", version: app.library.version) { (d: PlaylistDetail, remote) in
            let p = d.playlist, tracks = d.items.map(\.track), source = PlayFrom(type: .playlist, id: p.id, title: p.name)
            let mine = p.kind == .user && p.access != .viewer
            List {
                Group {
                    CollectionHeader(title: p.name, meta: [Format.count(d.items.count, "track"), Format.length(tracks.reduce(0) { $0 + $1.durationMs })].joined(separator: " · "), text: p.description, source: source, tracks: tracks, pin: p.access == .viewer ? nil : (.playlist, p.id)) {
                        PeopleLine(playlist: p)
                    } art: { PlaylistCover(playlist: p, size: $0, radius: 14) } menu: {
                        if mine { Button(t("pl.edit"), systemImage: "pencil") { editing = true }; Button(t("pl.addTracks"), systemImage: "plus") { adding = true } }
                        PlaylistMenu(playlist: p, opened: true)
                    }
                    if d.items.isEmpty {
                        EmptyState(symbol: "music.note.list", title: t("pages.playlist._id.empty"), text: mine ? t("pages.playlist._id.emptyMine") : nil) { if mine { Button(t("pl.addTracks")) { adding = true }.buttonStyle(.soft) } }
                    }
                    ForEach(Array(d.items.enumerated()), id: \.element.id) { i, x in
                        TrackLine(tracks: tracks, index: i, source: source)
                            .swipeActions(edge: .trailing) { if mine { Button(t("pl.remove"), systemImage: "minus.circle", role: .destructive) { remove([x.id], x.track.title, remote) } } }
                            .environment(\.takeOut, mine ? TakeOut(item: x.id) { remove([x.id], x.track.title, remote) } : nil)
                    }
                    if p.kind == .smart || p.generator == "describe" { SmartFooter(id: p.id) { await remote.load("/api/playlists/\(id)", app.core) } }
                }
                .listRowInsets(EdgeInsets()).listRowSeparator(.hidden).listRowBackground(Color.clear)
            }
            .listStyle(.plain).scrollContentBackground(.hidden).environment(\.defaultMinListRowHeight, 0)
            .sheet(isPresented: $editing) { PlaylistEditor(detail: d) { await remote.load("/api/playlists/\(id)", app.core); await app.library.load() } }
            .sheet(isPresented: $adding) { AddTracks(playlist: p, tracks: tracks) }
        }
        .screenBar(t("pages.playlist._id.title"))
    }

    private func restore(_ gone: [(PlaylistItem, String?)], _ remote: Remote<PlaylistDetail>) {
        Task {
            do {
                for (item, before) in gone {
                    try await app.core.run("POST", "/api/playlists/\(id)/items", before.map { ["trackIds": [.string(item.track.id)], "afterItemId": .string($0)] } ?? ["trackIds": [.string(item.track.id)], "atStart": true])
                }
            } catch { app.show("pl.failed", error: true) }
            await remote.load("/api/playlists/\(id)", app.core)
            app.library.reloadSoon()
        }
    }
    private func remove(_ items: [String], _ title: String, _ remote: Remote<PlaylistDetail>) {
        let all = remote.value?.items ?? []
        // Вернуть на прежние места: каждую — после той, что стояла перед ней
        let gone = all.enumerated().filter { items.contains($0.element.id) }.map { ($0.element, $0.offset > 0 ? all[$0.offset - 1].id : nil) }
        remote.edit { $0.items.removeAll { items.contains($0.id) } }
        Task {
            do {
                try await app.core.run("POST", "/api/playlists/\(id)/items/remove", ["itemIds": .array(items.map(JSON.string))])
                app.show("pl.removed", ["title": title], icon: "check") { restore(gone, remote) }
                app.library.reloadSoon()
            } catch { app.show("pl.failed", error: true); await remote.load("/api/playlists/\(id)", app.core) }
        }
    }
}

/// Чей плейлист и кто ещё в нём.
private struct PeopleLine: View {
    var playlist: PlaylistSummary
    @Environment(AppModel.self) private var app
    var body: some View {
        let people = playlist.members ?? []
        if playlist.collaborative == true, !people.isEmpty {
            Button { app.router.sheet = .people(playlist) } label: {
                HStack(spacing: 8) {
                    HStack(spacing: -8) { ForEach(people.prefix(4), id: \.id) { Avatar(name: $0.name, url: $0.avatarUrl, size: 26).overlay(Circle().stroke(Ink.ink1, lineWidth: 2)) } }
                    Text(people.count > 2 ? t("pages.playlist._id.andMore", ["names": people[0].name, "n": "\(people.count - 1)"]) : people.map(\.name).joined(separator: ", ")).font(.onest(14))
                }
            }
            .buttonStyle(.quiet)
        } else if let owner = playlist.owner, owner.id != app.user?.id { Text(owner.name) }
    }
}

/// Умный плейлист: ещё в том же духе и обновление каждую неделю.
private struct SmartFooter: View {
    var id: String
    var reload: () async -> Void
    @Environment(AppModel.self) private var app
    @State private var about: DescribedPlaylist?
    @State private var busy = false
    var body: some View {
        VStack(spacing: 14) {
            if about != nil {
                Button(t("pages.playlist._id.moreLikeThis")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        do {
                            let r: JSON = try await app.core.api("POST", "/api/playlists/\(id)/describe/more", ["count": 10])
                            let n = r["trackIds"].array.count
                            app.show(n > 0 ? "pages.playlist._id.moreAdded" : "pages.playlist._id.noMore", ["n": "\(n)"])
                            await reload()
                        } catch { app.show("pl.failed", error: true) }
                    }
                }
                .buttonStyle(.soft).disabled(busy)
                Toggle(t("pages.playlist._id.weekly"), isOn: Binding { about?.weekly == true } set: { on in
                    about?.weekly = on
                    Task { do { try await app.core.run("PATCH", "/api/playlists/\(id)/describe", ["weekly": .bool(on)]); app.show(on ? "pages.playlist._id.weeklyOn" : "pages.playlist._id.weeklyOff") } catch { about?.weekly = !on; app.show("pl.failed", error: true) } }
                })
                .font(.onest(15)).foregroundStyle(Ink.text1)
            }
        }
        .frame(maxWidth: 480).screenPadding().padding(.vertical, 24).frame(maxWidth: .infinity)
        .task { about = try? await app.core.get("/api/playlists/\(id)/describe") }
    }
}

struct PlaylistMenu: View {
    var playlist: PlaylistSummary
    var opened = false
    @Environment(AppModel.self) private var app
    var body: some View {
        let p = playlist, owner = p.kind == .user && (p.access ?? .owner) == .owner
        if !opened { PlayMenu(source: PlayFrom(type: .playlist, id: p.id, title: p.name)) }
        Button(t("track.enqueue"), systemImage: "text.append") {
            Task { if let d: PlaylistDetail = try? await app.core.get("/api/playlists/\(p.id)") { app.player.enqueue(d.items.map(\.track), title: p.name) } }
        }
        if p.access != .viewer {
            Button(t(p.pinned ? "pl.unpin" : "pl.pin"), systemImage: p.pinned ? "pin.slash" : "pin") { run(p.pinned ? "DELETE" : "PUT", "/pin") }
        }
        if owner {
            let folders = app.library.playlists.folders ?? []
            Group {
                Menu(t("folder.moveTo"), systemImage: "folder") {
                    Button(t("folder.new"), systemImage: "folder.badge.plus") { app.router.sheet = .newFolder }
                    ForEach(folders.filter { $0.id != p.folderId }, id: \.id) { f in Button(f.title) { run("POST", "/move", ["folderId": .string(f.id)]) } }
                    if p.folderId != nil { Button(t("folder.moveOut"), systemImage: "folder.badge.minus") { run("POST", "/move", ["folderId": .null]) } }
                }
            }
            Button(t(p.collaborative == true ? "pl.people" : "pl.invite"), systemImage: "person.badge.plus") { app.router.sheet = .people(p) }
            Button(t("pl.set.title"), systemImage: "slider.horizontal.below.rectangle") { app.router.sheet = .buildSet(p) }
        }
        Button(t(p.kind == .user ? "pl.duplicate" : "pl.saveAs"), systemImage: "plus.square.on.square") { copy() }
        let pinned = app.library.pin(.playlist, p.id) != nil
        if !opened { Button(t(pinned ? "offline.remove" : "offline.downloadAll"), systemImage: pinned ? "trash" : "arrow.down.circle") { app.library.pin(.playlist, p.id, !pinned) } }
        if let url = app.url("/playlist/\(p.id)") { ShareLink(item: url) { Label(t("share.action"), systemImage: "square.and.arrow.up") } }
        ExportMenu(path: "/api/export/playlists/\(p.id)", name: p.name)
        if owner { Section { Button(t("pl.delete"), systemImage: "trash", role: .destructive) { app.router.confirm = .deletePlaylist(p) } } }
        else if p.access == .member { Section { Button(t("pl.leave"), systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) { app.router.confirm = .leavePlaylist(p) } } }
    }
    private func run(_ method: String, _ path: String, _ body: JSON = .null) {
        Task { do { try await app.core.run(method, "/api/playlists/\(playlist.id)\(path)", body); await app.library.load() } catch { app.show("pl.failed", error: true) } }
    }
    private func copy() {
        let title = playlist.kind == .user ? t("pl.copyTitle", ["title": playlist.name]) : playlist.name
        Task {
            do {
                let d: PlaylistDetail = try await app.core.api("POST", "/api/playlists/\(playlist.id)/duplicate", ["title": .string(title)])
                await app.library.load()
                app.show(playlist.kind == .user ? "pl.duplicated" : "pl.saved", ["title": d.playlist.name], icon: "check")
            } catch { app.show("pl.failed", error: true) }
        }
    }
}

/// Название, описание, порядок и удаление — одним сохранением.
struct PlaylistEditor: View {
    var detail: PlaylistDetail
    var saved: () async -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var text = ""
    @State private var items: [PlaylistItem] = []
    @State private var busy = false

    var body: some View {
        let owner = detail.playlist.access != .member
        NavigationStack {
            List {
                if owner {
                    Section {
                        TextField(t("pl.titleLabel"), text: $title).font(.onest(17, .semibold))
                        TextField(t("pl.descPlaceholder"), text: $text, axis: .vertical).font(.onest(15)).lineLimit(1...5)
                    }
                    CoverEditor(playlist: detail.playlist, changed: saved)
                }
                Section {
                    ForEach(items, id: \.id) { x in
                        HStack(spacing: 12) {
                            Cover(image: x.track.album?.image, size: 40, radius: 6)
                            VStack(alignment: .leading, spacing: 1) { Text(x.track.title).font(.onest(15, .medium)); Text(x.track.artistLine).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
                        }
                    }
                    .onMove { items.move(fromOffsets: $0, toOffset: $1) }
                    .onDelete(perform: owner ? { items.remove(atOffsets: $0) } : nil)
                }
            }
            #if os(iOS)
            .environment(\.editMode, .constant(.active)).navigationBarTitleDisplayMode(.inline)
            #endif
            .navigationTitle(t("pl.edit"))
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("common.cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) { Button(t("common.save")) { Task { await save() } }.disabled(busy || title.trimmingCharacters(in: .whitespaces).isEmpty) }
            }
        }
        .interactiveDismissDisabled(busy)
        .onAppear { (title, text, items) = (detail.playlist.title, detail.playlist.description, detail.items) }
    }

    private func save() async {
        busy = true
        defer { busy = false }
        let base = "/api/playlists/\(detail.playlist.id)", left = Set(items.map(\.id)), gone = detail.items.map(\.id).filter { !left.contains($0) }
        do {
            if title != detail.playlist.title || text != detail.playlist.description { try await app.core.run("PATCH", base, ["title": .string(String(title.prefix(200))), "description": .string(String(text.prefix(2000)))]) }
            if !gone.isEmpty { try await app.core.run("POST", "\(base)/items/remove", ["itemIds": .array(gone.map(JSON.string))]) }
            if items.map(\.id) != detail.items.map(\.id).filter(left.contains) { try await app.core.run("PUT", "\(base)/order", ["itemIds": .array(items.map { .string($0.id) })]) }
            await saved()
            dismiss()
        } catch { app.show("pl.failed", error: true) }
    }
}
