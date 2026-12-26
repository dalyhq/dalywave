import SwiftUI

/// Шапка альбома, плейлиста и любимых: обложка, название, «Слушать» и «Перемешать».
struct CollectionHeader<Art: View, Menu: View, Line: View>: View {
    var title: String
    var meta: String
    var text = ""
    var source: PlayFrom
    var tracks: [Track]
    /// Скачать всё: вид и id закрепления.
    var pin: (Library.Kind, String)?
    /// Собрано не всё (длинный список): `nil` — играть то, что уже есть.
    var play: ((_ shuffle: Bool) -> Void)?
    @ViewBuilder var line: Line
    @ViewBuilder var art: (CGFloat) -> Art
    @ViewBuilder var menu: Menu
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        Group {
            if width == .compact {
                VStack(spacing: 18) {
                    art(240).shadow(color: .black.opacity(0.28), radius: 28, y: 14)
                    VStack(spacing: 5) { words(.center) }
                    HStack(spacing: 10) { buttons }
                }
                .frame(maxWidth: .infinity)
            } else {
                HStack(alignment: .bottom, spacing: 32) {
                    art(232).shadow(color: .black.opacity(0.28), radius: 28, y: 14)
                    VStack(alignment: .leading, spacing: 8) {
                        words(.leading)
                        HStack(spacing: 10) { buttons }.frame(maxWidth: 460).padding(.top, 12)
                    }
                    Spacer(minLength: 0)
                }
            }
        }
        .screenPadding().padding(.top, 8).padding(.bottom, 14)
    }

    @ViewBuilder private func words(_ align: TextAlignment) -> some View {
        Text(title).font(.onest(width == .compact ? 26 : 38, .bold, relativeTo: .title)).foregroundStyle(Ink.text1).multilineTextAlignment(align).accessibilityAddTraits(.isHeader)
        line.font(.onest(16, .medium)).foregroundStyle(Ink.text1)
        Text(meta).font(.caption2).foregroundStyle(Ink.text3).multilineTextAlignment(align)
        if !text.isEmpty { Text(text).font(.onest(14)).foregroundStyle(Ink.text2).multilineTextAlignment(align).lineLimit(3) }
    }

    @ViewBuilder private var buttons: some View {
        let mine = source.id.map { app.player.isSource(source.type, $0) } ?? (app.player.now.context?.type == source.type)
        let playing = mine && app.player.isPlaying
        Button { mine ? app.player.toggle() : start(false) } label: { Label(t(playing ? "common.pause" : "common.play"), systemImage: playing ? "pause.fill" : "play.fill") }.buttonStyle(CapsuleButtonStyle(solid: true))
        // На телефоне длинное слово не помещается ни на одном языке — там одна иконка
        if width == .compact { Button { start(true) } label: { Image(systemName: "shuffle").font(.system(size: 17, weight: .medium)).foregroundStyle(Ink.text1).frame(width: 46, height: 46).background(Ink.fill2, in: .circle) }.buttonStyle(.quiet).accessibilityLabel(t("common.shuffle")) }
        else { Button { start(true) } label: { Label(t("common.shuffle"), systemImage: "shuffle") }.buttonStyle(CapsuleButtonStyle(solid: false)) }
        if let pin { DownloadButton(kind: pin.0, id: pin.1) }
        SwiftUI.Menu { menu } label: { Image(systemName: "ellipsis").font(.system(size: 18)).foregroundStyle(Ink.text1).frame(width: 46, height: 46).background(Ink.fill2, in: .circle) }
            .accessibilityLabel(t("common.more"))
    }

    private func start(_ shuffle: Bool) {
        if let play { play(shuffle) } else { app.player.play(tracks, from: source, shuffle: shuffle) }
    }
}
struct CapsuleButtonStyle: ButtonStyle {
    var solid: Bool
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.labelStyle(TightLabel()).font(.onest(16, .semibold)).lineLimit(1).minimumScaleFactor(0.8)
            .foregroundStyle(solid ? Ink.onLight : Ink.text1).padding(.horizontal, 12).frame(maxWidth: .infinity, minHeight: 46)
            .background(solid ? Ink.text1 : Ink.fill2, in: .capsule).opacity(!enabled ? 0.4 : configuration.isPressed ? 0.75 : 1)
    }
}
private struct TightLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View { HStack(spacing: 7) { configuration.icon.font(.system(size: 15, weight: .bold)); configuration.title } }
}

