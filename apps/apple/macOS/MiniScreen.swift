import SwiftUI

/// Мини-плеер: другой вид того же плеера. Окно тянется за любое пустое место.
struct MiniScreen: View {
    var back: () -> Void
    @Environment(AppModel.self) private var app
    @State private var over = false
    var body: some View {
        let x = app.player.track, now = app.player.now
        VStack(spacing: 6) {
            HStack(spacing: 14) {
                Cover(image: x?.album?.image, size: 76, radius: 10)
                VStack(alignment: .leading, spacing: 6) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(x?.fullTitle ?? t("pages.mini.nothing")).font(.onest(15, .semibold)).foregroundStyle(Ink.text1)
                        if let x { Text(x.artistLine).font(.onest(13)).foregroundStyle(Ink.text2) }
                    }
                    .lineLimit(1).padding(.trailing, 24)
                    HStack(spacing: 14) {
                        Button { app.player.previous() } label: { Image(systemName: "backward.end.fill") }.accessibilityLabel(t("pages.mini.prev"))
                        Button { app.player.toggle() } label: { Image(systemName: now.playing ? "pause.fill" : "play.fill").font(.system(size: 22)).frame(width: 28) }.accessibilityLabel(t(now.playing ? "pages.mini.pause" : "pages.mini.play"))
                        Button { app.player.next() } label: { Image(systemName: "forward.end.fill") }.accessibilityLabel(t("pages.mini.next"))
                    }
                    .font(.system(size: 16)).foregroundStyle(Ink.text1).buttonStyle(.quiet).disabled(x == nil)
                }
                Spacer(minLength: 0)
            }
            .overlay(alignment: .topTrailing) {
                Button(action: back) { Image(systemName: "arrow.up.left.and.arrow.down.right").font(.system(size: 12, weight: .semibold)).foregroundStyle(Ink.text2).frame(width: 24, height: 24).contentShape(.rect) }
                    .buttonStyle(.quiet).opacity(over ? 1 : 0).accessibilityLabel(t("pages.mini.back")).help(t("pages.mini.back"))
            }
            LineScrubber().disabled(x == nil)
        }
        .padding(.horizontal, 14).padding(.top, 14).padding(.bottom, 8).frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { Ink.ink2; WindowDrag() }
        .onHover { over = $0 }.preferredColorScheme(Prefs.shared.scheme)
    }
}
