import SwiftUI

/// Что тянут мышью или пальцем: трек, плейлист, папку. Наружу это обычная ссылка DalyWave, а внутри приложения её узнают.
enum Dragged {
    case tracks([String]), node(String)
    init?(_ url: URL) {
        let p = url.path().split(separator: "/").map(String.init)
        guard p.count >= 2 else { return nil }
        switch p[p.count - 2] {
        case "track": self = .tracks(p[p.count - 1].split(separator: "+").map(String.init))
        case "playlist", "folder": self = .node(p[p.count - 1])
        default: return nil
        }
    }
}

extension View {
    /// Трек можно бросить на плейлист сбоку.
    @ViewBuilder func trackDrag(_ ids: [String], _ app: AppModel) -> some View {
        if let url = app.url("/track/\(ids.joined(separator: "+"))") { draggable(url) } else { self }
    }
    func libraryDrag(_ node: Library.Node) -> some View { modifier(LibraryDrag(node: node)) }
}

/// Строка плейлиста или папки: её тянут, а на неё бросают треки и соседей.
private struct LibraryDrag: ViewModifier {
    var node: Library.Node
    @Environment(AppModel.self) private var app
    @State private var over = false
    func body(content: Content) -> some View {
        let path = if case .folder = node { "/folder/" } else { "/playlist/" }
        let row = content.dropDestination(for: URL.self) { urls, _ in urls.first.flatMap(Dragged.init).map(drop) ?? false } isTargeted: { over = $0 }
            .background(over ? Ink.fill3 : .clear, in: .rect(cornerRadius: 10))
        if let url = app.url(path + node.id) { row.draggable(url) } else { row }
    }
    private func drop(_ d: Dragged) -> Bool {
        switch (d, node) {
        case (.tracks(let ids), .list(let p)):
            guard p.kind == .user, p.access != .viewer else { return false }
            app.put(ids, into: p)
        case (.node(let id), _) where id != node.id:
            Task {
                do {
                    switch node {
                    case .folder(let f):
                        if app.library.playlists.folders?.contains(where: { $0.id == id }) == true { try await app.library.move(id, before: node) } else { try await app.library.move(id, folder: f.id) }
                    case .list(let p): try await app.library.move(id, folder: p.folderId, before: node)
                    }
                } catch { app.show("folder.failed", error: true) }
            }
        default: return false
        }
        return true
    }
}

extension AppModel {
    /// Треки в плейлист — с «Отменить».
    func put(_ ids: [String], title: String? = nil, into p: PlaylistSummary) {
        Task {
            do {
                let before: PlaylistDetail = try await core.get("/api/playlists/\(p.id)")
                try await core.run("POST", "/api/playlists/\(p.id)/items", ["trackIds": .array(ids.map(JSON.string))])
                library.reloadSoon()
                let after: PlaylistDetail = try await core.get("/api/playlists/\(p.id)")
                let old = Set(before.items.map(\.id)), fresh = after.items.filter { !old.contains($0.id) }
                let name = title ?? (fresh.count == 1 ? fresh.first?.track.title : nil)
                show(name == nil ? "pl.addedMany" : "pl.added", ["title": name ?? "", "n": Format.count(ids.count, "track"), "playlist": p.name], icon: "check") { [self] in
                    act("POST", "/api/playlists/\(p.id)/items/remove", ["itemIds": .array(fresh.map { .string($0.id) })])
                    library.reloadSoon()
                }
            } catch { show("pl.addFailed", error: true) }
        }
    }
}
