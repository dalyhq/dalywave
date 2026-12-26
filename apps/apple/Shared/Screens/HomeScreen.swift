import SwiftUI

/// Главная: живая волна во весь верх, ниже — полки, порядок которых решает сервер.
struct HomeScreen: View {
    @Environment(AppModel.self) private var app
    /// Высота строки состояния: на внешнем экране iPhone Duo сверху её нет — часы стоят сбоку.
    @State private var top: CGFloat = 0

    var body: some View {
        ScrollView {
            VStack(spacing: 26) {
                WaveHero(top: top)
                RewindCard()
                RemoteShelves()
            }
            .padding(.bottom, 32)
        }
        .scrollIndicators(.never).ignoresSafeArea(edges: .top).background(Ink.ink1)
        .background { Color.clear.onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.top } action: { top = $0 } }
        .hiddenBar()
    }
}

private struct RemoteShelves: View {
    @State private var home = Remote<Home>()
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(alignment: .leading, spacing: 30) {
            if let shelves = home.value?.shelves {
                if shelves.isEmpty {
                    EmptyState(symbol: "waveform", title: t("pages.index.emptyTitle"), text: t("pages.index.emptyText")) {
                        Button(t("pages.index.find")) { app.router.tab = .search }.buttonStyle(.soft)
                    }
                }
                ForEach(shelves.filter { !$0.items.isEmpty }, id: \.id) { shelf in
                    if shelf.kind == .recentLikes { LikesShelf(shelf: shelf) }
                    else { ShelfRow(title: title(shelf)) { ForEach(Array(shelf.items.enumerated()), id: \.offset) { ShelfCard(item: $1) } } }
                }
            } else if let e = home.error {
                ErrorView(error: e) { await load() }
            } else { Spinner().frame(maxWidth: .infinity, minHeight: 200) }
        }
        .task(id: app.library.version) { await load() }
    }

    private func load() async { await home.load("/api/home", app.core) }
    private func title(_ s: Shelf) -> String {
        let key = "home.shelf.\(s.id)"
        return Words.shared.has(key) ? t(key) : s.title
    }
}

/// Недавно понравилось — строками: карточки с обложкой альбома путали бы трек с альбомом.
private struct LikesShelf: View {
    var shelf: Shelf
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        let tracks = shelf.items.compactMap { if case .track(let x) = $0 { x } else { nil } }
        let shown = Array(tracks.prefix(width == .compact ? 5 : 10))
        VStack(alignment: .leading, spacing: 4) {
            SectionTitle(t("home.shelf.recent-likes"), route: .liked)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 32), count: width == .compact ? 1 : 2), spacing: 0) {
                ForEach(Array(shown.enumerated()), id: \.element.id) { i, x in
                    TrackRow(track: x) { app.player.play(tracks, from: PlayFrom(type: .library, title: t("pages.liked.title")), at: i) }
                }
            }
        }
        .screenPadding()
    }
}

struct WaveHero: View {
    var top: CGFloat = 0
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.sections) private var sections
    @State private var visible = false

    var body: some View {
        let compact = width == .compact
        let wave = app.player.now.wave
        ZStack(alignment: .bottom) {
            // Волна уходит и под боковую полосу iPhone Duo, а подписи остаются слева от неё
            WaveView(layout: compact ? .heroPhone : .hero, active: visible && !app.router.player).ignoresSafeArea(edges: .horizontal)
            // Подпись читается на любой волне, а нижний край сходит в фон страницы
            LinearGradient(stops: [
                .init(color: Ink.ink1.opacity(0.25), location: 0), .init(color: .clear, location: 0.22), .init(color: .clear, location: 0.48),
                .init(color: Ink.ink1.opacity(0.72), location: 0.78), .init(color: Ink.ink1, location: 1),
            ], startPoint: .top, endPoint: .bottom).ignoresSafeArea(edges: .horizontal)
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: compact ? 16 : 22) {
                    if !compact { button }
                    VStack(alignment: .leading, spacing: 6) {
                        Text(t("wave.title")).font(.onest(compact ? 40 : 56, .bold, relativeTo: .largeTitle)).tracking(compact ? -1.2 : -1.7).minimumScaleFactor(0.7)
                        WaveLine()
                    }
                    .foregroundStyle(Ink.text1)
                    Spacer(minLength: 0)
                    if compact { button }
                }
                .lineLimit(1).screenPadding()
                MoodBar()
            }
            .padding(.bottom, 6)
        }
        .frame(height: compact ? 416 + top : 430)
        .overlay(alignment: .top) { if !sections.sidebar, !Sidebar.mac { TopBar().padding(.top, max(top, 12)) } }
        .onAppear { visible = true; WaveEngine.shared.setMood(wave.settings.mood?.rawValue ?? "any") }
        .onDisappear { visible = false }
        .onChange(of: wave.settings.mood) { WaveEngine.shared.setMood($1?.rawValue ?? "any") }
    }

    private var button: some View {
        let now = app.player.now
        return PlayButton(playing: now.wave.active && now.playing, loading: now.wave.loading) {
            if now.wave.active { app.player.toggle() } else { WaveEngine.shared.start(); app.player.startWave() }
        }
    }
}

