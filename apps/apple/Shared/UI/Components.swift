import SwiftUI

/// Заголовок полки; со стрелкой, если ведёт дальше.
struct SectionTitle: View {
    var title: String
    var route: Route?
    init(_ title: String, route: Route? = nil) { (self.title, self.route) = (title, route) }
    var body: some View {
        if let route { NavigationLink(value: route) { label }.buttonStyle(.quiet) } else { label }
    }
    private var label: some View {
        HStack(spacing: 6) {
            Text(title).font(.section).foregroundStyle(Ink.text1)
            if route != nil { Image(systemName: "chevron.right").font(.system(size: 13, weight: .bold)).foregroundStyle(Ink.text3) }
        }
        .frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader)
    }
}

/// Полка: заголовок и карточки в ряд, края карточек уходят за экран.
struct ShelfRow<Content: View>: View {
    var title: String
    var route: Route?
    @ViewBuilder var content: Content
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionTitle(title, route: route).screenPadding()
            ScrollView(.horizontal) { LazyHStack(alignment: .top, spacing: width == .compact ? 14 : 20) { content }.scrollTargetLayout() }
                .scrollIndicators(.never).scrollTargetBehavior(.viewAligned).scrollClipDisabled()
                .contentMargins(.horizontal, width == .compact ? 20 : 32, for: .scrollContent)
        }
    }
}

/// Карточка полки: обложка и две строки.
struct Card<Art: View>: View {
    var title: String
    var subtitle: String
    var route: Route
    var centered = false
    var size: CGFloat?
    @ViewBuilder var art: Art
    var body: some View {
        NavigationLink(value: route) {
            VStack(alignment: centered ? .center : .leading, spacing: 2) {
                art.padding(.bottom, 7)
                Text(title).font(.onest(14, .medium)).foregroundStyle(Ink.text1)
                Text(subtitle).font(.onest(13)).foregroundStyle(Ink.text3)
            }
            .lineLimit(1).frame(width: size, alignment: centered ? .center : .leading)
        }
        .buttonStyle(.quiet).accessibilityElement(children: .combine)
    }
}

/// Карточка полки: 148 на телефоне, 164 шире.
struct ShelfCard: View {
    var item: ShelfItem
    @Environment(\.horizontalSizeClass) private var width
    private var size: CGFloat { width == .compact ? 148 : 164 }
    var body: some View {
        switch item {
        case .album(let a): AlbumCard(album: a, size: size)
        case .artist(let a): ArtistCard(artist: a, size: size)
        case .playlist(let p): PlaylistCard(playlist: p, size: size)
        case .track(let x): TrackCard(track: x, size: size)
        case .unknown: EmptyView()
        }
    }
}

struct AlbumCard: View {
    var album: AlbumSummary
    var size: CGFloat?
    var subtitle: String?
    var body: some View {
        Card(title: album.title, subtitle: subtitle ?? album.artist.name, route: .album(album.id), size: size) { Cover(image: album.image, size: size) }
            .contextMenu { AlbumMenu(album: album) }
    }
}
struct ArtistCard: View {
    var artist: ArtistSummary
    var size: CGFloat?
    var body: some View {
        Card(title: artist.name, subtitle: t("pages.artist._id.title"), route: .artist(artist.id), centered: true, size: size) {
            Cover(image: artist.image, size: size, round: true, symbol: "person.fill")
        }
        .contextMenu { ArtistMenu(artist: artist) }
    }
}
struct PlaylistCard: View {
    var playlist: PlaylistSummary
    var size: CGFloat?
    var body: some View {
        Card(title: playlist.name, subtitle: playlist.kindLine, route: .playlist(playlist.id), size: size) { PlaylistCover(playlist: playlist, size: size) }
            .contextMenu { PlaylistMenu(playlist: playlist) }
    }
}
struct TrackCard: View {
    var track: Track
    var size: CGFloat?
    @Environment(AppModel.self) private var app
    var body: some View {
        Button { app.player.play([track], from: PlayFrom(type: .library, title: track.title)) } label: {
            VStack(alignment: .leading, spacing: 2) {
                Cover(image: track.album?.image, size: size).padding(.bottom, 7)
                Text(track.title).font(.onest(14, .medium)).foregroundStyle(Ink.text1)
                Text(track.artistLine).font(.onest(13)).foregroundStyle(Ink.text3)
            }
            .lineLimit(1).frame(width: size, alignment: .leading)
        }
        .buttonStyle(.quiet).trackMenu(track, app: app)
    }
}

extension PlaylistSummary {
    /// Имя подборки переводится: сервер присылает его по-русски.
    var name: String { MixTitle.translate(title) }
    var kindLine: String {
        t(kind == .user || kind == .system ? "pages.library.kind.playlist" : kind == .smart ? "pages.library.kind.smart" : "pages.library.kind.mix")
    }
    var line: String { "\(kindLine) · \(Format.count(tracksCount, "track"))" }
}

