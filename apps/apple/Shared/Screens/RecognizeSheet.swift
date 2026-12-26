import SwiftUI

/// Окно распознавания: слушаем → нашли → слушать, в любимые, волна.
struct RecognizeSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var open
    private let key = "components.recognize.Layer."
    var body: some View {
        let rec = app.recognizer
        VStack(spacing: 22) {
            Spacer(minLength: 0)
            if case .found(let r) = rec.phase { found(r) }
            else {
                Orb(live: rec.phase == .listening || rec.phase == .resolving, symbol: rec.phase == .failed("permission") ? "mic.slash.fill" : "mic.fill")
                VStack(spacing: 6) { Text(title).font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1); if let sub { Text(sub).font(.onest(16)).foregroundStyle(Ink.text2) } }.multilineTextAlignment(.center)
            }
            Spacer(minLength: 0)
            if again { Button { app.recognizer.start(app) } label: { Text(t(key + "again")).frame(maxWidth: .infinity) }.buttonStyle(.solid) }
            Button(t(key + (rec.phase == .listening || rec.phase == .resolving ? "cancel" : "close"))) { dismiss() }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text2).frame(minHeight: 44)
        }
        .padding(24).frame(maxWidth: 460).frame(maxWidth: .infinity)
        .presentationDetents([.large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
        .sensoryFeedback(trigger: rec.phase) { if case .found = $1 { .success } else if $1 == .nomatch { .warning } else { nil } }
        .onAppear { if case .found = rec.phase {} else { rec.start(app) } }
        .onDisappear { rec.stop() }
    }
    private var again: Bool { switch app.recognizer.phase { case .nomatch, .failed: true; default: false } }
    private var title: String {
        switch app.recognizer.phase { case .resolving: t(key + "found"); case .nomatch: t(key + "noMatch"); case .failed(let c): t(key + "fail.\(c).title"); default: t(key + "listening") }
    }
    private var sub: String? {
        switch app.recognizer.phase { case .resolving: app.recognizer.heard.map { "\($0.artist) — \($0.title)" }; case .nomatch: t(key + "closer"); case .failed(let c): t(key + "fail.\(c).text"); default: nil }
    }

    @ViewBuilder private func found(_ r: Recognition) -> some View {
        let x = r.track
        Group { if let x { Cover(image: x.album?.image, size: 240, radius: 20) } else { RemoteImage(url: r.artworkUrl.flatMap(URL.init)).frame(width: 240, height: 240).background { Ink.fill2.overlay { Image(systemName: "music.note").font(.system(size: 64)).foregroundStyle(Ink.text3) } }.clipShape(.rect(cornerRadius: 20)) } }
            .shadow(color: .black.opacity(0.4), radius: 28, y: 14)
        VStack(spacing: 4) { Text(x?.title ?? r.title).font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1); Text(x?.artistLine ?? r.artist).font(.onest(17)).foregroundStyle(Ink.text2) }.multilineTextAlignment(.center)
        if let x {
            Button { app.player.play([x], from: PlayFrom(type: .library, title: t(key + "recognized"))); dismiss() } label: { Label(t(key + "play"), systemImage: "play.fill").frame(maxWidth: .infinity) }.buttonStyle(.solid)
            HStack(spacing: 28) {
                let liked = app.library.isLiked(x)
                small(liked ? "heart.fill" : "heart", t(key + (liked ? "liked" : "like"))) { app.player.like(x) }
                small("text.badge.plus", t(key + "playlist")) { app.router.sheet = .addToPlaylist([x]) }
                small("dot.radiowaves.left.and.right", t(key + "wave")) { app.player.startWave(seed: ["type": "track", "id": .string(x.id)], title: x.title); dismiss() }
            }
        } else {
            Text(t(key + "missing")).font(.onest(16)).foregroundStyle(Ink.text2)
            Button { (app.router.tab, app.router.query) = (.search, "\(r.artist) \(r.title)"); dismiss() } label: { Text(t(key + "search")).frame(maxWidth: .infinity) }.buttonStyle(.solid)
        }
    }
    private func small(_ symbol: String, _ label: String, _ act: @escaping () -> Void) -> some View { Button(action: act) { Image(systemName: symbol).font(.system(size: 22)).frame(width: 52, height: 52) }.buttonStyle(.quiet).foregroundStyle(Ink.text1).accessibilityLabel(label) }
}

/// Круги расходятся, пока идёт запись.
private struct Orb: View {
    var live: Bool
    var symbol: String
    @Environment(\.accessibilityReduceMotion) private var still
    var body: some View {
        TimelineView(.animation(paused: !live || still)) { c in
            let time = c.date.timeIntervalSinceReferenceDate
            ZStack {
                ForEach(0..<3, id: \.self) { i in
                    let k = (time / 2.4 + Double(i) / 3).truncatingRemainder(dividingBy: 1)
                    Circle().strokeBorder(Ink.text1.opacity(live && !still ? 0.35 * (1 - k) : 0), lineWidth: 1.5).scaleEffect(0.5 + 0.5 * k)
                }
                Circle().fill(Ink.text1).frame(width: 116, height: 116)
                Image(systemName: symbol).font(.system(size: 42, weight: .medium)).foregroundStyle(Ink.sheetSolid)
            }
            .frame(width: 260, height: 260)
        }
        .accessibilityHidden(true)
    }
}

/// «Распознанное» — в пустом поиске.
struct RecognizeHistory: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let items = app.recognizer.history
        Group {
            if !items.isEmpty {
                ShelfRow(title: t("components.recognize.History.title")) {
                    ForEach(items, id: \.id) { r in
                        Button { app.recognizer.show(r); app.router.sheet = .recognize } label: {
                            VStack(alignment: .leading, spacing: 8) {
                                if let x = r.track { Cover(image: x.album?.image, size: 120, radius: 12) } else { RemoteImage(url: r.artworkUrl.flatMap(URL.init)).frame(width: 120, height: 120).background(Ink.fill2).clipShape(.rect(cornerRadius: 12)) }
                                VStack(alignment: .leading, spacing: 2) { Text(r.track?.title ?? r.title).font(.onest(14, .medium)).foregroundStyle(Ink.text1); Text(r.track?.artistLine ?? r.artist).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
                            }
                            .frame(width: 120, alignment: .leading)
                        }
                        .buttonStyle(.quiet).contextMenu { Button(t("components.recognize.History.remove"), systemImage: "trash", role: .destructive) { app.recognizer.remove(r, app) } }
                    }
                }
            }
        }
        .task { if app.canRecognize { await app.recognizer.loadHistory(app) } }
    }
}
