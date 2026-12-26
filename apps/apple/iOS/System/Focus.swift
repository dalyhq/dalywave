import AppIntents
import SwiftUI

// Фокусирование: «Настройки» → «Фокусирование» → режим → фильтр DalyWave → сочетание волны. Система
// вызывает фильтр при включении и выключении режима, даже если приложение не запущено.

struct WavePresetEntity: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Wave"
    static let defaultQuery = WavePresetQuery()
    /// Сочетание целиком: фильтр работает и после того, как его переименовали или удалили.
    let id: String
    let preset: WidgetPreset
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(preset.name)", image: .init(systemName: "waveform")) }

    init(_ p: WidgetPreset) {
        preset = p
        id = [p.id, p.name, p.mood ?? "", p.activity ?? "", p.character ?? "", p.language ?? ""].map { $0.replacing("|", with: "/") }.joined(separator: "|")
    }
    init?(id: String) {
        let p = id.split(separator: "|", maxSplits: 5, omittingEmptySubsequences: false).map(String.init)
        guard p.count == 6, !p[0].isEmpty else { return nil }
        func opt(_ s: String) -> String? { s.isEmpty ? nil : s }
        preset = WidgetPreset(id: p[0], name: p[1], icon: "sparkle", mood: opt(p[2]), activity: opt(p[3]), character: opt(p[4]), language: opt(p[5]))
        self.id = id
    }
}

struct WavePresetQuery: EntityQuery {
    func entities(for ids: [WavePresetEntity.ID]) async throws -> [WavePresetEntity] { ids.compactMap(WavePresetEntity.init(id:)) }
    func suggestedEntities() async throws -> [WavePresetEntity] {
        if let saved = WidgetStore.library?.presets, !saved.isEmpty { return saved.map(WavePresetEntity.init) }
        return [
            WidgetPreset(id: "work", name: String(localized: "Work"), icon: "laptop", activity: "work"),
            WidgetPreset(id: "road", name: String(localized: "Road"), icon: "car", activity: "road"),
            WidgetPreset(id: "night", name: String(localized: "Night"), icon: "moon-stars", activity: "sleep"),
        ].map(WavePresetEntity.init)
    }
}

struct DalyWaveFocusFilter: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Set My Wave"
    static let description: IntentDescription? = IntentDescription("My Wave plays the chosen mix while this Focus is on.")
    @Parameter(title: "Wave") var wave: WavePresetEntity?
    var displayRepresentation: DisplayRepresentation {
        if let wave { DisplayRepresentation(title: "\(wave.preset.name)", subtitle: "My Wave") } else { DisplayRepresentation(title: "My Wave") }
    }
    func perform() async throws -> some IntentResult {
        await FocusWave.shared.changed(wave?.preset)
        return .result()
    }
}

/// Пока режим включён, «Моя волна» идёт под него; выключился — прежние настройки возвращаются,
/// если волна не играет: идущую не дёргаем.
@MainActor @Observable
final class FocusWave {
    static let shared = FocusWave()
    private struct Saved: Codable { var enabled = false; var before: WaveSettings?; var applied: String?; var wanted: WidgetPreset? }
    private var saved: Saved { didSet { UserDefaults.standard.set(try? JSONEncoder().encode(saved), forKey: "dw.focus") } }
    @ObservationIgnored weak var app: AppModel?

    private init() { saved = UserDefaults.standard.data(forKey: "dw.focus").flatMap { try? JSONDecoder().decode(Saved.self, from: $0) } ?? Saved() }

    var enabled: Bool {
        get { saved.enabled }
        set { saved.enabled = newValue; if newValue { check() } else { (saved.applied, saved.before) = (nil, nil) } }
    }
    func changed(_ p: WidgetPreset?) { saved.wanted = p; check() }

    /// Режим могли включить, пока приложение спало, — свериться и при запуске, и при каждом открытии.
    func check() {
        guard enabled, let app, app.phase == .ready else { return }
        let active = app.player.now.wave.active
        if let p = saved.wanted {
            guard saved.applied != p.id else { return }
            if saved.applied == nil { saved.before = app.player.now.wave.settings }
            saved.applied = p.id
            app.player.setWave(VoiceCommand(action: "wave", mood: p.mood, activity: p.activity, character: p.character, language: p.language).wave)
            if !active { app.show("focus.applied", ["name": p.name], icon: "moon") }
        } else if saved.applied != nil {
            if let before = saved.before, !active { app.player.setWave(before) }
            (saved.applied, saved.before) = (nil, nil)
        }
    }
}

struct FocusToggle: View {
    @State private var focus = FocusWave.shared
    var body: some View { Toggle(isOn: $focus.enabled) { Hinted(t("pages.settings.focus"), t("pages.settings.focusDesc")) } }
}
