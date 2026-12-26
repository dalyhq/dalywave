import SwiftUI

/// Плейлист по описанию: сказать словами, послушать, поправить, сохранить.
struct DescribeScreen: View {
    var start = ""
    @Environment(AppModel.self) private var app
    @State private var text = ""
    @State private var preview: DescribePreview?
    @State private var tracks: [Track] = []
    /// Всё, что уже показали: «пересобрать» предложит другое.
    @State private var seen: Set<String> = []
    @State private var title = ""
    @State private var weekly = false
    @State private var busy = false
    @State private var saving = false
    @State private var problem: String?
    @FocusState private var focused: Bool
    private let key = "pages.describe."

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .bottom, spacing: 10) {
                    TextField(t(key + "placeholder"), text: $text, axis: .vertical).textFieldStyle(.plain).font(.onest(17)).lineLimit(1...4).focused($focused).submitLabel(.go).onSubmit { build() }
                        .onChange(of: text) { if $1.contains("\n") { text = $1.replacing("\n", with: ""); build() } }.padding(.vertical, 15)
                    Button { build() } label: { Image(systemName: "arrow.up").font(.system(size: 17, weight: .bold)).foregroundStyle(Ink.onLight).frame(width: 38, height: 38).background(Ink.text1, in: .circle) }
                        .buttonStyle(.quiet).disabled(busy || text.trimmed.isEmpty).opacity(text.trimmed.isEmpty ? 0.3 : 1).padding(.bottom, 7).accessibilityLabel(t(key + "build"))
                }
                .padding(.leading, 20).padding(.trailing, 7).background(Ink.fill2, in: .rect(cornerRadius: 26)).screenPadding().padding(.top, 8)
                if busy, preview == nil { VStack(spacing: 14) { Spinner(); Text(t(key + "building")).font(.onest(15)).foregroundStyle(Ink.text3) }.frame(maxWidth: .infinity).padding(48) }
                else if let problem { EmptyState(symbol: "magnifyingglass", title: t(key + problem), text: problem == "empty" ? t(key + "emptyText") : nil) { EmptyView() } }
                else if let preview { result(preview) }
                else {
                    Text(t(key + "try")).font(.onest(15, .semibold)).foregroundStyle(Ink.text3).screenPadding().padding(.top, 28).padding(.bottom, 4)
                    ForEach(1...3, id: \.self) { i in
                        Button { text = t(key + "example\(i)"); build() } label: { Text(t(key + "example\(i)")).font(.onest(17)).foregroundStyle(Ink.text1).frame(maxWidth: .infinity, minHeight: 48, alignment: .leading).contentShape(.rect) }.buttonStyle(.quiet).screenPadding()
                    }
                }
            }
            .padding(.bottom, 24)
        }
        .screenBar(t(key + "title")).scrollDismissesKeyboard(.immediately)
        .onAppear { if text.isEmpty { text = start; if start.isEmpty { focused = true } else { build() } } }
    }

    @ViewBuilder private func result(_ p: DescribePreview) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            TextField(t(key + "name"), text: $title).textFieldStyle(.plain).font(.onest(28, .bold, relativeTo: .title)).foregroundStyle(Ink.text1).submitLabel(.done).accessibilityHint(t(key + "rename"))
            Text("\(Format.count(tracks.count, "track")) · \(Format.length(tracks.reduce(0) { $0 + $1.durationMs }))").font(.caption2).foregroundStyle(Ink.text3)
            HStack(spacing: 10) {
                Button { app.player.play(tracks, from: source) } label: { Label(t(key + "listen"), systemImage: "play.fill") }.buttonStyle(CapsuleButtonStyle(solid: true))
                Button(t(key + "save")) { save(p) }.buttonStyle(CapsuleButtonStyle(solid: false)).disabled(saving)
                Button { build(again: true) } label: { Image(systemName: "arrow.clockwise").font(.system(size: 17, weight: .medium)).foregroundStyle(Ink.text1).frame(width: 46, height: 46).background(Ink.fill2, in: .circle).symbolEffect(.rotate, isActive: busy) }.buttonStyle(.quiet).disabled(busy).accessibilityLabel(t(key + "rebuild"))
            }
            .padding(.vertical, 12)
            Toggle(isOn: $weekly) { VStack(alignment: .leading, spacing: 2) { Text(t(key + "weekly")).font(.onest(16)); Text(t(key + "weeklyHint")).font(.caption2).foregroundStyle(Ink.text3) } }
        }
        .foregroundStyle(Ink.text1).screenPadding().padding(.top, 26).padding(.bottom, 8)
        ForEach(Array(tracks.enumerated()), id: \.element.id) { i, x in
            HStack(spacing: 0) {
                TrackLine(tracks: tracks, index: i, source: source)
                Button { remove(i) } label: { Image(systemName: "xmark").font(.system(size: 14, weight: .medium)).foregroundStyle(Ink.text3).frame(width: 40, height: 44) }.buttonStyle(.quiet).padding(.trailing, 12).accessibilityLabel(t(key + "remove") + " " + x.title)
            }
        }
        Button(t(key + "more")) { more(p) }.buttonStyle(.soft).disabled(busy).frame(maxWidth: .infinity).padding(.top, 18)
    }

    private var source: PlayFrom { PlayFrom(type: .playlist, title: title) }

    private func build(again: Bool = false) {
        let v = text.trimmed
        guard !v.isEmpty, !busy else { return }
        focused = false
        if !again { (seen, preview) = ([], nil) }
        (busy, problem) = (true, nil)
        Task {
            do {
                let p: DescribePreview = try await app.core.api("POST", "/api/describe", ["text": .string(v), "exclude": .array(seen.prefix(500).map(JSON.string))])
                if p.items.isEmpty, preview == nil { problem = "empty" }
                else if p.items.isEmpty { app.show(key + "noMore") }
                else {
                    if !again { title = p.title }
                    (preview, tracks) = (p, p.items.map(\.track))
                    seen.formUnion(tracks.map(\.id))
                }
            } catch {
                let e = (error as? CoreError)?.status == 429 ? "tooOften" : "failed"
                if preview == nil { problem = e } else { app.show(key + e, error: true) }
            }
            busy = false
        }
    }
    private func more(_ p: DescribePreview) {
        busy = true
        Task {
            do {
                let l: WaveItems = try await app.core.api("POST", "/api/describe/more", ["brief": .init(model: p.brief), "exclude": .array(seen.prefix(500).map(JSON.string)), "afterTrackId": JSON(tracks.last?.id), "count": 10])
                if l.items.isEmpty { app.show(key + "noMore") }
                withAnimation(.snappy) { tracks += l.items.map(\.track) }
                seen.formUnion(l.items.map(\.track.id))
            } catch { app.show(key + ((error as? CoreError)?.status == 429 ? "tooOften" : "failed"), error: true) }
            busy = false
        }
    }
    private func remove(_ i: Int) {
        let x = withAnimation(.snappy) { tracks.remove(at: i) }
        app.show(key + "removed", ["title": x.title]) { withAnimation(.snappy) { tracks.insert(x, at: min(i, tracks.count)) } }
    }
    private func save(_ p: DescribePreview) {
        saving = true
        let name = title.trimmed.isEmpty ? p.title : title.trimmed
        Task {
            do {
                let s: PlaylistSummary = try await app.core.api("POST", "/api/describe/save", ["brief": .init(model: p.brief), "title": .string(name), "description": .string(p.description), "trackIds": .array(tracks.map { .string($0.id) }), "weekly": .bool(weekly)])
                await app.library.load()
                app.show(key + "saved", ["title": name], icon: "check")
                app.router.back()
                app.router.go(.playlist(s.id))
            } catch { app.show(key + "saveFailed", error: true); saving = false }
        }
    }
}

extension String { var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) } }
