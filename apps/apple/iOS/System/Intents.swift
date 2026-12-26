import AppIntents
import Intents

// Siri и «Команды». Фразы — ключи AppShortcuts.strings: менять их только вместе с переводами.
// Команду выполняет AppModel (Shared/App/Commands.swift), одинаково для Siri, виджетов и HomePod.

struct IntentFailure: Error, CustomLocalizedStringResourceConvertible {
    var starting = false
    var localizedStringResource: LocalizedStringResource { starting ? "DalyWave is still starting. Try again in a moment." : "DalyWave couldn't do that." }
}

@MainActor func perform(_ c: VoiceCommand) async throws {
    guard let app = AppModel.current else { throw IntentFailure(starting: true) }
    do { try await app.perform(c) } catch { throw IntentFailure() }
}

/// Кнопки виджетов: система выполняет их в процессе приложения.
enum WidgetActions {
    static func perform(_ command: [String: Any]) async throws {
        let c = try JSONDecoder().decode(VoiceCommand.self, from: JSONSerialization.data(withJSONObject: command))
        try await DalyWave.perform(c)
        if c.action == "pause" { await WidgetWriter.shared.paused() }
    }
}

enum MoodChoice: String, AppEnum {
    case energetic, happy, calm, sad
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [MoodChoice: DisplayRepresentation] = [
        .energetic: DisplayRepresentation(title: "energetic", synonyms: ["upbeat"]),
        .happy: DisplayRepresentation(title: "happy", synonyms: ["cheerful"]),
        .calm: DisplayRepresentation(title: "calm", synonyms: ["chill"]),
        .sad: DisplayRepresentation(title: "sad", synonyms: ["melancholic"]),
    ]
}

enum ActivityChoice: String, AppEnum {
    case wake, road, work, sport, rest, sleep, party
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Activity"
    static let caseDisplayRepresentations: [ActivityChoice: DisplayRepresentation] = [
        .wake: "waking up", .road: "the road", .work: "work", .sport: "a workout", .rest: "rest", .sleep: "sleep", .party: "a party",
    ]
}

struct PlayWaveIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Play My Wave"
    static let description = IntentDescription("Starts My Wave in DalyWave, with a mood or an activity if you like.")
    @Parameter(title: "Mood") var mood: MoodChoice?
    @Parameter(title: "Activity") var activity: ActivityChoice?
    func perform() async throws -> some IntentResult {
        try await DalyWave.perform(VoiceCommand(action: "wave", mood: mood?.rawValue, activity: activity?.rawValue))
        return .result()
    }
}

/// Плейлист, альбом или артист. Всё нужное — в `id`: сущность восстанавливается без сети.
struct MediaEntity: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Music"
    static let defaultQuery = MediaQuery()
    let id: String
    let music: FoundMusic
    var displayRepresentation: DisplayRepresentation {
        music.subtitle.isEmpty ? DisplayRepresentation(title: "\(music.title)") : DisplayRepresentation(title: "\(music.title)", subtitle: "\(music.subtitle)")
    }
    init(_ m: FoundMusic) { (id, music) = ([m.kind, m.id, m.title.replacing("|", with: "/"), m.subtitle].joined(separator: "|"), m) }
    init?(id: String) {
        let p = id.split(separator: "|", maxSplits: 3, omittingEmptySubsequences: false).map(String.init)
        guard p.count == 4, !p[0].isEmpty, !p[1].isEmpty else { return nil }
        (self.id, music) = (id, FoundMusic(kind: p[0], id: p[1], title: p[2], subtitle: p[3]))
    }
}

struct MediaQuery: EntityStringQuery {
    func entities(for ids: [MediaEntity.ID]) async throws -> [MediaEntity] { ids.compactMap(MediaEntity.init(id:)) }
    @MainActor func entities(matching text: String) async throws -> [MediaEntity] {
        guard let app = AppModel.current, await app.whenReady() else { return [] }
        return try await app.find(text).map(MediaEntity.init)
    }
    @MainActor func suggestedEntities() async throws -> [MediaEntity] { await AppModel.current?.suggestions().map(MediaEntity.init) ?? [] }
}

struct PlayMediaIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Play in DalyWave"
    static let description = IntentDescription("Plays a playlist, an album or an artist from DalyWave.")
    @Parameter(title: "Music") var item: MediaEntity
    @Parameter(title: "Shuffle", default: false) var shuffle: Bool
    func perform() async throws -> some IntentResult {
        try await DalyWave.perform(VoiceCommand(action: "play", kind: item.music.kind, id: item.music.id, title: item.music.title, shuffle: shuffle))
        return .result()
    }
}

