import SwiftUI

/// «Послушать припев»: ~15 секунд с припева. Очередь и история не трогаются: играющее ждёт на паузе
/// и потом продолжается с того же места. Любое обычное включение заканчивает отрывок.
@MainActor @Observable
final class Hook {
    private(set) var track: Track?
    private(set) var from = Date.now
    private(set) var length = 15.0
    /// Ищем место и звук.
    private(set) var loading = false
    @ObservationIgnored private var run: Task<Void, Never>?

    func start(_ x: Track, _ app: AppModel) {
        if track?.id == x.id { return }
        run?.cancel()
        withAnimation(.snappy) { (track, loading) = (x, true) }
        run = Task {
            do {
                let hook = try await app.core.get("/api/tracks/\(x.id)/hook", as: TrackHook.self)
                guard !Task.isCancelled else { return }
                let on = hook.ready ? await app.player.preview(x, startMs: hook.startMs) : false
                guard !Task.isCancelled else { return }
                guard on else { stop(app); app.show("hook.unavailable"); return }
                (length, from, loading) = (Double(hook.lengthMs) / 1000, .now, false)
                await fade(app, 0, 1, 250)
                try? await Task.sleep(for: .milliseconds(max(1000, hook.lengthMs - 1450)))
                await fade(app, 1, 0, 1200)
                if !Task.isCancelled { stop(app) }
            } catch { if !Task.isCancelled { stop(app); app.show("hook.failed", error: true) } }
        }
    }

    /// Отрывок кончился или закрыт: играющее до него продолжается.
    func stop(_ app: AppModel, resume: Bool? = nil) {
        guard track != nil else { return }
        close()
        app.player.stopPreview(resume: resume)
    }
    /// Плеер уже занялся другим — остаётся убрать плашку.
    func close() {
        run?.cancel()
        withAnimation(.snappy) { (track, loading) = (nil, false) }
    }
    func listen(_ app: AppModel) {
        guard let x = track else { return }
        stop(app, resume: false)
        app.player.play([x], from: PlayFrom(title: x.title))
    }

    private func fade(_ app: AppModel, _ from: Double, _ to: Double, _ ms: Int) async {
        for k in 0...10 where !Task.isCancelled {
            app.core.send("player.previewControl", ["gain": .number(from + (to - from) * Double(k) / 10)])
            try? await Task.sleep(for: .milliseconds(ms / 10))
        }
    }
}

/// Плашка над плеером, пока звучит отрывок.
struct HookBar: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        if let x = app.hook.track {
            HStack(spacing: 12) {
                Cover(image: x.album?.image, size: 44, radius: 8)
                VStack(alignment: .leading, spacing: 2) {
                    Text(x.title).font(.rowTitle).foregroundStyle(Ink.text1).lineLimit(1)
                    Text(x.artistLine).font(.caption2).foregroundStyle(Ink.text3).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Button(t("hook.play")) { app.hook.listen(app) }.font(.onest(15, .semibold)).foregroundStyle(Ink.text1).buttonStyle(.quiet).frame(minHeight: 44)
                Button { app.hook.stop(app) } label: { Image(systemName: "xmark").font(.system(size: 14, weight: .medium)).foregroundStyle(Ink.text3).frame(width: 36, height: 44).contentShape(.rect) }
                    .buttonStyle(.quiet).accessibilityLabel(t("hook.close"))
            }
            .padding(.leading, 10).padding(.trailing, 8).padding(.vertical, 8)
            .overlay(alignment: .bottomLeading) {
                TimelineView(.animation(minimumInterval: 1 / 30, paused: app.hook.loading)) { c in
                    let done = app.hook.loading ? 0 : min(1, c.date.timeIntervalSince(app.hook.from) / app.hook.length)
                    Rectangle().fill(Accent.of(app.player.now.wave.settings.mood)).frame(height: 2).scaleEffect(x: max(0, done), anchor: .leading)
                }
                .accessibilityHidden(true)
            }
            .background(Ink.sheetSolid).clipShape(.rect(cornerRadius: 18))
            .overlay { RoundedRectangle(cornerRadius: 18).strokeBorder(Ink.line) }.shadow(color: .black.opacity(0.3), radius: 18, y: 8)
            .transition(.move(edge: .bottom).combined(with: .opacity))
            .accessibilityElement(children: .contain).accessibilityLabel(t("hook.title"))
            .onChange(of: app.player.now.preview) { if $0 == x.id, $1 != x.id { app.hook.close() } }
        }
    }
}