/// Под заголовком: что волна делает или как настроена.
private struct WaveLine: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let wave = app.player.now.wave
        HStack(spacing: 8) {
            if let prep = wave.prep {
                Text(t("components.music.WavePrepNote.preparing", ["name": wave.starting ?? t("wave.title")]) + (prep.need > 1 ? " · " + t("components.music.WavePrepNote.of", ["ready": "\(min(prep.ready, prep.need))", "need": "\(prep.need)"]) : ""))
                Button { app.core.send("wave.cancel") } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Ink.text3) }.buttonStyle(.quiet).accessibilityLabel(t("common.cancel"))
            } else { Text(WaveWords.line(wave.settings)) }
        }
        .font(.onest(15)).foregroundStyle(Ink.text2)
    }
}

/// Настроения строкой и кнопка остальных настроек.
private struct MoodBar: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    var body: some View {
        let settings = app.player.now.wave.settings
        HStack(spacing: 0) {
            ScrollView(.horizontal) {
                HStack(spacing: width == .compact ? 20 : 24) {
                    ForEach(WaveWords.moods, id: \.self) { mood in
                        let on = (settings.mood ?? .any) == mood
                        Button {
                            var next = settings
                            next.mood = mood
                            app.player.setWave(next)
                        } label: {
                            HStack(spacing: 7) {
                                MoodDot(mood: mood, size: 10)
                                Text(t("wave.mood.\(mood.rawValue)")).font(.onest(15, on ? .semibold : .regular)).foregroundStyle(on ? Ink.text1 : Ink.text2)
                            }
                            .frame(height: 44)
                        }
                        .buttonStyle(.quiet).accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
            }
            .scrollIndicators(.never).contentMargins(.horizontal, width == .compact ? 20 : 32, for: .scrollContent)
            .frame(maxWidth: width == .compact ? nil : 524)
            .mask { LinearGradient(stops: [.init(color: .black, location: 0.88), .init(color: .clear, location: 1)], startPoint: .leading, endPoint: .trailing) }
            Button { app.router.sheet = .waveSettings } label: { Image(systemName: "slider.horizontal.3").font(.system(size: 19)).foregroundStyle(Ink.text2).frame(width: 44, height: 44) }
                .buttonStyle(.quiet).accessibilityLabel(t("pages.index.settings")).padding(.trailing, width == .compact ? 10 : 22)
            if width != .compact { Spacer(minLength: 0) }
        }
    }
}

struct MoodDot: View {
    var mood: WaveMood
    var size: CGFloat
    var body: some View {
        let c = (MoodPalette.spectrum[mood.rawValue] ?? []).map(\.color)
        if mood == .any { Circle().fill(AngularGradient(colors: c + c.prefix(1), center: .center)).frame(width: size, height: size) }
        else { Circle().fill(c.count > 1 ? c[1] : Ink.text2).frame(width: size, height: size) }
    }
}

/// Верх главной на телефоне: знак и человек.
private struct TopBar: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        HStack {
            Mark().fill(Ink.text1).frame(width: 30, height: 30).accessibilityHidden(true)
            Spacer()
            NavigationLink(value: Route.settings) { Avatar(name: app.user?.name ?? "", url: app.user?.avatarUrl).frame(width: 44, height: 44) }
                .buttonStyle(.quiet).accessibilityLabel(t("nav.settings"))
        }
        .padding(.leading, 20).padding(.trailing, 16)
    }
}

/// Слова настроек волны (apps/ui/app/utils/wave-options.ts).
enum WaveWords {
    static let moods: [WaveMood] = [.any, .energetic, .happy, .calm, .sad]
    static let activities: [WaveActivity] = [.any, .wake, .road, .work, .sport, .rest, .sleep, .party]
    static let characters: [WaveCharacter] = [.fav, .mix, .new, .pop, .rare]
    static let languages: [WaveLanguage] = [.any, .ru, .foreign, .none]