/// Имена миксов сервер собирает по-русски (apps/ui/app/utils/mixTitles.ts).
enum MixTitle {
    static func translate(_ title: String) -> String {
        guard Words.shared.code != "ru" else { return title }
        if let n = title.firstMatch(of: /^Микс дня (\d+)$/)?.1 { return t("utils.mixTitles.dailyMix", ["n": String(n)]) }
        switch title {
        case "Открытия недели": return t("utils.mixTitles.title.discover_weekly")
        case "На повторе": return t("utils.mixTitles.title.on_repeat")
        case "Старые хиты на повторе": return t("utils.mixTitles.title.repeat_rewind")
        default: return title
        }
    }
}

/// Столбики у играющего трека.
struct PlayingBars: View {
    var playing: Bool
    var color: Color
    @Environment(\.accessibilityReduceMotion) private var still
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 20, paused: !playing || still)) { c in
            let time = c.date.timeIntervalSinceReferenceDate
            HStack(alignment: .bottom, spacing: 2.5) {
                ForEach(0..<3) { i in
                    let wave = 0.5 + 0.5 * sin(time * [5.1, 6.7, 4.3][i] + Double(i) * 1.9)
                    Capsule().fill(color).frame(width: 3, height: playing ? 4 + 10 * wave : 4)
                }
            }
            .frame(width: 14, height: 14, alignment: .bottom)
        }
        .accessibilityHidden(true)
    }
}

/// Строка трека: обложка или номер, название, исполнитель и меню.
struct TrackRow: View {
    var track: Track
    var number: Int?
    /// Вторая строка вместо исполнителя.
    var subtitle: String?
    var showTime = false
    var action: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        let playing = app.player.track?.id == track.id
        let status = app.library.status(track)
        let dim = status == .unavailable || (!app.library.offline.online && app.library.downloads[track.id]?.state != "ready" && !app.library.offline.synced)
        HStack(spacing: 12) {
            Button(action: action) {
                HStack(spacing: 12) {
                    if let number {
                        ZStack {
                            if playing { PlayingBars(playing: app.player.isPlaying, color: Accent.of(app.player.now.wave.settings.mood)) }
                            else { Text("\(number)").font(.onest(15)).monospacedDigit().foregroundStyle(Ink.text3) }
                        }
                        .frame(width: 28)
                    } else { Cover(image: track.album?.image, size: 48, radius: 8) }
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text(track.fullTitle).font(.rowTitle).foregroundStyle(playing ? Accent.of(app.player.now.wave.settings.mood) : Ink.text1)
                            if track.explicit { ExplicitMark() }
                        }
                        HStack(spacing: 5) {
                            DownloadMark(state: app.library.downloads[track.id]?.state)
                            Text(subtitle ?? track.artistLine).font(.caption2).foregroundStyle(Ink.text3)
                        }
                    }
                    .lineLimit(1)
                    Spacer(minLength: 0)
                    if playing, number == nil { PlayingBars(playing: app.player.isPlaying, color: Accent.of(app.player.now.wave.settings.mood)) }
                    if app.library.isLiked(track) { Image(systemName: "heart.fill").font(.system(size: 14)).foregroundStyle(Accent.of(app.player.now.wave.settings.mood)).accessibilityLabel(t("player.liked")) }
                    if showTime || width == .regular { Text(Format.clock(track.durationMs)).font(.caption2).monospacedDigit().foregroundStyle(Ink.text3) }
                }
                .contentShape(.rect)
            }
            .buttonStyle(.quiet)
            Menu { TrackMenu(track: track) } label: {
                Image(systemName: "ellipsis").font(.system(size: 17)).foregroundStyle(Ink.text3).frame(width: 36, height: 44).contentShape(.rect)
            }
            .accessibilityLabel(t("common.more"))
        }
        .frame(minHeight: 62).opacity(dim ? 0.45 : 1).trackMenu(track, app: app)
    }
}

struct ExplicitMark: View {
    var body: some View {
        Text(verbatim: "E").font(.system(size: 9, weight: .bold)).foregroundStyle(Ink.text3).frame(width: 14, height: 14)
            .background(Ink.fill3, in: .rect(cornerRadius: 3)).accessibilityLabel(t("common.explicit"))
    }
}

struct DownloadMark: View {
    var state: String?
    var body: some View {
        switch state {
        case "ready": Image(systemName: "arrow.down.circle.fill").font(.system(size: 11)).foregroundStyle(Ink.success).accessibilityLabel(t("offline.track.ready"))
        case "downloading", "queued": Image(systemName: "arrow.down.circle").font(.system(size: 11)).foregroundStyle(Ink.text3).accessibilityLabel(t("offline.track.queued"))
        default: EmptyView()
        }
    }
}

