import SwiftUI

/// «Настроения и жанры»: настроение включает волну, жанр ищет по каталогу.
/// Плитки — ровной заливкой: цвет несут шар настроения и фото артиста этого жанра.
struct Browse: View {
    private static let moods: [(WaveMood, String)] = [(.energetic, "#9a3a12"), (.happy, "#8a2468"), (.calm, "#14557a"), (.sad, "#363080")]
    private static let genres: [(id: String, query: String, seed: String, color: String)] = [
        ("ruRap", "русский рэп", "Mzlff", "#331ba3"), ("hyperpop", "hyperpop", "5opka", "#72179a"), ("phonk", "phonk", "Kordhell", "#7e1430"),
        ("alt", "альтернатива", "Lowborn", "#1f474a"), ("popPunk", "pop punk", "кис-кис", "#a32c52"), ("electronic", "electronic", "Moderat", "#1b4087"),
        ("indie", "indie", "Хадн Дадн", "#7c421a"), ("rock", "рок", "Кино", "#3d404b"),
    ]
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var art = GenreArt.shared

    var body: some View {
        let compact = width == .compact, on = app.player.now.wave.active ? app.player.now.wave.settings.mood ?? .any : nil
        VStack(alignment: .leading, spacing: 0) {
            SectionTitle(t("components.search.Browse.title")).padding(.bottom, 12)
            LazyVGrid(columns: compact ? Array(repeating: GridItem(.flexible(), spacing: 10), count: 2) : [GridItem(.adaptive(minimum: 190), spacing: 16)], spacing: compact ? 10 : 16) {
                ForEach(Self.moods, id: \.0) { mood, color in
                    tile(t("wave.mood.\(mood.rawValue)"), color, on: on == mood) { app.player.startWave(WaveSettings(mood: mood)) } corner: {
                        MoodDot(mood: mood, size: compact ? 64 : 76).offset(x: 14, y: 18)
                    }
                }
                ForEach(Self.genres, id: \.id) { g in
                    tile(t("components.search.Browse.genre.\(g.id)"), g.color) { app.router.query = g.query } corner: {
                        if let image = art.items[g.id] { Cover(image: image, size: compact ? 64 : 72, radius: 6).rotationEffect(.degrees(24)).offset(x: 12, y: 6) }
                    }
                }
            }
        }
        .screenPadding()
        .task { await art.load(Self.genres.map { ($0.id, $0.seed) }, app.core) }
    }

    private func tile(_ name: String, _ color: String, on: Bool = false, action: @escaping () -> Void, @ViewBuilder corner: () -> some View) -> some View {
        let corner = corner()
        return Button(action: action) {
            RoundedRectangle(cornerRadius: 14).fill(Color(hex: color) ?? .gray).frame(height: width == .compact ? 96 : 112)
                .overlay(alignment: .bottomTrailing) { corner.accessibilityHidden(true) }
                .overlay(alignment: .topLeading) { Text(name).font(.onest(16, .bold)).foregroundStyle(.white).multilineTextAlignment(.leading).padding(12).padding(.trailing, 44) }
                .overlay(alignment: .bottomLeading) { if on { Image(systemName: "waveform").font(.system(size: 18)).foregroundStyle(.white).padding(12) } }
                .clipShape(.rect(cornerRadius: 14)).contentShape(.rect(cornerRadius: 14))
        }
        .buttonStyle(.quiet).accessibilityLabel(name).accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Фото артистов для плиток жанров: берутся из каталога и помнятся неделю.
@MainActor @Observable
final class GenreArt {
    static let shared = GenreArt()
    private struct Saved: Codable { var at: Date; var items: [String: ImageSet] }
    private static let key = "search.genreArt"
    private(set) var items: [String: ImageSet] = [:]
    @ObservationIgnored private var at = Date.distantPast
    @ObservationIgnored private var busy = false

    init() {
        guard let data = UserDefaults.standard.data(forKey: Self.key), let s = try? JSONDecoder().decode(Saved.self, from: data) else { return }
        (items, at) = (s.items, s.at)
    }

    func load(_ genres: [(id: String, seed: String)], _ core: Core) async {
        let fresh = Date.now.timeIntervalSince(at) < 7 * 24 * 3600
        let wanted = genres.filter { !fresh || items[$0.id] == nil }
        guard !busy, !wanted.isEmpty else { return }
        busy = true
        defer { busy = false }
        if !fresh { at = .now }
        // Каждое найденное фото сохраняется сразу: ушли с экрана — остальные догрузятся в другой раз
        for g in wanted {
            guard let r = try? await core.get("/api/search?q=\(g.seed.query)&scope=catalog&limit=3", as: SearchResults.self) else { if Task.isCancelled { return }; continue }
            guard let image = (r.artists.first { $0.name.lowercased() == g.seed.lowercased() } ?? r.artists.first)?.image else { continue }
            items[g.id] = image
            if let data = try? JSONEncoder().encode(Saved(at: at, items: items)) { UserDefaults.standard.set(data, forKey: Self.key) }
        }
    }
}