    /// «Знакомое и новое, для работы»: настроение уже видно в строке ниже.
    static func line(_ s: WaveSettings) -> String {
        let w = "utils.waveOptions.summary"
        var parts = [t("\(w).character.\((s.character ?? .mix).rawValue)")]
        if let a = s.activity, a != .any { parts.append(t("\(w).activity.\(a.rawValue)")) }
        parts.append(s.language == nil || s.language == .any ? t("wave.language.anyLong").lowercased() : t("\(w).language.\(s.language!.rawValue)"))
        let line = parts.joined(separator: ", ")
        return line.prefix(1).uppercased() + line.dropFirst()
    }

    static func meta(_ s: WaveSettings) -> String {
        let w = "utils.waveOptions.short"
        var parts: [String] = []
        if let v = s.mood, v != .any { parts.append(t("\(w).mood.\(v.rawValue)")) }
        if let v = s.language, v != .any { parts.append(t("\(w).language.\(v.rawValue)")) }
        if let v = s.character, v != .mix { parts.append(t("\(w).character.\(v.rawValue)")) }
        return parts.isEmpty ? t("utils.waveOptions.familiarAndNew") : parts.joined(separator: ", ").lowercased()
    }

    static let symbols: [String: String] = [
        "laptop": "laptopcomputer", "car": "car", "moon-stars": "moon.stars", "coffee": "cup.and.saucer", "barbell": "dumbbell",
        "sun-horizon": "sunrise", "confetti": "party.popper", "headphones": "headphones", "waves": "water.waves", "lightning": "bolt",
        "cloud-rain": "cloud.rain", "heart": "heart", "book-open": "book", "sparkle": "sparkles",
    ]
}

/// Настройки волны: сохранённые сочетания и четыре группы.
struct WaveSettingsSheet: View {
    @Environment(AppModel.self) private var app
    @State private var presets = Remote<WavePresetList>()
    @State private var saving = false
    @State private var editing: WavePreset?
    @State private var name = ""
    private let keys = "components.music.SavedCombos."