/// Вкладки словами: выбранная ярче, без подложек.
struct TextTabs<Value: Hashable>: View {
    var items: [(Value, String)]
    @Binding var selection: Value
    var edge: CGFloat?
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        let edge = edge ?? (width == .compact ? 20 : 32)
        // Не помещаются — сначала сдвигаются ближе, и только потом прокручиваются
        ViewThatFits(in: .horizontal) {
            row(22).padding(.horizontal, edge).frame(maxWidth: .infinity, alignment: .leading)
            row(12).padding(.horizontal, edge).frame(maxWidth: .infinity, alignment: .leading)
            ScrollView(.horizontal) { row(22) }.scrollIndicators(.never).contentMargins(.horizontal, edge, for: .scrollContent)
        }
    }

    private func row(_ spacing: CGFloat) -> some View {
        HStack(spacing: spacing) {
            ForEach(items, id: \.0) { value, name in
                Button { withAnimation(.snappy(duration: 0.2)) { selection = value } } label: {
                    Text(name).font(.onest(16, selection == value ? .semibold : .regular)).lineLimit(1).fixedSize().foregroundStyle(selection == value ? Ink.text1 : Ink.text3).frame(height: 44)
                }
                .buttonStyle(.quiet).accessibilityAddTraits(selection == value ? .isSelected : [])
            }
        }
    }
}

/// Круглая кнопка «играть».
struct PlayButton: View {
    var playing = false
    var loading = false
    var size: CGFloat = 64
    var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack {
                Circle().fill(Ink.text1)
                if loading { ProgressView().tint(Ink.onLight) }
                else { Image(systemName: playing ? "pause.fill" : "play.fill").font(.system(size: size * 0.4)).foregroundStyle(Ink.onLight).offset(x: playing ? 0 : size * 0.03).contentTransition(.symbolEffect(.replace)) }
            }
            .frame(width: size, height: size)
        }
        .buttonStyle(.quiet).sensoryFeedback(.impact(weight: .light), trigger: playing).accessibilityLabel(t(playing ? "common.pause" : "common.play"))
    }
}

/// Уведомления внизу: коротко, с отменой или действием.
struct Toasts: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        VStack(spacing: 8) {
            HookBar()
            ForEach(app.toasts) { x in
                HStack(spacing: 14) {
                    Text(t(x.key, (x.args ?? [:]).mapValues { $0.string ?? $0.int.map(String.init) ?? "" }))
                        .font(.onest(15, .medium)).foregroundStyle(Ink.text1).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
                    if let a = x.action { button(t(a.key, (a.args ?? [:]).compactMapValues(\.string))) { app.act(a.id, from: x) } }
                    else if let u = x.undo { button(t("common.undo")) { app.act(u, from: x) } }
                }
                .padding(.horizontal, 18).padding(.vertical, 13).background(Ink.sheetSolid, in: .rect(cornerRadius: 18))
                .overlay { RoundedRectangle(cornerRadius: 18).strokeBorder(Ink.line) }.shadow(color: .black.opacity(0.3), radius: 18, y: 8)
                .onTapGesture { app.dismiss(x.id) }
                .transition(.move(edge: .bottom).combined(with: .opacity)).accessibilityElement(children: .combine)
            }
        }
        .frame(maxWidth: 460).padding(.horizontal, 16)
    }
    private func button(_ title: String, _ action: @escaping () -> Void) -> some View {
        Button(title, action: action).font(.onest(15, .semibold)).foregroundStyle(Accent.of(app.player.now.wave.settings.mood)).buttonStyle(.quiet)
    }
}

/// Знак DalyWave: волна-«W».
struct Mark: Shape {
    func path(in r: CGRect) -> Path {
        let s = min(r.width, r.height) / 100
        func p(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: r.minX + x * s, y: r.minY + y * s) }
        var w = Path()
        w.move(to: p(16, 31))
        w.addCurve(to: p(33, 69), control1: p(18.83, 37.33), control2: p(27.33, 67.33))
        w.addCurve(to: p(50, 41), control1: p(38.67, 70.67), control2: p(44.33, 41))
        w.addCurve(to: p(67, 69), control1: p(55.67, 41), control2: p(61.33, 70.67))
        w.addCurve(to: p(84, 31), control1: p(72.67, 67.33), control2: p(81.17, 37.33))
        return w.strokedPath(StrokeStyle(lineWidth: 11.5 * s, lineCap: .round))
    }
}

/// Почему волна поставила трек: сервер присылает подпись по-русски (crates/server/src/reco/rank.rs).
enum Why {
    static func text(_ s: String?) -> String? {
        guard let s, Words.shared.code != "ru" else { return s }
        let fixed = ["Давно не слушали": "forgotten", "Новинка из подписок": "newFollowed", "Вы часто слушаете": "often", "Из любимого": "favorite", "Популярное у слушателей": "popular", "Редкая находка": "rare", "Новое для тебя": "newToYou"]
        if let k = fixed[s] { return t("wave.why.\(k)") }
        for (start, end, k, arg) in [("Новинка: ", "", "newRelease", "name"), ("По запросу «", "»", "query", "text"), ("Ещё ", "", "more", "name"), ("Похоже на ", "", "like", "name")] where s.hasPrefix(start) && s.hasSuffix(end) {
            return t("wave.why.\(k)", [arg: String(s.dropFirst(start.count).dropLast(end.count))])
        }
        // Незнакомая подпись на другом языке хуже, чем никакой
        return nil
    }
}
