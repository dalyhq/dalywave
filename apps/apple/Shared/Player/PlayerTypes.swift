import Foundation

// Состояние плеера, как его присылает ядро (crates/client/app/src/app/flush.rs).

enum ShuffleMode: String, Codable, Sendable { case off, on, smart }
enum LoopMode: String, Codable, Sendable { case off, all, one }

/// Откуда играет. Тип — из списка сервера: незнакомый он отклоняет, и воспроизведение не начинается.
/// Любимое, история и чарты — это `library` со своим `id`.
struct PlayFrom: Codable, Hashable, Sendable {
    var type = ContextType.library
    var id: String?
    var title = ""
    var json: JSON { ["type": .string(type.rawValue), "id": JSON(id), "title": .string(title)] }
}

struct Entry: Codable, Hashable, Identifiable, Sendable {
    var uid: String
    var track: Track
    var source: String
    var reason: String?
    var round: Int
    var suggested: Bool
    var id: String { uid }
}

struct NowPlaying: Codable, Hashable, Sendable {
    struct Pending: Codable, Hashable, Sendable { var uid: String; var status: String; var queuePosition: Int? }
    struct File: Codable, Hashable, Sendable { var codec: String?; var bitrateKbps: Int?; var lossless: Bool?; var offline: Bool }
    struct Prep: Codable, Hashable, Sendable { var session: String; var ready: Int; var need: Int }
    struct Wave: Codable, Hashable, Sendable {
        var settings = WaveSettings()
        var active = false
        var session: String?
        var loading = false
        var prep: Prep?
        var starting: String?
    }
    struct Versions: Codable, Hashable, Sendable { var kind: VersionKind; var options: [VersionKind]; var waiting: VersionKind? }
    struct DeviceNow: Codable, Hashable, Sendable {
        var mirrored = false
        var remote = false
        var orphaned = false
        var name = ""
        var kind: ConnectKind?
        var volume = true
        var dj = true
    }

    var current: Entry?
    var context: PlayFrom?
    var playing = false
    var buffering = false
    var soundLost = false
    var durationMs = 0
    var pending: Pending?
    var file: File?
    var volume = 1.0
    var muted = false
    var transition = "smart"
    var expressiveness = 0.5
    var normalize = true
    var shuffle = ShuffleMode.off
    var smartAvailable = false
    var `repeat` = LoopMode.off
    var hasNext = false
    var wave = Wave()
    var versions: Versions?
    var device = DeviceNow()
    var preview: String?

    var track: Track? { current?.track }
}

struct PlayQueue: Codable, Hashable, Sendable {
    var manual: [Entry] = []
    var upcoming: [Entry] = []
    var upcomingTotal = 0
    var history: [Entry] = []
}

struct PlayPosition: Codable, Hashable, Sendable {
    var positionMs = 0
    var durationMs = 0
    var moving = false
}

struct PlayDevice: Codable, Hashable, Identifiable, Sendable {
    var id: String
    var name: String
    var kind: ConnectKind
    var platform: Platform
    var current: Bool
    var online: Bool
    var active: Bool
    var lastSeenAt: String?
    var volume: Bool
    var remote: Bool
    var choice: PlayChoice
    var mediaPlayer: Bool
}

/// Mac: колонки, наушники и другие выводы звука.
struct AudioOutput: Codable, Hashable, Identifiable, Sendable { var id: String; var name: String; var kind: String; var current: Bool }

struct SleepState: Codable, Hashable, Sendable {
    var timer: String?
    var endsAtMs: Double?
    var fading: Bool? = false
    var finished: Bool? = false
}

struct SoundLevel: Codable, Sendable { var rms: Double; var peak: Double; var bands: [Double] }

struct CoreToast: Codable, Identifiable, Hashable, Sendable {
    struct Action: Codable, Hashable, Sendable { var id: Int; var key: String; var args: [String: JSON]? }
    var id: Int
    var key: String
    var args: [String: JSON]?
    var icon: String?
    var error: Bool?
    var undo: Int?
    var action: Action?
    var durationMs: Int?
}

struct ServerInfo: Codable, Hashable, Sendable {
    struct Recent: Codable, Hashable, Sendable { var url: String; var name: String? }
    var url = ""
    var chosen = false
    var recent: [Recent] = []
    var demo = ""
    var host: String { URL(string: url)?.host() ?? url }
}

struct AppSession: Codable, Hashable, Sendable {
    var serverUrl: String
    var user: User?
    var device: Device?
}