    var body: some View {
        let s = app.player.now.wave.settings
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                if let items = presets.value?.items {
                    group(t("wave.preset.saved")) {
                        ForEach(items, id: \.id) { p in
                            Button {
                                app.router.sheet = nil
                                WaveEngine.shared.start()
                                app.player.startWave(p.settings)
                            } label: { Label(WaveNames.preset(p.name), systemImage: WaveWords.symbols[p.icon] ?? "sparkles") }.buttonStyle(ChoiceStyle(on: Self.same(p.settings, s)))
                                .contextMenu {
                                    Button(t(keys + "rename"), systemImage: "pencil") { (editing, name) = (p, p.name) }
                                    Button(t(keys + "remove"), systemImage: "trash", role: .destructive) { remove(p) }
                                }
                        }
                        if items.count < 24, !items.contains(where: { Self.same($0.settings, s) }) {
                            Button { name = suggested(s); saving = true } label: { Label(t(keys + "save"), systemImage: "plus") }.buttonStyle(ChoiceStyle(on: false))
                        }
                    }
                }
                choice("mood", WaveWords.moods, s.mood ?? .any) { $0.mood = $1 }
                choice("activity", WaveWords.activities, s.activity ?? .any) { $0.activity = $1 }
                choice("character", WaveWords.characters, s.character ?? .mix) { $0.character = $1 }
                choice("language", WaveWords.languages, s.language ?? .any) { $0.language = $1 }
            }
            .padding(20)
        }
        .task { await presets.load("/api/wave/presets", app.core) }
        .alert(t(keys + "saveTitle"), isPresented: $saving) { field { save(s) } }
        .alert(t(keys + "editTitle"), isPresented: Binding { editing != nil } set: { if !$0 { editing = nil } }, presenting: editing) { p in field { change("PATCH", "/api/wave/presets/\(p.id)", ["name": .string(name.trimmed)]) } }
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }

    // Сочетания
    private static func same(_ a: WaveSettings, _ b: WaveSettings) -> Bool {
        (a.mood ?? .any) == (b.mood ?? .any) && (a.activity ?? .any) == (b.activity ?? .any) && (a.character ?? .mix) == (b.character ?? .mix) && (a.language ?? .any) == (b.language ?? .any)
    }
    private func suggested(_ s: WaveSettings) -> String {
        func word(_ group: String, _ v: String?, _ skip: String) -> String? { v.flatMap { $0 == skip ? nil : t("utils.waveOptions.short.\(group).\($0)") } }
        let parts = [word("activity", s.activity?.rawValue, "any"), word("mood", s.mood?.rawValue, "any"), word("language", s.language?.rawValue, "any"), word("character", s.character?.rawValue, "mix")].compactMap(\.self).prefix(2)
        return parts.isEmpty ? t("utils.waveOptions.myWave") : parts.joined(separator: " · ")
    }
    @ViewBuilder private func field(_ done: @escaping () -> Void) -> some View {
        TextField(t("components.music.PresetEditor.name"), text: $name)
        Button(t(keys + "done"), action: done).disabled(name.trimmed.isEmpty)
        Button(t("common.cancel"), role: .cancel) {}
    }
    private func save(_ s: WaveSettings) {
        let own = s.activity.map(\.rawValue).flatMap { ["wake": "sun-horizon", "road": "car", "work": "laptop", "sport": "barbell", "rest": "coffee", "sleep": "moon-stars", "party": "confetti"][$0] } ?? "sparkle"
        change("POST", "/api/wave/presets", ["name": .string(String(name.trimmed.prefix(40))), "icon": .string(own), "settings": .init(model: WaveSettings(activity: s.activity, character: s.character, language: s.language, mood: s.mood))], "savedToast")
    }
    private func change(_ method: String, _ path: String, _ body: JSON, _ done: String? = nil) {
        let title = name.trimmed
        Task {
            do { try await app.core.run(method, path, body); if let done { app.show(keys + done, ["name": title], icon: "check") } } catch { app.show(keys + "failed", error: true) }
            await presets.load("/api/wave/presets", app.core)
        }
    }
    private func remove(_ p: WavePreset) {
        Task {
            do {
                try await app.core.run("DELETE", "/api/wave/presets/\(p.id)")
                app.show(keys + "removed", ["name": p.name], icon: "check") { change("POST", "/api/wave/presets", ["name": .string(p.name), "icon": .string(p.icon), "settings": .init(model: p.settings)]) }
            } catch { app.show(keys + "failed", error: true) }
            await presets.load("/api/wave/presets", app.core)
        }
    }

    private func choice<V: RawRepresentable & Hashable>(_ key: String, _ all: [V], _ current: V, _ set: @escaping (inout WaveSettings, V) -> Void) -> some View where V.RawValue == String {
        group(t("wave.\(key).label")) {
            ForEach(all, id: \.self) { v in
                Button(t("wave.\(key).\(v.rawValue)")) {
                    var next = app.player.now.wave.settings
                    set(&next, v)
                    app.player.setWave(next)
                }
                .buttonStyle(ChoiceStyle(on: v == current)).accessibilityAddTraits(v == current ? .isSelected : [])
            }
        }
    }
    private func group(_ title: String, @ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.onest(13, .medium)).foregroundStyle(Ink.text3)
            Flow(spacing: 8) { content() }
        }
    }
}

enum WaveNames {
    /// Три первых сочетания завёл сервер — их имена переводятся.
    static func preset(_ name: String) -> String {
        switch name {
        case "Работа": t("utils.mixTitles.preset.work")
        case "Дорога": t("utils.mixTitles.preset.road")
        case "Ночь": t("utils.mixTitles.preset.night")
        default: name
        }
    }
}

struct ChoiceStyle: ButtonStyle {
    var on: Bool
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.onest(15, .medium)).foregroundStyle(on ? Ink.onLight : Ink.text1).lineLimit(1)
            .padding(.horizontal, 16).frame(minHeight: 40).background(on ? Ink.text1 : Ink.fill3, in: .capsule).opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// Ряд с переносом.
struct Flow: Layout {
    var spacing: CGFloat = 8
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let r = arrange(proposal.width ?? .infinity, subviews)
        return CGSize(width: proposal.width ?? r.width, height: r.height)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (v, p) in zip(subviews, arrange(b.width, subviews).points) { v.place(at: CGPoint(x: b.minX + p.x, y: b.minY + p.y), proposal: .unspecified) }
    }
    private func arrange(_ width: CGFloat, _ views: Subviews) -> (points: [CGPoint], width: CGFloat, height: CGFloat) {
        var (x, y, line, widest, points) = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0), [CGPoint]())
        for v in views {
            let s = v.sizeThatFits(.unspecified)
            if x > 0, x + s.width > width { (x, y, line) = (0, y + line + spacing, 0) }
            points.append(CGPoint(x: x, y: y))
            x += s.width + spacing
            (line, widest) = (max(line, s.height), max(widest, x - spacing))
        }
        return (points, widest, y + line)
    }
}