/// «Скачать»: стрелка → кольцо с долей → галочка.
struct DownloadButton: View {
    var kind: Library.Kind
    var id: String
    @Environment(AppModel.self) private var app
    var body: some View {
        let pin = app.library.pin(kind, id)
        let part = pin.map { Double($0.tracksReady) / Double(max(1, $0.tracksTotal)) } ?? 0
        Button { app.library.pin(kind, id, pin == nil) } label: {
            ZStack {
                if pin != nil, part < 1 { Circle().stroke(Ink.line, lineWidth: 2.5).padding(3); Circle().trim(to: max(0.03, part)).stroke(Ink.text1, style: .init(lineWidth: 2.5, lineCap: .round)).rotationEffect(.degrees(-90)).padding(3) }
                Image(systemName: pin == nil ? "arrow.down" : part < 1 ? "stop.fill" : "checkmark").font(.system(size: pin != nil && part < 1 ? 11 : 17, weight: .semibold)).contentTransition(.symbolEffect(.replace))
            }
            .foregroundStyle(Ink.text1).frame(width: 46, height: 46).background(Ink.fill2, in: .circle)
        }
        .buttonStyle(.quiet).accessibilityLabel(t(pin == nil ? "offline.downloadAll" : "offline.remove"))
        .accessibilityValue(pin == nil ? "" : "\(Int(part * 100))%")
    }
}

/// Список треков одного источника.
struct TrackLines: View {
    var tracks: [Track]
    var source: PlayFrom
    var numbered = false
    var body: some View {
        ForEach(Array(tracks.enumerated()), id: \.offset) { i, x in
            TrackLine(tracks: tracks, index: i, source: source, number: numbered ? x.trackPosition ?? i + 1 : nil)
        }
    }
}
struct TrackLine: View {
    var tracks: [Track]
    var index: Int
    var source: PlayFrom
    var number: Int?
    @Environment(AppModel.self) private var app
    var body: some View {
        TrackRow(track: tracks[index], number: number) {
            // Нажали на играющий — пауза, а не с начала
            if app.player.track?.id == tracks[index].id, app.player.now.context?.type == source.type { app.player.toggle() }
            else { app.player.play(tracks, from: source, at: index) }
        }
        .screenPadding().trackDrag([tracks[index].id], app)
    }
}

/// Сетка карточек: на телефоне две в ряд, шире — сколько поместится.
struct CardGrid<Content: View>: View {
    @ViewBuilder var content: Content
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        LazyVGrid(columns: width == .compact ? [GridItem(.flexible(), spacing: 14), GridItem(.flexible())] : [GridItem(.adaptive(minimum: 158, maximum: 220), spacing: 20)], alignment: .leading, spacing: 22) { content }.screenPadding()
    }
}

/// Строка списка с обложкой: альбом, плейлист, артист.
struct CoverRow<Art: View>: View {
    var title: String
    var subtitle: String
    var route: Route
    var pinned = false
    @ViewBuilder var art: Art
    var body: some View {
        NavigationLink(value: route) {
            HStack(spacing: 14) {
                art
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).font(.rowTitle).foregroundStyle(Ink.text1)
                    Text(subtitle).font(.caption2).foregroundStyle(Ink.text3)
                }
                .lineLimit(1)
                Spacer(minLength: 0)
                if pinned { Image(systemName: "pin.fill").font(.system(size: 13)).foregroundStyle(Ink.text3).accessibilityLabel(t("nav.pinned")) }
            }
            .frame(minHeight: 68).contentShape(.rect)
        }
        .buttonStyle(.quiet).screenPadding()
    }
}
