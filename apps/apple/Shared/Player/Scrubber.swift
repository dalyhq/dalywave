import SwiftUI

/// Форма волны трека: настоящая с сервера, а пока её нет — похожая на песню и всегда одна и та же для этого трека.
enum Peaks {
    static func bars(_ peaks: [Double], _ seed: String, _ count: Int) -> [Double] {
        guard count > 0 else { return [] }
        guard !peaks.isEmpty else { return synthetic(seed, count) }
        return (0..<count).map { i in
            let a = i * peaks.count / count, b = max(a + 1, (i + 1) * peaks.count / count)
            return min(1, max(0.08, peaks[min(a, peaks.count - 1)..<min(b, peaks.count)].max() ?? 0))
        }
    }

    static func synthetic(_ seed: String, _ count: Int) -> [Double] {
        var state = seed.utf8.reduce(UInt32(2_166_136_261)) { ($0 ^ UInt32($1)) &* 16_777_619 }
        func random() -> Double {
            state = state &+ 0x6d2b79f5
            var x = (state ^ (state >> 15)) &* (1 | state)
            x = (x &+ ((x ^ (x >> 7)) &* (61 | x))) ^ x
            return Double(x ^ (x >> 14)) / 4_294_967_296
        }
        let sections: [(Double, Double)] = [(0, 0.3), (0.08, 0.56), (0.24, 0.88), (0.37, 0.6), (0.5, 0.92), (0.64, 0.46), (0.74, 0.96), (0.9, 0.34), (0.97, 0.16)]
        let raw = (0..<count).map { i in
            let level = sections.last { Double(i) / Double(max(1, count - 1)) >= $0.0 }!.1
            return min(1, max(0.08, level * (0.7 + 0.3 * random()) + (random() - 0.5) * 0.1))
        }
        return raw.indices.map { (raw[$0] * 2 + raw[max(0, $0 - 1)] + raw[min(count - 1, $0 + 1)]) / 4 }
    }
}

/// Полоса перемотки волной: вести пальцем, отпустить — перемотать. Ромб — где начнётся переход.
struct Scrubber: View {
    var height: CGFloat = 38
    @Environment(AppModel.self) private var app
    @State private var drag: Double?

    private var transition: Double? {
        let now = app.player.now, total = app.player.duration
        guard now.hasNext, now.pending == nil, now.transition != "gapless", now.repeat != .one, total > 30_000 else { return nil }
        return Double(total - (now.transition == "smooth" ? 6400 : 4400)) / Double(total)
    }

    var body: some View {
        let player = app.player
        let accent = Accent.of(player.now.wave.settings.mood)
        TimelineView(.animation(minimumInterval: 0.1, paused: !player.position.moving && drag == nil)) { c in
            let total = max(1, player.duration)
            let ms = drag.map { Int($0 * Double(total)) } ?? player.positionMs(at: c.date)
            VStack(spacing: 6) {
                GeometryReader { g in
                    let bars = Peaks.bars(player.peaks, player.track?.id ?? "", max(1, Int(g.size.width / 4)))
                    Canvas { ctx, size in
                        let step = size.width / CGFloat(max(1, bars.count)), played = CGFloat(ms) / CGFloat(total) * size.width
                        var (before, after) = (Path(), Path())
                        for (i, v) in bars.enumerated() {
                            let h = max(4, v * size.height), x = (CGFloat(i) + 0.5) * step
                            let bar = Path(roundedRect: CGRect(x: x - 1.2, y: (size.height - h) / 2, width: 2.4, height: h), cornerRadius: 1.2)
                            if x <= played { before.addPath(bar) } else { after.addPath(bar) }
                        }
                        ctx.fill(after, with: .color(Ink.text1.opacity(0.24)))
                        ctx.fill(before, with: .color(Ink.text1))
                    }
                    .overlay(alignment: .topLeading) {
                        if let transition {
                            RoundedRectangle(cornerRadius: 1.5).fill(accent).frame(width: 7, height: 7).rotationEffect(.degrees(45))
                                .offset(x: transition * g.size.width - 3.5, y: -8)
                        }
                    }
                    .contentShape(.rect.inset(by: -10))
                    .gesture(DragGesture(minimumDistance: 0).onChanged { drag = min(1, max(0, $0.location.x / g.size.width)) }.onEnded { _ in
                        if let drag { player.seek(to: Int(drag * Double(total))) }
                        drag = nil
                    })
                }
                .frame(height: height).scaleEffect(y: drag == nil ? 1 : 1.12).animation(.snappy, value: drag == nil)
                HStack {
                    Text(Format.clock(ms))
                    Spacer()
                    Text("−" + Format.clock(max(0, total - ms)))
                }
                .font(.onest(13, .regular, relativeTo: .caption)).monospacedDigit().foregroundStyle(Ink.text2)
            }
            .accessibilityElement(children: .ignore).accessibilityLabel(t("player.seek"))
            .accessibilityValue(t("components.music.Scrubber.valueText", ["pos": Format.clock(ms), "dur": Format.clock(total)]))
            .accessibilityAdjustableAction { player.seek(to: min(total, max(0, ms + ($0 == .increment ? 10_000 : -10_000)))) }
        }
        .sensoryFeedback(.selection, trigger: drag == nil)
    }
}

/// Полоса по вкусу: волна или линия.
struct PlayerScrubber: View {
    var body: some View { if Prefs.shared.scrubber == .line { ThinScrubber() } else { Scrubber() } }
}

struct ThinScrubber: View {
    @Environment(AppModel.self) private var app
    @State private var drag: Double?
    var body: some View {
        let player = app.player
        TimelineView(.animation(minimumInterval: 0.25, paused: !player.position.moving && drag == nil)) { c in
            let total = max(1, player.duration), ms = drag.map { Int($0 * Double(total)) } ?? player.positionMs(at: c.date)
            VStack(spacing: 8) {
                GeometryReader { g in
                    ZStack(alignment: .leading) { Ink.text1.opacity(0.24); Ink.text1.frame(width: g.size.width * Double(ms) / Double(total)) }
                        .frame(height: drag == nil ? 6 : 10).clipShape(.capsule).frame(maxHeight: .infinity).contentShape(.rect)
                        .gesture(DragGesture(minimumDistance: 0).onChanged { drag = min(1, max(0, $0.location.x / g.size.width)) }.onEnded { _ in if let drag { player.seek(to: Int(drag * Double(total))) }; drag = nil })
                }
                .frame(height: 38).animation(.snappy, value: drag == nil)
                HStack { Text(Format.clock(ms)); Spacer(); Text("−" + Format.clock(max(0, total - ms))) }.font(.onest(13, .regular, relativeTo: .caption)).monospacedDigit().foregroundStyle(Ink.text2)
            }
            .accessibilityElement(children: .ignore).accessibilityLabel(t("player.seek"))
            .accessibilityValue(t("components.music.Scrubber.valueText", ["pos": Format.clock(ms), "dur": Format.clock(total)]))
            .accessibilityAdjustableAction { player.seek(to: min(total, max(0, ms + ($0 == .increment ? 10_000 : -10_000)))) }
        }
        .sensoryFeedback(.selection, trigger: drag == nil)
    }
}