struct SearchAndPlayIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Find and Play in DalyWave"
    static let description = IntentDescription("Finds a playlist, an artist, an album or a song in DalyWave and plays it.")
    @Parameter(title: "Search") var query: String
    func perform() async throws -> some IntentResult { try await DalyWave.perform(VoiceCommand(action: "search", query: query)); return .result() }
}

struct PauseIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Pause DalyWave"
    func perform() async throws -> some IntentResult { try await DalyWave.perform(VoiceCommand(action: "pause")); return .result() }
}
struct ResumeIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Resume DalyWave"
    func perform() async throws -> some IntentResult { try await DalyWave.perform(VoiceCommand(action: "resume")); return .result() }
}
struct NextTrackIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Next Track"
    func perform() async throws -> some IntentResult { try await DalyWave.perform(VoiceCommand(action: "next")); return .result() }
}
struct PreviousTrackIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Previous Track"
    func perform() async throws -> some IntentResult { try await DalyWave.perform(VoiceCommand(action: "previous")); return .result() }
}
struct LikeTrackIntent: AppIntent {
    static let title: LocalizedStringResource = "Like This Song"
    static let description = IntentDescription("Adds the song that is playing in DalyWave to your likes.")
    func perform() async throws -> some IntentResult & ProvidesDialog { try await DalyWave.perform(VoiceCommand(action: "like")); return .result(dialog: "Added to your likes") }
}

struct DalyWaveAppShortcuts: AppShortcutsProvider {
    static let shortcutTileColor: ShortcutTileColor = .purple
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: PlayWaveIntent(), phrases: [
            "Play my wave in \(.applicationName)", "Turn on my wave in \(.applicationName)", "Start my wave in \(.applicationName)",
            "Play \(\.$mood) wave in \(.applicationName)", "Play a wave for \(\.$activity) in \(.applicationName)",
        ], shortTitle: "My Wave", systemImageName: "waveform")
        AppShortcut(intent: PlayMediaIntent(), phrases: ["Play \(\.$item) in \(.applicationName)", "Turn on \(\.$item) in \(.applicationName)"], shortTitle: "Play", systemImageName: "play.fill")
        AppShortcut(intent: PauseIntent(), phrases: ["Pause \(.applicationName)", "Pause the music in \(.applicationName)"], shortTitle: "Pause", systemImageName: "pause.fill")
        AppShortcut(intent: ResumeIntent(), phrases: ["Resume \(.applicationName)", "Continue the music in \(.applicationName)"], shortTitle: "Resume", systemImageName: "play.circle")
        AppShortcut(intent: NextTrackIntent(), phrases: ["Next track in \(.applicationName)", "Skip this song in \(.applicationName)"], shortTitle: "Next", systemImageName: "forward.fill")
        AppShortcut(intent: PreviousTrackIntent(), phrases: ["Previous track in \(.applicationName)"], shortTitle: "Previous", systemImageName: "backward.fill")
        AppShortcut(intent: LikeTrackIntent(), phrases: ["Like this song in \(.applicationName)", "I like this song in \(.applicationName)"], shortTitle: "Like", systemImageName: "heart.fill")
    }
}

/// Запрос музыки от Siri и HomePod: расширение SiriKit превращает его в команду, выполняет приложение.
final class SiriRequests: NSObject, INPlayMediaIntentHandling {
    func handle(intent: INPlayMediaIntent) async -> INPlayMediaIntentResponse {
        let json = intent.mediaItems?.first?.identifier ?? #"{"action":"wave"}"#
        do {
            try await DalyWave.perform(JSONDecoder().decode(VoiceCommand.self, from: Data(json.utf8)))
            return INPlayMediaIntentResponse(code: .success, userActivity: nil)
        } catch { return INPlayMediaIntentResponse(code: .failure, userActivity: nil) }
    }

    /// После входа: разрешение Siri, «здесь есть своя музыка» и подсказки фраз из медиатеки.
    @MainActor static func prepare() {
        #if DEBUG
        if ProcessInfo.processInfo.environment["DW_DRIVE"] != nil { return }
        #endif
        if INPreferences.siriAuthorizationStatus() == .notDetermined { INPreferences.requestSiriAuthorization { _ in } }
        let me = INMediaUserContext()
        me.subscriptionStatus = .subscribed
        me.becomeCurrent()
        DalyWaveAppShortcuts.updateAppShortcutParameters()
    }
}
