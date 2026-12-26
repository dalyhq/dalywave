import SwiftUI

/// Очередь: сейчас, добавленное вручную и что будет дальше.
struct QueueView: View {
    @Environment(AppModel.self) private var app
    @State private var saving = false
    var body: some View {
        let q = app.player.queue
        List {
            if !q.manual.isEmpty {
                section {
                    ForEach(q.manual) { row($0) }
                        .onMove { from, to in if let i = from.first { app.player.move(from: i, to: to > i ? to - 1 : to) } }
                        .onDelete { $0.map { q.manual[$0] }.forEach(app.player.remove) }
                } header: {
                    HStack {
                        header(t("queue.manual"))
                        Spacer()
                        Button(t("queue.clear")) { app.player.clearManual() }.buttonStyle(.quiet).font(.onest(13, .medium)).foregroundStyle(Ink.text2)
                    }
                }
            }
            if !q.upcoming.isEmpty {
                section {
                    ForEach(q.upcoming) { row($0) }.onDelete { $0.map { q.upcoming[$0] }.forEach(out) }
                    if q.upcomingTotal > q.upcoming.count {
                        Text(t("queue.andMore", ["n": "\(q.upcomingTotal - q.upcoming.count)"])).font(.caption2).foregroundStyle(Ink.text3).listRowBackground(Color.clear).listRowSeparator(.hidden)
                    }
                } header: {
                    HStack {
                        header(t(app.player.now.wave.active ? "queue.fromWave" : "queue.fromContext"))
                        Spacer()
                        // Волна не сохраняется сама — то, что в очереди сейчас, можно забрать в плейлист
                        if app.player.now.wave.active { Button(t("queue.saveAsPlaylist")) { save() }.buttonStyle(.quiet).font(.onest(13, .medium)).foregroundStyle(Ink.text2).disabled(saving) }
                    }
                }
            }
        }
        .listStyle(.plain).scrollContentBackground(.hidden).environment(\.defaultMinListRowHeight, 60)
        .overlay { if q.manual.isEmpty, q.upcoming.isEmpty { EmptyState(symbol: "list.bullet", title: t("queue.empty"), text: t("queue.emptyHint")) { if !app.player.now.wave.active { Button(t("wave.title")) { app.player.startWave() }.buttonStyle(.soft) } } } }
        .mask { LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.03), .init(color: .black, location: 0.95), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom) }
    }

    private func out(_ e: Entry) { if e.suggested { app.player.drop(e) } else { app.player.remove(e) } }
    /// Подобранное — в плейлист, который играет (если он свой), иначе выбор плейлиста.
    private func add(_ e: Entry) {
        guard let from = app.player.now.context, from.type == .playlist, let own = app.library.editable.first(where: { $0.id == from.id }) else { app.router.sheet = .addToPlaylist([e.track]); return }
        app.put([e.track.id], title: e.track.title, into: own)
        app.player.keep(e)
    }
    private func save() {
        let q = app.player.queue
        var seen = Set<String>()
        let ids = ([app.player.now.current].compactMap { $0 } + q.manual + q.upcoming).map(\.track.id).filter { seen.insert($0).inserted }
        let title = "\(t("wave.title")) — \(Date.now.formatted(.dateTime.day().month(.wide).locale(Words.shared.locale)))"
        saving = true
        Task {
            defer { saving = false }
            do {
                let _: PlaylistDetail = try await app.core.api("POST", "/api/playlists", ["title": .string(title), "trackIds": .array(ids.map(JSON.string))])
                await app.library.load()
                app.show("queue.saved", ["title": title], icon: "check")
            } catch { app.show("queue.saveFailed", error: true) }
        }
    }

    private func header(_ s: String) -> some View { Text(s).font(.onest(13, .medium)).foregroundStyle(Ink.text3).textCase(nil)}
    /// На Mac прилипший заголовок получает подложку и черту — там он просто первая строка.
    @ViewBuilder private func section(@ViewBuilder _ rows: () -> some View, @ViewBuilder header: () -> some View) -> some View {
        #if os(macOS)
        header().padding(.top, 14).listRowBackground(Color.clear).listRowSeparator(.hidden).listRowInsets(.init())
        rows()
        #else
        Section { rows() } header: { header() }
        #endif
    }

    private func row(_ e: Entry) -> some View {
        Button { app.player.jump(e) } label: {
            HStack(spacing: 12) {
                Cover(image: e.track.album?.image, size: 44, radius: 8)
                VStack(alignment: .leading, spacing: 2) {
                    Text(e.track.fullTitle).font(.onest(15, .medium)).foregroundStyle(Ink.text1)
                    Text(e.suggested ? "\(t("player.suggested")) · \(e.track.artistLine)" : app.jam.addedBy(e.track.id).map { "\(e.track.artistLine) · \(t("jam.addedBy", ["name": $0]))" } ?? (Why.text(e.reason).map { "\(e.track.artistLine) · \($0)" } ?? e.track.artistLine)).font(.caption2).foregroundStyle(Ink.text3)
                }
                .lineLimit(1)
                Spacer(minLength: 0)
                if e.suggested {
                    Button { add(e) } label: { Image(systemName: "plus").frame(width: 36, height: 44) }.buttonStyle(.quiet).foregroundStyle(Ink.text2).accessibilityLabel(t("player.suggestAdd"))
                }
                Text(Format.clock(e.track.durationMs)).font(.caption2).monospacedDigit().foregroundStyle(Ink.text3)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.quiet).listRowBackground(Color.clear).listRowSeparator(.hidden).listRowInsets(.init(top: 0, leading: Sidebar.mac ? 0 : 24, bottom: 0, trailing: Sidebar.mac ? 0 : 24))
        .contextMenu { TrackMenu(track: e.track); Button(t("track.removeFromQueue"), systemImage: "minus.circle", role: .destructive) { out(e) } }
    }
}
