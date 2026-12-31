// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.
// swiftlint:disable all

import Foundation

/// Свой аккаунт в настройках: логин, пароль, привязанные входы.
struct Account: Codable, Hashable, Sendable {
    var hasPassword: Bool
    var identities: [LinkedIdentity]
    /// Провайдеры, которые ещё можно привязать.
    var linkable: [OidcProvider]
    /// Можно ли задать логин и пароль (свои аккаунты включены на сервере).
    var local: Bool
    var username: String?

    init(hasPassword: Bool = false, identities: [LinkedIdentity] = [], linkable: [OidcProvider] = [], local: Bool = false, username: String? = nil) {
        self.hasPassword = hasPassword
        self.identities = identities
        self.linkable = linkable
        self.local = local
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        hasPassword = try c.decodeIfPresent(Bool.self, forKey: "hasPassword") ?? false
        identities = try c.decodeIfPresent([LinkedIdentity].self, forKey: "identities") ?? []
        linkable = try c.decodeIfPresent([OidcProvider].self, forKey: "linkable") ?? []
        local = try c.decodeIfPresent(Bool.self, forKey: "local") ?? false
        username = try c.decodeIfPresent(String.self, forKey: "username")
    }
}

/// Зачем скачивается запись. Хранится в `acquisitions.reason`.
enum AcquireReason: String, Codable, Hashable, Sendable, CaseIterable {
    case play = "play"
    case wave = "wave"
    case like = "like"
    case playlist = "playlist"
    case album = "album"
    case subscription = "subscription"
    case discovery = "discovery"
    case `import` = "import"
    case manual = "manual"
    case upgrade = "upgrade"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Скачивание записи: шаг, место в очереди, есть ли кому качать.
struct Acquisition: Codable, Hashable, Sendable, Identifiable {
    /// Сколько раз задачу брали в работу.
    var attempts: Int
    var audioStatus: AudioStatus
    var createdAt: String
    /// Загрузчики на связи (обращались в последние две минуты).
    var downloadersOnline: Int
    var error: String?
    var finishedAt: String?
    var id: String
    var lane: String
    /// Сколько скачиваний впереди; 0 — следующее или уже идёт; `null`, если скачивание закончилось.
    var queuePosition: Int?
    var reason: AcquireReason
    var recordingId: String
    var status: AcquisitionStatus
    var trackId: String
    var updatedAt: String
    /// В очереди, но качать некому: загрузчиков на связи нет, серверный fetcher выключен.
    var waitingForDownloader: Bool

    init(attempts: Int = 0, audioStatus: AudioStatus = .unknown, createdAt: String = "", downloadersOnline: Int = 0, error: String? = nil, finishedAt: String? = nil, id: String = "", lane: String = "", queuePosition: Int? = nil, reason: AcquireReason = .unknown, recordingId: String = "", status: AcquisitionStatus = .unknown, trackId: String = "", updatedAt: String = "", waitingForDownloader: Bool = false) {
        self.attempts = attempts
        self.audioStatus = audioStatus
        self.createdAt = createdAt
        self.downloadersOnline = downloadersOnline
        self.error = error
        self.finishedAt = finishedAt
        self.id = id
        self.lane = lane
        self.queuePosition = queuePosition
        self.reason = reason
        self.recordingId = recordingId
        self.status = status
        self.trackId = trackId
        self.updatedAt = updatedAt
        self.waitingForDownloader = waitingForDownloader
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        attempts = try c.decodeIfPresent(Int.self, forKey: "attempts") ?? 0
        audioStatus = try c.decodeIfPresent(AudioStatus.self, forKey: "audioStatus") ?? .unknown
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        downloadersOnline = try c.decodeIfPresent(Int.self, forKey: "downloadersOnline") ?? 0
        error = try c.decodeIfPresent(String.self, forKey: "error")
        finishedAt = try c.decodeIfPresent(String.self, forKey: "finishedAt")
        id = try c.decode(String.self, forKey: "id")
        lane = try c.decodeIfPresent(String.self, forKey: "lane") ?? ""
        queuePosition = try c.decodeIfPresent(Int.self, forKey: "queuePosition")
        reason = try c.decodeIfPresent(AcquireReason.self, forKey: "reason") ?? .unknown
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId") ?? ""
        status = try c.decodeIfPresent(AcquisitionStatus.self, forKey: "status") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
        waitingForDownloader = try c.decodeIfPresent(Bool.self, forKey: "waitingForDownloader") ?? false
    }
}

/// Шаг поиска и скачивания одной записи. Хранится в `acquisitions.status`.
enum AcquisitionStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case queued = "queued"
    case matching = "matching"
    case downloading = "downloading"
    case verifying = "verifying"
    case processing = "processing"
    case ready = "ready"
    case disputed = "disputed"
    case unavailable = "unavailable"
    case failed = "failed"
    case cancelled = "cancelled"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct AcquisitionUpdate: Codable, Hashable, Sendable, Identifiable {
    var audioStatus: AudioStatus
    var error: String?
    var id: String
    var recordingId: String
    var status: AcquisitionStatus
    var trackId: String

    init(audioStatus: AudioStatus = .unknown, error: String? = nil, id: String = "", recordingId: String = "", status: AcquisitionStatus = .unknown, trackId: String = "") {
        self.audioStatus = audioStatus
        self.error = error
        self.id = id
        self.recordingId = recordingId
        self.status = status
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        audioStatus = try c.decodeIfPresent(AudioStatus.self, forKey: "audioStatus") ?? .unknown
        error = try c.decodeIfPresent(String.self, forKey: "error")
        id = try c.decode(String.self, forKey: "id")
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId") ?? ""
        status = try c.decodeIfPresent(AcquisitionStatus.self, forKey: "status") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Годы на сцене. `to: null` — по сей день.
struct ActiveYears: Codable, Hashable, Sendable {
    var from: Int
    var to: Int?

    init(from: Int = 0, to: Int? = nil) {
        self.from = from
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        from = try c.decodeIfPresent(Int.self, forKey: "from") ?? 0
        to = try c.decodeIfPresent(Int.self, forKey: "to")
    }
}

/// Откуда играет: альбом, плейлист, артист — нажатие открывает его.
struct ActivityContext: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var title: String
    var type: ContextType

    init(id: String = "", title: String = "", type: ContextType = .unknown) {
        self.id = id
        self.title = title
        self.type = type
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        type = try c.decodeIfPresent(ContextType.self, forKey: "type") ?? .unknown
    }
}

/// Добавить треки: в конец, в начало или после позиции.
struct AddPlaylistItems: Codable, Hashable, Sendable {
    /// После этой позиции; без неё — в конец (или в начало при `atStart`).
    var afterItemId: String?
    var atStart: Bool?
    var trackIds: [String]

    init(afterItemId: String? = nil, atStart: Bool? = nil, trackIds: [String] = []) {
        self.afterItemId = afterItemId
        self.atStart = atStart
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        afterItemId = try c.decodeIfPresent(String.self, forKey: "afterItemId")
        atStart = try c.decodeIfPresent(Bool.self, forKey: "atStart")
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

/// Пригласить друзей в совместный плейлист.
struct AddPlaylistMembers: Codable, Hashable, Sendable {
    var userIds: [String]

    init(userIds: [String] = []) {
        self.userIds = userIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        userIds = try c.decodeIfPresent([String].self, forKey: "userIds") ?? []
    }
}

struct AddedPlaylistItems: Codable, Hashable, Sendable {
    var items: [PlaylistItem]
    /// Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист.
    var rebalanced: Bool

    init(items: [PlaylistItem] = [], rebalanced: Bool = false) {
        self.items = items
        self.rebalanced = rebalanced
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([PlaylistItem].self, forKey: "items") ?? []
        rebalanced = try c.decodeIfPresent(Bool.self, forKey: "rebalanced") ?? false
    }
}

/// Живое событие админке: у человека сменилось, что играет, или устройства.
struct AdminPresence: Codable, Hashable, Sendable {
    var userId: String

    init(userId: String = "") {
        self.userId = userId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        userId = try c.decodeIfPresent(String.self, forKey: "userId") ?? ""
    }
}

struct AgentComputer: Codable, Hashable, Sendable {
    /// Владелец пустил запросы в домашнюю сеть
    var homeNetwork: Bool?
    var name: String
    var online: Bool

    init(homeNetwork: Bool? = nil, name: String = "", online: Bool = false) {
        self.homeNetwork = homeNetwork
        self.name = name
        self.online = online
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        homeNetwork = try c.decodeIfPresent(Bool.self, forKey: "homeNetwork")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        online = try c.decodeIfPresent(Bool.self, forKey: "online") ?? false
    }
}

/// `GET /api/bridge/agent/status?sub=`: кто сейчас готов сходить по адресу. По нему сервис решает, предлагать ли
/// источник, которому нужен домашний агент, и не ждёт отказа от каждого запроса.
struct AgentReady: Codable, Hashable, Sendable {
    var own: AgentComputer?
    var shared: AgentComputer?

    init(own: AgentComputer? = nil, shared: AgentComputer? = nil) {
        self.own = own
        self.shared = shared
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        own = try c.decodeIfPresent(AgentComputer.self, forKey: "own")
        shared = try c.decodeIfPresent(AgentComputer.self, forKey: "shared")
    }
}

/// Страница альбома.
struct AlbumDetail: Codable, Hashable, Sendable {
    var album: AlbumSummary
    var fans: Int?
    var genres: [String]
    var label: String?
    /// Сколько треков уже на сервере.
    var readyTracks: Int
    /// Сумма длительностей треков.
    var totalDurationMs: Int
    /// По порядку: диск, затем позиция.
    var tracks: [Track]
    var upc: String?

    init(album: AlbumSummary, fans: Int? = nil, genres: [String] = [], label: String? = nil, readyTracks: Int = 0, totalDurationMs: Int = 0, tracks: [Track] = [], upc: String? = nil) {
        self.album = album
        self.fans = fans
        self.genres = genres
        self.label = label
        self.readyTracks = readyTracks
        self.totalDurationMs = totalDurationMs
        self.tracks = tracks
        self.upc = upc
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decode(AlbumSummary.self, forKey: "album")
        fans = try c.decodeIfPresent(Int.self, forKey: "fans")
        genres = try c.decodeIfPresent([String].self, forKey: "genres") ?? []
        label = try c.decodeIfPresent(String.self, forKey: "label")
        readyTracks = try c.decodeIfPresent(Int.self, forKey: "readyTracks") ?? 0
        totalDurationMs = try c.decodeIfPresent(Int.self, forKey: "totalDurationMs") ?? 0
        tracks = try c.decodeIfPresent([Track].self, forKey: "tracks") ?? []
        upc = try c.decodeIfPresent(String.self, forKey: "upc")
    }
}

/// Живая обложка альбома.
struct AlbumMotion: Codable, Hashable, Sendable {
    var albumId: String
    /// Квадратное видео (MP4, H.264, без звука), подписанная ссылка на несколько часов.
    var square: String?
    var state: VideoState
    /// Вертикальное видео для телефона, если у обложки оно есть.
    var tall: String?

    init(albumId: String = "", square: String? = nil, state: VideoState = .unknown, tall: String? = nil) {
        self.albumId = albumId
        self.square = square
        self.state = state
        self.tall = tall
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albumId = try c.decodeIfPresent(String.self, forKey: "albumId") ?? ""
        square = try c.decodeIfPresent(String.self, forKey: "square")
        state = try c.decodeIfPresent(VideoState.self, forKey: "state") ?? .unknown
        tall = try c.decodeIfPresent(String.self, forKey: "tall")
    }
}

struct AlbumRef: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var image: ImageSet?
    var title: String

    init(id: String = "", image: ImageSet? = nil, title: String = "") {
        self.id = id
        self.image = image
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Карточка альбома в списках.
struct AlbumSummary: Codable, Hashable, Sendable, Identifiable {
    var artist: ArtistRef
    var deezerId: Int?
    var durationMs: Int?
    var explicit: Bool
    var id: String
    var image: ImageSet?
    /// 3–5 основных цветов обложки (`#rrggbb`, самый заметный первым); `null`, пока обложка не скопирована.
    var palette: [String]?
    var recordType: RecordType
    var releaseDate: String?
    var saved: Bool
    var title: String
    var tracksCount: Int?

    init(artist: ArtistRef, deezerId: Int? = nil, durationMs: Int? = nil, explicit: Bool = false, id: String = "", image: ImageSet? = nil, palette: [String]? = nil, recordType: RecordType = .unknown, releaseDate: String? = nil, saved: Bool = false, title: String = "", tracksCount: Int? = nil) {
        self.artist = artist
        self.deezerId = deezerId
        self.durationMs = durationMs
        self.explicit = explicit
        self.id = id
        self.image = image
        self.palette = palette
        self.recordType = recordType
        self.releaseDate = releaseDate
        self.saved = saved
        self.title = title
        self.tracksCount = tracksCount
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistRef.self, forKey: "artist")
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        explicit = try c.decodeIfPresent(Bool.self, forKey: "explicit") ?? false
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        palette = try c.decodeIfPresent([String].self, forKey: "palette")
        recordType = try c.decodeIfPresent(RecordType.self, forKey: "recordType") ?? .unknown
        releaseDate = try c.decodeIfPresent(String.self, forKey: "releaseDate")
        saved = try c.decodeIfPresent(Bool.self, forKey: "saved") ?? false
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        tracksCount = try c.decodeIfPresent(Int.self, forKey: "tracksCount")
    }
}

/// Предложенные точки сведения: с какой сильной доли входить в трек и где из него выходить.
struct AnalysisCues: Codable, Hashable, Sendable {
    var mixInMs: Int
    var mixOutMs: Int

    init(mixInMs: Int = 0, mixOutMs: Int = 0) {
        self.mixInMs = mixInMs
        self.mixOutMs = mixOutMs
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        mixInMs = try c.decodeIfPresent(Int.self, forKey: "mixInMs") ?? 0
        mixOutMs = try c.decodeIfPresent(Int.self, forKey: "mixOutMs") ?? 0
    }
}

/// Среда APNs: отладочные сборки получают токены песочницы, TestFlight и App Store — боевые.
enum ApnsEnvironment: String, Codable, Hashable, Sendable, CaseIterable {
    case sandbox = "sandbox"
    case production = "production"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct AppDownload: Codable, Hashable, Sendable {
    /// `aarch64`, `x86_64` или `universal` (Android и плагин)
    var arch: String
    /// Под каким именем файл сохранится, например `DalyWave-0.2.0.dmg`
    var fileName: String
    /// Минимальная версия системы: `13` — macOS 13, `10` — Windows 10, `8` — Android 8.0, `7.6` — Stream Deck
    var minOsVersion: String
    /// `macos`, `windows`, `android` или `streamdeck`
    var os: String
    /// `mac` (Apple silicon), `mac-intel`, `windows`, `android`, `streamdeck` (плагин Stream Deck)
    var platform: String
    var publishedAt: String
    /// Размер установщика
    var sizeBytes: Int
    /// Скачать: редирект на файл этого сервера или прямая ссылка на файл выпуска GitHub
    var url: String
    var version: String

    init(arch: String = "", fileName: String = "", minOsVersion: String = "", os: String = "", platform: String = "", publishedAt: String = "", sizeBytes: Int = 0, url: String = "", version: String = "") {
        self.arch = arch
        self.fileName = fileName
        self.minOsVersion = minOsVersion
        self.os = os
        self.platform = platform
        self.publishedAt = publishedAt
        self.sizeBytes = sizeBytes
        self.url = url
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        arch = try c.decodeIfPresent(String.self, forKey: "arch") ?? ""
        fileName = try c.decodeIfPresent(String.self, forKey: "fileName") ?? ""
        minOsVersion = try c.decodeIfPresent(String.self, forKey: "minOsVersion") ?? ""
        os = try c.decodeIfPresent(String.self, forKey: "os") ?? ""
        platform = try c.decodeIfPresent(String.self, forKey: "platform") ?? ""
        publishedAt = try c.decodeIfPresent(String.self, forKey: "publishedAt") ?? ""
        sizeBytes = try c.decodeIfPresent(Int.self, forKey: "sizeBytes") ?? 0
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

struct AppRelease: Codable, Hashable, Sendable {
    var arch: String
    /// Размер установщика, если он есть в выпуске
    var installerSizeBytes: Int?
    var notes: String?
    var publishedAt: String
    var sizeBytes: Int
    var target: String
    var version: String

    init(arch: String = "", installerSizeBytes: Int? = nil, notes: String? = nil, publishedAt: String = "", sizeBytes: Int = 0, target: String = "", version: String = "") {
        self.arch = arch
        self.installerSizeBytes = installerSizeBytes
        self.notes = notes
        self.publishedAt = publishedAt
        self.sizeBytes = sizeBytes
        self.target = target
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        arch = try c.decodeIfPresent(String.self, forKey: "arch") ?? ""
        installerSizeBytes = try c.decodeIfPresent(Int.self, forKey: "installerSizeBytes")
        notes = try c.decodeIfPresent(String.self, forKey: "notes")
        publishedAt = try c.decodeIfPresent(String.self, forKey: "publishedAt") ?? ""
        sizeBytes = try c.decodeIfPresent(Int.self, forKey: "sizeBytes") ?? 0
        target = try c.decodeIfPresent(String.self, forKey: "target") ?? ""
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

struct AppToken: Codable, Hashable, Sendable {
    var device: Device
    /// `dwd_…`: передаётся как `Authorization: Bearer`. Показывается один раз.
    var token: String
    var user: User

    init(device: Device, token: String = "", user: User) {
        self.device = device
        self.token = token
        self.user = user
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        device = try c.decode(Device.self, forKey: "device")
        token = try c.decodeIfPresent(String.self, forKey: "token") ?? ""
        user = try c.decode(User.self, forKey: "user")
    }
}

struct AppTokenRequest: Codable, Hashable, Sendable {
    var appVersion: String?
    /// Одноразовый код из адреса возврата, живёт 60 секунд.
    var code: String
    var codeVerifier: String

    init(appVersion: String? = nil, code: String = "", codeVerifier: String = "") {
        self.appVersion = appVersion
        self.code = code
        self.codeVerifier = codeVerifier
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        code = try c.decodeIfPresent(String.self, forKey: "code") ?? ""
        codeVerifier = try c.decodeIfPresent(String.self, forKey: "codeVerifier") ?? ""
    }
}

/// Коротко об артисте из Википедии.
struct ArtistAbout: Codable, Hashable, Sendable {
    var active: ActiveYears?
    /// До трёх жанров.
    var genres: [String]
    /// Группа, а не человек.
    var group: Bool
    /// Язык статьи: `ru` или `en`.
    var lang: String
    /// Город рождения или основания.
    var origin: String?
    /// Начало статьи: несколько предложений, без ударений.
    var summary: String
    /// Статья целиком — «Читать дальше».
    var url: String

    init(active: ActiveYears? = nil, genres: [String] = [], group: Bool = false, lang: String = "", origin: String? = nil, summary: String = "", url: String = "") {
        self.active = active
        self.genres = genres
        self.group = group
        self.lang = lang
        self.origin = origin
        self.summary = summary
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        active = try c.decodeIfPresent(ActiveYears.self, forKey: "active")
        genres = try c.decodeIfPresent([String].self, forKey: "genres") ?? []
        group = try c.decodeIfPresent(Bool.self, forKey: "group") ?? false
        lang = try c.decodeIfPresent(String.self, forKey: "lang") ?? ""
        origin = try c.decodeIfPresent(String.self, forKey: "origin")
        summary = try c.decodeIfPresent(String.self, forKey: "summary") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Страница артиста.
struct ArtistDetail: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    var follow: FollowState?
    var related: [ArtistSummary]
    var releases: Releases
    var topTracks: [Track]
    /// Сколько треков дискографии уже на сервере («скачано 48 из 132»).
    var tracksOnServer: Int
    var tracksTotal: Int
    /// Анонсированные релизы («Скоро»), ближайшие первыми. В `releases` их нет.
    var upcoming: [UpcomingRelease]?

    init(artist: ArtistSummary, follow: FollowState? = nil, related: [ArtistSummary] = [], releases: Releases, topTracks: [Track] = [], tracksOnServer: Int = 0, tracksTotal: Int = 0, upcoming: [UpcomingRelease]? = nil) {
        self.artist = artist
        self.follow = follow
        self.related = related
        self.releases = releases
        self.topTracks = topTracks
        self.tracksOnServer = tracksOnServer
        self.tracksTotal = tracksTotal
        self.upcoming = upcoming
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        follow = try c.decodeIfPresent(FollowState.self, forKey: "follow")
        related = try c.decodeIfPresent([ArtistSummary].self, forKey: "related") ?? []
        releases = try c.decode(Releases.self, forKey: "releases")
        topTracks = try c.decodeIfPresent([Track].self, forKey: "topTracks") ?? []
        tracksOnServer = try c.decodeIfPresent(Int.self, forKey: "tracksOnServer") ?? 0
        tracksTotal = try c.decodeIfPresent(Int.self, forKey: "tracksTotal") ?? 0
        upcoming = try c.decodeIfPresent([UpcomingRelease].self, forKey: "upcoming")
    }
}

/// Ответ `GET /api/artists/{id}/about`. `about: null` — статьи нет, блока нет.
struct ArtistInfo: Codable, Hashable, Sendable {
    var about: ArtistAbout?
    var artistId: String

    init(about: ArtistAbout? = nil, artistId: String = "") {
        self.about = about
        self.artistId = artistId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        about = try c.decodeIfPresent(ArtistAbout.self, forKey: "about")
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId") ?? ""
    }
}

struct ArtistRef: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String

    init(id: String = "", name: String = "") {
        self.id = id
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
    }
}

enum ArtistRole: String, Codable, Hashable, Sendable, CaseIterable {
    case main = "main"
    case featured = "featured"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Карточка артиста в списках.
struct ArtistSummary: Codable, Hashable, Sendable, Identifiable {
    var albumsCount: Int?
    var deezerId: Int?
    var fans: Int?
    var followed: Bool
    var id: String
    var image: ImageSet?
    var name: String

    init(albumsCount: Int? = nil, deezerId: Int? = nil, fans: Int? = nil, followed: Bool = false, id: String = "", image: ImageSet? = nil, name: String = "") {
        self.albumsCount = albumsCount
        self.deezerId = deezerId
        self.fans = fans
        self.followed = followed
        self.id = id
        self.image = image
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albumsCount = try c.decodeIfPresent(Int.self, forKey: "albumsCount")
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        fans = try c.decodeIfPresent(Int.self, forKey: "fans")
        followed = try c.decodeIfPresent(Bool.self, forKey: "followed") ?? false
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
    }
}

/// Кодек аудиофайла. Хранится в `audio_files.codec`.
enum AudioCodec: String, Codable, Hashable, Sendable, CaseIterable {
    case opus = "opus"
    case vorbis = "vorbis"
    case aac = "aac"
    case mp3 = "mp3"
    case flac = "flac"
    case alac = "alac"
    case pcm = "pcm"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Контейнер аудиофайла. Хранится в `audio_files.container`.
enum AudioContainer: String, Codable, Hashable, Sendable, CaseIterable {
    case ogg = "ogg"
    case webm = "webm"
    case mp4 = "mp4"
    case mp3 = "mp3"
    case flac = "flac"
    case wav = "wav"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Есть ли аудио записи на сервере. Интерфейс показывает это значками.
enum AudioStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case none = "none"
    case queued = "queued"
    case acquiring = "acquiring"
    case ready = "ready"
    case disputed = "disputed"
    case unavailable = "unavailable"
    case failed = "failed"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Какие способы входа включены на сервере.
struct AuthProviders: Codable, Hashable, Sendable {
    /// Публичное демо: на экране входа — «Войти в демо» без пароля (`POST /api/auth/demo`).
    var demo: Bool?
    /// Свои аккаунты: форма логина и пароля.
    var local: Bool
    var oidc: OidcProvider?
    /// Включён ли аварийный вход паролем из `.env`.
    var password: Bool
    /// Провайдеры OIDC в порядке кнопок.
    var providers: [OidcProvider]
    /// Первый запуск: людей ещё нет, экран входа предлагает создать администратора.
    var setup: Bool

    init(demo: Bool? = nil, local: Bool = false, oidc: OidcProvider? = nil, password: Bool = false, providers: [OidcProvider] = [], setup: Bool = false) {
        self.demo = demo
        self.local = local
        self.oidc = oidc
        self.password = password
        self.providers = providers
        self.setup = setup
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        demo = try c.decodeIfPresent(Bool.self, forKey: "demo")
        local = try c.decodeIfPresent(Bool.self, forKey: "local") ?? false
        oidc = try c.decodeIfPresent(OidcProvider.self, forKey: "oidc")
        password = try c.decodeIfPresent(Bool.self, forKey: "password") ?? false
        providers = try c.decodeIfPresent([OidcProvider].self, forKey: "providers") ?? []
        setup = try c.decodeIfPresent(Bool.self, forKey: "setup") ?? false
    }
}

/// Как открыта текущая сессия.
enum AuthVia: String, Codable, Hashable, Sendable, CaseIterable {
    case oidc = "oidc"
    case password = "password"
    case device = "device"
    case local = "local"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// «Не рекомендовать»: трек или артист.
struct BlockedItem: Codable, Hashable, Sendable, Identifiable {
    var artist: ArtistSummary?
    var createdAt: String
    var id: String
    var kind: BlockedKind
    var track: Track?

    init(artist: ArtistSummary? = nil, createdAt: String = "", id: String = "", kind: BlockedKind = .unknown, track: Track? = nil) {
        self.artist = artist
        self.createdAt = createdAt
        self.id = id
        self.kind = kind
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decodeIfPresent(ArtistSummary.self, forKey: "artist")
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(BlockedKind.self, forKey: "kind") ?? .unknown
        track = try c.decodeIfPresent(Track.self, forKey: "track")
    }
}

enum BlockedKind: String, Codable, Hashable, Sendable, CaseIterable {
    case track = "track"
    case artist = "artist"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct BlockedList: Codable, Hashable, Sendable {
    var items: [BlockedItem]

    init(items: [BlockedItem] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([BlockedItem].self, forKey: "items") ?? []
    }
}

/// Артист-ориентир («как Скриптонит») или исключение («без Моргенштерна»).
struct BriefArtist: Codable, Hashable, Sendable, Identifiable {
    /// Найденный артист каталога; `None` — не нашли.
    var id: String?
    /// Имя артиста в каталоге (или как написано, если не нашли).
    var name: String
    /// Как написал человек: «Скриптонита».
    var said: String

    init(id: String? = nil, name: String = "", said: String = "") {
        self.id = id
        self.name = name
        self.said = said
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decodeIfPresent(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        said = try c.decodeIfPresent(String.self, forKey: "said") ?? ""
    }
}

/// Адрес для окна браузера: действует один раз и недолго.
struct BrowserTicket: Codable, Hashable, Sendable {
    /// Путь на этом сервере.
    var url: String

    init(url: String = "") {
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Наша сущность для id Deezer: поле `type` говорит, какая.
enum CatalogEntity: Codable, Hashable, Sendable {
    case artist(ArtistSummary)
    case album(AlbumSummary)
    case track(Track)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "type")
        switch tag {
        case "artist": self = .artist(try ArtistSummary(from: decoder))
        case "album": self = .album(try AlbumSummary(from: decoder))
        case "track": self = .track(try Track(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .artist(let v):
            try c.encode("artist", forKey: "type")
            try v.encode(to: encoder)
        case .album(let v):
            try c.encode("album", forKey: "type")
            try v.encode(to: encoder)
        case .track(let v):
            try c.encode("track", forKey: "type")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "type")
        }
    }
}

/// Качество по сотовой сети: «Обычное» или «Экономия» — Opus 64 кбит/с.
enum CellularQuality: String, Codable, Hashable, Sendable, CaseIterable {
    case normal = "normal"
    case saver = "saver"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Чарт целиком: треки по местам, альбомы и артисты — по трекам чарта.
struct ChartDetail: Codable, Hashable, Sendable {
    /// Альбомы и EP, чьи треки стоят выше всего.
    var albums: [AlbumSummary]
    /// Артисты, чьи треки стоят выше всего.
    var artists: [ArtistSummary]
    var chart: ChartSummary
    /// По местам: первый — №1.
    var tracks: [Track]
    /// Чарт собирается прямо сейчас: стоит спросить ещё раз через несколько секунд.
    var updating: Bool

    init(albums: [AlbumSummary] = [], artists: [ArtistSummary] = [], chart: ChartSummary, tracks: [Track] = [], updating: Bool = false) {
        self.albums = albums
        self.artists = artists
        self.chart = chart
        self.tracks = tracks
        self.updating = updating
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent([AlbumSummary].self, forKey: "albums") ?? []
        artists = try c.decodeIfPresent([ArtistSummary].self, forKey: "artists") ?? []
        chart = try c.decode(ChartSummary.self, forKey: "chart")
        tracks = try c.decodeIfPresent([Track].self, forKey: "tracks") ?? []
        updating = try c.decodeIfPresent(Bool.self, forKey: "updating") ?? false
    }
}

enum ChartKind: String, Codable, Hashable, Sendable, CaseIterable {
    case country = "country"
    case world = "world"
    case genre = "genre"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct ChartList: Codable, Hashable, Sendable {
    var items: [ChartSummary]

    init(items: [ChartSummary] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([ChartSummary].self, forKey: "items") ?? []
    }
}

/// Чарт в списке.
struct ChartSummary: Codable, Hashable, Sendable, Identifiable {
    /// `ru`, `world`, `genre-116`.
    var id: String
    var image: ImageSet?
    var kind: ChartKind
    /// По-русски; интерфейс переводит по `id`.
    var title: String
    /// Когда чарт собран. `null` — ещё ни разу.
    var updatedAt: String?

    init(id: String = "", image: ImageSet? = nil, kind: ChartKind = .unknown, title: String = "", updatedAt: String? = nil) {
        self.id = id
        self.image = image
        self.kind = kind
        self.title = title
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        kind = try c.decodeIfPresent(ChartKind.self, forKey: "kind") ?? .unknown
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt")
    }
}

/// Кандидат в клипы из выдачи YouTube с оценкой загрузчика.
struct ClipCandidate: Codable, Hashable, Sendable {
    var channel: String?
    var durationS: Double?
    /// Почему не годится; нет — годится.
    var rejected: [String]?
    var score: Double?
    /// Чей канал: `artist` (исполнителя), `official` (проверенный, с пометкой клипа), `vevo`,
    /// `label` (лейбла альбома); нет — чужой.
    var source: String?
    var title: String?
    var videoId: String
    var views: Int?

    init(channel: String? = nil, durationS: Double? = nil, rejected: [String]? = nil, score: Double? = nil, source: String? = nil, title: String? = nil, videoId: String = "", views: Int? = nil) {
        self.channel = channel
        self.durationS = durationS
        self.rejected = rejected
        self.score = score
        self.source = source
        self.title = title
        self.videoId = videoId
        self.views = views
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        channel = try c.decodeIfPresent(String.self, forKey: "channel")
        durationS = try c.decodeIfPresent(Double.self, forKey: "durationS")
        rejected = try c.decodeIfPresent([String].self, forKey: "rejected")
        score = try c.decodeIfPresent(Double.self, forKey: "score")
        source = try c.decodeIfPresent(String.self, forKey: "source")
        title = try c.decodeIfPresent(String.self, forKey: "title")
        videoId = try c.decodeIfPresent(String.self, forKey: "videoId") ?? ""
        views = try c.decodeIfPresent(Int.self, forKey: "views")
    }
}

/// Выбор администратора.
enum ClipChoice: Codable, Hashable, Sendable {
    /// Закрепить ролик из кандидатов.
    case video(Video)
    /// Закрепить ролик по ссылке YouTube.
    case url(Url)
    /// Без клипа: показывать обложку и больше не искать.
    case none
    /// Снять выбор и найти лучший заново.
    case auto
    /// Оставить нынешний клип (жалобы разобраны).
    case keep
    /// Обновить кандидатов.
    case search
    case unknown(String)

    struct Video: Codable, Hashable, Sendable {
        var videoId: String

        init(videoId: String = "") {
            self.videoId = videoId
        }

        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: Key.self)
            videoId = try c.decodeIfPresent(String.self, forKey: "videoId") ?? ""
        }
    }

    struct Url: Codable, Hashable, Sendable {
        var url: String

        init(url: String = "") {
            self.url = url
        }

        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: Key.self)
            url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
        }
    }

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "action")
        switch tag {
        case "video": self = .video(try Video(from: decoder))
        case "url": self = .url(try Url(from: decoder))
        case "none": self = .none
        case "auto": self = .auto
        case "keep": self = .keep
        case "search": self = .search
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .video(let v):
            try c.encode("video", forKey: "action")
            try v.encode(to: encoder)
        case .url(let v):
            try c.encode("url", forKey: "action")
            try v.encode(to: encoder)
        case .none:
            try c.encode("none", forKey: "action")
        case .auto:
            try c.encode("auto", forKey: "action")
        case .keep:
            try c.encode("keep", forKey: "action")
        case .search:
            try c.encode("search", forKey: "action")
        case .unknown(let tag): try c.encode(tag, forKey: "action")
        }
    }
}

struct ClipList: Codable, Hashable, Sendable {
    /// В порядке запроса; неизвестные треки пропущены.
    var items: [TrackClip]

    init(items: [TrackClip] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([TrackClip].self, forKey: "items") ?? []
    }
}

/// Кусок клипа `[video_start_ms, video_end_ms)` на своей прямой.
struct ClipSegment: Codable, Hashable, Sendable {
    var offsetMs: Int
    var rate: Double
    var videoEndMs: Int
    var videoStartMs: Int

    init(offsetMs: Int = 0, rate: Double = 0, videoEndMs: Int = 0, videoStartMs: Int = 0) {
        self.offsetMs = offsetMs
        self.rate = rate
        self.videoEndMs = videoEndMs
        self.videoStartMs = videoStartMs
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        offsetMs = try c.decodeIfPresent(Int.self, forKey: "offsetMs") ?? 0
        rate = try c.decodeIfPresent(Double.self, forKey: "rate") ?? 0
        videoEndMs = try c.decodeIfPresent(Int.self, forKey: "videoEndMs") ?? 0
        videoStartMs = try c.decodeIfPresent(Int.self, forKey: "videoStartMs") ?? 0
    }
}

/// Клип целиком в такт с треком: позиция трека = `offset_ms` + позиция видео × `rate`.
/// Сценка посреди клипа или вырезанный куплет сдвигают остаток — тогда кусков несколько
/// (`segments`), у каждого своя прямая; `offset_ms` и `rate` — у самого длинного.
struct ClipSync: Codable, Hashable, Sendable {
    var offsetMs: Int
    var rate: Double
    /// Пусто — весь клип на одной прямой.
    var segments: [ClipSegment]?

    init(offsetMs: Int = 0, rate: Double = 0, segments: [ClipSegment]? = nil) {
        self.offsetMs = offsetMs
        self.rate = rate
        self.segments = segments
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        offsetMs = try c.decodeIfPresent(Int.self, forKey: "offsetMs") ?? 0
        rate = try c.decodeIfPresent(Double.self, forKey: "rate") ?? 0
        segments = try c.decodeIfPresent([ClipSegment].self, forKey: "segments")
    }
}

/// Клип трека для листа «Клип».
struct ClipView: Codable, Hashable, Sendable {
    /// Может выбирать клип (администратор). Остальные — только «Скрыть клип».
    var canChoose: Bool
    /// Администратору: кандидаты последнего поиска (до 8), годные первыми.
    var candidates: [ClipCandidate]
    var channel: String?
    /// Этот человек скрыл нынешний клип у себя.
    var hidden: Bool
    /// Выбор администратора: закреплён ролик или «без клипа». Автопоиск его не меняет.
    var pinned: Bool
    /// Администратору: сколько человек скрыли нынешний клип.
    var reports: Int
    /// Администратору: ищутся кандидаты.
    var searching: Bool
    /// Чей канал (см. [`ClipCandidate::source`]); `pinned` — выбрал администратор.
    var source: String?
    /// `ready` — есть (ссылка в `url`), `pending` — ищется или режется, `none` — нет.
    var state: VideoState
    var trackId: String
    var url: String?
    var videoId: String?
    var videoTitle: String?

    init(canChoose: Bool = false, candidates: [ClipCandidate] = [], channel: String? = nil, hidden: Bool = false, pinned: Bool = false, reports: Int = 0, searching: Bool = false, source: String? = nil, state: VideoState = .unknown, trackId: String = "", url: String? = nil, videoId: String? = nil, videoTitle: String? = nil) {
        self.canChoose = canChoose
        self.candidates = candidates
        self.channel = channel
        self.hidden = hidden
        self.pinned = pinned
        self.reports = reports
        self.searching = searching
        self.source = source
        self.state = state
        self.trackId = trackId
        self.url = url
        self.videoId = videoId
        self.videoTitle = videoTitle
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        canChoose = try c.decodeIfPresent(Bool.self, forKey: "canChoose") ?? false
        candidates = try c.decodeIfPresent([ClipCandidate].self, forKey: "candidates") ?? []
        channel = try c.decodeIfPresent(String.self, forKey: "channel")
        hidden = try c.decodeIfPresent(Bool.self, forKey: "hidden") ?? false
        pinned = try c.decodeIfPresent(Bool.self, forKey: "pinned") ?? false
        reports = try c.decodeIfPresent(Int.self, forKey: "reports") ?? 0
        searching = try c.decodeIfPresent(Bool.self, forKey: "searching") ?? false
        source = try c.decodeIfPresent(String.self, forKey: "source")
        state = try c.decodeIfPresent(VideoState.self, forKey: "state") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url")
        videoId = try c.decodeIfPresent(String.self, forKey: "videoId")
        videoTitle = try c.decodeIfPresent(String.self, forKey: "videoTitle")
    }
}

/// Подготовить видео ленты: клипы и живые обложки этих треков ставятся в очередь, готовые —
/// со ссылками.
struct ClipsRequest: Codable, Hashable, Sendable {
    /// До 20 треков.
    var trackIds: [String]

    init(trackIds: [String] = []) {
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

/// Подтверждение команды: клиент шлёт его с `to` (кому), сервер доставляет с `from` (от кого).
struct ConnectAck: Codable, Hashable, Sendable, Identifiable {
    /// Машинная причина: `offline` (устройства нет в сети), `failed`, `unsupported`.
    var error: String?
    var from: String?
    var id: String
    var ok: Bool
    var to: String?

    init(error: String? = nil, from: String? = nil, id: String = "", ok: Bool = false, to: String? = nil) {
        self.error = error
        self.from = from
        self.id = id
        self.ok = ok
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        error = try c.decodeIfPresent(String.self, forKey: "error")
        from = try c.decodeIfPresent(String.self, forKey: "from")
        id = try c.decode(String.self, forKey: "id")
        ok = try c.decodeIfPresent(Bool.self, forKey: "ok") ?? false
        to = try c.decodeIfPresent(String.self, forKey: "to")
    }
}

/// Активным стало другое устройство (или то же после переподключения). Прежнее активное
/// останавливает звук и становится пультом; при переносе `to` берёт `state` и продолжает.
struct ConnectActive: Codable, Hashable, Sendable {
    var deviceId: String?
    /// Кто был активным до этого.
    var from: String?
    var state: PlaybackState?
    /// Перенос воспроизведения: новое активное устройство продолжает `state`.
    var transfer: Bool

    init(deviceId: String? = nil, from: String? = nil, state: PlaybackState? = nil, transfer: Bool = false) {
        self.deviceId = deviceId
        self.from = from
        self.state = state
        self.transfer = transfer
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId")
        from = try c.decodeIfPresent(String.self, forKey: "from")
        state = try c.decodeIfPresent(PlaybackState.self, forKey: "state")
        transfer = try c.decodeIfPresent(Bool.self, forKey: "transfer") ?? false
    }
}

/// Что устройство умеет — пульт прячет то, чего нет.
struct ConnectCapabilities: Codable, Hashable, Sendable {
    /// Режим переходов «Диджей» (движок приложения).
    var dj: Bool?
    /// Только пульт: звук здесь не играет (часы), перенести сюда воспроизведение нельзя.
    var remote: Bool?
    /// Громкость меняется из приложения (у Safari на iPhone — только кнопками телефона).
    var volume: Bool?

    init(dj: Bool? = nil, remote: Bool? = nil, volume: Bool? = nil) {
        self.dj = dj
        self.remote = remote
        self.volume = volume
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        dj = try c.decodeIfPresent(Bool.self, forKey: "dj")
        remote = try c.decodeIfPresent(Bool.self, forKey: "remote")
        volume = try c.decodeIfPresent(Bool.self, forKey: "volume")
    }
}

/// Команда от устройства `from`: выполнить и ответить `connect.ack`.
struct ConnectCommand: Codable, Hashable, Sendable, Identifiable {
    var command: RemoteCommand
    var from: String
    var id: String

    init(command: RemoteCommand, from: String = "", id: String = "") {
        self.command = command
        self.from = from
        self.id = id
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        command = try c.decode(RemoteCommand.self, forKey: "command")
        from = try c.decodeIfPresent(String.self, forKey: "from") ?? ""
        id = try c.decode(String.self, forKey: "id")
    }
}

/// Устройство в списке «Где играть».
struct ConnectDevice: Codable, Hashable, Sendable, Identifiable {
    /// Звук играет здесь (даже если устройство пропало из сети).
    var active: Bool
    var appVersion: String?
    var capabilities: ConnectCapabilities
    /// Где играть музыку, выбранную на этом устройстве, пока она играет на другом.
    var choice: PlayChoice?
    var id: String
    var kind: ConnectKind
    var lastSeenAt: String
    /// Медиаплеер (компьютер у колонок): пока звук на нём, выбор на других устройствах идёт сюда.
    var mediaPlayer: Bool?
    var name: String
    /// Соединение открыто и устройство напоминало о себе за последние 15 с.
    var online: Bool
    var platform: Platform

    init(active: Bool = false, appVersion: String? = nil, capabilities: ConnectCapabilities, choice: PlayChoice? = nil, id: String = "", kind: ConnectKind = .unknown, lastSeenAt: String = "", mediaPlayer: Bool? = nil, name: String = "", online: Bool = false, platform: Platform = .unknown) {
        self.active = active
        self.appVersion = appVersion
        self.capabilities = capabilities
        self.choice = choice
        self.id = id
        self.kind = kind
        self.lastSeenAt = lastSeenAt
        self.mediaPlayer = mediaPlayer
        self.name = name
        self.online = online
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        active = try c.decodeIfPresent(Bool.self, forKey: "active") ?? false
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        capabilities = try c.decode(ConnectCapabilities.self, forKey: "capabilities")
        choice = try c.decodeIfPresent(PlayChoice.self, forKey: "choice")
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(ConnectKind.self, forKey: "kind") ?? .unknown
        lastSeenAt = try c.decodeIfPresent(String.self, forKey: "lastSeenAt") ?? ""
        mediaPlayer = try c.decodeIfPresent(Bool.self, forKey: "mediaPlayer")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        online = try c.decodeIfPresent(Bool.self, forKey: "online") ?? false
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

/// `PATCH /api/devices/{id}`: настройки устройства; не заданное не меняется.
struct ConnectDevicePatch: Codable, Hashable, Sendable {
    var choice: PlayChoice?
    var mediaPlayer: Bool?

    init(choice: PlayChoice? = nil, mediaPlayer: Bool? = nil) {
        self.choice = choice
        self.mediaPlayer = mediaPlayer
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        choice = try c.decodeIfPresent(PlayChoice.self, forKey: "choice")
        mediaPlayer = try c.decodeIfPresent(Bool.self, forKey: "mediaPlayer")
    }
}

/// Список устройств: активное — первым, затем в сети, затем недавние.
struct ConnectDevices: Codable, Hashable, Sendable {
    var activeDeviceId: String?
    var devices: [ConnectDevice]

    init(activeDeviceId: String? = nil, devices: [ConnectDevice] = []) {
        self.activeDeviceId = activeDeviceId
        self.devices = devices
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activeDeviceId = try c.decodeIfPresent(String.self, forKey: "activeDeviceId")
        devices = try c.decodeIfPresent([ConnectDevice].self, forKey: "devices") ?? []
    }
}

/// `connect.handoff`: музыку подхватили (`transferred`) или предлагают подхватить на устройстве `to`.
struct ConnectHandoff: Codable, Hashable, Sendable {
    var from: String
    /// Имя наушников («AirPods Захара»), если причина — они.
    var output: String?
    /// Продолжить со звуком (на прежнем устройстве музыка играла).
    var play: Bool
    var reason: HandoffReason
    var to: String
    /// Перенос уже сделан (режим «Сразу»); иначе — предложение «Продолжить здесь?».
    var transferred: Bool

    init(from: String = "", output: String? = nil, play: Bool = false, reason: HandoffReason = .unknown, to: String = "", transferred: Bool = false) {
        self.from = from
        self.output = output
        self.play = play
        self.reason = reason
        self.to = to
        self.transferred = transferred
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        from = try c.decodeIfPresent(String.self, forKey: "from") ?? ""
        output = try c.decodeIfPresent(String.self, forKey: "output")
        play = try c.decodeIfPresent(Bool.self, forKey: "play") ?? false
        reason = try c.decodeIfPresent(HandoffReason.self, forKey: "reason") ?? .unknown
        to = try c.decodeIfPresent(String.self, forKey: "to") ?? ""
        transferred = try c.decodeIfPresent(Bool.self, forKey: "transferred") ?? false
    }
}

/// Первое сообщение устройства после `hello` сервера: кто оно. Повторяется после каждого переподключения.
struct ConnectHello: Codable, Hashable, Sendable {
    var appVersion: String?
    var capabilities: ConnectCapabilities?
    /// Постоянный id приложения или id вкладки; до 64 символов.
    var deviceId: String
    var kind: ConnectKind
    /// Имя для списка. У приложений сервер берёт имя устройства из входа («MacBook Pro Захара»).
    var name: String
    var platform: Platform

    init(appVersion: String? = nil, capabilities: ConnectCapabilities? = nil, deviceId: String = "", kind: ConnectKind = .unknown, name: String = "", platform: Platform = .unknown) {
        self.appVersion = appVersion
        self.capabilities = capabilities
        self.deviceId = deviceId
        self.kind = kind
        self.name = name
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        capabilities = try c.decodeIfPresent(ConnectCapabilities.self, forKey: "capabilities")
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId") ?? ""
        kind = try c.decodeIfPresent(ConnectKind.self, forKey: "kind") ?? .unknown
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

/// Вид устройства — для значка в списке.
enum ConnectKind: String, Codable, Hashable, Sendable, CaseIterable {
    case web = "web"
    case laptop = "laptop"
    case desktop = "desktop"
    case phone = "phone"
    case tablet = "tablet"
    case watch = "watch"
    case tv = "tv"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// `connect.learned`: две одинаковые поправки подряд — сервер запомнил, где играть выбранное на `from`,
/// пока звук на `to` (на 12 часов или до обратной поправки).
struct ConnectLearned: Codable, Hashable, Sendable {
    var from: String
    /// Играть на `from` (иначе — на `to`).
    var here: Bool
    var to: String
    var until: String

    init(from: String = "", here: Bool = false, to: String = "", until: String = "") {
        self.from = from
        self.here = here
        self.to = to
        self.until = until
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        from = try c.decodeIfPresent(String.self, forKey: "from") ?? ""
        here = try c.decodeIfPresent(Bool.self, forKey: "here") ?? false
        to = try c.decodeIfPresent(String.self, forKey: "to") ?? ""
        until = try c.decodeIfPresent(String.self, forKey: "until") ?? ""
    }
}

/// `GET /api/devices`: устройства и последнее состояние.
struct ConnectOverview: Codable, Hashable, Sendable {
    var activeDeviceId: String?
    var devices: [ConnectDevice]
    var state: PlaybackState?

    init(activeDeviceId: String? = nil, devices: [ConnectDevice] = [], state: PlaybackState? = nil) {
        self.activeDeviceId = activeDeviceId
        self.devices = devices
        self.state = state
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activeDeviceId = try c.decodeIfPresent(String.self, forKey: "activeDeviceId")
        devices = try c.decodeIfPresent([ConnectDevice].self, forKey: "devices") ?? []
        state = try c.decodeIfPresent(PlaybackState.self, forKey: "state")
    }
}

/// Музыку выбрали на этом устройстве — где ей играть, решает сервер ([`ConnectSend::pick`]).
struct ConnectPick: Codable, Hashable, Sendable {
    /// Здесь подключены наушники.
    var headphones: Bool?

    init(headphones: Bool? = nil) {
        self.headphones = headphones
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        headphones = try c.decodeIfPresent(Bool.self, forKey: "headphones")
    }
}

/// `connect.placed`: где заиграет музыка, выбранная командой с `pick`. `here` — на этом устройстве:
/// пульт включает её сам (активное уже стало им, прежнее остановится).
struct ConnectPlaced: Codable, Hashable, Sendable, Identifiable {
    /// Где заиграет.
    var deviceId: String
    var here: Bool
    /// Id команды.
    var id: String
    /// Второе устройство пары — для «Включить на …».
    var other: String
    var reason: PlaceReason

    init(deviceId: String = "", here: Bool = false, id: String = "", other: String = "", reason: PlaceReason = .unknown) {
        self.deviceId = deviceId
        self.here = here
        self.id = id
        self.other = other
        self.reason = reason
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId") ?? ""
        here = try c.decodeIfPresent(Bool.self, forKey: "here") ?? false
        id = try c.decode(String.self, forKey: "id")
        other = try c.decodeIfPresent(String.self, forKey: "other") ?? ""
        reason = try c.decodeIfPresent(PlaceReason.self, forKey: "reason") ?? .unknown
    }
}

/// Зачем приложение открывает окно провайдера: дать доступ к общему списку друзей или привязать вход.
enum ConnectPurpose: String, Codable, Hashable, Sendable, CaseIterable {
    case friends = "friends"
    case link = "link"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Окно провайдера из приложения, без нового входа и новой сессии.
struct ConnectRequest: Codable, Hashable, Sendable {
    var purpose: ConnectPurpose
    /// Куда вернуть: `dalywave://auth` или `http://127.0.0.1:<порт>/callback`, как у входа.
    var redirectUri: String
    /// Возвращается приложению без изменений.
    var state: String?

    init(purpose: ConnectPurpose = .unknown, redirectUri: String = "", state: String? = nil) {
        self.purpose = purpose
        self.redirectUri = redirectUri
        self.state = state
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        purpose = try c.decodeIfPresent(ConnectPurpose.self, forKey: "purpose") ?? .unknown
        redirectUri = try c.decodeIfPresent(String.self, forKey: "redirectUri") ?? ""
        state = try c.decodeIfPresent(String.self, forKey: "state")
    }
}

/// Команда устройству `to`. Ответ — `connect.ack` с тем же `id`.
struct ConnectSend: Codable, Hashable, Sendable, Identifiable {
    var command: RemoteCommand
    var id: String
    var pick: ConnectPick?
    var to: String

    init(command: RemoteCommand, id: String = "", pick: ConnectPick? = nil, to: String = "") {
        self.command = command
        self.id = id
        self.pick = pick
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        command = try c.decode(RemoteCommand.self, forKey: "command")
        id = try c.decode(String.self, forKey: "id")
        pick = try c.decodeIfPresent(ConnectPick.self, forKey: "pick")
        to = try c.decodeIfPresent(String.self, forKey: "to") ?? ""
    }
}

/// Снимок активного устройства — всем устройствам человека.
struct ConnectState: Codable, Hashable, Sendable {
    var deviceId: String
    var state: PlaybackState

    init(deviceId: String = "", state: PlaybackState) {
        self.deviceId = deviceId
        self.state = state
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId") ?? ""
        state = try c.decode(PlaybackState.self, forKey: "state")
    }
}

/// «Перенести воспроизведение»: устройство `to` продолжит с того же места с той же очередью.
struct ConnectTransfer: Codable, Hashable, Sendable, Identifiable {
    /// Если задан — ответ `connect.ack` с этим `id` (например, `offline`, если устройства нет в сети).
    var id: String?
    /// Играть ли после переноса; не задано — как было.
    var play: Bool?
    var to: String

    init(id: String? = nil, play: Bool? = nil, to: String = "") {
        self.id = id
        self.play = play
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decodeIfPresent(String.self, forKey: "id")
        play = try c.decodeIfPresent(Bool.self, forKey: "play")
        to = try c.decodeIfPresent(String.self, forKey: "to") ?? ""
    }
}

/// Откуда запущено.
enum ContextType: String, Codable, Hashable, Sendable, CaseIterable {
    case album = "album"
    case playlist = "playlist"
    case artist = "artist"
    case wave = "wave"
    case radio = "radio"
    case mix = "mix"
    case search = "search"
    case library = "library"
    case queue = "queue"
    case remote = "remote"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Человек и что он делал. Один человек — одна строка, роли по порядку важности.
struct CreditPerson: Codable, Hashable, Sendable, Identifiable {
    /// Артист каталога, если MusicBrainz знает его страницу в Deezer: нажатие ведёт к его трекам.
    /// `null` — просто имя.
    var artistId: String?
    /// id в MusicBrainz.
    var id: String
    var name: String
    var roles: [CreditRole]

    init(artistId: String? = nil, id: String = "", name: String = "", roles: [CreditRole] = []) {
        self.artistId = artistId
        self.id = id
        self.name = name
        self.roles = roles
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId")
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        roles = try c.decodeIfPresent([CreditRole].self, forKey: "roles") ?? []
    }
}

/// Роль в работе над треком (отношения MusicBrainz).
enum CreditRole: String, Codable, Hashable, Sendable, CaseIterable {
    case writer = "writer"
    case composer = "composer"
    case lyricist = "lyricist"
    case arranger = "arranger"
    case producer = "producer"
    case engineer = "engineer"
    case recording = "recording"
    case mix = "mix"
    case mastering = "mastering"
    case programming = "programming"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct DayPartShare: Codable, Hashable, Sendable {
    /// `morning` (5–12), `day` (12–17), `evening` (17–23), `night`.
    var part: String
    /// Доля времени прослушивания, 0..1.
    var share: Double

    init(part: String = "", share: Double = 0) {
        self.part = part
        self.share = share
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        part = try c.decodeIfPresent(String.self, forKey: "part") ?? ""
        share = try c.decodeIfPresent(Double.self, forKey: "share") ?? 0
    }
}

/// Что искать в Deezer по его id.
enum DeezerKind: String, Codable, Hashable, Sendable, CaseIterable {
    case artist = "artist"
    case album = "album"
    case track = "track"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Вход в общий аккаунт публичного демо — без логина и пароля.
struct DemoLogin: Codable, Hashable, Sendable {
    /// Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения.
    var app: Bool?

    init(app: Bool? = nil) {
        self.app = app
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(Bool.self, forKey: "app")
    }
}

/// Телевизор входит в демо без подтверждения на телефоне: свой код из `/api/auth/tv/code`.
struct DemoTvLogin: Codable, Hashable, Sendable {
    /// `deviceCode` из `/api/auth/tv/code`; сессию телевизор забирает обычным `/api/auth/tv/token`.
    var deviceCode: String

    init(deviceCode: String = "") {
        self.deviceCode = deviceCode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceCode = try c.decodeIfPresent(String.self, forKey: "deviceCode") ?? ""
    }
}

/// Что понято из описания: по этому собирается плейлист. Отдаётся в предпросмотре и приходит обратно
/// в «Ещё в том же духе» и при сохранении — повторно запрос не разбирается.
struct DescribeBrief: Codable, Hashable, Sendable {
    var activity: WaveActivity?
    /// Жанры, которых не надо («без попсы»).
    var avoidGenres: [String]?
    var character: WaveCharacter?
    /// Число треков («20 треков»).
    var count: Int?
    /// В описании есть конкретика — жанр, ориентир или своё слово о звуке: подбор держится описания,
    /// а вкус только подмешивается. Без неё («40 минут для зала») — подбор из своего вкуса под настройки.
    var focused: Bool?
    /// Жанры: `phonk`, `indie`, `rap` …
    var genres: [String]?
    var language: WaveLanguage?
    /// Ориентиры: «как Скриптонит».
    var like: [BriefArtist]?
    /// Длительность, минут («40 минут», «на час»).
    var minutes: Int?
    var mood: WaveMood?
    /// «Без мата».
    var noExplicit: Bool?
    /// «Без медляков».
    var noSlow: Bool?
    /// Обстановка словами для названия: «для зала», «под дождь».
    var scene: String?
    /// Текст для поиска по звучанию (CLAP): то, что описывает звук.
    var sound: String?
    /// Описание как есть.
    var text: String?
    /// Исключённые артисты: «без Моргенштерна».
    var without: [BriefArtist]?

    init(activity: WaveActivity? = nil, avoidGenres: [String]? = nil, character: WaveCharacter? = nil, count: Int? = nil, focused: Bool? = nil, genres: [String]? = nil, language: WaveLanguage? = nil, like: [BriefArtist]? = nil, minutes: Int? = nil, mood: WaveMood? = nil, noExplicit: Bool? = nil, noSlow: Bool? = nil, scene: String? = nil, sound: String? = nil, text: String? = nil, without: [BriefArtist]? = nil) {
        self.activity = activity
        self.avoidGenres = avoidGenres
        self.character = character
        self.count = count
        self.focused = focused
        self.genres = genres
        self.language = language
        self.like = like
        self.minutes = minutes
        self.mood = mood
        self.noExplicit = noExplicit
        self.noSlow = noSlow
        self.scene = scene
        self.sound = sound
        self.text = text
        self.without = without
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activity = try c.decodeIfPresent(WaveActivity.self, forKey: "activity")
        avoidGenres = try c.decodeIfPresent([String].self, forKey: "avoidGenres")
        character = try c.decodeIfPresent(WaveCharacter.self, forKey: "character")
        count = try c.decodeIfPresent(Int.self, forKey: "count")
        focused = try c.decodeIfPresent(Bool.self, forKey: "focused")
        genres = try c.decodeIfPresent([String].self, forKey: "genres")
        language = try c.decodeIfPresent(WaveLanguage.self, forKey: "language")
        like = try c.decodeIfPresent([BriefArtist].self, forKey: "like")
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes")
        mood = try c.decodeIfPresent(WaveMood.self, forKey: "mood")
        noExplicit = try c.decodeIfPresent(Bool.self, forKey: "noExplicit")
        noSlow = try c.decodeIfPresent(Bool.self, forKey: "noSlow")
        scene = try c.decodeIfPresent(String.self, forKey: "scene")
        sound = try c.decodeIfPresent(String.self, forKey: "sound")
        text = try c.decodeIfPresent(String.self, forKey: "text")
        without = try c.decodeIfPresent([BriefArtist].self, forKey: "without")
    }
}

/// «Ещё в том же духе» для предпросмотра: следующие треки после `afterTrackId` без уже показанных.
struct DescribeMore: Codable, Hashable, Sendable {
    /// Последний трек списка — к нему подстраивается начало новых.
    var afterTrackId: String?
    var brief: DescribeBrief
    /// 1–30, по умолчанию 10.
    var count: Int?
    /// Уже показанные треки.
    var exclude: [String]?

    init(afterTrackId: String? = nil, brief: DescribeBrief, count: Int? = nil, exclude: [String]? = nil) {
        self.afterTrackId = afterTrackId
        self.brief = brief
        self.count = count
        self.exclude = exclude
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        afterTrackId = try c.decodeIfPresent(String.self, forKey: "afterTrackId")
        brief = try c.decode(DescribeBrief.self, forKey: "brief")
        count = try c.decodeIfPresent(Int.self, forKey: "count")
        exclude = try c.decodeIfPresent([String].self, forKey: "exclude")
    }
}

/// Предпросмотр: название, описание и треки по порядку (плавно, как сет).
struct DescribePreview: Codable, Hashable, Sendable {
    var brief: DescribeBrief
    /// «Без медляков · только русское»; пустая строка — описывать нечего.
    var description: String
    /// Длительность всех треков.
    var durationMs: Int
    var items: [WaveItem]
    /// «Фонк для зала · 40 мин».
    var title: String

    init(brief: DescribeBrief, description: String = "", durationMs: Int = 0, items: [WaveItem] = [], title: String = "") {
        self.brief = brief
        self.description = description
        self.durationMs = durationMs
        self.items = items
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        brief = try c.decode(DescribeBrief.self, forKey: "brief")
        description = try c.decodeIfPresent(String.self, forKey: "description") ?? ""
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        items = try c.decodeIfPresent([WaveItem].self, forKey: "items") ?? []
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Собрать плейлист по описанию. `exclude` — треки прошлой сборки («Пересобрать»): их сервер
/// постарается не повторять.
struct DescribeRequest: Codable, Hashable, Sendable {
    var exclude: [String]?
    /// 2–300 символов.
    var text: String

    init(exclude: [String]? = nil, text: String = "") {
        self.exclude = exclude
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        exclude = try c.decodeIfPresent([String].self, forKey: "exclude")
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

/// Добавленное «Ещё в том же духе»: id треков по порядку.
struct DescribedAdded: Codable, Hashable, Sendable {
    var trackIds: [String]

    init(trackIds: [String] = []) {
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

/// «Ещё в том же духе» для сохранённого плейлиста: сколько добавить в конец.
struct DescribedMore: Codable, Hashable, Sendable {
    /// 1–30, по умолчанию 10.
    var count: Int?

    init(count: Int? = nil) {
        self.count = count
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        count = try c.decodeIfPresent(Int.self, forKey: "count")
    }
}

/// Настройки сохранённого плейлиста по описанию.
struct DescribedPatch: Codable, Hashable, Sendable {
    var weekly: Bool

    init(weekly: Bool = false) {
        self.weekly = weekly
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        weekly = try c.decodeIfPresent(Bool.self, forKey: "weekly") ?? false
    }
}

/// Плейлист, собранный по описанию.
struct DescribedPlaylist: Codable, Hashable, Sendable {
    var brief: DescribeBrief
    var playlistId: String
    /// Когда неделя обновила его в последний раз.
    var refreshedAt: String?
    var weekly: Bool

    init(brief: DescribeBrief, playlistId: String = "", refreshedAt: String? = nil, weekly: Bool = false) {
        self.brief = brief
        self.playlistId = playlistId
        self.refreshedAt = refreshedAt
        self.weekly = weekly
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        brief = try c.decode(DescribeBrief.self, forKey: "brief")
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId") ?? ""
        refreshedAt = try c.decodeIfPresent(String.self, forKey: "refreshedAt")
        weekly = try c.decodeIfPresent(Bool.self, forKey: "weekly") ?? false
    }
}

/// Устройство с приложением: у каждого свой токен.
struct Device: Codable, Hashable, Sendable, Identifiable {
    var appVersion: String?
    var createdAt: String
    var id: String
    var lastSeenAt: String?
    var name: String
    var platform: Platform

    init(appVersion: String? = nil, createdAt: String = "", id: String = "", lastSeenAt: String? = nil, name: String = "", platform: Platform = .unknown) {
        self.appVersion = appVersion
        self.createdAt = createdAt
        self.id = id
        self.lastSeenAt = lastSeenAt
        self.name = name
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        lastSeenAt = try c.decodeIfPresent(String.self, forKey: "lastSeenAt")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

/// Закреплённое на устройстве.
struct DeviceDownload: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    var id: String
    var kind: DownloadKind
    var refId: String?
    /// Треков в нём на сервере сейчас и всего.
    var tracksReady: Int
    var tracksTotal: Int

    init(createdAt: String = "", id: String = "", kind: DownloadKind = .unknown, refId: String? = nil, tracksReady: Int = 0, tracksTotal: Int = 0) {
        self.createdAt = createdAt
        self.id = id
        self.kind = kind
        self.refId = refId
        self.tracksReady = tracksReady
        self.tracksTotal = tracksTotal
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(DownloadKind.self, forKey: "kind") ?? .unknown
        refId = try c.decodeIfPresent(String.self, forKey: "refId")
        tracksReady = try c.decodeIfPresent(Int.self, forKey: "tracksReady") ?? 0
        tracksTotal = try c.decodeIfPresent(Int.self, forKey: "tracksTotal") ?? 0
    }
}

struct DeviceDownloadList: Codable, Hashable, Sendable {
    var items: [DeviceDownload]

    init(items: [DeviceDownload] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([DeviceDownload].self, forKey: "items") ?? []
    }
}

/// Набор волны устройства после пересборки. Сами строки приходят синхронизацией (`deviceSets`).
struct DeviceSet: Codable, Hashable, Sendable {
    var builtAt: String
    var favorites: Int
    var fresh: Int
    /// Ушло из набора: новое, которое уже сыграно, и то, что больше не подходит.
    var removed: Int

    init(builtAt: String = "", favorites: Int = 0, fresh: Int = 0, removed: Int = 0) {
        self.builtAt = builtAt
        self.favorites = favorites
        self.fresh = fresh
        self.removed = removed
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        builtAt = try c.decodeIfPresent(String.self, forKey: "builtAt") ?? ""
        favorites = try c.decodeIfPresent(Int.self, forKey: "favorites") ?? 0
        fresh = try c.decodeIfPresent(Int.self, forKey: "fresh") ?? 0
        removed = try c.decodeIfPresent(Int.self, forKey: "removed") ?? 0
    }
}

/// Собрать набор волны для устройства: сколько треков любимого и нового поместится в запас.
struct DeviceSetRequest: Codable, Hashable, Sendable {
    /// 0–2000.
    var favorites: Int
    /// 0–2000.
    var fresh: Int

    init(favorites: Int = 0, fresh: Int = 0) {
        self.favorites = favorites
        self.fresh = fresh
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        favorites = try c.decodeIfPresent(Int.self, forKey: "favorites") ?? 0
        fresh = try c.decodeIfPresent(Int.self, forKey: "fresh") ?? 0
    }
}

/// Что закрепить на устройстве.
enum DownloadKind: String, Codable, Hashable, Sendable, CaseIterable {
    case track = "track"
    case album = "album"
    case playlist = "playlist"
    case artist = "artist"
    case liked = "liked"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Что докачивать на сервер по подписке на артиста.
struct DownloadPolicy: Codable, Hashable, Sendable {
    var albums: Bool
    /// Релизы, где главный артист альбома — другой (совместные, «участие»).
    var appearsOn: Bool
    var compilations: Bool
    var eps: Bool
    /// Концертные записи (по названию релиза).
    var live: Bool
    var singles: Bool

    init(albums: Bool = false, appearsOn: Bool = false, compilations: Bool = false, eps: Bool = false, live: Bool = false, singles: Bool = false) {
        self.albums = albums
        self.appearsOn = appearsOn
        self.compilations = compilations
        self.eps = eps
        self.live = live
        self.singles = singles
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent(Bool.self, forKey: "albums") ?? false
        appearsOn = try c.decodeIfPresent(Bool.self, forKey: "appearsOn") ?? false
        compilations = try c.decodeIfPresent(Bool.self, forKey: "compilations") ?? false
        eps = try c.decodeIfPresent(Bool.self, forKey: "eps") ?? false
        live = try c.decodeIfPresent(Bool.self, forKey: "live") ?? false
        singles = try c.decodeIfPresent(Bool.self, forKey: "singles") ?? false
    }
}

/// Качество загрузок на устройство.
enum DownloadQuality: String, Codable, Hashable, Sendable, CaseIterable {
    case high = "high"
    case normal = "normal"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct Downloads: Codable, Hashable, Sendable {
    /// Платформы, для которых есть установщик; порядок — Mac, Mac Intel, Windows, Stream Deck
    var apps: [AppDownload]

    init(apps: [AppDownload] = []) {
        self.apps = apps
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        apps = try c.decodeIfPresent([AppDownload].self, forKey: "apps") ?? []
    }
}

/// Копия плейлиста или микса — обычный плейлист человека.
struct DuplicatePlaylist: Codable, Hashable, Sendable {
    /// Название копии; без него — как у исходного.
    var title: String?

    init(title: String? = nil) {
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        title = try c.decodeIfPresent(String.self, forKey: "title")
    }
}

/// Можно ли встраивать плейлист на чужие сайты (`/embed/playlist/{id}`). По умолчанию — нет.
struct EmbedSettings: Codable, Hashable, Sendable {
    var embeddable: Bool

    init(embeddable: Bool = false) {
        self.embeddable = embeddable
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        embeddable = try c.decodeIfPresent(Bool.self, forKey: "embeddable") ?? false
    }
}

/// Почему прослушивание закончилось.
enum EndReason: String, Codable, Hashable, Sendable, CaseIterable {
    case completed = "completed"
    case skipped = "skipped"
    case previous = "previous"
    case stopped = "stopped"
    case error = "error"
    case interrupted = "interrupted"
    case transferred = "transferred"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Тело любой ошибки API: `{ "error": { "code": "...", "message": "..." } }`.
struct ErrorBody: Codable, Hashable, Sendable {
    var error: ErrorInfo

    init(error: ErrorInfo) {
        self.error = error
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        error = try c.decode(ErrorInfo.self, forKey: "error")
    }
}

struct ErrorInfo: Codable, Hashable, Sendable {
    /// Машинный код в snake_case: по нему интерфейс выбирает текст и действие.
    var code: String
    /// Понятный текст по-русски.
    var message: String

    init(code: String = "", message: String = "") {
        self.code = code
        self.message = message
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        code = try c.decodeIfPresent(String.self, forKey: "code") ?? ""
        message = try c.decodeIfPresent(String.self, forKey: "message") ?? ""
    }
}

/// Пачка событий из приложения: до 500 каждого вида.
struct EventBatch: Codable, Hashable, Sendable {
    var feedback: [FeedbackEvent]?
    var plays: [PlayEvent]?

    init(feedback: [FeedbackEvent]? = nil, plays: [PlayEvent]? = nil) {
        self.feedback = feedback
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        feedback = try c.decodeIfPresent([FeedbackEvent].self, forKey: "feedback")
        plays = try c.decodeIfPresent([PlayEvent].self, forKey: "plays")
    }
}

/// Итог приёма. Принятые и повторы приложение может удалить у себя; отклонённые повторять бессмысленно.
struct EventResult: Codable, Hashable, Sendable {
    var accepted: Int
    /// Уже были приняты раньше.
    var duplicates: Int
    var rejected: [RejectedEvent]

    init(accepted: Int = 0, duplicates: Int = 0, rejected: [RejectedEvent] = []) {
        self.accepted = accepted
        self.duplicates = duplicates
        self.rejected = rejected
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        accepted = try c.decodeIfPresent(Int.self, forKey: "accepted") ?? 0
        duplicates = try c.decodeIfPresent(Int.self, forKey: "duplicates") ?? 0
        rejected = try c.decodeIfPresent([RejectedEvent].self, forKey: "rejected") ?? []
    }
}

/// Вариант этого подбора.
struct ExplainCandidate: Codable, Hashable, Sendable {
    /// Номер грани в `facets`, из которой пришёл вариант.
    var facet: Int?
    /// Оценка подбора (у отсеянных — нет): чем выше, тем ярче точка.
    var score: Double?
    var stage: ExplainStage
    var trackId: String
    var x: Double
    var y: Double

    init(facet: Int? = nil, score: Double? = nil, stage: ExplainStage = .unknown, trackId: String = "", x: Double = 0, y: Double = 0) {
        self.facet = facet
        self.score = score
        self.stage = stage
        self.trackId = trackId
        self.x = x
        self.y = y
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        facet = try c.decodeIfPresent(Int.self, forKey: "facet")
        score = try c.decodeIfPresent(Double.self, forKey: "score")
        stage = try c.decodeIfPresent(ExplainStage.self, forKey: "stage") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        x = try c.decodeIfPresent(Double.self, forKey: "x") ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: "y") ?? 0
    }
}

/// Грань вкуса на карте: облако с подписью.
struct ExplainFacet: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var label: String
    /// Радиус облака.
    var r: Double
    /// Доля вкуса, 0..1.
    var weight: Double
    var x: Double
    var y: Double

    init(id: String = "", label: String = "", r: Double = 0, weight: Double = 0, x: Double = 0, y: Double = 0) {
        self.id = id
        self.label = label
        self.r = r
        self.weight = weight
        self.x = x
        self.y = y
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        label = try c.decodeIfPresent(String.self, forKey: "label") ?? ""
        r = try c.decodeIfPresent(Double.self, forKey: "r") ?? 0
        weight = try c.decodeIfPresent(Double.self, forKey: "weight") ?? 0
        x = try c.decodeIfPresent(Double.self, forKey: "x") ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: "y") ?? 0
    }
}

/// Ближайший соперник выбранного.
struct ExplainRival: Codable, Hashable, Sendable {
    var artists: String
    var title: String
    var trackId: String
    var x: Double
    var y: Double

    init(artists: String = "", title: String = "", trackId: String = "", x: Double = 0, y: Double = 0) {
        self.artists = artists
        self.title = title
        self.trackId = trackId
        self.x = x
        self.y = y
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent(String.self, forKey: "artists") ?? ""
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        x = try c.decodeIfPresent(Double.self, forKey: "x") ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: "y") ?? 0
    }
}

/// Что стало с вариантом подбора.
enum ExplainStage: String, Codable, Hashable, Sendable, CaseIterable {
    case ranked = "ranked"
    case picked = "picked"
    case dropped = "dropped"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Трек сессии до выбранного: линия того, что играло.
struct ExplainStep: Codable, Hashable, Sendable {
    var artists: String
    var outcome: WaveFeedbackKind?
    var title: String
    var trackId: String
    var x: Double
    var y: Double

    init(artists: String = "", outcome: WaveFeedbackKind? = nil, title: String = "", trackId: String = "", x: Double = 0, y: Double = 0) {
        self.artists = artists
        self.outcome = outcome
        self.title = title
        self.trackId = trackId
        self.x = x
        self.y = y
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent(String.self, forKey: "artists") ?? ""
        outcome = try c.decodeIfPresent(WaveFeedbackKind.self, forKey: "outcome")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        x = try c.decodeIfPresent(Double.self, forKey: "x") ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: "y") ?? 0
    }
}

/// Формат выгрузки.
///
/// `csv` — таблица «Артист, Трек, Альбом, ISRC, Длительность, Добавлено» (UTF-8 с BOM: её понимают
/// Excel, TuneMyMusic и Soundiiz); `m3u8` — список для плееров со ссылками на страницы треков;
/// `json` — всё с порядком, папками и датами; `zip` — вся медиатека отдельными файлами.
enum ExportFormat: String, Codable, Hashable, Sendable, CaseIterable {
    case csv = "csv"
    case m3u8 = "m3u8"
    case json = "json"
    case zip = "zip"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Строка стека.
struct FailureFrame: Codable, Hashable, Sendable {
    /// Адрес в памяти: у Apple вместо имён, их Sentry находит по dSYM.
    var address: Int?
    var column: Int?
    /// Файл сборки (`_nuxt/x.js`) или исходника (`Player.kt`).
    var file: String?
    var function: String?
    var image: FailureImage?
    var line: Int?
    /// Класс: у Kotlin и C#.
    var module: String?

    init(address: Int? = nil, column: Int? = nil, file: String? = nil, function: String? = nil, image: FailureImage? = nil, line: Int? = nil, module: String? = nil) {
        self.address = address
        self.column = column
        self.file = file
        self.function = function
        self.image = image
        self.line = line
        self.module = module
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        address = try c.decodeIfPresent(Int.self, forKey: "address")
        column = try c.decodeIfPresent(Int.self, forKey: "column")
        file = try c.decodeIfPresent(String.self, forKey: "file")
        function = try c.decodeIfPresent(String.self, forKey: "function")
        image = try c.decodeIfPresent(FailureImage.self, forKey: "image")
        line = try c.decodeIfPresent(Int.self, forKey: "line")
        module = try c.decodeIfPresent(String.self, forKey: "module")
    }
}

/// Загруженный в память файл программы.
struct FailureImage: Codable, Hashable, Sendable {
    /// Куда загружен.
    var base: Int
    var name: String
    var uuid: String

    init(base: Int = 0, name: String = "", uuid: String = "") {
        self.base = base
        self.name = name
        self.uuid = uuid
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        base = try c.decodeIfPresent(Int.self, forKey: "base") ?? 0
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        uuid = try c.decodeIfPresent(String.self, forKey: "uuid") ?? ""
    }
}

struct FeedbackEvent: Codable, Hashable, Sendable {
    var artistId: String?
    var at: String
    var clientEventId: String
    var contextId: String?
    var contextType: ContextType?
    var kind: FeedbackKind
    var trackId: String?
    var waveSessionId: String?

    init(artistId: String? = nil, at: String = "", clientEventId: String = "", contextId: String? = nil, contextType: ContextType? = nil, kind: FeedbackKind = .unknown, trackId: String? = nil, waveSessionId: String? = nil) {
        self.artistId = artistId
        self.at = at
        self.clientEventId = clientEventId
        self.contextId = contextId
        self.contextType = contextType
        self.kind = kind
        self.trackId = trackId
        self.waveSessionId = waveSessionId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId")
        at = try c.decodeIfPresent(String.self, forKey: "at") ?? ""
        clientEventId = try c.decodeIfPresent(String.self, forKey: "clientEventId") ?? ""
        contextId = try c.decodeIfPresent(String.self, forKey: "contextId")
        contextType = try c.decodeIfPresent(ContextType.self, forKey: "contextType")
        kind = try c.decodeIfPresent(FeedbackKind.self, forKey: "kind") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId")
        waveSessionId = try c.decodeIfPresent(String.self, forKey: "waveSessionId")
    }
}

enum FeedbackKind: String, Codable, Hashable, Sendable, CaseIterable {
    case like = "like"
    case unlike = "unlike"
    case dislike = "dislike"
    case undislike = "undislike"
    case notNow = "not_now"
    case moreLikeThis = "more_like_this"
    case playlistAdd = "playlist_add"
    case queueAdd = "queue_add"
    case replay = "replay"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Файл трека для загрузки на устройство.
struct FileLink: Codable, Hashable, Sendable {
    var codec: AudioCodec
    var container: AudioContainer
    var durationMs: Int
    var expiresAt: String
    var fileId: String
    var loudnessLufs: Double?
    var mimeType: String
    var recordingId: String
    /// SHA-256 в hex, если известен.
    var sha256: String?
    /// Размер файла: по нему приложение проверяет скачанное.
    var sizeBytes: Int
    var trackId: String
    var truePeakDb: Double?
    /// Подписанная ссылка на файл; поддерживает `Range` — недокачанное продолжается.
    var url: String
    /// Огибающая для полосы прокрутки: 512 точек, 0..1000.
    var waveform: [Int]?

    init(codec: AudioCodec = .unknown, container: AudioContainer = .unknown, durationMs: Int = 0, expiresAt: String = "", fileId: String = "", loudnessLufs: Double? = nil, mimeType: String = "", recordingId: String = "", sha256: String? = nil, sizeBytes: Int = 0, trackId: String = "", truePeakDb: Double? = nil, url: String = "", waveform: [Int]? = nil) {
        self.codec = codec
        self.container = container
        self.durationMs = durationMs
        self.expiresAt = expiresAt
        self.fileId = fileId
        self.loudnessLufs = loudnessLufs
        self.mimeType = mimeType
        self.recordingId = recordingId
        self.sha256 = sha256
        self.sizeBytes = sizeBytes
        self.trackId = trackId
        self.truePeakDb = truePeakDb
        self.url = url
        self.waveform = waveform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        codec = try c.decodeIfPresent(AudioCodec.self, forKey: "codec") ?? .unknown
        container = try c.decodeIfPresent(AudioContainer.self, forKey: "container") ?? .unknown
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        fileId = try c.decodeIfPresent(String.self, forKey: "fileId") ?? ""
        loudnessLufs = try c.decodeIfPresent(Double.self, forKey: "loudnessLufs")
        mimeType = try c.decodeIfPresent(String.self, forKey: "mimeType") ?? ""
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId") ?? ""
        sha256 = try c.decodeIfPresent(String.self, forKey: "sha256")
        sizeBytes = try c.decodeIfPresent(Int.self, forKey: "sizeBytes") ?? 0
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        truePeakDb = try c.decodeIfPresent(Double.self, forKey: "truePeakDb")
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
        waveform = try c.decodeIfPresent([Int].self, forKey: "waveform")
    }
}

struct FileLinks: Codable, Hashable, Sendable {
    var items: [FileLink]
    /// Файла на сервере ещё нет: скачивание поставлено в очередь, спросить позже.
    var pending: [String]

    init(items: [FileLink] = [], pending: [String] = []) {
        self.items = items
        self.pending = pending
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([FileLink].self, forKey: "items") ?? []
        pending = try c.decodeIfPresent([String].self, forKey: "pending") ?? []
    }
}

/// Ссылки на файлы треков: до 200 за раз.
struct FileLinksRequest: Codable, Hashable, Sendable {
    var trackIds: [String]

    init(trackIds: [String] = []) {
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

/// Новый импорт файлов: дальше файлы грузятся по одному, затем `finish`.
struct FilesImportRequest: Codable, Hashable, Sendable {
    var title: String?

    init(title: String? = nil) {
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        title = try c.decodeIfPresent(String.self, forKey: "title")
    }
}

/// Подписаться или изменить подписку: только переданные поля.
struct FollowRequest: Codable, Hashable, Sendable {
    var downloadPolicy: DownloadPolicy?
    /// Сообщать о новых релизах.
    var notify: Bool?

    init(downloadPolicy: DownloadPolicy? = nil, notify: Bool? = nil) {
        self.downloadPolicy = downloadPolicy
        self.notify = notify
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        downloadPolicy = try c.decodeIfPresent(DownloadPolicy.self, forKey: "downloadPolicy")
        notify = try c.decodeIfPresent(Bool.self, forKey: "notify")
    }
}

/// Подписка на артиста.
struct FollowState: Codable, Hashable, Sendable {
    var followedAt: String
    var notify: Bool
    var policy: DownloadPolicy

    init(followedAt: String = "", notify: Bool = false, policy: DownloadPolicy) {
        self.followedAt = followedAt
        self.notify = notify
        self.policy = policy
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        followedAt = try c.decodeIfPresent(String.self, forKey: "followedAt") ?? ""
        notify = try c.decodeIfPresent(Bool.self, forKey: "notify") ?? false
        policy = try c.decode(DownloadPolicy.self, forKey: "policy")
    }
}

struct FollowedArtist: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    var followedAt: String
    var notify: Bool
    var policy: DownloadPolicy
    /// Сколько треков дискографии на сервере и сколько всего.
    var tracksOnServer: Int
    var tracksTotal: Int

    init(artist: ArtistSummary, followedAt: String = "", notify: Bool = false, policy: DownloadPolicy, tracksOnServer: Int = 0, tracksTotal: Int = 0) {
        self.artist = artist
        self.followedAt = followedAt
        self.notify = notify
        self.policy = policy
        self.tracksOnServer = tracksOnServer
        self.tracksTotal = tracksTotal
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        followedAt = try c.decodeIfPresent(String.self, forKey: "followedAt") ?? ""
        notify = try c.decodeIfPresent(Bool.self, forKey: "notify") ?? false
        policy = try c.decode(DownloadPolicy.self, forKey: "policy")
        tracksOnServer = try c.decodeIfPresent(Int.self, forKey: "tracksOnServer") ?? 0
        tracksTotal = try c.decodeIfPresent(Int.self, forKey: "tracksTotal") ?? 0
    }
}

struct FollowedArtistPage: Codable, Hashable, Sendable {
    var items: [FollowedArtist]
    var nextCursor: String?

    init(items: [FollowedArtist] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([FollowedArtist].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

struct Friend: Codable, Hashable, Sendable {
    var activity: FriendActivity?
    var person: PersonRef
    var since: String

    init(activity: FriendActivity? = nil, person: PersonRef, since: String = "") {
        self.activity = activity
        self.person = person
        self.since = since
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activity = try c.decodeIfPresent(FriendActivity.self, forKey: "activity")
        person = try c.decode(PersonRef.self, forKey: "person")
        since = try c.decodeIfPresent(String.self, forKey: "since") ?? ""
    }
}

/// Что слушает (или слушал последним) друг.
struct FriendActivity: Codable, Hashable, Sendable {
    /// Сейчас — когда начался трек; последнее — когда слушал.
    var at: String
    var context: ActivityContext?
    /// У друга открыто «Слушать вместе»: код для `/jam/{code}`.
    var jamCode: String?
    /// Играет прямо сейчас; иначе — последнее, что слушал, в `at`.
    var now: Bool
    var track: Track

    init(at: String = "", context: ActivityContext? = nil, jamCode: String? = nil, now: Bool = false, track: Track) {
        self.at = at
        self.context = context
        self.jamCode = jamCode
        self.now = now
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        at = try c.decodeIfPresent(String.self, forKey: "at") ?? ""
        context = try c.decodeIfPresent(ActivityContext.self, forKey: "context")
        jamCode = try c.decodeIfPresent(String.self, forKey: "jamCode")
        now = try c.decodeIfPresent(Bool.self, forKey: "now") ?? false
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Друг начал слушать другое (или перестал).
struct FriendActivityEvent: Codable, Hashable, Sendable {
    var activity: FriendActivity?
    var userId: String

    init(activity: FriendActivity? = nil, userId: String = "") {
        self.activity = activity
        self.userId = userId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activity = try c.decodeIfPresent(FriendActivity.self, forKey: "activity")
        userId = try c.decodeIfPresent(String.self, forKey: "userId") ?? ""
    }
}

/// Друзья (слушающие сейчас — первыми) и запросы.
struct FriendList: Codable, Hashable, Sendable {
    var friends: [Friend]
    /// Ждут моего ответа.
    var incoming: [FriendRequest]
    /// Я отправил, ответа нет.
    var outgoing: [FriendRequest]
    /// Люди из общего списка, которых в этом DalyWave нет. Действия с ними — по тем же адресам.
    var outside: [OutsideFriend]
    var shared: SharedFriends

    init(friends: [Friend] = [], incoming: [FriendRequest] = [], outgoing: [FriendRequest] = [], outside: [OutsideFriend] = [], shared: SharedFriends) {
        self.friends = friends
        self.incoming = incoming
        self.outgoing = outgoing
        self.outside = outside
        self.shared = shared
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        friends = try c.decodeIfPresent([Friend].self, forKey: "friends") ?? []
        incoming = try c.decodeIfPresent([FriendRequest].self, forKey: "incoming") ?? []
        outgoing = try c.decodeIfPresent([FriendRequest].self, forKey: "outgoing") ?? []
        outside = try c.decodeIfPresent([OutsideFriend].self, forKey: "outside") ?? []
        shared = try c.decode(SharedFriends.self, forKey: "shared")
    }
}

/// Страница друга.
struct FriendProfile: Codable, Hashable, Sendable {
    var activity: FriendActivity?
    /// Ваши общие артисты: кого слушаете оба, самые общие первыми.
    var commonArtists: [ArtistSummary]
    var person: PersonRef
    /// Его плейлисты, открытые друзьям.
    var playlists: [PlaylistSummary]
    var relation: Relation
    /// Друзья с этого момента (только у друзей).
    var since: String?
    var tasteMatch: TasteMatch?
    /// Топ артистов за 30 дней.
    var topArtists: [FriendTopArtist]

    init(activity: FriendActivity? = nil, commonArtists: [ArtistSummary] = [], person: PersonRef, playlists: [PlaylistSummary] = [], relation: Relation = .unknown, since: String? = nil, tasteMatch: TasteMatch? = nil, topArtists: [FriendTopArtist] = []) {
        self.activity = activity
        self.commonArtists = commonArtists
        self.person = person
        self.playlists = playlists
        self.relation = relation
        self.since = since
        self.tasteMatch = tasteMatch
        self.topArtists = topArtists
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activity = try c.decodeIfPresent(FriendActivity.self, forKey: "activity")
        commonArtists = try c.decodeIfPresent([ArtistSummary].self, forKey: "commonArtists") ?? []
        person = try c.decode(PersonRef.self, forKey: "person")
        playlists = try c.decodeIfPresent([PlaylistSummary].self, forKey: "playlists") ?? []
        relation = try c.decodeIfPresent(Relation.self, forKey: "relation") ?? .unknown
        since = try c.decodeIfPresent(String.self, forKey: "since")
        tasteMatch = try c.decodeIfPresent(TasteMatch.self, forKey: "tasteMatch")
        topArtists = try c.decodeIfPresent([FriendTopArtist].self, forKey: "topArtists") ?? []
    }
}

struct FriendRequest: Codable, Hashable, Sendable {
    var createdAt: String
    var person: PersonRef

    init(createdAt: String = "", person: PersonRef) {
        self.createdAt = createdAt
        self.person = person
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        person = try c.decode(PersonRef.self, forKey: "person")
    }
}

/// Чем закончился запрос: отправлен или (встречный уже был) — сразу друзья.
struct FriendRequestResult: Codable, Hashable, Sendable {
    var relation: Relation

    init(relation: Relation = .unknown) {
        self.relation = relation
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        relation = try c.decodeIfPresent(Relation.self, forKey: "relation") ?? .unknown
    }
}

/// Артист в топе друга за месяц.
struct FriendTopArtist: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    var plays: Int

    init(artist: ArtistSummary, plays: Int = 0) {
        self.artist = artist
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

/// Друзья или запросы изменились: перечитать список.
struct FriendsChange: Codable, Hashable, Sendable {
    /// Что поменялось: `requests`, `friends`, `privacy`.
    var what: String

    init(what: String = "") {
        self.what = what
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        what = try c.decodeIfPresent(String.self, forKey: "what") ?? ""
    }
}

/// «Подхват на другом устройстве»: наушники перешли с компьютера на телефон (или телефон открыли, пока
/// компьютер заблокирован) — музыка за ними. По умолчанию — предложение: ложный перенос (наушники просто
/// сели) останавливает музыку там, где её слушали, а предложение стоит одного нажатия.
enum HandoffMode: String, Codable, Hashable, Sendable, CaseIterable {
    case off = "off"
    case suggest = "suggest"
    case auto = "auto"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Почему музыка переходит.
enum HandoffReason: String, Codable, Hashable, Sendable, CaseIterable {
    case headphones = "headphones"
    case away = "away"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct Health: Codable, Hashable, Sendable {
    var db: HealthStatus
    var status: HealthStatus
    /// Сколько секунд работает процесс API.
    var uptimeS: Int
    var version: String

    init(db: HealthStatus = .unknown, status: HealthStatus = .unknown, uptimeS: Int = 0, version: String = "") {
        self.db = db
        self.status = status
        self.uptimeS = uptimeS
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        db = try c.decodeIfPresent(HealthStatus.self, forKey: "db") ?? .unknown
        status = try c.decodeIfPresent(HealthStatus.self, forKey: "status") ?? .unknown
        uptimeS = try c.decodeIfPresent(Int.self, forKey: "uptimeS") ?? 0
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

enum HealthStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case ok = "ok"
    case error = "error"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct Hello: Codable, Hashable, Sendable {
    /// Как часто сервер шлёт ping-кадры WebSocket. Без ответа за два интервала соединение закрывается.
    var heartbeatMs: Int
    var serverTime: String
    var sessionId: String
    var userId: String

    init(heartbeatMs: Int = 0, serverTime: String = "", sessionId: String = "", userId: String = "") {
        self.heartbeatMs = heartbeatMs
        self.serverTime = serverTime
        self.sessionId = sessionId
        self.userId = userId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        heartbeatMs = try c.decodeIfPresent(Int.self, forKey: "heartbeatMs") ?? 0
        serverTime = try c.decodeIfPresent(String.self, forKey: "serverTime") ?? ""
        sessionId = try c.decodeIfPresent(String.self, forKey: "sessionId") ?? ""
        userId = try c.decodeIfPresent(String.self, forKey: "userId") ?? ""
    }
}

struct HistoryDay: Codable, Hashable, Sendable {
    var day: String
    var plays: Int

    init(day: String = "", plays: Int = 0) {
        self.day = day
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        day = try c.decodeIfPresent(String.self, forKey: "day") ?? ""
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

/// Дни с прослушиваниями, новые первыми.
struct HistoryDays: Codable, Hashable, Sendable {
    var days: [HistoryDay]

    init(days: [HistoryDay] = []) {
        self.days = days
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        days = try c.decodeIfPresent([HistoryDay].self, forKey: "days") ?? []
    }
}

struct HistoryItem: Codable, Hashable, Sendable, Identifiable {
    var contextId: String?
    /// Название источника: альбом, плейлист, артист; у волны, радио и поиска — нет.
    var contextTitle: String?
    var contextType: ContextType?
    var endReason: EndReason
    var id: String
    /// Из истории Spotify (импорт архива).
    var imported: Bool?
    var playedMs: Int
    var startedAt: String
    var track: Track

    init(contextId: String? = nil, contextTitle: String? = nil, contextType: ContextType? = nil, endReason: EndReason = .unknown, id: String = "", imported: Bool? = nil, playedMs: Int = 0, startedAt: String = "", track: Track) {
        self.contextId = contextId
        self.contextTitle = contextTitle
        self.contextType = contextType
        self.endReason = endReason
        self.id = id
        self.imported = imported
        self.playedMs = playedMs
        self.startedAt = startedAt
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        contextId = try c.decodeIfPresent(String.self, forKey: "contextId")
        contextTitle = try c.decodeIfPresent(String.self, forKey: "contextTitle")
        contextType = try c.decodeIfPresent(ContextType.self, forKey: "contextType")
        endReason = try c.decodeIfPresent(EndReason.self, forKey: "endReason") ?? .unknown
        id = try c.decode(String.self, forKey: "id")
        imported = try c.decodeIfPresent(Bool.self, forKey: "imported")
        playedMs = try c.decodeIfPresent(Int.self, forKey: "playedMs") ?? 0
        startedAt = try c.decodeIfPresent(String.self, forKey: "startedAt") ?? ""
        track = try c.decode(Track.self, forKey: "track")
    }
}

struct HistoryPage: Codable, Hashable, Sendable {
    var items: [HistoryItem]
    var nextCursor: String?

    init(items: [HistoryItem] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([HistoryItem].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

/// Пустые полки не приходят.
struct Home: Codable, Hashable, Sendable {
    var generatedAt: String
    var shelves: [Shelf]

    init(generatedAt: String = "", shelves: [Shelf] = []) {
        self.generatedAt = generatedAt
        self.shelves = shelves
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        generatedAt = try c.decodeIfPresent(String.self, forKey: "generatedAt") ?? ""
        shelves = try c.decodeIfPresent([Shelf].self, forKey: "shelves") ?? []
    }
}

/// Откуда место отрывка.
enum HookFrom: String, Codable, Hashable, Sendable, CaseIterable {
    case analysis = "analysis"
    case estimate = "estimate"
    case preview = "preview"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct HubCodeRequest: Codable, Hashable, Sendable {
    /// Код авторизации, который телевизор получил от Хаба
    var code: String
    var codeVerifier: String
    /// Имя устройства в «Доступе»
    var name: String
    var platform: Platform

    init(code: String = "", codeVerifier: String = "", name: String = "", platform: Platform = .unknown) {
        self.code = code
        self.codeVerifier = codeVerifier
        self.name = name
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        code = try c.decodeIfPresent(String.self, forKey: "code") ?? ""
        codeVerifier = try c.decodeIfPresent(String.self, forKey: "codeVerifier") ?? ""
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

struct HubComputer: Codable, Hashable, Sendable {
    var hubUrl: String
    var machineId: String
    var sub: String
    /// Токен агента; показывается один раз
    var token: String
    var tunnelUrl: String

    init(hubUrl: String = "", machineId: String = "", sub: String = "", token: String = "", tunnelUrl: String = "") {
        self.hubUrl = hubUrl
        self.machineId = machineId
        self.sub = sub
        self.token = token
        self.tunnelUrl = tunnelUrl
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        hubUrl = try c.decodeIfPresent(String.self, forKey: "hubUrl") ?? ""
        machineId = try c.decodeIfPresent(String.self, forKey: "machineId") ?? ""
        sub = try c.decodeIfPresent(String.self, forKey: "sub") ?? ""
        token = try c.decodeIfPresent(String.self, forKey: "token") ?? ""
        tunnelUrl = try c.decodeIfPresent(String.self, forKey: "tunnelUrl") ?? ""
    }
}

struct HubComputerRequest: Codable, Hashable, Sendable {
    /// Постоянный номер установки: повторная привязка обновит компьютер, а не добавит второй
    var fingerprint: String
    var name: String
    var os: String

    init(fingerprint: String = "", name: String = "", os: String = "") {
        self.fingerprint = fingerprint
        self.name = name
        self.os = os
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        fingerprint = try c.decodeIfPresent(String.self, forKey: "fingerprint") ?? ""
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        os = try c.decodeIfPresent(String.self, forKey: "os") ?? ""
    }
}

struct HubToken: Codable, Hashable, Sendable {
    /// `dwd_…`; показывается один раз
    var token: String

    init(token: String = "") {
        self.token = token
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        token = try c.decodeIfPresent(String.self, forKey: "token") ?? ""
    }
}

/// Картинка в трёх размерах.
struct ImageSet: Codable, Hashable, Sendable {
    /// 1000×1000.
    var large: String
    /// 500×500.
    var medium: String
    /// 250×250.
    var small: String

    init(large: String = "", medium: String = "", small: String = "") {
        self.large = large
        self.medium = medium
        self.small = small
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        large = try c.decodeIfPresent(String.self, forKey: "large") ?? ""
        medium = try c.decodeIfPresent(String.self, forKey: "medium") ?? ""
        small = try c.decodeIfPresent(String.self, forKey: "small") ?? ""
    }
}

/// Кандидат Deezer для позиции, которая нашлась неуверенно.
struct ImportCandidate: Codable, Hashable, Sendable {
    var album: String?
    var artist: String
    var deezerId: Int
    var durationMs: Int?
    /// Оценка совпадения 0..1.
    var score: Double
    var title: String

    init(album: String? = nil, artist: String = "", deezerId: Int = 0, durationMs: Int? = nil, score: Double = 0, title: String = "") {
        self.album = album
        self.artist = artist
        self.deezerId = deezerId
        self.durationMs = durationMs
        self.score = score
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decodeIfPresent(String.self, forKey: "album")
        artist = try c.decodeIfPresent(String.self, forKey: "artist") ?? ""
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId") ?? 0
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        score = try c.decodeIfPresent(Double.self, forKey: "score") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Загруженный файл: формат и что с ним стало.
struct ImportFileInfo: Codable, Hashable, Sendable {
    var bitDepth: Int?
    var bitrateKbps: Int?
    var codec: String?
    /// Файл не прочитался: почему.
    var error: String?
    var lossless: Bool?
    var name: String?
    var sampleRate: Int?
    var sizeBytes: Int?
    /// Стал основным файлом записи (лучше прежнего).
    var upgraded: Bool?
    /// Отпечаток совпал с превью Deezer; `null` — сравнить было не с чем.
    var verified: Bool?

    init(bitDepth: Int? = nil, bitrateKbps: Int? = nil, codec: String? = nil, error: String? = nil, lossless: Bool? = nil, name: String? = nil, sampleRate: Int? = nil, sizeBytes: Int? = nil, upgraded: Bool? = nil, verified: Bool? = nil) {
        self.bitDepth = bitDepth
        self.bitrateKbps = bitrateKbps
        self.codec = codec
        self.error = error
        self.lossless = lossless
        self.name = name
        self.sampleRate = sampleRate
        self.sizeBytes = sizeBytes
        self.upgraded = upgraded
        self.verified = verified
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        bitDepth = try c.decodeIfPresent(Int.self, forKey: "bitDepth")
        bitrateKbps = try c.decodeIfPresent(Int.self, forKey: "bitrateKbps")
        codec = try c.decodeIfPresent(String.self, forKey: "codec")
        error = try c.decodeIfPresent(String.self, forKey: "error")
        lossless = try c.decodeIfPresent(Bool.self, forKey: "lossless")
        name = try c.decodeIfPresent(String.self, forKey: "name")
        sampleRate = try c.decodeIfPresent(Int.self, forKey: "sampleRate")
        sizeBytes = try c.decodeIfPresent(Int.self, forKey: "sizeBytes")
        upgraded = try c.decodeIfPresent(Bool.self, forKey: "upgraded")
        verified = try c.decodeIfPresent(Bool.self, forKey: "verified")
    }
}

struct ImportItem: Codable, Hashable, Sendable, Identifiable {
    var album: String?
    /// Как позиция называлась в источнике.
    var artist: String
    /// Лучшие кандидаты, если найти уверенно не вышло.
    var candidates: [ImportCandidate]
    var confidence: Double?
    var file: ImportFileInfo?
    var id: String
    var kind: ImportItemKind
    var liked: Bool
    /// Сколько раз позиция встречается в истории прослушиваний.
    var plays: Int
    var position: Int
    var status: ImportItemStatus
    var title: String
    var track: Track?

    init(album: String? = nil, artist: String = "", candidates: [ImportCandidate] = [], confidence: Double? = nil, file: ImportFileInfo? = nil, id: String = "", kind: ImportItemKind = .unknown, liked: Bool = false, plays: Int = 0, position: Int = 0, status: ImportItemStatus = .unknown, title: String = "", track: Track? = nil) {
        self.album = album
        self.artist = artist
        self.candidates = candidates
        self.confidence = confidence
        self.file = file
        self.id = id
        self.kind = kind
        self.liked = liked
        self.plays = plays
        self.position = position
        self.status = status
        self.title = title
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decodeIfPresent(String.self, forKey: "album")
        artist = try c.decodeIfPresent(String.self, forKey: "artist") ?? ""
        candidates = try c.decodeIfPresent([ImportCandidate].self, forKey: "candidates") ?? []
        confidence = try c.decodeIfPresent(Double.self, forKey: "confidence")
        file = try c.decodeIfPresent(ImportFileInfo.self, forKey: "file")
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(ImportItemKind.self, forKey: "kind") ?? .unknown
        liked = try c.decodeIfPresent(Bool.self, forKey: "liked") ?? false
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        position = try c.decodeIfPresent(Int.self, forKey: "position") ?? 0
        status = try c.decodeIfPresent(ImportItemStatus.self, forKey: "status") ?? .unknown
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        track = try c.decodeIfPresent(Track.self, forKey: "track")
    }
}

/// Исправить позицию: выбрать трек (наш id из поиска или кандидат Deezer) или пропустить.
struct ImportItemFix: Codable, Hashable, Sendable {
    var albumId: String?
    var artistId: String?
    var deezerId: Int?
    /// Не искать больше: позиция пропускается.
    var skip: Bool?
    var trackId: String?

    init(albumId: String? = nil, artistId: String? = nil, deezerId: Int? = nil, skip: Bool? = nil, trackId: String? = nil) {
        self.albumId = albumId
        self.artistId = artistId
        self.deezerId = deezerId
        self.skip = skip
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albumId = try c.decodeIfPresent(String.self, forKey: "albumId")
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId")
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        skip = try c.decodeIfPresent(Bool.self, forKey: "skip")
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId")
    }
}

enum ImportItemKind: String, Codable, Hashable, Sendable, CaseIterable {
    case track = "track"
    case album = "album"
    case artist = "artist"
    case file = "file"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct ImportItemPage: Codable, Hashable, Sendable {
    var items: [ImportItem]
    var nextCursor: String?

    init(items: [ImportItem] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([ImportItem].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

enum ImportItemStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case pending = "pending"
    case matched = "matched"
    case unmatched = "unmatched"
    case skipped = "skipped"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Что импортируется. Хранится в `imports.kind`.
enum ImportKind: String, Codable, Hashable, Sendable, CaseIterable {
    case text = "text"
    case csv = "csv"
    case m3u = "m3u"
    case files = "files"
    case spotifyArchive = "spotify_archive"
    case yandex = "yandex"
    case youtubePlaylist = "youtube_playlist"
    case youtubeTakeout = "youtube_takeout"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct ImportList: Codable, Hashable, Sendable {
    var items: [ImportSummary]

    init(items: [ImportSummary] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([ImportSummary].self, forKey: "items") ?? []
    }
}

/// Шаг импорта: файлы ещё грузятся → сопоставление с каталогом → раскладка в медиатеку → готово.
enum ImportPhase: String, Codable, Hashable, Sendable, CaseIterable {
    case uploading = "uploading"
    case matching = "matching"
    case applying = "applying"
    case done = "done"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Что добавилось в медиатеку.
struct ImportStats: Codable, Hashable, Sendable {
    var albums: Int?
    var artists: Int?
    /// Принятых файлов.
    var files: Int?
    var likes: Int?
    var playlistTracks: Int?
    var playlists: Int?
    /// Прослушиваний из истории.
    var plays: Int?
    /// Файлов, заменивших копию хуже качеством.
    var upgraded: Int?

    init(albums: Int? = nil, artists: Int? = nil, files: Int? = nil, likes: Int? = nil, playlistTracks: Int? = nil, playlists: Int? = nil, plays: Int? = nil, upgraded: Int? = nil) {
        self.albums = albums
        self.artists = artists
        self.files = files
        self.likes = likes
        self.playlistTracks = playlistTracks
        self.playlists = playlists
        self.plays = plays
        self.upgraded = upgraded
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent(Int.self, forKey: "albums")
        artists = try c.decodeIfPresent(Int.self, forKey: "artists")
        files = try c.decodeIfPresent(Int.self, forKey: "files")
        likes = try c.decodeIfPresent(Int.self, forKey: "likes")
        playlistTracks = try c.decodeIfPresent(Int.self, forKey: "playlistTracks")
        playlists = try c.decodeIfPresent(Int.self, forKey: "playlists")
        plays = try c.decodeIfPresent(Int.self, forKey: "plays")
        upgraded = try c.decodeIfPresent(Int.self, forKey: "upgraded")
    }
}

enum ImportStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case running = "running"
    case done = "done"
    case failed = "failed"
    case cancelled = "cancelled"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct ImportSummary: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    var error: String?
    var finishedAt: String?
    var id: String
    var kind: ImportKind
    var matched: Int
    var phase: ImportPhase
    /// Плейлист, куда легли треки списка.
    var playlistId: String?
    /// Разобрано (найдено, не найдено или пропущено).
    var processed: Int
    var stats: ImportStats
    var status: ImportStatus
    var title: String
    /// Позиций для сопоставления.
    var total: Int
    /// Ждут проверки.
    var unmatched: Int

    init(createdAt: String = "", error: String? = nil, finishedAt: String? = nil, id: String = "", kind: ImportKind = .unknown, matched: Int = 0, phase: ImportPhase = .unknown, playlistId: String? = nil, processed: Int = 0, stats: ImportStats, status: ImportStatus = .unknown, title: String = "", total: Int = 0, unmatched: Int = 0) {
        self.createdAt = createdAt
        self.error = error
        self.finishedAt = finishedAt
        self.id = id
        self.kind = kind
        self.matched = matched
        self.phase = phase
        self.playlistId = playlistId
        self.processed = processed
        self.stats = stats
        self.status = status
        self.title = title
        self.total = total
        self.unmatched = unmatched
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        error = try c.decodeIfPresent(String.self, forKey: "error")
        finishedAt = try c.decodeIfPresent(String.self, forKey: "finishedAt")
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(ImportKind.self, forKey: "kind") ?? .unknown
        matched = try c.decodeIfPresent(Int.self, forKey: "matched") ?? 0
        phase = try c.decodeIfPresent(ImportPhase.self, forKey: "phase") ?? .unknown
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId")
        processed = try c.decodeIfPresent(Int.self, forKey: "processed") ?? 0
        stats = try c.decode(ImportStats.self, forKey: "stats")
        status = try c.decodeIfPresent(ImportStatus.self, forKey: "status") ?? .unknown
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        total = try c.decodeIfPresent(Int.self, forKey: "total") ?? 0
        unmatched = try c.decodeIfPresent(Int.self, forKey: "unmatched") ?? 0
    }
}

/// Куда кладётся найденное из списка.
enum ImportTarget: String, Codable, Hashable, Sendable, CaseIterable {
    case likes = "likes"
    case playlist = "playlist"
    case library = "library"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Приглашение по ссылке: что оно даст.
struct InviteInfo: Codable, Hashable, Sendable {
    var expiresAt: String
    var roles: [Role]

    init(expiresAt: String = "", roles: [Role] = []) {
        self.expiresAt = expiresAt
        self.roles = roles
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        roles = try c.decodeIfPresent([Role].self, forKey: "roles") ?? []
    }
}

/// Ссылка «Добавить в друзья»: кто откроет её, станет другом сразу. Если список общий, ссылка ведёт к
/// провайдеру и годится для всех его приложений.
struct InviteLink: Codable, Hashable, Sendable {
    var code: String
    /// Полный адрес для QR-кода и «Поделиться».
    var url: String

    init(code: String = "", url: String = "") {
        self.code = code
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        code = try c.decodeIfPresent(String.self, forKey: "code") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Сессия глазами хозяина.
struct Jam: Codable, Hashable, Sendable, Identifiable {
    var code: String
    var createdAt: String
    /// Закроется сама, если до этого времени ничего не произойдёт.
    var expiresAt: String
    var guests: [JamGuest]
    var id: String
    /// Ждущие одобрения и добавленные (для подписи «добавил Миша» в очереди), новые первыми.
    var requests: [JamRequest]
    var settings: JamSettings
    /// Ссылка для гостей (и QR-кода).
    var url: String

    init(code: String = "", createdAt: String = "", expiresAt: String = "", guests: [JamGuest] = [], id: String = "", requests: [JamRequest] = [], settings: JamSettings, url: String = "") {
        self.code = code
        self.createdAt = createdAt
        self.expiresAt = expiresAt
        self.guests = guests
        self.id = id
        self.requests = requests
        self.settings = settings
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        code = try c.decodeIfPresent(String.self, forKey: "code") ?? ""
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        guests = try c.decodeIfPresent([JamGuest].self, forKey: "guests") ?? []
        id = try c.decode(String.self, forKey: "id")
        requests = try c.decodeIfPresent([JamRequest].self, forKey: "requests") ?? []
        settings = try c.decode(JamSettings.self, forKey: "settings")
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// `POST /api/jam/guest/queue`.
struct JamAdd: Codable, Hashable, Sendable {
    var trackId: String

    init(trackId: String = "") {
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// `jam.changed`: участники, настройки или треки гостей изменились — перечитать. `ended` — сессия
/// закрыта; `removed` — этого гостя убрал хозяин.
struct JamChanged: Codable, Hashable, Sendable {
    var ended: Bool?
    var jamId: String
    var removed: String?

    init(ended: Bool? = nil, jamId: String = "", removed: String? = nil) {
        self.ended = ended
        self.jamId = jamId
        self.removed = removed
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        ended = try c.decodeIfPresent(Bool.self, forKey: "ended")
        jamId = try c.decodeIfPresent(String.self, forKey: "jamId") ?? ""
        removed = try c.decodeIfPresent(String.self, forKey: "removed")
    }
}

/// Участник сессии.
struct JamGuest: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var joinedAt: String
    /// Вошёл со своим аккаунтом DalyWave.
    var member: Bool
    var name: String
    /// Страница гостя открыта (был на связи последние 2 минуты).
    var online: Bool

    init(id: String = "", joinedAt: String = "", member: Bool = false, name: String = "", online: Bool = false) {
        self.id = id
        self.joinedAt = joinedAt
        self.member = member
        self.name = name
        self.online = online
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        joinedAt = try c.decodeIfPresent(String.self, forKey: "joinedAt") ?? ""
        member = try c.decodeIfPresent(Bool.self, forKey: "member") ?? false
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        online = try c.decodeIfPresent(Bool.self, forKey: "online") ?? false
    }
}

/// `GET /api/jam/guest`: всё для страницы гостя.
struct JamGuestView: Codable, Hashable, Sendable {
    var expiresAt: String
    var guests: [JamGuest]
    var hostName: String
    var jamId: String
    var me: JamGuest
    /// Свои треки (ждут одобрения, добавлены, отклонены), новые первыми.
    var mine: [JamRequest]
    var now: JamNow?
    var settings: JamSettings
    /// Сколько голосов «пропустить» уже за текущий трек и сколько нужно.
    var skip: JamSkip

    init(expiresAt: String = "", guests: [JamGuest] = [], hostName: String = "", jamId: String = "", me: JamGuest, mine: [JamRequest] = [], now: JamNow? = nil, settings: JamSettings, skip: JamSkip) {
        self.expiresAt = expiresAt
        self.guests = guests
        self.hostName = hostName
        self.jamId = jamId
        self.me = me
        self.mine = mine
        self.now = now
        self.settings = settings
        self.skip = skip
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        guests = try c.decodeIfPresent([JamGuest].self, forKey: "guests") ?? []
        hostName = try c.decodeIfPresent(String.self, forKey: "hostName") ?? ""
        jamId = try c.decodeIfPresent(String.self, forKey: "jamId") ?? ""
        me = try c.decode(JamGuest.self, forKey: "me")
        mine = try c.decodeIfPresent([JamRequest].self, forKey: "mine") ?? []
        now = try c.decodeIfPresent(JamNow.self, forKey: "now")
        settings = try c.decode(JamSettings.self, forKey: "settings")
        skip = try c.decode(JamSkip.self, forKey: "skip")
    }
}

/// `GET /api/jam/join/{code}`: что показать на странице входа гостя.
struct JamInvite: Codable, Hashable, Sendable {
    var current: JamTrack?
    var guests: Int
    var hostAvatar: String?
    var hostName: String
    /// Ссылку открыл человек со своим аккаунтом: имя возьмётся оттуда.
    var memberName: String?

    init(current: JamTrack? = nil, guests: Int = 0, hostAvatar: String? = nil, hostName: String = "", memberName: String? = nil) {
        self.current = current
        self.guests = guests
        self.hostAvatar = hostAvatar
        self.hostName = hostName
        self.memberName = memberName
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        current = try c.decodeIfPresent(JamTrack.self, forKey: "current")
        guests = try c.decodeIfPresent(Int.self, forKey: "guests") ?? 0
        hostAvatar = try c.decodeIfPresent(String.self, forKey: "hostAvatar")
        hostName = try c.decodeIfPresent(String.self, forKey: "hostName") ?? ""
        memberName = try c.decodeIfPresent(String.self, forKey: "memberName")
    }
}

/// `POST /api/jam/join/{code}`.
struct JamJoin: Codable, Hashable, Sendable {
    /// Имя гостя, 1–32 символа. Со своим аккаунтом можно не указывать.
    var name: String?

    init(name: String? = nil) {
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        name = try c.decodeIfPresent(String.self, forKey: "name")
    }
}

/// Гость вошёл. Токен показывается один раз: на сервере только его хеш.
struct JamJoined: Codable, Hashable, Sendable {
    var guest: JamGuest
    /// `dwj_…` для `Authorization: Bearer` на `/api/jam/guest/*`.
    var token: String

    init(guest: JamGuest, token: String = "") {
        self.guest = guest
        self.token = token
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        guest = try c.decode(JamGuest.self, forKey: "guest")
        token = try c.decodeIfPresent(String.self, forKey: "token") ?? ""
    }
}

/// Что играет у хозяина: трек, позиция и ближайшая очередь — без остального его состояния.
struct JamNow: Codable, Hashable, Sendable {
    /// Время сервера, к которому относится позиция.
    var at: String
    var current: JamQueueItem?
    var durationMs: Int
    /// Активное устройство хозяина на связи.
    var live: Bool
    var playing: Bool
    /// Позиция на момент `at`.
    var positionMs: Int
    /// Ближайшие треки: добавленные вручную, затем остальное (до 30).
    var queue: [JamQueueItem]

    init(at: String = "", current: JamQueueItem? = nil, durationMs: Int = 0, live: Bool = false, playing: Bool = false, positionMs: Int = 0, queue: [JamQueueItem] = []) {
        self.at = at
        self.current = current
        self.durationMs = durationMs
        self.live = live
        self.playing = playing
        self.positionMs = positionMs
        self.queue = queue
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        at = try c.decodeIfPresent(String.self, forKey: "at") ?? ""
        current = try c.decodeIfPresent(JamQueueItem.self, forKey: "current")
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        live = try c.decodeIfPresent(Bool.self, forKey: "live") ?? false
        playing = try c.decodeIfPresent(Bool.self, forKey: "playing") ?? false
        positionMs = try c.decodeIfPresent(Int.self, forKey: "positionMs") ?? 0
        queue = try c.decodeIfPresent([JamQueueItem].self, forKey: "queue") ?? []
    }
}

/// `jam.now` — гостям: что играет у хозяина (при каждом снимке его активного устройства).
struct JamNowEvent: Codable, Hashable, Sendable {
    var jamId: String
    var now: JamNow

    init(jamId: String = "", now: JamNow) {
        self.jamId = jamId
        self.now = now
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        jamId = try c.decodeIfPresent(String.self, forKey: "jamId") ?? ""
        now = try c.decode(JamNow.self, forKey: "now")
    }
}

/// `GET /api/jam`: открытая сессия хозяина или `null`.
struct JamOverview: Codable, Hashable, Sendable {
    var jam: Jam?

    init(jam: Jam? = nil) {
        self.jam = jam
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        jam = try c.decodeIfPresent(Jam.self, forKey: "jam")
    }
}

/// `PATCH /api/jam`.
struct JamPatch: Codable, Hashable, Sendable {
    var approval: Bool?
    var guestsCanAdd: Bool?
    var guestsCanListen: Bool?

    init(approval: Bool? = nil, guestsCanAdd: Bool? = nil, guestsCanListen: Bool? = nil) {
        self.approval = approval
        self.guestsCanAdd = guestsCanAdd
        self.guestsCanListen = guestsCanListen
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        approval = try c.decodeIfPresent(Bool.self, forKey: "approval")
        guestsCanAdd = try c.decodeIfPresent(Bool.self, forKey: "guestsCanAdd")
        guestsCanListen = try c.decodeIfPresent(Bool.self, forKey: "guestsCanListen")
    }
}

/// Элемент очереди для гостя.
struct JamQueueItem: Codable, Hashable, Sendable {
    /// Имя гостя, который добавил трек.
    var addedBy: String?
    var track: JamTrack

    init(addedBy: String? = nil, track: JamTrack) {
        self.addedBy = addedBy
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        addedBy = try c.decodeIfPresent(String.self, forKey: "addedBy")
        track = try c.decode(JamTrack.self, forKey: "track")
    }
}

/// `POST /api/jam/guest/react`.
struct JamReact: Codable, Hashable, Sendable {
    var kind: JamReactionKind

    init(kind: JamReactionKind = .unknown) {
        self.kind = kind
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(JamReactionKind.self, forKey: "kind") ?? .unknown
    }
}

/// `jam.reaction` — всем в сессии: кто-то поставил ❤ текущему треку.
struct JamReaction: Codable, Hashable, Sendable {
    var guestName: String
    var jamId: String
    var kind: JamReactionKind
    var trackId: String?

    init(guestName: String = "", jamId: String = "", kind: JamReactionKind = .unknown, trackId: String? = nil) {
        self.guestName = guestName
        self.jamId = jamId
        self.kind = kind
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        guestName = try c.decodeIfPresent(String.self, forKey: "guestName") ?? ""
        jamId = try c.decodeIfPresent(String.self, forKey: "jamId") ?? ""
        kind = try c.decodeIfPresent(JamReactionKind.self, forKey: "kind") ?? .unknown
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId")
    }
}

enum JamReactionKind: String, Codable, Hashable, Sendable, CaseIterable {
    case heart = "heart"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Трек от гостя.
struct JamRequest: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    var guestId: String
    var guestName: String
    var id: String
    var status: JamRequestStatus
    var track: JamTrack

    init(createdAt: String = "", guestId: String = "", guestName: String = "", id: String = "", status: JamRequestStatus = .unknown, track: JamTrack) {
        self.createdAt = createdAt
        self.guestId = guestId
        self.guestName = guestName
        self.id = id
        self.status = status
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        guestId = try c.decodeIfPresent(String.self, forKey: "guestId") ?? ""
        guestName = try c.decodeIfPresent(String.self, forKey: "guestName") ?? ""
        id = try c.decode(String.self, forKey: "id")
        status = try c.decodeIfPresent(JamRequestStatus.self, forKey: "status") ?? .unknown
        track = try c.decode(JamTrack.self, forKey: "track")
    }
}

enum JamRequestStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case pending = "pending"
    case added = "added"
    case declined = "declined"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct JamSearchResults: Codable, Hashable, Sendable {
    var items: [JamTrack]

    init(items: [JamTrack] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([JamTrack].self, forKey: "items") ?? []
    }
}

/// Настройки сессии.
struct JamSettings: Codable, Hashable, Sendable {
    /// Добавленное гостями ждёт одобрения хозяина.
    var approval: Bool
    /// «Гости могут добавлять».
    var guestsCanAdd: Bool
    /// Гости могут слушать у себя.
    var guestsCanListen: Bool

    init(approval: Bool = false, guestsCanAdd: Bool = false, guestsCanListen: Bool = false) {
        self.approval = approval
        self.guestsCanAdd = guestsCanAdd
        self.guestsCanListen = guestsCanListen
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        approval = try c.decodeIfPresent(Bool.self, forKey: "approval") ?? false
        guestsCanAdd = try c.decodeIfPresent(Bool.self, forKey: "guestsCanAdd") ?? false
        guestsCanListen = try c.decodeIfPresent(Bool.self, forKey: "guestsCanListen") ?? false
    }
}

struct JamSkip: Codable, Hashable, Sendable {
    var needed: Int
    /// Этот гость уже голосовал за текущий трек.
    var voted: Bool
    var votes: Int

    init(needed: Int = 0, voted: Bool = false, votes: Int = 0) {
        self.needed = needed
        self.voted = voted
        self.votes = votes
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        needed = try c.decodeIfPresent(Int.self, forKey: "needed") ?? 0
        voted = try c.decodeIfPresent(Bool.self, forKey: "voted") ?? false
        votes = try c.decodeIfPresent(Int.self, forKey: "votes") ?? 0
    }
}

/// Ссылка на аудио для «Слушать у себя»: только текущий и следующий трек хозяина.
struct JamStream: Codable, Hashable, Sendable {
    var durationMs: Int
    var expiresAt: String
    var loudnessLufs: Double?
    var mimeType: String
    var trackId: String
    var truePeakDb: Double?
    var url: String

    init(durationMs: Int = 0, expiresAt: String = "", loudnessLufs: Double? = nil, mimeType: String = "", trackId: String = "", truePeakDb: Double? = nil, url: String = "") {
        self.durationMs = durationMs
        self.expiresAt = expiresAt
        self.loudnessLufs = loudnessLufs
        self.mimeType = mimeType
        self.trackId = trackId
        self.truePeakDb = truePeakDb
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        loudnessLufs = try c.decodeIfPresent(Double.self, forKey: "loudnessLufs")
        mimeType = try c.decodeIfPresent(String.self, forKey: "mimeType") ?? ""
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        truePeakDb = try c.decodeIfPresent(Double.self, forKey: "truePeakDb")
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Трек для гостя: только то, что видно на экране (без медиатеки хозяина).
struct JamTrack: Codable, Hashable, Sendable, Identifiable {
    var album: String?
    var artists: [String]
    var durationMs: Int
    var explicit: Bool
    var id: String
    var image: ImageSet?
    var title: String
    /// «Slowed», «Remastered 2011»; пустая строка, если версии нет.
    var version: String

    init(album: String? = nil, artists: [String] = [], durationMs: Int = 0, explicit: Bool = false, id: String = "", image: ImageSet? = nil, title: String = "", version: String = "") {
        self.album = album
        self.artists = artists
        self.durationMs = durationMs
        self.explicit = explicit
        self.id = id
        self.image = image
        self.title = title
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decodeIfPresent(String.self, forKey: "album")
        artists = try c.decodeIfPresent([String].self, forKey: "artists") ?? []
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        explicit = try c.decodeIfPresent(Bool.self, forKey: "explicit") ?? false
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

enum JobStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case queued = "queued"
    case running = "running"
    case done = "done"
    case failed = "failed"
    case cancelled = "cancelled"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct JobUpdate: Codable, Hashable, Sendable, Identifiable {
    var attempts: Int
    var id: String
    var kind: String
    var lane: String
    var lastError: String?
    var maxAttempts: Int
    var runAfter: String
    var status: JobStatus

    init(attempts: Int = 0, id: String = "", kind: String = "", lane: String = "", lastError: String? = nil, maxAttempts: Int = 0, runAfter: String = "", status: JobStatus = .unknown) {
        self.attempts = attempts
        self.id = id
        self.kind = kind
        self.lane = lane
        self.lastError = lastError
        self.maxAttempts = maxAttempts
        self.runAfter = runAfter
        self.status = status
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        attempts = try c.decodeIfPresent(Int.self, forKey: "attempts") ?? 0
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(String.self, forKey: "kind") ?? ""
        lane = try c.decodeIfPresent(String.self, forKey: "lane") ?? ""
        lastError = try c.decodeIfPresent(String.self, forKey: "lastError")
        maxAttempts = try c.decodeIfPresent(Int.self, forKey: "maxAttempts") ?? 0
        runAfter = try c.decodeIfPresent(String.self, forKey: "runAfter") ?? ""
        status = try c.decodeIfPresent(JobStatus.self, forKey: "status") ?? .unknown
    }
}

struct LibraryChange: Codable, Hashable, Sendable {
    /// Какие таблицы локальной базы затронуты.
    var entities: [SyncEntity]

    init(entities: [SyncEntity] = []) {
        self.entities = entities
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        entities = try c.decodeIfPresent([SyncEntity].self, forKey: "entities") ?? []
    }
}

struct LibraryCounts: Codable, Hashable, Sendable {
    var followedArtists: Int
    var likedTracks: Int
    var playlists: Int
    /// Треки медиатеки, которые уже на сервере.
    var readyTracks: Int
    var savedAlbums: Int

    init(followedArtists: Int = 0, likedTracks: Int = 0, playlists: Int = 0, readyTracks: Int = 0, savedAlbums: Int = 0) {
        self.followedArtists = followedArtists
        self.likedTracks = likedTracks
        self.playlists = playlists
        self.readyTracks = readyTracks
        self.savedAlbums = savedAlbums
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        followedArtists = try c.decodeIfPresent(Int.self, forKey: "followedArtists") ?? 0
        likedTracks = try c.decodeIfPresent(Int.self, forKey: "likedTracks") ?? 0
        playlists = try c.decodeIfPresent(Int.self, forKey: "playlists") ?? 0
        readyTracks = try c.decodeIfPresent(Int.self, forKey: "readyTracks") ?? 0
        savedAlbums = try c.decodeIfPresent(Int.self, forKey: "savedAlbums") ?? 0
    }
}

/// Начальный экран медиатеки.
struct LibraryOverview: Codable, Hashable, Sendable {
    var counts: LibraryCounts
    /// Подписки, недавние первыми (до 50).
    var followedArtists: [FollowedArtist]
    var pinnedPlaylists: [PlaylistSummary]

    init(counts: LibraryCounts, followedArtists: [FollowedArtist] = [], pinnedPlaylists: [PlaylistSummary] = []) {
        self.counts = counts
        self.followedArtists = followedArtists
        self.pinnedPlaylists = pinnedPlaylists
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        counts = try c.decode(LibraryCounts.self, forKey: "counts")
        followedArtists = try c.decodeIfPresent([FollowedArtist].self, forKey: "followedArtists") ?? []
        pinnedPlaylists = try c.decodeIfPresent([PlaylistSummary].self, forKey: "pinnedPlaylists") ?? []
    }
}

struct LikedTrack: Codable, Hashable, Sendable {
    var likedAt: String
    var track: Track

    init(likedAt: String = "", track: Track) {
        self.likedAt = likedAt
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        likedAt = try c.decodeIfPresent(String.self, forKey: "likedAt") ?? ""
        track = try c.decode(Track.self, forKey: "track")
    }
}

struct LikedTrackPage: Codable, Hashable, Sendable {
    var items: [LikedTrack]
    var nextCursor: String?

    init(items: [LikedTrack] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([LikedTrack].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

/// Откуда ссылка.
enum LinkSource: String, Codable, Hashable, Sendable, CaseIterable {
    case dalywave = "dalywave"
    case deezer = "deezer"
    case spotify = "spotify"
    case apple = "apple"
    case youtube = "youtube"
    case soundcloud = "soundcloud"
    case bandcamp = "bandcamp"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Вход через провайдера, привязанный к аккаунту.
struct LinkedIdentity: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    var email: String?
    var icon: String?
    var id: String
    var lastLoginAt: String?
    /// id провайдера из настроек; `null` — провайдер больше не подключён.
    var provider: String?
    /// Название провайдера или его адрес, если он больше не подключён.
    var title: String

    init(createdAt: String = "", email: String? = nil, icon: String? = nil, id: String = "", lastLoginAt: String? = nil, provider: String? = nil, title: String = "") {
        self.createdAt = createdAt
        self.email = email
        self.icon = icon
        self.id = id
        self.lastLoginAt = lastLoginAt
        self.provider = provider
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        email = try c.decodeIfPresent(String.self, forKey: "email")
        icon = try c.decodeIfPresent(String.self, forKey: "icon")
        id = try c.decode(String.self, forKey: "id")
        lastLoginAt = try c.decodeIfPresent(String.self, forKey: "lastLoginAt")
        provider = try c.decodeIfPresent(String.self, forKey: "provider")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

enum ListFormat: String, Codable, Hashable, Sendable, CaseIterable {
    case text = "text"
    case csv = "csv"
    case m3u = "m3u"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Импорт списка. Формат без указания определяется по тексту.
struct ListImportRequest: Codable, Hashable, Sendable {
    var format: ListFormat?
    /// Название нового плейлиста; по умолчанию — имя файла или «Импорт от …».
    var playlistTitle: String?
    var target: ImportTarget?
    var text: String

    init(format: ListFormat? = nil, playlistTitle: String? = nil, target: ImportTarget? = nil, text: String = "") {
        self.format = format
        self.playlistTitle = playlistTitle
        self.target = target
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        format = try c.decodeIfPresent(ListFormat.self, forKey: "format")
        playlistTitle = try c.decodeIfPresent(String.self, forKey: "playlistTitle")
        target = try c.decodeIfPresent(ImportTarget.self, forKey: "target")
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

/// Прослушивания за текущий месяц по времени слушателя.
struct ListeningStats: Codable, Hashable, Sendable {
    var artists: Int
    var dayParts: [DayPartShare]
    var minutes: Int
    var plays: Int
    /// Столько же за прошлый месяц — для сравнения.
    var previousMinutes: Int
    /// Начало месяца.
    var since: String
    var topArtists: [TopArtist]
    var topGenres: [TopGenre]
    var tracks: Int

    init(artists: Int = 0, dayParts: [DayPartShare] = [], minutes: Int = 0, plays: Int = 0, previousMinutes: Int = 0, since: String = "", topArtists: [TopArtist] = [], topGenres: [TopGenre] = [], tracks: Int = 0) {
        self.artists = artists
        self.dayParts = dayParts
        self.minutes = minutes
        self.plays = plays
        self.previousMinutes = previousMinutes
        self.since = since
        self.topArtists = topArtists
        self.topGenres = topGenres
        self.tracks = tracks
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent(Int.self, forKey: "artists") ?? 0
        dayParts = try c.decodeIfPresent([DayPartShare].self, forKey: "dayParts") ?? []
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        previousMinutes = try c.decodeIfPresent(Int.self, forKey: "previousMinutes") ?? 0
        since = try c.decodeIfPresent(String.self, forKey: "since") ?? ""
        topArtists = try c.decodeIfPresent([TopArtist].self, forKey: "topArtists") ?? []
        topGenres = try c.decodeIfPresent([TopGenre].self, forKey: "topGenres") ?? []
        tracks = try c.decodeIfPresent(Int.self, forKey: "tracks") ?? 0
    }
}

/// Вход своим аккаунтом.
struct LocalLogin: Codable, Hashable, Sendable {
    /// Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения.
    var app: Bool?
    var password: String
    var username: String

    init(app: Bool? = nil, password: String = "", username: String = "") {
        self.app = app
        self.password = password
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(Bool.self, forKey: "app")
        password = try c.decodeIfPresent(String.self, forKey: "password") ?? ""
        username = try c.decodeIfPresent(String.self, forKey: "username") ?? ""
    }
}

/// Трек, в тексте которого нашлась строчка.
struct LyricsHit: Codable, Hashable, Sendable {
    /// Строка текста, где нашлось.
    var line: String
    var track: Track

    init(line: String = "", track: Track) {
        self.line = line
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        line = try c.decodeIfPresent(String.self, forKey: "line") ?? ""
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Что известно о тексте трека.
enum LyricsKind: String, Codable, Hashable, Sendable, CaseIterable {
    case synced = "synced"
    case plain = "plain"
    case instrumental = "instrumental"
    case none = "none"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Строка синхронного текста. Пустой `text` — проигрыш без слов.
struct LyricsLine: Codable, Hashable, Sendable {
    /// Начало строки от начала трека, мс.
    var tMs: Int
    var text: String

    init(tMs: Int = 0, text: String = "") {
        self.tMs = tMs
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        tMs = try c.decodeIfPresent(Int.self, forKey: "tMs") ?? 0
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

struct LyricsSearchResults: Codable, Hashable, Sendable {
    var items: [LyricsHit]

    init(items: [LyricsHit] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([LyricsHit].self, forKey: "items") ?? []
    }
}

/// Кто вошёл. Отвечает и людям без ролей: интерфейс показывает им «ждём доступа».
struct Me: Codable, Hashable, Sendable {
    /// Общий аккаунт публичного демо: пароль, логин, входы, удаление аккаунта и админка закрыты.
    var demo: Bool?
    var device: Device?
    /// Ошибки приложения отправлять через `POST /api/errors`: включил администратор. Действует, пока
    /// человек не выключил `shareProblems`.
    var errors: Bool?
    var permissions: [Permission]
    var problems: ProblemReaders?
    var roles: [Role]
    var sessionId: String
    var user: User
    var via: AuthVia

    init(demo: Bool? = nil, device: Device? = nil, errors: Bool? = nil, permissions: [Permission] = [], problems: ProblemReaders? = nil, roles: [Role] = [], sessionId: String = "", user: User, via: AuthVia = .unknown) {
        self.demo = demo
        self.device = device
        self.errors = errors
        self.permissions = permissions
        self.problems = problems
        self.roles = roles
        self.sessionId = sessionId
        self.user = user
        self.via = via
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        demo = try c.decodeIfPresent(Bool.self, forKey: "demo")
        device = try c.decodeIfPresent(Device.self, forKey: "device")
        errors = try c.decodeIfPresent(Bool.self, forKey: "errors")
        permissions = try c.decodeIfPresent([Permission].self, forKey: "permissions") ?? []
        problems = try c.decodeIfPresent(ProblemReaders.self, forKey: "problems")
        roles = try c.decodeIfPresent([Role].self, forKey: "roles") ?? []
        sessionId = try c.decodeIfPresent(String.self, forKey: "sessionId") ?? ""
        user = try c.decode(User.self, forKey: "user")
        via = try c.decodeIfPresent(AuthVia.self, forKey: "via") ?? .unknown
    }
}

/// Переложить плейлист: в папку (`folderId`) или из неё (`null`) и на место среди соседей. Сосед
/// `afterId` — плейлист или (вне папок) папка; без него — в конец, при `atStart` — в начало.
struct MovePlaylist: Codable, Hashable, Sendable {
    var afterId: String?
    var atStart: Bool?
    var folderId: String?

    init(afterId: String? = nil, atStart: Bool? = nil, folderId: String? = nil) {
        self.afterId = afterId
        self.atStart = atStart
        self.folderId = folderId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        afterId = try c.decodeIfPresent(String.self, forKey: "afterId")
        atStart = try c.decodeIfPresent(Bool.self, forKey: "atStart")
        folderId = try c.decodeIfPresent(String.self, forKey: "folderId")
    }
}

/// Переставить папку среди папок и плейлистов вне папок.
struct MovePlaylistFolder: Codable, Hashable, Sendable {
    var afterId: String?
    var atStart: Bool?

    init(afterId: String? = nil, atStart: Bool? = nil) {
        self.afterId = afterId
        self.atStart = atStart
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        afterId = try c.decodeIfPresent(String.self, forKey: "afterId")
        atStart = try c.decodeIfPresent(Bool.self, forKey: "atStart")
    }
}

/// Переставить позицию: после другой или в начало (`afterItemId: null`).
struct MovePlaylistItem: Codable, Hashable, Sendable {
    var afterItemId: String?

    init(afterItemId: String? = nil) {
        self.afterItemId = afterItemId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        afterItemId = try c.decodeIfPresent(String.self, forKey: "afterItemId")
    }
}

struct MovedPlaylistItem: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var position: Double
    /// Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист.
    var rebalanced: Bool

    init(id: String = "", position: Double = 0, rebalanced: Bool = false) {
        self.id = id
        self.position = position
        self.rebalanced = rebalanced
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        rebalanced = try c.decodeIfPresent(Bool.self, forKey: "rebalanced") ?? false
    }
}

struct MyHub: Codable, Hashable, Sendable {
    /// Этот человек входит через Хаб
    var account: Bool
    var agent: AgentReady?
    var connected: Bool
    /// Как хозяин назвал дом
    var name: String?
    /// `sub` человека в Хабе: по нему приложение узнаёт, чей агент уже привязан на этом компьютере
    var sub: String?
    var url: String?

    init(account: Bool = false, agent: AgentReady? = nil, connected: Bool = false, name: String? = nil, sub: String? = nil, url: String? = nil) {
        self.account = account
        self.agent = agent
        self.connected = connected
        self.name = name
        self.sub = sub
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        account = try c.decodeIfPresent(Bool.self, forKey: "account") ?? false
        agent = try c.decodeIfPresent(AgentReady.self, forKey: "agent")
        connected = try c.decodeIfPresent(Bool.self, forKey: "connected") ?? false
        name = try c.decodeIfPresent(String.self, forKey: "name")
        sub = try c.decodeIfPresent(String.self, forKey: "sub")
        url = try c.decodeIfPresent(String.self, forKey: "url")
    }
}

/// Сеть, по которой играет устройство: качество тогда берётся из настроек слушателя.
enum NetworkKind: String, Codable, Hashable, Sendable, CaseIterable {
    case wifi = "wifi"
    case cellular = "cellular"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Новый аккаунт: мастер первого запуска, приглашение.
struct NewAccount: Codable, Hashable, Sendable {
    var app: Bool?
    /// Как показывать человека; пусто — логин.
    var name: String?
    /// Не короче 10 символов.
    var password: String
    /// 3–32 символа: буквы, цифры, `.`, `_`, `-`. Регистр не важен.
    var username: String

    init(app: Bool? = nil, name: String? = nil, password: String = "", username: String = "") {
        self.app = app
        self.name = name
        self.password = password
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(Bool.self, forKey: "app")
        name = try c.decodeIfPresent(String.self, forKey: "name")
        password = try c.decodeIfPresent(String.self, forKey: "password") ?? ""
        username = try c.decodeIfPresent(String.self, forKey: "username") ?? ""
    }
}

/// Закрепить на этом устройстве. `refId` — у всех, кроме `liked`.
struct NewDeviceDownload: Codable, Hashable, Sendable {
    var kind: DownloadKind
    var refId: String?

    init(kind: DownloadKind = .unknown, refId: String? = nil) {
        self.kind = kind
        self.refId = refId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(DownloadKind.self, forKey: "kind") ?? .unknown
        refId = try c.decodeIfPresent(String.self, forKey: "refId")
    }
}

/// `POST /api/errors`: ошибка приложения.
struct NewFailure: Codable, Hashable, Sendable {
    var app: String?
    /// Приложение закрылось само.
    var crash: Bool?
    /// Стек: первой — строка, где упало.
    var frames: [FailureFrame]?
    /// Вид ошибки: `TypeError`.
    var kind: String
    var message: String?
    var screen: String?
    var system: String?
    var trail: [ProblemStep]?

    init(app: String? = nil, crash: Bool? = nil, frames: [FailureFrame]? = nil, kind: String = "", message: String? = nil, screen: String? = nil, system: String? = nil, trail: [ProblemStep]? = nil) {
        self.app = app
        self.crash = crash
        self.frames = frames
        self.kind = kind
        self.message = message
        self.screen = screen
        self.system = system
        self.trail = trail
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(String.self, forKey: "app")
        crash = try c.decodeIfPresent(Bool.self, forKey: "crash")
        frames = try c.decodeIfPresent([FailureFrame].self, forKey: "frames")
        kind = try c.decodeIfPresent(String.self, forKey: "kind") ?? ""
        message = try c.decodeIfPresent(String.self, forKey: "message")
        screen = try c.decodeIfPresent(String.self, forKey: "screen")
        system = try c.decodeIfPresent(String.self, forKey: "system")
        trail = try c.decodeIfPresent([ProblemStep].self, forKey: "trail")
    }
}

struct NewFriendRequest: Codable, Hashable, Sendable {
    var userId: String

    init(userId: String = "") {
        self.userId = userId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        userId = try c.decodeIfPresent(String.self, forKey: "userId") ?? ""
    }
}

struct NewPlaylist: Codable, Hashable, Sendable {
    var description: String?
    var title: String
    /// Треки в этом порядке.
    var trackIds: [String]?

    init(description: String? = nil, title: String = "", trackIds: [String]? = nil) {
        self.description = description
        self.title = title
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        description = try c.decodeIfPresent(String.self, forKey: "description")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds")
    }
}

/// Новая папка; названные плейлисты сразу переезжают в неё.
struct NewPlaylistFolder: Codable, Hashable, Sendable {
    var playlistIds: [String]?
    var title: String

    init(playlistIds: [String]? = nil, title: String = "") {
        self.playlistIds = playlistIds
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        playlistIds = try c.decodeIfPresent([String].self, forKey: "playlistIds")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// `POST /api/problems`.
struct NewProblem: Codable, Hashable, Sendable {
    /// Версия приложения или сайта.
    var app: String?
    /// Вид экрана, а не адрес: `player`, `album`, `settings`.
    var screen: String?
    /// Снимок экрана в base64 (JPEG, PNG или WebP), если человек его приложил.
    var shot: String?
    /// Система приложения: `iOS 27.2`. У сайта сервер определяет браузер сам.
    var system: String?
    /// До 2000 знаков.
    var text: String
    /// Последние шаги, старые первыми; сервер берёт не больше 30.
    var trail: [ProblemStep]?

    init(app: String? = nil, screen: String? = nil, shot: String? = nil, system: String? = nil, text: String = "", trail: [ProblemStep]? = nil) {
        self.app = app
        self.screen = screen
        self.shot = shot
        self.system = system
        self.text = text
        self.trail = trail
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(String.self, forKey: "app")
        screen = try c.decodeIfPresent(String.self, forKey: "screen")
        shot = try c.decodeIfPresent(String.self, forKey: "shot")
        system = try c.decodeIfPresent(String.self, forKey: "system")
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
        trail = try c.decodeIfPresent([ProblemStep].self, forKey: "trail")
    }
}

/// Новое сочетание — в конец ряда.
struct NewWavePreset: Codable, Hashable, Sendable {
    var icon: String
    /// 1–40 символов.
    var name: String
    var settings: WaveSettings

    init(icon: String = "", name: String = "", settings: WaveSettings) {
        self.icon = icon
        self.name = name
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        icon = try c.decodeIfPresent(String.self, forKey: "icon") ?? ""
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        settings = try c.decode(WaveSettings.self, forKey: "settings")
    }
}

struct NewWaveSession: Codable, Hashable, Sendable {
    var settings: WaveSettings?

    init(settings: WaveSettings? = nil) {
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        settings = try c.decodeIfPresent(WaveSettings.self, forKey: "settings")
    }
}

struct AppNotification: Codable, Hashable, Sendable, Identifiable {
    var body: String
    /// Сколько событий собрано в уведомлении.
    var count: Int
    var createdAt: String
    var id: String
    /// Картинка: адрес `/api/images/…`.
    var image: String?
    /// События по отдельности (пусто, если событие одно и всё сказано в заголовке).
    var items: [NotificationItem]
    var kind: NotificationKind
    /// Куда ведёт нажатие: путь сайта (`/album/{id}`, `/import`, `/rewind?year=2026`). Приложения
    /// открывают его как `dalywave://album/{id}`.
    var link: String?
    var readAt: String?
    var title: String

    init(body: String = "", count: Int = 0, createdAt: String = "", id: String = "", image: String? = nil, items: [NotificationItem] = [], kind: NotificationKind = .unknown, link: String? = nil, readAt: String? = nil, title: String = "") {
        self.body = body
        self.count = count
        self.createdAt = createdAt
        self.id = id
        self.image = image
        self.items = items
        self.kind = kind
        self.link = link
        self.readAt = readAt
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        body = try c.decodeIfPresent(String.self, forKey: "body") ?? ""
        count = try c.decodeIfPresent(Int.self, forKey: "count") ?? 0
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(String.self, forKey: "image")
        items = try c.decodeIfPresent([NotificationItem].self, forKey: "items") ?? []
        kind = try c.decodeIfPresent(NotificationKind.self, forKey: "kind") ?? .unknown
        link = try c.decodeIfPresent(String.self, forKey: "link")
        readAt = try c.decodeIfPresent(String.self, forKey: "readAt")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Одно событие внутри уведомления: у «3 новых релиза» — три альбома.
struct NotificationItem: Codable, Hashable, Sendable {
    /// Обложка: адрес `/api/images/…`.
    var image: String?
    /// Путь сайта, например `/album/{id}`.
    var link: String?
    var subtitle: String?
    var title: String

    init(image: String? = nil, link: String? = nil, subtitle: String? = nil, title: String = "") {
        self.image = image
        self.link = link
        self.subtitle = subtitle
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        image = try c.decodeIfPresent(String.self, forKey: "image")
        link = try c.decodeIfPresent(String.self, forKey: "link")
        subtitle = try c.decodeIfPresent(String.self, forKey: "subtitle")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Вид уведомления.
enum NotificationKind: String, Codable, Hashable, Sendable, CaseIterable {
    case release = "release"
    case `import` = "import"
    case rewind = "rewind"
    case review = "review"
    case sources = "sources"
    case test = "test"
    case friends = "friends"
    case sharedPlaylist = "shared_playlist"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Вид уведомлений включён или нет.
struct NotificationKindSetting: Codable, Hashable, Sendable {
    var enabled: Bool
    var kind: NotificationKind

    init(enabled: Bool = false, kind: NotificationKind = .unknown) {
        self.enabled = enabled
        self.kind = kind
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        enabled = try c.decodeIfPresent(Bool.self, forKey: "enabled") ?? false
        kind = try c.decodeIfPresent(NotificationKind.self, forKey: "kind") ?? .unknown
    }
}

/// Страница центра уведомлений: новые первыми.
struct NotificationPage: Codable, Hashable, Sendable {
    var items: [AppNotification]
    /// Курсор следующей страницы (`?before=`); `null` — дальше ничего.
    var next: String?
    /// Непрочитанных всего.
    var unread: Int

    init(items: [AppNotification] = [], next: String? = nil, unread: Int = 0) {
        self.items = items
        self.next = next
        self.unread = unread
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([AppNotification].self, forKey: "items") ?? []
        next = try c.decodeIfPresent(String.self, forKey: "next")
        unread = try c.decodeIfPresent(Int.self, forKey: "unread") ?? 0
    }
}

/// Отметить прочитанными: перечисленные или (пустой список) все.
struct NotificationReadRequest: Codable, Hashable, Sendable {
    var ids: [String]?

    init(ids: [String]? = nil) {
        self.ids = ids
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        ids = try c.decodeIfPresent([String].self, forKey: "ids")
    }
}

struct NotificationSettings: Codable, Hashable, Sendable {
    /// Виды, доступные этому человеку (админские — только администраторам).
    var kinds: [NotificationKindSetting]
    var quiet: QuietHours
    /// Часовой пояс для тихих часов: минуты к UTC (Москва — 180).
    var utcOffsetMin: Int

    init(kinds: [NotificationKindSetting] = [], quiet: QuietHours, utcOffsetMin: Int = 0) {
        self.kinds = kinds
        self.quiet = quiet
        self.utcOffsetMin = utcOffsetMin
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kinds = try c.decodeIfPresent([NotificationKindSetting].self, forKey: "kinds") ?? []
        quiet = try c.decode(QuietHours.self, forKey: "quiet")
        utcOffsetMin = try c.decodeIfPresent(Int.self, forKey: "utcOffsetMin") ?? 0
    }
}

/// Изменить часть настроек.
struct NotificationSettingsPatch: Codable, Hashable, Sendable {
    /// Только перечисленные виды; остальные как были.
    var kinds: [NotificationKindSetting]?
    var quiet: QuietHours?
    var utcOffsetMin: Int?

    init(kinds: [NotificationKindSetting]? = nil, quiet: QuietHours? = nil, utcOffsetMin: Int? = nil) {
        self.kinds = kinds
        self.quiet = quiet
        self.utcOffsetMin = utcOffsetMin
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kinds = try c.decodeIfPresent([NotificationKindSetting].self, forKey: "kinds")
        quiet = try c.decodeIfPresent(QuietHours.self, forKey: "quiet")
        utcOffsetMin = try c.decodeIfPresent(Int.self, forKey: "utcOffsetMin")
    }
}

/// Событие WebSocket `notification.read` и ответ на отметку прочтения.
struct NotificationsRead: Codable, Hashable, Sendable {
    var all: Bool
    /// Прочитанные; пусто вместе с `all` — все.
    var ids: [String]
    /// Непрочитанных осталось.
    var unread: Int

    init(all: Bool = false, ids: [String] = [], unread: Int = 0) {
        self.all = all
        self.ids = ids
        self.unread = unread
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        all = try c.decodeIfPresent(Bool.self, forKey: "all") ?? false
        ids = try c.decodeIfPresent([String].self, forKey: "ids") ?? []
        unread = try c.decodeIfPresent(Int.self, forKey: "unread") ?? 0
    }
}

struct OidcProvider: Codable, Hashable, Sendable, Identifiable {
    /// Картинка на кнопке: адрес `https://…` или путь на сайте; `null` — без картинки.
    var icon: String?
    /// Имя в адресах: `/api/auth/oidc/{id}/start`.
    var id: String
    /// Подпись кнопки входа, например `daly.rest`.
    var title: String

    init(icon: String? = nil, id: String = "", title: String = "") {
        self.icon = icon
        self.id = id
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        icon = try c.decodeIfPresent(String.self, forKey: "icon")
        id = try c.decode(String.self, forKey: "id")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Страница сайта из приложения, уже со входом (админка).
struct OpenSiteRequest: Codable, Hashable, Sendable {
    /// Путь на этом же сайте, например `/admin`.
    var next: String

    init(next: String = "") {
        self.next = next
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        next = try c.decodeIfPresent(String.self, forKey: "next") ?? ""
    }
}

/// Друг или запрос из общего списка без доступа к этому DalyWave: слушать вместе с ним нельзя.
struct OutsideFriend: Codable, Hashable, Sendable {
    var person: PersonRef
    var relation: Relation
    var since: String

    init(person: PersonRef, relation: Relation = .unknown, since: String = "") {
        self.person = person
        self.relation = relation
        self.since = since
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        person = try c.decode(PersonRef.self, forKey: "person")
        relation = try c.decodeIfPresent(Relation.self, forKey: "relation") ?? .unknown
        since = try c.decodeIfPresent(String.self, forKey: "since") ?? ""
    }
}

/// Сессия для сопряжённого устройства (Apple Watch) от уже вошедшего приложения. Это не новый
/// способ входа: человек уже вошёл через daly.rest на iPhone, часы получают дочернюю сессию.
struct PairRequest: Codable, Hashable, Sendable {
    var appVersion: String?
    /// Имя для списка устройств; по умолчанию «Apple Watch».
    var deviceName: String?
    /// Только `watchos`.
    var platform: Platform

    init(appVersion: String? = nil, deviceName: String? = nil, platform: Platform = .unknown) {
        self.appVersion = appVersion
        self.deviceName = deviceName
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        deviceName = try c.decodeIfPresent(String.self, forKey: "deviceName")
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

/// `GET /api/party`; событие `party.changed`.
struct Party: Codable, Hashable, Sendable {
    /// Вечеринка идёт.
    var active: Bool
    var settings: PartySettings
    /// Закончится сама в это время.
    var until: String?

    init(active: Bool = false, settings: PartySettings, until: String? = nil) {
        self.active = active
        self.settings = settings
        self.until = until
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        active = try c.decodeIfPresent(Bool.self, forKey: "active") ?? false
        settings = try c.decode(PartySettings.self, forKey: "settings")
        until = try c.decodeIfPresent(String.self, forKey: "until")
    }
}

/// Настройки вечеринки.
struct PartySettings: Codable, Hashable, Sendable {
    /// Переходы «Диджей» на устройстве, где играет звук.
    var dj: Bool
    /// Волна — только энергичное.
    var energetic: Bool
    /// Волна не повторяет артистов, которые уже звучали на этой вечеринке.
    var noArtistRepeat: Bool

    init(dj: Bool = false, energetic: Bool = false, noArtistRepeat: Bool = false) {
        self.dj = dj
        self.energetic = energetic
        self.noArtistRepeat = noArtistRepeat
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        dj = try c.decodeIfPresent(Bool.self, forKey: "dj") ?? false
        energetic = try c.decodeIfPresent(Bool.self, forKey: "energetic") ?? false
        noArtistRepeat = try c.decodeIfPresent(Bool.self, forKey: "noArtistRepeat") ?? false
    }
}

/// Смена пароля своего аккаунта.
struct PasswordChange: Codable, Hashable, Sendable {
    /// Нынешний пароль; не нужен, если пароля ещё нет.
    var current: String?
    var password: String
    /// Логин, если его ещё нет.
    var username: String?

    init(current: String? = nil, password: String = "", username: String? = nil) {
        self.current = current
        self.password = password
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        current = try c.decodeIfPresent(String.self, forKey: "current")
        password = try c.decodeIfPresent(String.self, forKey: "password") ?? ""
        username = try c.decodeIfPresent(String.self, forKey: "username")
    }
}

struct PasswordLogin: Codable, Hashable, Sendable {
    var password: String

    init(password: String = "") {
        self.password = password
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        password = try c.decodeIfPresent(String.self, forKey: "password") ?? ""
    }
}

/// Трек выбран, но файла на сервере ещё нет.
enum PendingStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case acquiring = "acquiring"
    case waitingForDownloader = "waiting_for_downloader"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct PeopleList: Codable, Hashable, Sendable {
    var items: [PersonCard]

    init(items: [PersonCard] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([PersonCard].self, forKey: "items") ?? []
    }
}

enum Permission: String, Codable, Hashable, Sendable, CaseIterable {
    case play = "play"
    case library = "library"
    case admin = "admin"
    case downloader = "downloader"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Человек в поиске и в приглашении: кем приходится.
struct PersonCard: Codable, Hashable, Sendable {
    var person: PersonRef
    var relation: Relation

    init(person: PersonRef, relation: Relation = .unknown) {
        self.person = person
        self.relation = relation
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        person = try c.decode(PersonRef.self, forKey: "person")
        relation = try c.decodeIfPresent(Relation.self, forKey: "relation") ?? .unknown
    }
}

/// Человек на сервере: имя и аватар из daly.rest.
struct PersonRef: Codable, Hashable, Sendable, Identifiable {
    var avatarUrl: String?
    var id: String
    var name: String

    init(avatarUrl: String? = nil, id: String = "", name: String = "") {
        self.avatarUrl = avatarUrl
        self.id = id
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        avatarUrl = try c.decodeIfPresent(String.self, forKey: "avatarUrl")
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
    }
}

/// Почему выбранная музыка заиграла там, где заиграла.
enum PlaceReason: String, Codable, Hashable, Sendable, CaseIterable {
    case setting = "setting"
    case headphones = "headphones"
    case learned = "learned"
    case mediaPlayer = "media_player"
    case away = "away"
    case inUse = "in_use"
    case unknown = "unknown"

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

enum Platform: String, Codable, Hashable, Sendable, CaseIterable {
    case web = "web"
    case macos = "macos"
    case windows = "windows"
    case linux = "linux"
    case ios = "ios"
    case ipados = "ipados"
    case android = "android"
    case watchos = "watchos"
    case tvos = "tvos"
    case streamdeck = "streamdeck"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// «Когда выбираю музыку здесь» — настройка устройства, где выбирают.
enum PlayChoice: String, Codable, Hashable, Sendable, CaseIterable {
    case auto = "auto"
    case here = "here"
    case there = "there"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Что играет: альбом, плейлист, волна…
struct PlayContext: Codable, Hashable, Sendable, Identifiable {
    var id: String?
    var title: String
    var type: ContextType

    init(id: String? = nil, title: String = "", type: ContextType = .unknown) {
        self.id = id
        self.title = title
        self.type = type
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decodeIfPresent(String.self, forKey: "id")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        type = try c.decodeIfPresent(ContextType.self, forKey: "type") ?? .unknown
    }
}

/// Одно прослушивание.
struct PlayEvent: Codable, Hashable, Sendable {
    var clientEventId: String
    var contextId: String?
    var contextType: ContextType?
    /// Длительность трека у плеера.
    var durationMs: Int
    var endReason: EndReason
    /// Выход звука: `headphones`, `speaker`, `bluetooth`, `airplay`.
    var output: String?
    /// Сколько реально сыграно, без перемоток.
    var playedMs: Int
    /// С какой позиции началось.
    var positionStartMs: Int?
    var source: PlaySource?
    var startedAt: String
    var trackId: String
    /// Режим перехода к следующему треку: `gapless`, `crossfade`, `smart`, `dj`.
    var transition: String?
    var waveSessionId: String?

    init(clientEventId: String = "", contextId: String? = nil, contextType: ContextType? = nil, durationMs: Int = 0, endReason: EndReason = .unknown, output: String? = nil, playedMs: Int = 0, positionStartMs: Int? = nil, source: PlaySource? = nil, startedAt: String = "", trackId: String = "", transition: String? = nil, waveSessionId: String? = nil) {
        self.clientEventId = clientEventId
        self.contextId = contextId
        self.contextType = contextType
        self.durationMs = durationMs
        self.endReason = endReason
        self.output = output
        self.playedMs = playedMs
        self.positionStartMs = positionStartMs
        self.source = source
        self.startedAt = startedAt
        self.trackId = trackId
        self.transition = transition
        self.waveSessionId = waveSessionId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        clientEventId = try c.decodeIfPresent(String.self, forKey: "clientEventId") ?? ""
        contextId = try c.decodeIfPresent(String.self, forKey: "contextId")
        contextType = try c.decodeIfPresent(ContextType.self, forKey: "contextType")
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        endReason = try c.decodeIfPresent(EndReason.self, forKey: "endReason") ?? .unknown
        output = try c.decodeIfPresent(String.self, forKey: "output")
        playedMs = try c.decodeIfPresent(Int.self, forKey: "playedMs") ?? 0
        positionStartMs = try c.decodeIfPresent(Int.self, forKey: "positionStartMs")
        source = try c.decodeIfPresent(PlaySource.self, forKey: "source")
        startedAt = try c.decodeIfPresent(String.self, forKey: "startedAt") ?? ""
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        transition = try c.decodeIfPresent(String.self, forKey: "transition")
        waveSessionId = try c.decodeIfPresent(String.self, forKey: "waveSessionId")
    }
}

enum PlaySource: String, Codable, Hashable, Sendable, CaseIterable {
    case stream = "stream"
    case offline = "offline"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Снимок состояния активного устройства. Очередь — окно: ближайшие треки и немного истории.
struct PlaybackState: Codable, Hashable, Sendable {
    /// Когда снят снимок — время сервера (его ставит сервер при приёме).
    var at: String?
    var context: PlayContext?
    var current: QueueItem?
    var durationMs: Int?
    var history: [QueueItem]?
    var manual: [QueueItem]?
    var muted: Bool?
    /// Форма волны текущего трека, 0…1 — для полосы прокрутки на пульте.
    var peaks: [Double]?
    var pending: PendingStatus?
    var playing: Bool?
    /// Позиция на момент `at`.
    var positionMs: Int?
    var `repeat`: RepeatMode?
    /// Перемешивание очереди альбома или плейлиста.
    var shuffle: Bool?
    var transition: TransitionMode?
    var upcoming: [QueueItem]?
    /// 0…1
    var volume: Double?
    var wave: WaveSettings?
    var waveSessionId: String?

    init(at: String? = nil, context: PlayContext? = nil, current: QueueItem? = nil, durationMs: Int? = nil, history: [QueueItem]? = nil, manual: [QueueItem]? = nil, muted: Bool? = nil, peaks: [Double]? = nil, pending: PendingStatus? = nil, playing: Bool? = nil, positionMs: Int? = nil, repeat: RepeatMode? = nil, shuffle: Bool? = nil, transition: TransitionMode? = nil, upcoming: [QueueItem]? = nil, volume: Double? = nil, wave: WaveSettings? = nil, waveSessionId: String? = nil) {
        self.at = at
        self.context = context
        self.current = current
        self.durationMs = durationMs
        self.history = history
        self.manual = manual
        self.muted = muted
        self.peaks = peaks
        self.pending = pending
        self.playing = playing
        self.positionMs = positionMs
        self.repeat = `repeat`
        self.shuffle = shuffle
        self.transition = transition
        self.upcoming = upcoming
        self.volume = volume
        self.wave = wave
        self.waveSessionId = waveSessionId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        at = try c.decodeIfPresent(String.self, forKey: "at")
        context = try c.decodeIfPresent(PlayContext.self, forKey: "context")
        current = try c.decodeIfPresent(QueueItem.self, forKey: "current")
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        history = try c.decodeIfPresent([QueueItem].self, forKey: "history")
        manual = try c.decodeIfPresent([QueueItem].self, forKey: "manual")
        muted = try c.decodeIfPresent(Bool.self, forKey: "muted")
        peaks = try c.decodeIfPresent([Double].self, forKey: "peaks")
        pending = try c.decodeIfPresent(PendingStatus.self, forKey: "pending")
        playing = try c.decodeIfPresent(Bool.self, forKey: "playing")
        positionMs = try c.decodeIfPresent(Int.self, forKey: "positionMs")
        `repeat` = try c.decodeIfPresent(RepeatMode.self, forKey: "repeat")
        shuffle = try c.decodeIfPresent(Bool.self, forKey: "shuffle")
        transition = try c.decodeIfPresent(TransitionMode.self, forKey: "transition")
        upcoming = try c.decodeIfPresent([QueueItem].self, forKey: "upcoming")
        volume = try c.decodeIfPresent(Double.self, forKey: "volume")
        wave = try c.decodeIfPresent(WaveSettings.self, forKey: "wave")
        waveSessionId = try c.decodeIfPresent(String.self, forKey: "waveSessionId")
    }
}

/// Кем человек приходится плейлисту.
enum PlaylistAccess: String, Codable, Hashable, Sendable, CaseIterable {
    case owner = "owner"
    case member = "member"
    case viewer = "viewer"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct PlaylistDetail: Codable, Hashable, Sendable {
    var items: [PlaylistItem]
    var playlist: PlaylistSummary

    init(items: [PlaylistItem] = [], playlist: PlaylistSummary) {
        self.items = items
        self.playlist = playlist
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([PlaylistItem].self, forKey: "items") ?? []
        playlist = try c.decode(PlaylistSummary.self, forKey: "playlist")
    }
}

/// Папка плейлистов в медиатеке и боковой панели. Вложенных папок нет.
struct PlaylistFolder: Codable, Hashable, Sendable, Identifiable {
    /// Свёрнута ли — общее для всех устройств.
    var collapsed: Bool
    var createdAt: String
    var id: String
    /// Место в «Своём порядке» среди папок и плейлистов вне папок.
    var position: Double
    var title: String
    var updatedAt: String

    init(collapsed: Bool = false, createdAt: String = "", id: String = "", position: Double = 0, title: String = "", updatedAt: String = "") {
        self.collapsed = collapsed
        self.createdAt = createdAt
        self.id = id
        self.position = position
        self.title = title
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        collapsed = try c.decodeIfPresent(Bool.self, forKey: "collapsed") ?? false
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

struct PlaylistFolderPatch: Codable, Hashable, Sendable {
    var collapsed: Bool?
    var title: String?

    init(collapsed: Bool? = nil, title: String? = nil) {
        self.collapsed = collapsed
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        collapsed = try c.decodeIfPresent(Bool.self, forKey: "collapsed")
        title = try c.decodeIfPresent(String.self, forKey: "title")
    }
}

/// Приглашение в совместный плейлист по ссылке: что за плейлист, чей и вошёл ли уже.
struct PlaylistInvite: Codable, Hashable, Sendable {
    /// Уже участник (или владелец): ссылка просто открывает плейлист.
    var joined: Bool
    var owner: PersonRef
    var playlist: PlaylistSummary

    init(joined: Bool = false, owner: PersonRef, playlist: PlaylistSummary) {
        self.joined = joined
        self.owner = owner
        self.playlist = playlist
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        joined = try c.decodeIfPresent(Bool.self, forKey: "joined") ?? false
        owner = try c.decode(PersonRef.self, forKey: "owner")
        playlist = try c.decode(PlaylistSummary.self, forKey: "playlist")
    }
}

struct PlaylistItem: Codable, Hashable, Sendable, Identifiable {
    var addedAt: String
    /// Кто добавил трек (видно в совместном плейлисте).
    var addedBy: String?
    var id: String
    /// Дробная позиция: порядок — по возрастанию.
    var position: Double
    var track: Track

    init(addedAt: String = "", addedBy: String? = nil, id: String = "", position: Double = 0, track: Track) {
        self.addedAt = addedAt
        self.addedBy = addedBy
        self.id = id
        self.position = position
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        addedAt = try c.decodeIfPresent(String.self, forKey: "addedAt") ?? ""
        addedBy = try c.decodeIfPresent(String.self, forKey: "addedBy")
        id = try c.decode(String.self, forKey: "id")
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        track = try c.decode(Track.self, forKey: "track")
    }
}

enum PlaylistKind: String, Codable, Hashable, Sendable, CaseIterable {
    case user = "user"
    case smart = "smart"
    case mix = "mix"
    case system = "system"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct PlaylistList: Codable, Hashable, Sendable {
    /// Папки по «Своему порядку»; плейлисты ссылаются на них `folderId`.
    var folders: [PlaylistFolder]?
    var items: [PlaylistSummary]

    init(folders: [PlaylistFolder]? = nil, items: [PlaylistSummary] = []) {
        self.folders = folders
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        folders = try c.decodeIfPresent([PlaylistFolder].self, forKey: "folders")
        items = try c.decodeIfPresent([PlaylistSummary].self, forKey: "items") ?? []
    }
}

/// Порядок плейлиста целиком: названные позиции — в этом порядке, остальные (добавленные тем
/// временем) — за ними в прежнем порядке. Так «Отменить» возвращает порядок до сборки сета.
struct PlaylistOrder: Codable, Hashable, Sendable {
    var itemIds: [String]

    init(itemIds: [String] = []) {
        self.itemIds = itemIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        itemIds = try c.decodeIfPresent([String].self, forKey: "itemIds") ?? []
    }
}

struct PlaylistPatch: Codable, Hashable, Sendable {
    var description: String?
    var title: String?

    init(description: String? = nil, title: String? = nil) {
        self.description = description
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        description = try c.decodeIfPresent(String.self, forKey: "description")
        title = try c.decodeIfPresent(String.self, forKey: "title")
    }
}

/// Порядок плейлистов в медиатеке и боковой панели. Закреплённые — всегда первыми.
enum PlaylistSort: String, Codable, Hashable, Sendable, CaseIterable {
    case recent = "recent"
    case title = "title"
    case custom = "custom"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct PlaylistSummary: Codable, Hashable, Sendable, Identifiable {
    /// Кем плейлист приходится смотрящему: свой, участник совместного, плейлист друга.
    var access: PlaylistAccess?
    /// Совместный: участники добавляют и переставляют треки.
    var collaborative: Bool?
    /// Обложки первых альбомов плейлиста (до четырёх) — для мозаики.
    var covers: [ImageSet]
    var createdAt: String
    var description: String
    var durationMs: Int
    /// Папка, в которой лежит плейлист; `null` — вне папок.
    var folderId: String?
    /// Друзья видят плейлист на странице владельца.
    var friendsCanSee: Bool?
    /// Кто собрал плейлист вида `mix`: `daily_mix`, `discover_weekly`, `on_repeat`, `repeat_rewind`, `rewind`…
    var generator: String?
    var id: String
    var image: ImageSet?
    var kind: PlaylistKind
    /// Участники совместного (без владельца).
    var members: [PersonRef]?
    var owner: PersonRef?
    var pinned: Bool
    /// Когда плейлист в последний раз играл — для порядка «Недавние».
    var playedAt: String?
    /// Место в «Своём порядке» (дробное, по возрастанию): вне папок — общая шкала с папками.
    var position: Double?
    var title: String
    var tracksCount: Int
    var updatedAt: String

    init(access: PlaylistAccess? = nil, collaborative: Bool? = nil, covers: [ImageSet] = [], createdAt: String = "", description: String = "", durationMs: Int = 0, folderId: String? = nil, friendsCanSee: Bool? = nil, generator: String? = nil, id: String = "", image: ImageSet? = nil, kind: PlaylistKind = .unknown, members: [PersonRef]? = nil, owner: PersonRef? = nil, pinned: Bool = false, playedAt: String? = nil, position: Double? = nil, title: String = "", tracksCount: Int = 0, updatedAt: String = "") {
        self.access = access
        self.collaborative = collaborative
        self.covers = covers
        self.createdAt = createdAt
        self.description = description
        self.durationMs = durationMs
        self.folderId = folderId
        self.friendsCanSee = friendsCanSee
        self.generator = generator
        self.id = id
        self.image = image
        self.kind = kind
        self.members = members
        self.owner = owner
        self.pinned = pinned
        self.playedAt = playedAt
        self.position = position
        self.title = title
        self.tracksCount = tracksCount
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        access = try c.decodeIfPresent(PlaylistAccess.self, forKey: "access")
        collaborative = try c.decodeIfPresent(Bool.self, forKey: "collaborative")
        covers = try c.decodeIfPresent([ImageSet].self, forKey: "covers") ?? []
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        description = try c.decodeIfPresent(String.self, forKey: "description") ?? ""
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        folderId = try c.decodeIfPresent(String.self, forKey: "folderId")
        friendsCanSee = try c.decodeIfPresent(Bool.self, forKey: "friendsCanSee")
        generator = try c.decodeIfPresent(String.self, forKey: "generator")
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        kind = try c.decodeIfPresent(PlaylistKind.self, forKey: "kind") ?? .unknown
        members = try c.decodeIfPresent([PersonRef].self, forKey: "members")
        owner = try c.decodeIfPresent(PersonRef.self, forKey: "owner")
        pinned = try c.decodeIfPresent(Bool.self, forKey: "pinned") ?? false
        playedAt = try c.decodeIfPresent(String.self, forKey: "playedAt")
        position = try c.decodeIfPresent(Double.self, forKey: "position")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        tracksCount = try c.decodeIfPresent(Int.self, forKey: "tracksCount") ?? 0
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

/// Открыть или скрыть плейлист от друзей.
struct PlaylistVisibility: Codable, Hashable, Sendable {
    var friendsCanSee: Bool

    init(friendsCanSee: Bool = false) {
        self.friendsCanSee = friendsCanSee
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        friendsCanSee = try c.decodeIfPresent(Bool.self, forKey: "friendsCanSee") ?? false
    }
}

struct Pong: Codable, Hashable, Sendable, Identifiable {
    var id: String?

    init(id: String? = nil) {
        self.id = id
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decodeIfPresent(String.self, forKey: "id")
    }
}

/// Ответ «Сохранить заранее».
struct PresaveResult: Codable, Hashable, Sendable {
    /// Релиз уже вышел — альбом сразу сохранён в медиатеку (предсохранения нет).
    var savedNow: Bool

    init(savedNow: Bool = false) {
        self.savedNow = savedNow
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        savedNow = try c.decodeIfPresent(Bool.self, forKey: "savedNow") ?? false
    }
}

/// Приватность прослушиваний.
struct Privacy: Codable, Hashable, Sendable {
    /// Приватная сессия идёт: друзья не видят, что играет, а сыгранное в ней не попадает в
    /// «последнее» и в топ на странице друга.
    var privateSession: Bool
    /// Когда сессия закончится сама; `null` — до выключения (или сессии нет).
    var privateUntil: String?
    /// «Показывать друзьям, что я слушаю».
    var shareListening: Bool

    init(privateSession: Bool = false, privateUntil: String? = nil, shareListening: Bool = false) {
        self.privateSession = privateSession
        self.privateUntil = privateUntil
        self.shareListening = shareListening
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        privateSession = try c.decodeIfPresent(Bool.self, forKey: "privateSession") ?? false
        privateUntil = try c.decodeIfPresent(String.self, forKey: "privateUntil")
        shareListening = try c.decodeIfPresent(Bool.self, forKey: "shareListening") ?? false
    }
}

struct PrivacyPatch: Codable, Hashable, Sendable {
    var privateSession: PrivateSessionMode?
    var shareListening: Bool?

    init(privateSession: PrivateSessionMode? = nil, shareListening: Bool? = nil) {
        self.privateSession = privateSession
        self.shareListening = shareListening
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        privateSession = try c.decodeIfPresent(PrivateSessionMode.self, forKey: "privateSession")
        shareListening = try c.decodeIfPresent(Bool.self, forKey: "shareListening")
    }
}

/// Приватная сессия: на 6 часов или до выключения.
enum PrivateSessionMode: String, Codable, Hashable, Sendable, CaseIterable {
    case off = "off"
    case hours6 = "hours6"
    case untilOff = "until_off"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Кто прочтёт сообщение.
enum ProblemReaders: String, Codable, Hashable, Sendable, CaseIterable {
    case server = "server"
    case developers = "developers"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Шаг перед проблемой.
struct ProblemStep: Codable, Hashable, Sendable {
    /// Сколько секунд назад.
    var ago: Int
    var kind: ProblemStepKind
    /// Вид экрана (`player`) или отказ сервера (`GET /api/albums/42 502`; `0` — нет связи). Номера и
    /// названия из адреса сервер убирает.
    var what: String

    init(ago: Int = 0, kind: ProblemStepKind = .unknown, what: String = "") {
        self.ago = ago
        self.kind = kind
        self.what = what
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        ago = try c.decodeIfPresent(Int.self, forKey: "ago") ?? 0
        kind = try c.decodeIfPresent(ProblemStepKind.self, forKey: "kind") ?? .unknown
        what = try c.decodeIfPresent(String.self, forKey: "what") ?? ""
    }
}

enum ProblemStepKind: String, Codable, Hashable, Sendable, CaseIterable {
    case screen = "screen"
    case api = "api"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Канал доставки push.
enum PushChannel: String, Codable, Hashable, Sendable, CaseIterable {
    case apns = "apns"
    case webpush = "webpush"
    case fcm = "fcm"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Устройство, подписанное на push.
struct PushDevice: Codable, Hashable, Sendable, Identifiable {
    var channel: PushChannel
    var createdAt: String
    /// Подписка этой сессии (этого браузера или приложения).
    var current: Bool
    var id: String
    var lastSentAt: String?
    var name: String

    init(channel: PushChannel = .unknown, createdAt: String = "", current: Bool = false, id: String = "", lastSentAt: String? = nil, name: String = "") {
        self.channel = channel
        self.createdAt = createdAt
        self.current = current
        self.id = id
        self.lastSentAt = lastSentAt
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        channel = try c.decodeIfPresent(PushChannel.self, forKey: "channel") ?? .unknown
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        current = try c.decodeIfPresent(Bool.self, forKey: "current") ?? false
        id = try c.decode(String.self, forKey: "id")
        lastSentAt = try c.decodeIfPresent(String.self, forKey: "lastSentAt")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
    }
}

/// Какие каналы push есть на сервере и какие устройства человека подписаны.
struct PushInfo: Codable, Hashable, Sendable {
    /// APNs настроен: приложению на iPhone и iPad есть смысл просить разрешение.
    var apns: Bool
    var devices: [PushDevice]
    var fcm: Bool
    /// Открытый ключ VAPID (base64url) для `pushManager.subscribe`; `null` — Web Push на сервере выключен.
    var webPushKey: String?

    init(apns: Bool = false, devices: [PushDevice] = [], fcm: Bool = false, webPushKey: String? = nil) {
        self.apns = apns
        self.devices = devices
        self.fcm = fcm
        self.webPushKey = webPushKey
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        apns = try c.decodeIfPresent(Bool.self, forKey: "apns") ?? false
        devices = try c.decodeIfPresent([PushDevice].self, forKey: "devices") ?? []
        fcm = try c.decodeIfPresent(Bool.self, forKey: "fcm") ?? false
        webPushKey = try c.decodeIfPresent(String.self, forKey: "webPushKey")
    }
}

struct PushRegistered: Codable, Hashable, Sendable, Identifiable {
    var id: String

    init(id: String = "") {
        self.id = id
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
    }
}

/// Подписать это устройство на push. Повтор с тем же токеном обновляет подписку (токен APNs стоит
/// присылать при каждом запуске приложения).
struct PushRegistration: Codable, Hashable, Sendable {
    var channel: PushChannel
    var environment: ApnsEnvironment?
    /// Как назвать устройство в списке («iPhone», «Chrome»). По умолчанию — по сессии.
    var name: String?
    var subscription: WebPushSubscription?
    /// APNs и FCM: токен устройства (у APNs — hex).
    var token: String?
    /// Часовой пояс устройства (минуты к UTC) — для тихих часов.
    var utcOffsetMin: Int?

    init(channel: PushChannel = .unknown, environment: ApnsEnvironment? = nil, name: String? = nil, subscription: WebPushSubscription? = nil, token: String? = nil, utcOffsetMin: Int? = nil) {
        self.channel = channel
        self.environment = environment
        self.name = name
        self.subscription = subscription
        self.token = token
        self.utcOffsetMin = utcOffsetMin
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        channel = try c.decodeIfPresent(PushChannel.self, forKey: "channel") ?? .unknown
        environment = try c.decodeIfPresent(ApnsEnvironment.self, forKey: "environment")
        name = try c.decodeIfPresent(String.self, forKey: "name")
        subscription = try c.decodeIfPresent(WebPushSubscription.self, forKey: "subscription")
        token = try c.decodeIfPresent(String.self, forKey: "token")
        utcOffsetMin = try c.decodeIfPresent(Int.self, forKey: "utcOffsetMin")
    }
}

/// Ответ на пробное уведомление.
struct PushTest: Codable, Hashable, Sendable {
    /// На сколько устройств ушёл push.
    var devices: Int

    init(devices: Int = 0) {
        self.devices = devices
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        devices = try c.decodeIfPresent(Int.self, forKey: "devices") ?? 0
    }
}

/// Отписать устройство: токен APNs/FCM или адрес подписки браузера.
struct PushUnregister: Codable, Hashable, Sendable {
    var endpoint: String?
    var token: String?

    init(endpoint: String? = nil, token: String? = nil) {
        self.endpoint = endpoint
        self.token = token
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        endpoint = try c.decodeIfPresent(String.self, forKey: "endpoint")
        token = try c.decodeIfPresent(String.self, forKey: "token")
    }
}

/// Элемент очереди: `uid` — id элемента у активного устройства (команды ссылаются на него).
struct QueueItem: Codable, Hashable, Sendable {
    /// «Почему этот трек» у волны.
    var reason: String?
    var source: QueueSource
    var track: Track
    var uid: String

    init(reason: String? = nil, source: QueueSource = .unknown, track: Track, uid: String = "") {
        self.reason = reason
        self.source = source
        self.track = track
        self.uid = uid
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        reason = try c.decodeIfPresent(String.self, forKey: "reason")
        source = try c.decodeIfPresent(QueueSource.self, forKey: "source") ?? .unknown
        track = try c.decode(Track.self, forKey: "track")
        uid = try c.decodeIfPresent(String.self, forKey: "uid") ?? ""
    }
}

/// Откуда элемент очереди.
enum QueueSource: String, Codable, Hashable, Sendable, CaseIterable {
    case manual = "manual"
    case context = "context"
    case wave = "wave"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Тихие часы: в это время push не приходят — они ждут утра (центр уведомлений и окно приложения
/// получают их сразу). Время — минуты от полуночи по часовому поясу человека; `from > to` — через полночь.
struct QuietHours: Codable, Hashable, Sendable {
    var enabled: Bool
    /// 0…1439, например 1380 — 23:00.
    var from: Int
    /// 0…1439, например 480 — 08:00.
    var to: Int

    init(enabled: Bool = false, from: Int = 0, to: Int = 0) {
        self.enabled = enabled
        self.from = from
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        enabled = try c.decodeIfPresent(Bool.self, forKey: "enabled") ?? false
        from = try c.decodeIfPresent(Int.self, forKey: "from") ?? 0
        to = try c.decodeIfPresent(Int.self, forKey: "to") ?? 0
    }
}

/// Подпись под названием трека: вид для иконки и готовый текст по-русски.
struct Reason: Codable, Hashable, Sendable {
    var kind: ReasonKind
    var text: String

    init(kind: ReasonKind = .unknown, text: String = "") {
        self.kind = kind
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(ReasonKind.self, forKey: "kind") ?? .unknown
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

/// Почему трек здесь.
enum ReasonKind: String, Codable, Hashable, Sendable, CaseIterable {
    case similar = "similar"
    case session = "session"
    case seed = "seed"
    case query = "query"
    case newToYou = "new_to_you"
    case forgotten = "forgotten"
    case favorite = "favorite"
    case often = "often"
    case newRelease = "new_release"
    case popular = "popular"
    case rare = "rare"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Распознанная песня из истории.
struct Recognition: Codable, Hashable, Sendable, Identifiable {
    var artist: String
    var artworkUrl: String?
    var id: String
    var isrc: String?
    var recognizedAt: String
    /// Как прислал Shazam.
    var title: String
    var track: Track?

    init(artist: String = "", artworkUrl: String? = nil, id: String = "", isrc: String? = nil, recognizedAt: String = "", title: String = "", track: Track? = nil) {
        self.artist = artist
        self.artworkUrl = artworkUrl
        self.id = id
        self.isrc = isrc
        self.recognizedAt = recognizedAt
        self.title = title
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decodeIfPresent(String.self, forKey: "artist") ?? ""
        artworkUrl = try c.decodeIfPresent(String.self, forKey: "artworkUrl")
        id = try c.decode(String.self, forKey: "id")
        isrc = try c.decodeIfPresent(String.self, forKey: "isrc")
        recognizedAt = try c.decodeIfPresent(String.self, forKey: "recognizedAt") ?? ""
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        track = try c.decodeIfPresent(Track.self, forKey: "track")
    }
}

struct RecognitionPage: Codable, Hashable, Sendable {
    var items: [Recognition]
    var nextCursor: String?

    init(items: [Recognition] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([Recognition].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

/// Что узнал Shazam.
struct RecognizeRequest: Codable, Hashable, Sendable {
    var appleMusicId: String?
    /// Артист (до 300 символов).
    var artist: String
    /// Обложка от Shazam, только `https://`.
    var artworkUrl: String?
    /// ISRC записи: по нему трек находится точнее всего.
    var isrc: String?
    var shazamId: String?
    /// Название (до 300 символов).
    var title: String

    init(appleMusicId: String? = nil, artist: String = "", artworkUrl: String? = nil, isrc: String? = nil, shazamId: String? = nil, title: String = "") {
        self.appleMusicId = appleMusicId
        self.artist = artist
        self.artworkUrl = artworkUrl
        self.isrc = isrc
        self.shazamId = shazamId
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appleMusicId = try c.decodeIfPresent(String.self, forKey: "appleMusicId")
        artist = try c.decodeIfPresent(String.self, forKey: "artist") ?? ""
        artworkUrl = try c.decodeIfPresent(String.self, forKey: "artworkUrl")
        isrc = try c.decodeIfPresent(String.self, forKey: "isrc")
        shazamId = try c.decodeIfPresent(String.self, forKey: "shazamId")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Тип релиза у Deezer.
enum RecordType: String, Codable, Hashable, Sendable, CaseIterable {
    case album = "album"
    case ep = "ep"
    case single = "single"
    case compile = "compile"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct RejectedEvent: Codable, Hashable, Sendable {
    var clientEventId: String
    /// Машинная причина: `unknown_track`, `unknown_artist`, `invalid`.
    var reason: String

    init(clientEventId: String = "", reason: String = "") {
        self.clientEventId = clientEventId
        self.reason = reason
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        clientEventId = try c.decodeIfPresent(String.self, forKey: "clientEventId") ?? ""
        reason = try c.decodeIfPresent(String.self, forKey: "reason") ?? ""
    }
}

/// Кем человек приходится тому, кто спрашивает.
enum Relation: String, Codable, Hashable, Sendable, CaseIterable {
    case me = "me"
    case none = "none"
    case friend = "friend"
    case outgoing = "outgoing"
    case incoming = "incoming"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Загрузчик бросает задание (приложение закрывают посреди скачивания): задание сразу возвращается
/// в очередь, попытка не тратится.
struct ReleaseRequest: Codable, Hashable, Sendable {
    /// Почему: `quit`, `pause`, `control` — для журнала задачи.
    var reason: String?
    var workerId: String?

    init(reason: String? = nil, workerId: String? = nil) {
        self.reason = reason
        self.workerId = workerId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        reason = try c.decodeIfPresent(String.self, forKey: "reason")
        workerId = try c.decodeIfPresent(String.self, forKey: "workerId")
    }
}

struct ReleaseUpload: Codable, Hashable, Sendable {
    var expiresAt: String
    /// Ключ файла в хранилище
    var key: String
    /// Подписанная ссылка: `PUT` с телом файла
    var url: String

    init(expiresAt: String = "", key: String = "", url: String = "") {
        self.expiresAt = expiresAt
        self.key = key
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        key = try c.decodeIfPresent(String.self, forKey: "key") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

struct ReleaseUploadRequest: Codable, Hashable, Sendable {
    /// `aarch64`, `x86_64`, `i686`, `armv7`; у `streamdeck` — только `universal`
    var arch: String
    /// Имя файла обновления, например `DalyWave.app.tar.gz` или `DalyWave_0.2.0_x64-setup.exe`
    var fileName: String
    /// `darwin`, `windows`, `linux`; `streamdeck` — плагин Stream Deck
    var target: String
    /// SemVer, например `0.2.0`
    var version: String

    init(arch: String = "", fileName: String = "", target: String = "", version: String = "") {
        self.arch = arch
        self.fileName = fileName
        self.target = target
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        arch = try c.decodeIfPresent(String.self, forKey: "arch") ?? ""
        fileName = try c.decodeIfPresent(String.self, forKey: "fileName") ?? ""
        target = try c.decodeIfPresent(String.self, forKey: "target") ?? ""
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

/// Дискография по типам релизов, новые первыми.
struct Releases: Codable, Hashable, Sendable {
    var albums: [AlbumSummary]
    var compilations: [AlbumSummary]
    var eps: [AlbumSummary]
    var singles: [AlbumSummary]

    init(albums: [AlbumSummary] = [], compilations: [AlbumSummary] = [], eps: [AlbumSummary] = [], singles: [AlbumSummary] = []) {
        self.albums = albums
        self.compilations = compilations
        self.eps = eps
        self.singles = singles
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent([AlbumSummary].self, forKey: "albums") ?? []
        compilations = try c.decodeIfPresent([AlbumSummary].self, forKey: "compilations") ?? []
        eps = try c.decodeIfPresent([AlbumSummary].self, forKey: "eps") ?? []
        singles = try c.decodeIfPresent([AlbumSummary].self, forKey: "singles") ?? []
    }
}

/// Команда пульта. Поле `action`, параметры — рядом с ним.
enum RemoteCommand: Codable, Hashable, Sendable {
    case play
    case pause
    case toggle
    case next
    case previous
    case seek(RemoteSeek)
    case setVolume(RemoteVolume)
    case setMuted(RemoteMuted)
    case setTransition(RemoteTransition)
    case setShuffle(RemoteShuffle)
    case setRepeat(RemoteRepeat)
    /// «Не нравится» текущему треку — и следующий.
    case dislike
    case notNow
    case moreLikeThis
    case playTracks(RemotePlayTracks)
    case startWave(RemoteWave)
    /// Новые настройки идущей волны.
    case setWave(RemoteWave)
    case jumpTo(RemoteQueueItem)
    case remove(RemoteQueueItem)
    case playNext(RemoteTrack)
    case enqueue(RemoteTrack)
    case clearManual
    /// Перестановка в «добавлено вручную».
    case moveManual(RemoteMove)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "action")
        switch tag {
        case "play": self = .play
        case "pause": self = .pause
        case "toggle": self = .toggle
        case "next": self = .next
        case "previous": self = .previous
        case "seek": self = .seek(try RemoteSeek(from: decoder))
        case "setVolume": self = .setVolume(try RemoteVolume(from: decoder))
        case "setMuted": self = .setMuted(try RemoteMuted(from: decoder))
        case "setTransition": self = .setTransition(try RemoteTransition(from: decoder))
        case "setShuffle": self = .setShuffle(try RemoteShuffle(from: decoder))
        case "setRepeat": self = .setRepeat(try RemoteRepeat(from: decoder))
        case "dislike": self = .dislike
        case "notNow": self = .notNow
        case "moreLikeThis": self = .moreLikeThis
        case "playTracks": self = .playTracks(try RemotePlayTracks(from: decoder))
        case "startWave": self = .startWave(try RemoteWave(from: decoder))
        case "setWave": self = .setWave(try RemoteWave(from: decoder))
        case "jumpTo": self = .jumpTo(try RemoteQueueItem(from: decoder))
        case "remove": self = .remove(try RemoteQueueItem(from: decoder))
        case "playNext": self = .playNext(try RemoteTrack(from: decoder))
        case "enqueue": self = .enqueue(try RemoteTrack(from: decoder))
        case "clearManual": self = .clearManual
        case "moveManual": self = .moveManual(try RemoteMove(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .play:
            try c.encode("play", forKey: "action")
        case .pause:
            try c.encode("pause", forKey: "action")
        case .toggle:
            try c.encode("toggle", forKey: "action")
        case .next:
            try c.encode("next", forKey: "action")
        case .previous:
            try c.encode("previous", forKey: "action")
        case .seek(let v):
            try c.encode("seek", forKey: "action")
            try v.encode(to: encoder)
        case .setVolume(let v):
            try c.encode("setVolume", forKey: "action")
            try v.encode(to: encoder)
        case .setMuted(let v):
            try c.encode("setMuted", forKey: "action")
            try v.encode(to: encoder)
        case .setTransition(let v):
            try c.encode("setTransition", forKey: "action")
            try v.encode(to: encoder)
        case .setShuffle(let v):
            try c.encode("setShuffle", forKey: "action")
            try v.encode(to: encoder)
        case .setRepeat(let v):
            try c.encode("setRepeat", forKey: "action")
            try v.encode(to: encoder)
        case .dislike:
            try c.encode("dislike", forKey: "action")
        case .notNow:
            try c.encode("notNow", forKey: "action")
        case .moreLikeThis:
            try c.encode("moreLikeThis", forKey: "action")
        case .playTracks(let v):
            try c.encode("playTracks", forKey: "action")
            try v.encode(to: encoder)
        case .startWave(let v):
            try c.encode("startWave", forKey: "action")
            try v.encode(to: encoder)
        case .setWave(let v):
            try c.encode("setWave", forKey: "action")
            try v.encode(to: encoder)
        case .jumpTo(let v):
            try c.encode("jumpTo", forKey: "action")
            try v.encode(to: encoder)
        case .remove(let v):
            try c.encode("remove", forKey: "action")
            try v.encode(to: encoder)
        case .playNext(let v):
            try c.encode("playNext", forKey: "action")
            try v.encode(to: encoder)
        case .enqueue(let v):
            try c.encode("enqueue", forKey: "action")
            try v.encode(to: encoder)
        case .clearManual:
            try c.encode("clearManual", forKey: "action")
        case .moveManual(let v):
            try c.encode("moveManual", forKey: "action")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "action")
        }
    }
}

struct RemoteMove: Codable, Hashable, Sendable {
    var from: Int
    var to: Int

    init(from: Int = 0, to: Int = 0) {
        self.from = from
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        from = try c.decodeIfPresent(Int.self, forKey: "from") ?? 0
        to = try c.decodeIfPresent(Int.self, forKey: "to") ?? 0
    }
}

struct RemoteMuted: Codable, Hashable, Sendable {
    var muted: Bool

    init(muted: Bool = false) {
        self.muted = muted
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        muted = try c.decodeIfPresent(Bool.self, forKey: "muted") ?? false
    }
}

/// Играть список на устройстве: треки — по id (устройство загрузит их само).
struct RemotePlayTracks: Codable, Hashable, Sendable {
    var context: PlayContext
    var index: Int?
    var shuffle: Bool?
    var trackIds: [String]

    init(context: PlayContext, index: Int? = nil, shuffle: Bool? = nil, trackIds: [String] = []) {
        self.context = context
        self.index = index
        self.shuffle = shuffle
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        context = try c.decode(PlayContext.self, forKey: "context")
        index = try c.decodeIfPresent(Int.self, forKey: "index")
        shuffle = try c.decodeIfPresent(Bool.self, forKey: "shuffle")
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

struct RemoteQueueItem: Codable, Hashable, Sendable {
    var uid: String

    init(uid: String = "") {
        self.uid = uid
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        uid = try c.decodeIfPresent(String.self, forKey: "uid") ?? ""
    }
}

struct RemoteRepeat: Codable, Hashable, Sendable {
    var mode: RepeatMode

    init(mode: RepeatMode = .unknown) {
        self.mode = mode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        mode = try c.decodeIfPresent(RepeatMode.self, forKey: "mode") ?? .unknown
    }
}

struct RemoteSeek: Codable, Hashable, Sendable {
    var positionMs: Int

    init(positionMs: Int = 0) {
        self.positionMs = positionMs
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        positionMs = try c.decodeIfPresent(Int.self, forKey: "positionMs") ?? 0
    }
}

struct RemoteShuffle: Codable, Hashable, Sendable {
    var shuffle: Bool

    init(shuffle: Bool = false) {
        self.shuffle = shuffle
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        shuffle = try c.decodeIfPresent(Bool.self, forKey: "shuffle") ?? false
    }
}

struct RemoteTrack: Codable, Hashable, Sendable {
    var track: Track

    init(track: Track) {
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        track = try c.decode(Track.self, forKey: "track")
    }
}

struct RemoteTransition: Codable, Hashable, Sendable {
    var mode: TransitionMode

    init(mode: TransitionMode = .unknown) {
        self.mode = mode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        mode = try c.decodeIfPresent(TransitionMode.self, forKey: "mode") ?? .unknown
    }
}

struct RemoteVolume: Codable, Hashable, Sendable {
    /// 0…1
    var volume: Double

    init(volume: Double = 0) {
        self.volume = volume
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        volume = try c.decodeIfPresent(Double.self, forKey: "volume") ?? 0
    }
}

struct RemoteWave: Codable, Hashable, Sendable {
    var settings: WaveSettings?

    init(settings: WaveSettings? = nil) {
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        settings = try c.decodeIfPresent(WaveSettings.self, forKey: "settings")
    }
}

/// Убрать несколько позиций разом (выбранные в списке).
struct RemovePlaylistItems: Codable, Hashable, Sendable {
    var itemIds: [String]

    init(itemIds: [String] = []) {
        self.itemIds = itemIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        itemIds = try c.decodeIfPresent([String].self, forKey: "itemIds") ?? []
    }
}

/// Повтор: выключен, вся очередь по кругу (альбом, плейлист) или один трек.
enum RepeatMode: String, Codable, Hashable, Sendable, CaseIterable {
    case off = "off"
    case all = "all"
    case one = "one"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Одноразовая ссылка сброса пароля: для кого она.
struct ResetInfo: Codable, Hashable, Sendable {
    var expiresAt: String
    var name: String
    /// `null` — логина ещё нет, его надо придумать.
    var username: String?

    init(expiresAt: String = "", name: String = "", username: String? = nil) {
        self.expiresAt = expiresAt
        self.name = name
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        username = try c.decodeIfPresent(String.self, forKey: "username")
    }
}

struct ResetPassword: Codable, Hashable, Sendable {
    var password: String
    /// Только если логина ещё нет.
    var username: String?

    init(password: String = "", username: String? = nil) {
        self.password = password
        self.username = username
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        password = try c.decodeIfPresent(String.self, forKey: "password") ?? ""
        username = try c.decodeIfPresent(String.self, forKey: "username")
    }
}

/// Ссылка или текст, в котором она есть (так приходит «Поделиться» из других приложений).
struct ResolveLinkRequest: Codable, Hashable, Sendable {
    var url: String

    init(url: String = "") {
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Найденное по ссылке: заполнено поле своего вида (`track`, `album`, `artist` или `playlistId`).
struct ResolvedLink: Codable, Hashable, Sendable {
    var album: AlbumSummary?
    var artist: ArtistSummary?
    var kind: ShareKind
    var playlistId: String?
    /// Текст, по которому искали в каталоге (для ссылок не на Deezer и не на DalyWave).
    var query: String?
    var source: LinkSource
    var track: Track?

    init(album: AlbumSummary? = nil, artist: ArtistSummary? = nil, kind: ShareKind = .unknown, playlistId: String? = nil, query: String? = nil, source: LinkSource = .unknown, track: Track? = nil) {
        self.album = album
        self.artist = artist
        self.kind = kind
        self.playlistId = playlistId
        self.query = query
        self.source = source
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decodeIfPresent(AlbumSummary.self, forKey: "album")
        artist = try c.decodeIfPresent(ArtistSummary.self, forKey: "artist")
        kind = try c.decodeIfPresent(ShareKind.self, forKey: "kind") ?? .unknown
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId")
        query = try c.decodeIfPresent(String.self, forKey: "query")
        source = try c.decodeIfPresent(LinkSource.self, forKey: "source") ?? .unknown
        track = try c.decodeIfPresent(Track.self, forKey: "track")
    }
}

struct Resync: Codable, Hashable, Sendable {
    /// Почему: `lagged` — клиент не успевал читать события.
    var reason: String

    init(reason: String = "") {
        self.reason = reason
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        reason = try c.decodeIfPresent(String.self, forKey: "reason") ?? ""
    }
}

/// `GET /api/rewind/{year}`.
struct Rewind: Codable, Hashable, Sendable {
    var artists: Int
    /// Год закончился: итоги окончательные. Иначе — «по сей день».
    var complete: Bool
    var computedAt: String
    /// Дней, когда что-то играло.
    var days: Int
    /// Дней в году на сегодня (для «N из M дней»).
    var daysInRange: Int
    var discoveries: [RewindDiscovery]
    var firstTrack: RewindFirst?
    var genres: [RewindGenre]
    /// Лайков за год.
    var likes: Int
    var minutes: Int
    /// Двенадцать месяцев по порядку.
    var months: [RewindMonth]
    var moods: [RewindMood]
    /// Артистов, которых до этого года не слушали.
    var newArtists: Int
    var personality: RewindPersonality
    /// Плейлист «Твои лучшие треки {год}», если уже сохранён.
    var playlistId: String?
    /// Прослушиваний (от 30 секунд или до конца).
    var plays: Int
    /// Сезон итогов: с 1 декабря и после конца года — карточка на главной.
    var season: Bool
    var streak: RewindStreak?
    var topAlbums: [RewindAlbum]
    var topArtists: [RewindArtist]
    var topDay: RewindDay?
    var topTracks: [RewindTrack]
    var trackOfYear: RewindTrackOfYear?
    var tracks: Int
    /// Сессий «Моей волны» и радио за год.
    var waveSessions: Int
    var year: Int

    init(artists: Int = 0, complete: Bool = false, computedAt: String = "", days: Int = 0, daysInRange: Int = 0, discoveries: [RewindDiscovery] = [], firstTrack: RewindFirst? = nil, genres: [RewindGenre] = [], likes: Int = 0, minutes: Int = 0, months: [RewindMonth] = [], moods: [RewindMood] = [], newArtists: Int = 0, personality: RewindPersonality, playlistId: String? = nil, plays: Int = 0, season: Bool = false, streak: RewindStreak? = nil, topAlbums: [RewindAlbum] = [], topArtists: [RewindArtist] = [], topDay: RewindDay? = nil, topTracks: [RewindTrack] = [], trackOfYear: RewindTrackOfYear? = nil, tracks: Int = 0, waveSessions: Int = 0, year: Int = 0) {
        self.artists = artists
        self.complete = complete
        self.computedAt = computedAt
        self.days = days
        self.daysInRange = daysInRange
        self.discoveries = discoveries
        self.firstTrack = firstTrack
        self.genres = genres
        self.likes = likes
        self.minutes = minutes
        self.months = months
        self.moods = moods
        self.newArtists = newArtists
        self.personality = personality
        self.playlistId = playlistId
        self.plays = plays
        self.season = season
        self.streak = streak
        self.topAlbums = topAlbums
        self.topArtists = topArtists
        self.topDay = topDay
        self.topTracks = topTracks
        self.trackOfYear = trackOfYear
        self.tracks = tracks
        self.waveSessions = waveSessions
        self.year = year
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent(Int.self, forKey: "artists") ?? 0
        complete = try c.decodeIfPresent(Bool.self, forKey: "complete") ?? false
        computedAt = try c.decodeIfPresent(String.self, forKey: "computedAt") ?? ""
        days = try c.decodeIfPresent(Int.self, forKey: "days") ?? 0
        daysInRange = try c.decodeIfPresent(Int.self, forKey: "daysInRange") ?? 0
        discoveries = try c.decodeIfPresent([RewindDiscovery].self, forKey: "discoveries") ?? []
        firstTrack = try c.decodeIfPresent(RewindFirst.self, forKey: "firstTrack")
        genres = try c.decodeIfPresent([RewindGenre].self, forKey: "genres") ?? []
        likes = try c.decodeIfPresent(Int.self, forKey: "likes") ?? 0
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        months = try c.decodeIfPresent([RewindMonth].self, forKey: "months") ?? []
        moods = try c.decodeIfPresent([RewindMood].self, forKey: "moods") ?? []
        newArtists = try c.decodeIfPresent(Int.self, forKey: "newArtists") ?? 0
        personality = try c.decode(RewindPersonality.self, forKey: "personality")
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId")
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        season = try c.decodeIfPresent(Bool.self, forKey: "season") ?? false
        streak = try c.decodeIfPresent(RewindStreak.self, forKey: "streak")
        topAlbums = try c.decodeIfPresent([RewindAlbum].self, forKey: "topAlbums") ?? []
        topArtists = try c.decodeIfPresent([RewindArtist].self, forKey: "topArtists") ?? []
        topDay = try c.decodeIfPresent(RewindDay.self, forKey: "topDay")
        topTracks = try c.decodeIfPresent([RewindTrack].self, forKey: "topTracks") ?? []
        trackOfYear = try c.decodeIfPresent(RewindTrackOfYear.self, forKey: "trackOfYear")
        tracks = try c.decodeIfPresent(Int.self, forKey: "tracks") ?? 0
        waveSessions = try c.decodeIfPresent(Int.self, forKey: "waveSessions") ?? 0
        year = try c.decodeIfPresent(Int.self, forKey: "year") ?? 0
    }
}

struct RewindAlbum: Codable, Hashable, Sendable {
    var album: AlbumSummary
    var minutes: Int
    var plays: Int

    init(album: AlbumSummary, minutes: Int = 0, plays: Int = 0) {
        self.album = album
        self.minutes = minutes
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decode(AlbumSummary.self, forKey: "album")
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

struct RewindArtist: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    var minutes: Int
    var plays: Int

    init(artist: ArtistSummary, minutes: Int = 0, plays: Int = 0) {
        self.artist = artist
        self.minutes = minutes
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

/// Звук слайда историй: что играет и с какого места.
struct RewindCue: Codable, Hashable, Sendable {
    /// Слайд: `intro`, `minutes`, `days`, `first`, `tracks`, `toy`, `artists`, `albums`, `sound`,
    /// `discoveries`, `personality`, `summary`. Слайда нет в списке — играет прежний трек.
    var slide: String
    /// Откуда место: `analysis` — по кривой энергии полного анализа, `estimate` — 30 % трека.
    var startFrom: String
    /// С какого места играть: припев или самая энергичная часть.
    var startMs: Int
    var track: Track

    init(slide: String = "", startFrom: String = "", startMs: Int = 0, track: Track) {
        self.slide = slide
        self.startFrom = startFrom
        self.startMs = startMs
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        slide = try c.decodeIfPresent(String.self, forKey: "slide") ?? ""
        startFrom = try c.decodeIfPresent(String.self, forKey: "startFrom") ?? ""
        startMs = try c.decodeIfPresent(Int.self, forKey: "startMs") ?? 0
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// День, когда слушали больше всего.
struct RewindDay: Codable, Hashable, Sendable {
    /// Дата по времени слушателя.
    var date: String
    var minutes: Int
    var plays: Int
    var track: Track?
    /// Сколько раз он играл в тот день.
    var trackPlays: Int

    init(date: String = "", minutes: Int = 0, plays: Int = 0, track: Track? = nil, trackPlays: Int = 0) {
        self.date = date
        self.minutes = minutes
        self.plays = plays
        self.track = track
        self.trackPlays = trackPlays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        date = try c.decodeIfPresent(String.self, forKey: "date") ?? ""
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        track = try c.decodeIfPresent(Track.self, forKey: "track")
        trackPlays = try c.decodeIfPresent(Int.self, forKey: "trackPlays") ?? 0
    }
}

/// Открытие года: артист, которого впервые услышали в этом году, и он стал любимым.
struct RewindDiscovery: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    /// Первое прослушивание (дата по времени слушателя).
    var firstHeard: String
    /// Лайкнутых треков артиста.
    var likes: Int
    var plays: Int

    init(artist: ArtistSummary, firstHeard: String = "", likes: Int = 0, plays: Int = 0) {
        self.artist = artist
        self.firstHeard = firstHeard
        self.likes = likes
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        firstHeard = try c.decodeIfPresent(String.self, forKey: "firstHeard") ?? ""
        likes = try c.decodeIfPresent(Int.self, forKey: "likes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

struct RewindFirst: Codable, Hashable, Sendable {
    var at: String
    var track: Track

    init(at: String = "", track: Track) {
        self.at = at
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        at = try c.decodeIfPresent(String.self, forKey: "at") ?? ""
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Жанр года: стиль Discogs из анализа звука (по-русски), а без анализа — жанр Deezer.
struct RewindGenre: Codable, Hashable, Sendable, Identifiable {
    /// Как есть: «Hip Hop---Trap» или «Rap/Hip Hop».
    var id: String
    /// «Трэп».
    var name: String
    /// Доля времени прослушивания, 0..1.
    var share: Double

    init(id: String = "", name: String = "", share: Double = 0) {
        self.id = id
        self.name = name
        self.share = share
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        share = try c.decodeIfPresent(Double.self, forKey: "share") ?? 0
    }
}

struct RewindMonth: Codable, Hashable, Sendable {
    var minutes: Int
    /// 1..12
    var month: Int

    init(minutes: Int = 0, month: Int = 0) {
        self.minutes = minutes
        self.month = month
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        month = try c.decodeIfPresent(Int.self, forKey: "month") ?? 0
    }
}

/// Настроение года по анализу звука: `happy`, `sad`, `aggressive`, `relaxed`, `party`.
struct RewindMood: Codable, Hashable, Sendable, Identifiable {
    var id: String
    /// Средняя вероятность по времени прослушивания, 0..1.
    var score: Double

    init(id: String = "", score: Double = 0) {
        self.id = id
        self.score = score
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        score = try c.decodeIfPresent(Double.self, forKey: "score") ?? 0
    }
}

/// `GET /api/rewind/{year}/more`: «Ещё послушать» — новое для слушателя, похожее на любимое за год.
struct RewindMore: Codable, Hashable, Sendable {
    var items: [Track]
    /// Плейлист «Ещё послушать {год}», если уже сохранён.
    var playlistId: String?

    init(items: [Track] = [], playlistId: String? = nil) {
        self.items = items
        self.playlistId = playlistId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([Track].self, forKey: "items") ?? []
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId")
    }
}

/// Характер слушателя: `night_owl` (ночной слушатель), `early_bird` (утро), `explorer` (много нового),
/// `loyal` (переслушивает любимое), `wave_rider` (слушает волну), `balanced` (всего понемногу).
struct RewindPersonality: Codable, Hashable, Sendable, Identifiable {
    /// Доля времени по часам суток (24 значения, 0 — с полуночи до часа), по времени слушателя.
    var hours: [Double]
    var id: String
    /// Доля времени утром (5–12).
    var morningShare: Double
    /// Доля времени ночью (23–5).
    var nightShare: Double
    /// Доля треков года, которые до этого года не играли.
    var noveltyShare: Double
    /// Час, когда слушали больше всего, 0..23.
    var peakHour: Int
    /// Время суток с наибольшей долей: `morning`, `day`, `evening`, `night`.
    var peakPart: String
    /// Доля прослушиваний-повторов: 1 − треков / прослушиваний.
    var repeatShare: Double
    /// Доля времени в «Моей волне» и радио.
    var waveShare: Double

    init(hours: [Double] = [], id: String = "", morningShare: Double = 0, nightShare: Double = 0, noveltyShare: Double = 0, peakHour: Int = 0, peakPart: String = "", repeatShare: Double = 0, waveShare: Double = 0) {
        self.hours = hours
        self.id = id
        self.morningShare = morningShare
        self.nightShare = nightShare
        self.noveltyShare = noveltyShare
        self.peakHour = peakHour
        self.peakPart = peakPart
        self.repeatShare = repeatShare
        self.waveShare = waveShare
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        hours = try c.decodeIfPresent([Double].self, forKey: "hours") ?? []
        id = try c.decode(String.self, forKey: "id")
        morningShare = try c.decodeIfPresent(Double.self, forKey: "morningShare") ?? 0
        nightShare = try c.decodeIfPresent(Double.self, forKey: "nightShare") ?? 0
        noveltyShare = try c.decodeIfPresent(Double.self, forKey: "noveltyShare") ?? 0
        peakHour = try c.decodeIfPresent(Int.self, forKey: "peakHour") ?? 0
        peakPart = try c.decodeIfPresent(String.self, forKey: "peakPart") ?? ""
        repeatShare = try c.decodeIfPresent(Double.self, forKey: "repeatShare") ?? 0
        waveShare = try c.decodeIfPresent(Double.self, forKey: "waveShare") ?? 0
    }
}

/// `GET /api/rewind/{year}/soundtrack`: музыка историй. Треки, которых ещё нет на сервере, ставятся
/// на скачивание вне очереди — к своему слайду они успевают.
struct RewindSoundtrack: Codable, Hashable, Sendable {
    /// По порядку слайдов.
    var cues: [RewindCue]
    var year: Int

    init(cues: [RewindCue] = [], year: Int = 0) {
        self.cues = cues
        self.year = year
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        cues = try c.decodeIfPresent([RewindCue].self, forKey: "cues") ?? []
        year = try c.decodeIfPresent(Int.self, forKey: "year") ?? 0
    }
}

struct RewindStreak: Codable, Hashable, Sendable {
    /// Дней подряд.
    var days: Int
    var from: String
    var to: String

    init(days: Int = 0, from: String = "", to: String = "") {
        self.days = days
        self.from = from
        self.to = to
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        days = try c.decodeIfPresent(Int.self, forKey: "days") ?? 0
        from = try c.decodeIfPresent(String.self, forKey: "from") ?? ""
        to = try c.decodeIfPresent(String.self, forKey: "to") ?? ""
    }
}

/// Стиль историй: `wave` — «Волна года», `spread` — «Разворот», `record` — «Пластинка».
enum RewindStyle: String, Codable, Hashable, Sendable, CaseIterable {
    case wave = "wave"
    case spread = "spread"
    case record = "record"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct RewindTrack: Codable, Hashable, Sendable {
    var minutes: Int
    /// Прослушиваний (от 30 секунд или до конца).
    var plays: Int
    var track: Track

    init(minutes: Int = 0, plays: Int = 0, track: Track) {
        self.minutes = minutes
        self.plays = plays
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Трек года: самый слушаемый, с историей — когда впервые и в каком месяце его было больше всего.
struct RewindTrackOfYear: Codable, Hashable, Sendable {
    /// Первое прослушивание в году.
    var firstPlayed: String
    var minutes: Int
    /// 1..12
    var peakMonth: Int
    var plays: Int
    var track: Track

    init(firstPlayed: String = "", minutes: Int = 0, peakMonth: Int = 0, plays: Int = 0, track: Track) {
        self.firstPlayed = firstPlayed
        self.minutes = minutes
        self.peakMonth = peakMonth
        self.plays = plays
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        firstPlayed = try c.decodeIfPresent(String.self, forKey: "firstPlayed") ?? ""
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        peakMonth = try c.decodeIfPresent(Int.self, forKey: "peakMonth") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
        track = try c.decode(Track.self, forKey: "track")
    }
}

struct RewindYear: Codable, Hashable, Sendable {
    var minutes: Int
    var year: Int

    init(minutes: Int = 0, year: Int = 0) {
        self.minutes = minutes
        self.year = year
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        year = try c.decodeIfPresent(Int.self, forKey: "year") ?? 0
    }
}

/// `GET /api/rewind`: годы, за которые есть прослушивания (новые первыми), и текущий год слушателя.
struct RewindYears: Codable, Hashable, Sendable {
    /// Год итогов: открытый событием, а у администратора при закрытом — текущий.
    var current: Int
    /// Итоги открыты: карточки и истории видны. Закрытые видит только администратор (предпросмотр).
    var open: Bool
    /// Когда итоги откроются сами (режим «Автоматически», пока закрыто) — для напоминания в приложении.
    var opensAt: String?
    /// Сезон итогов текущего года (с 1 декабря).
    var season: Bool
    /// Итоги года `current` уже посмотрены: карточка «Твои итоги готовы» больше не нужна.
    var seen: Bool
    /// Стиль историй этого слушателя.
    var style: RewindStyle
    var years: [RewindYear]

    init(current: Int = 0, open: Bool = false, opensAt: String? = nil, season: Bool = false, seen: Bool = false, style: RewindStyle = .unknown, years: [RewindYear] = []) {
        self.current = current
        self.open = open
        self.opensAt = opensAt
        self.season = season
        self.seen = seen
        self.style = style
        self.years = years
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        current = try c.decodeIfPresent(Int.self, forKey: "current") ?? 0
        open = try c.decodeIfPresent(Bool.self, forKey: "open") ?? false
        opensAt = try c.decodeIfPresent(String.self, forKey: "opensAt")
        season = try c.decodeIfPresent(Bool.self, forKey: "season") ?? false
        seen = try c.decodeIfPresent(Bool.self, forKey: "seen") ?? false
        style = try c.decodeIfPresent(RewindStyle.self, forKey: "style") ?? .unknown
        years = try c.decodeIfPresent([RewindYear].self, forKey: "years") ?? []
    }
}

/// Роль в DalyWave. Роли совмещаются; человек без ролей видит экран «ждём доступа».
enum Role: String, Codable, Hashable, Sendable, CaseIterable {
    case admin = "admin"
    case listener = "listener"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Сохранить предпросмотр обычным плейлистом.
struct SaveDescribed: Codable, Hashable, Sendable {
    var brief: DescribeBrief
    var description: String?
    var title: String
    var trackIds: [String]
    /// Раз в неделю менять прослушанное на новое в том же духе.
    var weekly: Bool?

    init(brief: DescribeBrief, description: String? = nil, title: String = "", trackIds: [String] = [], weekly: Bool? = nil) {
        self.brief = brief
        self.description = description
        self.title = title
        self.trackIds = trackIds
        self.weekly = weekly
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        brief = try c.decode(DescribeBrief.self, forKey: "brief")
        description = try c.decodeIfPresent(String.self, forKey: "description")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
        weekly = try c.decodeIfPresent(Bool.self, forKey: "weekly")
    }
}

/// `POST /api/rewind/{year}/more`: сохранить показанное плейлистом.
struct SaveRewindMore: Codable, Hashable, Sendable {
    /// Треки по порядку, до 100.
    var trackIds: [String]

    init(trackIds: [String] = []) {
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

struct SavedAlbum: Codable, Hashable, Sendable {
    var album: AlbumSummary
    var savedAt: String

    init(album: AlbumSummary, savedAt: String = "") {
        self.album = album
        self.savedAt = savedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decode(AlbumSummary.self, forKey: "album")
        savedAt = try c.decodeIfPresent(String.self, forKey: "savedAt") ?? ""
    }
}

struct SavedAlbumPage: Codable, Hashable, Sendable {
    var items: [SavedAlbum]
    var nextCursor: String?

    init(items: [SavedAlbum] = [], nextCursor: String? = nil) {
        self.items = items
        self.nextCursor = nextCursor
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([SavedAlbum].self, forKey: "items") ?? []
        nextCursor = try c.decodeIfPresent(String.self, forKey: "nextCursor")
    }
}

struct SearchResults: Codable, Hashable, Sendable {
    var albums: [AlbumSummary]
    var artists: [ArtistSummary]
    var scope: SearchScope
    /// «Возможно, вы искали …»: нашлось только похожее (опечатка), уверенного совпадения нет.
    var suggestion: String?
    var top: SearchTop?
    var tracks: [Track]

    init(albums: [AlbumSummary] = [], artists: [ArtistSummary] = [], scope: SearchScope = .unknown, suggestion: String? = nil, top: SearchTop? = nil, tracks: [Track] = []) {
        self.albums = albums
        self.artists = artists
        self.scope = scope
        self.suggestion = suggestion
        self.top = top
        self.tracks = tracks
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent([AlbumSummary].self, forKey: "albums") ?? []
        artists = try c.decodeIfPresent([ArtistSummary].self, forKey: "artists") ?? []
        scope = try c.decodeIfPresent(SearchScope.self, forKey: "scope") ?? .unknown
        suggestion = try c.decodeIfPresent(String.self, forKey: "suggestion")
        top = try c.decodeIfPresent(SearchTop.self, forKey: "top")
        tracks = try c.decodeIfPresent([Track].self, forKey: "tracks") ?? []
    }
}

enum SearchScope: String, Codable, Hashable, Sendable, CaseIterable {
    case catalog = "catalog"
    case library = "library"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct SearchTop: Codable, Hashable, Sendable, Identifiable {
    var id: String
    /// `artist` или `album` — из тех, что в ответе.
    var kind: DeezerKind

    init(id: String = "", kind: DeezerKind = .unknown) {
        self.id = id
        self.kind = kind
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(DeezerKind.self, forKey: "kind") ?? .unknown
    }
}

/// От чего радио.
enum SeedKind: String, Codable, Hashable, Sendable, CaseIterable {
    case track = "track"
    case artist = "artist"
    case album = "album"
    case playlist = "playlist"
    case text = "text"
    case year = "year"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Что умеет этот сервер: интерфейс прячет выключенное. Отвечает без входа — экрану входа тоже нужно.
struct ServerConfig: Codable, Hashable, Sendable {
    /// Всегда `dalywave`: по нему приложения узнают, что по адресу именно сервер DalyWave.
    var app: String
    /// Каталог Deezer: поиск по каталогу, чарты, новинки, похожие, страницы артистов целиком.
    var deezer: Bool
    /// Загрузчик: скачивание записей, «Спорные», загрузчик на Mac, подписки с докачкой.
    var downloader: Bool
    /// Своя музыка из папок на сервере подключена.
    var library: Bool
    /// Название сервера (`DALYWAVE_SERVER_NAME`, по умолчанию «DalyWave»).
    var name: String
    var storage: StorageKind
    var version: String

    init(app: String = "", deezer: Bool = false, downloader: Bool = false, library: Bool = false, name: String = "", storage: StorageKind = .unknown, version: String = "") {
        self.app = app
        self.deezer = deezer
        self.downloader = downloader
        self.library = library
        self.name = name
        self.storage = storage
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        app = try c.decodeIfPresent(String.self, forKey: "app") ?? ""
        deezer = try c.decodeIfPresent(Bool.self, forKey: "deezer") ?? false
        downloader = try c.decodeIfPresent(Bool.self, forKey: "downloader") ?? false
        library = try c.decodeIfPresent(Bool.self, forKey: "library") ?? false
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        storage = try c.decodeIfPresent(StorageKind.self, forKey: "storage") ?? .unknown
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

/// Сообщение сервера.
enum ServerEvent: Codable, Hashable, Sendable {
    /// Первое сообщение после подключения.
    case hello(Hello)
    /// Ответ на `ping` клиента.
    case pong(Pong)
    /// Сменился шаг скачивания записи (и, возможно, состояние её аудио).
    case acquisitionUpdated(AcquisitionUpdate)
    /// Задача очереди сменила состояние. Только администраторам.
    case jobUpdated(JobUpdate)
    /// Медиатека изменилась (возможно, с другого устройства): пора запросить `/api/sync`.
    case libraryChanged(LibraryChange)
    /// Часть событий потеряна: перечитать то, что на экране, и запросить `/api/sync`.
    case resync(Resync)
    /// Управление между устройствами: список устройств изменился.
    case connectDevices(ConnectDevices)
    /// Снимок состояния активного устройства.
    case connectState(ConnectState)
    /// Активным стало другое устройство; при переносе — с состоянием, которое надо продолжить.
    case connectActive(ConnectActive)
    /// Команда этому устройству от пульта.
    case connectCommand(ConnectCommand)
    /// Ответ устройства на команду этого пульта.
    case connectAck(ConnectAck)
    /// Подхват на другом устройстве: музыка перешла сюда (или отсюда) или предложение «Продолжить здесь?».
    case connectHandoff(ConnectHandoff)
    /// Где заиграет музыка, выбранная на этом пульте (ответ на `connect.command` с `pick`).
    case connectPlaced(ConnectPlaced)
    /// После двух одинаковых поправок сервер запомнил, где играть выбранное на устройстве.
    case connectLearned(ConnectLearned)
    /// «Слушать вместе»: участники, настройки или треки гостей изменились (хозяину и гостям).
    case jamChanged(JamChanged)
    /// «Слушать вместе»: что играет у хозяина — только гостям.
    case jamNow(JamNowEvent)
    /// «Слушать вместе»: ❤ от участника (хозяину и гостям).
    case jamReaction(JamReaction)
    /// Новое уведомление (или собранное из нескольких событий): тост и центр уведомлений.
    case notificationNew(AppNotification)
    /// Уведомления прочитаны (на этом или другом устройстве).
    case notificationRead(NotificationsRead)
    /// Друзья или запросы в друзья изменились (и приватность — на других устройствах).
    case friendsChanged(FriendsChange)
    /// Друг начал слушать другое или перестал.
    case friendsActivity(FriendActivityEvent)
    /// Режим вечеринки включён, выключен или сменились его настройки.
    case partyChanged(Party)
    /// У человека сменилось, что играет, или устройства на связи. Только администраторам.
    case adminPresence(AdminPresence)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "type")
        switch tag {
        case "hello": self = .hello(try Hello(from: decoder))
        case "pong": self = .pong(try Pong(from: decoder))
        case "acquisition.updated": self = .acquisitionUpdated(try AcquisitionUpdate(from: decoder))
        case "job.updated": self = .jobUpdated(try JobUpdate(from: decoder))
        case "library.changed": self = .libraryChanged(try LibraryChange(from: decoder))
        case "resync": self = .resync(try Resync(from: decoder))
        case "connect.devices": self = .connectDevices(try ConnectDevices(from: decoder))
        case "connect.state": self = .connectState(try ConnectState(from: decoder))
        case "connect.active": self = .connectActive(try ConnectActive(from: decoder))
        case "connect.command": self = .connectCommand(try ConnectCommand(from: decoder))
        case "connect.ack": self = .connectAck(try ConnectAck(from: decoder))
        case "connect.handoff": self = .connectHandoff(try ConnectHandoff(from: decoder))
        case "connect.placed": self = .connectPlaced(try ConnectPlaced(from: decoder))
        case "connect.learned": self = .connectLearned(try ConnectLearned(from: decoder))
        case "jam.changed": self = .jamChanged(try JamChanged(from: decoder))
        case "jam.now": self = .jamNow(try JamNowEvent(from: decoder))
        case "jam.reaction": self = .jamReaction(try JamReaction(from: decoder))
        case "notification.new": self = .notificationNew(try AppNotification(from: decoder))
        case "notification.read": self = .notificationRead(try NotificationsRead(from: decoder))
        case "friends.changed": self = .friendsChanged(try FriendsChange(from: decoder))
        case "friends.activity": self = .friendsActivity(try FriendActivityEvent(from: decoder))
        case "party.changed": self = .partyChanged(try Party(from: decoder))
        case "admin.presence": self = .adminPresence(try AdminPresence(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .hello(let v):
            try c.encode("hello", forKey: "type")
            try v.encode(to: encoder)
        case .pong(let v):
            try c.encode("pong", forKey: "type")
            try v.encode(to: encoder)
        case .acquisitionUpdated(let v):
            try c.encode("acquisition.updated", forKey: "type")
            try v.encode(to: encoder)
        case .jobUpdated(let v):
            try c.encode("job.updated", forKey: "type")
            try v.encode(to: encoder)
        case .libraryChanged(let v):
            try c.encode("library.changed", forKey: "type")
            try v.encode(to: encoder)
        case .resync(let v):
            try c.encode("resync", forKey: "type")
            try v.encode(to: encoder)
        case .connectDevices(let v):
            try c.encode("connect.devices", forKey: "type")
            try v.encode(to: encoder)
        case .connectState(let v):
            try c.encode("connect.state", forKey: "type")
            try v.encode(to: encoder)
        case .connectActive(let v):
            try c.encode("connect.active", forKey: "type")
            try v.encode(to: encoder)
        case .connectCommand(let v):
            try c.encode("connect.command", forKey: "type")
            try v.encode(to: encoder)
        case .connectAck(let v):
            try c.encode("connect.ack", forKey: "type")
            try v.encode(to: encoder)
        case .connectHandoff(let v):
            try c.encode("connect.handoff", forKey: "type")
            try v.encode(to: encoder)
        case .connectPlaced(let v):
            try c.encode("connect.placed", forKey: "type")
            try v.encode(to: encoder)
        case .connectLearned(let v):
            try c.encode("connect.learned", forKey: "type")
            try v.encode(to: encoder)
        case .jamChanged(let v):
            try c.encode("jam.changed", forKey: "type")
            try v.encode(to: encoder)
        case .jamNow(let v):
            try c.encode("jam.now", forKey: "type")
            try v.encode(to: encoder)
        case .jamReaction(let v):
            try c.encode("jam.reaction", forKey: "type")
            try v.encode(to: encoder)
        case .notificationNew(let v):
            try c.encode("notification.new", forKey: "type")
            try v.encode(to: encoder)
        case .notificationRead(let v):
            try c.encode("notification.read", forKey: "type")
            try v.encode(to: encoder)
        case .friendsChanged(let v):
            try c.encode("friends.changed", forKey: "type")
            try v.encode(to: encoder)
        case .friendsActivity(let v):
            try c.encode("friends.activity", forKey: "type")
            try v.encode(to: encoder)
        case .partyChanged(let v):
            try c.encode("party.changed", forKey: "type")
            try v.encode(to: encoder)
        case .adminPresence(let v):
            try c.encode("admin.presence", forKey: "type")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "type")
        }
    }
}

/// Сет применён: новый порядок и прежний — для «Отменить».
struct SetApplied: Codable, Hashable, Sendable {
    /// Порядок позиций до сборки: вернуть — `PUT /api/playlists/{id}/order`.
    var previousItemIds: [String]
    var set: SetPreview

    init(previousItemIds: [String] = [], set: SetPreview) {
        self.previousItemIds = previousItemIds
        self.set = set
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        previousItemIds = try c.decodeIfPresent([String].self, forKey: "previousItemIds") ?? []
        set = try c.decode(SetPreview.self, forKey: "set")
    }
}

/// «Собрать как сет»: как идёт энергия.
enum SetCurve: String, Codable, Hashable, Sendable, CaseIterable {
    case rise = "rise"
    case wave = "wave"
    case flat = "flat"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct SetEntry: Codable, Hashable, Sendable {
    /// Энергия трека 0…1 — для линии энергии сета.
    var energy: Double?
    var fit: SetFit?
    var itemId: String
    /// Поставлен по анализу; `false` — анализа нет, трек в конце в прежнем порядке.
    var placed: Bool
    var trackId: String

    init(energy: Double? = nil, fit: SetFit? = nil, itemId: String = "", placed: Bool = false, trackId: String = "") {
        self.energy = energy
        self.fit = fit
        self.itemId = itemId
        self.placed = placed
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        energy = try c.decodeIfPresent(Double.self, forKey: "energy")
        fit = try c.decodeIfPresent(SetFit.self, forKey: "fit")
        itemId = try c.decodeIfPresent(String.self, forKey: "itemId") ?? ""
        placed = try c.decodeIfPresent(Bool.self, forKey: "placed") ?? false
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Как трек переходит из предыдущего — мягкая подсказка в списке.
enum SetFit: String, Codable, Hashable, Sendable, CaseIterable {
    case inKey = "in_key"
    case smooth = "smooth"
    case lift = "lift"
    case calm = "calm"
    case `switch` = "switch"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Настройки сборки сета.
struct SetOptions: Codable, Hashable, Sendable {
    var curve: SetCurve?
    /// Позиция, с которой начать сет; без неё первый выбирается сам.
    var firstItemId: String?
    /// Не ставить подряд треки одного исполнителя.
    var spreadArtists: Bool?

    init(curve: SetCurve? = nil, firstItemId: String? = nil, spreadArtists: Bool? = nil) {
        self.curve = curve
        self.firstItemId = firstItemId
        self.spreadArtists = spreadArtists
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        curve = try c.decodeIfPresent(SetCurve.self, forKey: "curve")
        firstItemId = try c.decodeIfPresent(String.self, forKey: "firstItemId")
        spreadArtists = try c.decodeIfPresent(Bool.self, forKey: "spreadArtists")
    }
}

/// Порядок сета: новый порядок позиций и что изменится.
struct SetPreview: Codable, Hashable, Sendable {
    /// Новый порядок отличается от нынешнего.
    var changed: Bool
    var curve: SetCurve
    /// Все позиции плейлиста в новом порядке.
    var entries: [SetEntry]
    /// Плейлист собирается сам (микс): применить можно к своей копии.
    var readOnly: Bool
    var smoothAfter: Int
    /// Переходов, которые сводятся плавно: сейчас и в новом порядке.
    var smoothBefore: Int
    /// Треков без анализа (они в конце).
    var unplaced: Int

    init(changed: Bool = false, curve: SetCurve = .unknown, entries: [SetEntry] = [], readOnly: Bool = false, smoothAfter: Int = 0, smoothBefore: Int = 0, unplaced: Int = 0) {
        self.changed = changed
        self.curve = curve
        self.entries = entries
        self.readOnly = readOnly
        self.smoothAfter = smoothAfter
        self.smoothBefore = smoothBefore
        self.unplaced = unplaced
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        changed = try c.decodeIfPresent(Bool.self, forKey: "changed") ?? false
        curve = try c.decodeIfPresent(SetCurve.self, forKey: "curve") ?? .unknown
        entries = try c.decodeIfPresent([SetEntry].self, forKey: "entries") ?? []
        readOnly = try c.decodeIfPresent(Bool.self, forKey: "readOnly") ?? false
        smoothAfter = try c.decodeIfPresent(Int.self, forKey: "smoothAfter") ?? 0
        smoothBefore = try c.decodeIfPresent(Int.self, forKey: "smoothBefore") ?? 0
        unplaced = try c.decodeIfPresent(Int.self, forKey: "unplaced") ?? 0
    }
}

/// Карточка для ссылки: то же видят превью в мессенджерах и статус в Discord.
struct ShareCard: Codable, Hashable, Sendable, Identifiable {
    var id: String
    /// Публичный адрес обложки (у Deezer), который открывается без входа; `null` — обложки нет.
    var image: String?
    var kind: ShareKind
    /// Трек — исполнители через запятую, альбом — главный исполнитель, плейлист — описание,
    /// артист — пусто.
    var subtitle: String
    var title: String
    /// Ссылка на страницу в DalyWave.
    var url: String

    init(id: String = "", image: String? = nil, kind: ShareKind = .unknown, subtitle: String = "", title: String = "", url: String = "") {
        self.id = id
        self.image = image
        self.kind = kind
        self.subtitle = subtitle
        self.title = title
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(String.self, forKey: "image")
        kind = try c.decodeIfPresent(ShareKind.self, forKey: "kind") ?? .unknown
        subtitle = try c.decodeIfPresent(String.self, forKey: "subtitle") ?? ""
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

/// Что открывает ссылка `https://wave.daly.rest/{kind}/{id}`.
enum ShareKind: String, Codable, Hashable, Sendable, CaseIterable {
    case track = "track"
    case album = "album"
    case artist = "artist"
    case playlist = "playlist"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Общий список друзей у провайдера входа: один на все его приложения.
struct SharedFriends: Codable, Hashable, Sendable {
    var provider: OidcProvider?
    var state: SharedState

    init(provider: OidcProvider? = nil, state: SharedState = .unknown) {
        self.provider = provider
        self.state = state
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        provider = try c.decodeIfPresent(OidcProvider.self, forKey: "provider")
        state = try c.decodeIfPresent(SharedState.self, forKey: "state") ?? .unknown
    }
}

enum SharedState: String, Codable, Hashable, Sendable, CaseIterable {
    case on = "on"
    case login = "login"
    case down = "down"
    case off = "off"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct Shelf: Codable, Hashable, Sendable, Identifiable {
    /// Постоянный id полки: `continue`, `daily-mixes`, `new-releases`, `discover-weekly`, `recent-likes`,
    /// `forgotten-favorites`, `top-artists`, `release-radar`, `recently-added`.
    var id: String
    var items: [ShelfItem]
    var kind: ShelfKind
    /// Заголовок по-русски; английский интерфейс берёт свой по `id`.
    var title: String

    init(id: String = "", items: [ShelfItem] = [], kind: ShelfKind = .unknown, title: String = "") {
        self.id = id
        self.items = items
        self.kind = kind
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        items = try c.decodeIfPresent([ShelfItem].self, forKey: "items") ?? []
        kind = try c.decodeIfPresent(ShelfKind.self, forKey: "kind") ?? .unknown
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Элемент полки: поле `type` говорит, что внутри.
enum ShelfItem: Codable, Hashable, Sendable {
    case track(Track)
    case album(AlbumSummary)
    case artist(ArtistSummary)
    case playlist(PlaylistSummary)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "type")
        switch tag {
        case "track": self = .track(try Track(from: decoder))
        case "album": self = .album(try AlbumSummary(from: decoder))
        case "artist": self = .artist(try ArtistSummary(from: decoder))
        case "playlist": self = .playlist(try PlaylistSummary(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .track(let v):
            try c.encode("track", forKey: "type")
            try v.encode(to: encoder)
        case .album(let v):
            try c.encode("album", forKey: "type")
            try v.encode(to: encoder)
        case .artist(let v):
            try c.encode("artist", forKey: "type")
            try v.encode(to: encoder)
        case .playlist(let v):
            try c.encode("playlist", forKey: "type")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "type")
        }
    }
}

enum ShelfKind: String, Codable, Hashable, Sendable, CaseIterable {
    case `continue` = "continue"
    case newReleases = "new_releases"
    case recentLikes = "recent_likes"
    case topArtists = "top_artists"
    case dailyMixes = "daily_mixes"
    case discoverWeekly = "discover_weekly"
    case forgottenFavorites = "forgotten_favorites"
    case releaseRadar = "release_radar"
    case recentlyAdded = "recently_added"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Итог входа без провайдера: сессия сайта (`me`) или адрес возврата в приложение с кодом.
struct SignInResult: Codable, Hashable, Sendable {
    var me: Me?
    /// Вход приложения: браузер переходит сюда, приложение меняет код на токен.
    var redirect: String?

    init(me: Me? = nil, redirect: String? = nil) {
        self.me = me
        self.redirect = redirect
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        me = try c.decodeIfPresent(Me.self, forKey: "me")
        redirect = try c.decodeIfPresent(String.self, forKey: "redirect")
    }
}

/// Поиск словами по звучанию: «грустный инди под дождь».
struct SoundSearch: Codable, Hashable, Sendable {
    /// Сколько треков в каждом списке: 1–50, по умолчанию 20.
    var limit: Int?
    var text: String

    init(limit: Int? = nil, text: String = "") {
        self.limit = limit
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        limit = try c.decodeIfPresent(Int.self, forKey: "limit")
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

struct SoundSearchResults: Codable, Hashable, Sendable {
    /// Ближайшее из индекса каталога: то, что ещё не слушал.
    var catalog: [Track]
    /// Ближайшее по звучанию из медиатеки: лайки, плейлисты, прослушанное, скачанное.
    var library: [Track]
    /// Запрос, как его понял сервис анализа (английский для CLAP).
    var query: String
    /// Запрос переведён словарём.
    var translated: Bool
    /// Незнакомые словарю слова: в поиск они не попали.
    var unknownWords: [String]

    init(catalog: [Track] = [], library: [Track] = [], query: String = "", translated: Bool = false, unknownWords: [String] = []) {
        self.catalog = catalog
        self.library = library
        self.query = query
        self.translated = translated
        self.unknownWords = unknownWords
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        catalog = try c.decodeIfPresent([Track].self, forKey: "catalog") ?? []
        library = try c.decodeIfPresent([Track].self, forKey: "library") ?? []
        query = try c.decodeIfPresent(String.self, forKey: "query") ?? ""
        translated = try c.decodeIfPresent(Bool.self, forKey: "translated") ?? false
        unknownWords = try c.decodeIfPresent([String].self, forKey: "unknownWords") ?? []
    }
}

/// Где сервер хранит файлы.
enum StorageKind: String, Codable, Hashable, Sendable, CaseIterable {
    case s3 = "s3"
    case fs = "fs"
    case memory = "memory"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Аудио ещё нет: скачивание стоит в очереди или идёт.
struct StreamPending: Codable, Hashable, Sendable {
    /// Следить за ним — `GET /api/acquisitions/{id}` или событие `acquisition.updated`.
    var acquisitionId: String
    /// Загрузчики на связи.
    var downloadersOnline: Int
    /// Сколько скачиваний впереди; 0 — следующее или уже идёт.
    var queuePosition: Int

    init(acquisitionId: String = "", downloadersOnline: Int = 0, queuePosition: Int = 0) {
        self.acquisitionId = acquisitionId
        self.downloadersOnline = downloadersOnline
        self.queuePosition = queuePosition
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        acquisitionId = try c.decodeIfPresent(String.self, forKey: "acquisitionId") ?? ""
        downloadersOnline = try c.decodeIfPresent(Int.self, forKey: "downloadersOnline") ?? 0
        queuePosition = try c.decodeIfPresent(Int.self, forKey: "queuePosition") ?? 0
    }
}

/// Копию в нужном формате делают.
struct StreamPreparing: Codable, Hashable, Sendable {
    /// Спросить снова не раньше, мс.
    var retryAfterMs: Int

    init(retryAfterMs: Int = 0) {
        self.retryAfterMs = retryAfterMs
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        retryAfterMs = try c.decodeIfPresent(Int.self, forKey: "retryAfterMs") ?? 0
    }
}

/// Какой файл записи отдать.
enum StreamQuality: String, Codable, Hashable, Sendable, CaseIterable {
    case high = "high"
    case normal = "normal"
    case saver = "saver"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Аудио готово: ссылка на файл и всё, что нужно плееру без лишних запросов.
struct StreamReady: Codable, Hashable, Sendable {
    var bitrateKbps: Int?
    var codec: AudioCodec
    var container: AudioContainer
    var durationMs: Int
    /// Ссылка перестаёт работать в это время (через 6 часов): потом — запросить поток снова.
    var expiresAt: String
    var fileId: String
    var lossless: Bool?
    /// Интегральная громкость (EBU R128) — для выравнивания.
    var loudnessLufs: Double?
    /// Для `<audio>` и `MediaSource`: `audio/mp4; codecs="opus"`.
    var mimeType: String
    /// Какое качество отдано: при `saver` до готовности копии — `normal`.
    var quality: StreamQuality?
    var truePeakDb: Double?
    /// Подписанная ссылка на файл в хранилище.
    var url: String
    /// Огибающая для полосы прокрутки: 512 точек, 0..1000.
    var waveform: [Int]?

    init(bitrateKbps: Int? = nil, codec: AudioCodec = .unknown, container: AudioContainer = .unknown, durationMs: Int = 0, expiresAt: String = "", fileId: String = "", lossless: Bool? = nil, loudnessLufs: Double? = nil, mimeType: String = "", quality: StreamQuality? = nil, truePeakDb: Double? = nil, url: String = "", waveform: [Int]? = nil) {
        self.bitrateKbps = bitrateKbps
        self.codec = codec
        self.container = container
        self.durationMs = durationMs
        self.expiresAt = expiresAt
        self.fileId = fileId
        self.lossless = lossless
        self.loudnessLufs = loudnessLufs
        self.mimeType = mimeType
        self.quality = quality
        self.truePeakDb = truePeakDb
        self.url = url
        self.waveform = waveform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        bitrateKbps = try c.decodeIfPresent(Int.self, forKey: "bitrateKbps")
        codec = try c.decodeIfPresent(AudioCodec.self, forKey: "codec") ?? .unknown
        container = try c.decodeIfPresent(AudioContainer.self, forKey: "container") ?? .unknown
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        fileId = try c.decodeIfPresent(String.self, forKey: "fileId") ?? ""
        lossless = try c.decodeIfPresent(Bool.self, forKey: "lossless")
        loudnessLufs = try c.decodeIfPresent(Double.self, forKey: "loudnessLufs")
        mimeType = try c.decodeIfPresent(String.self, forKey: "mimeType") ?? ""
        quality = try c.decodeIfPresent(StreamQuality.self, forKey: "quality")
        truePeakDb = try c.decodeIfPresent(Double.self, forKey: "truePeakDb")
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
        waveform = try c.decodeIfPresent([Int].self, forKey: "waveform")
    }
}

/// «Умное перемешивание»: похожее на весь список (альбом, плейлист), чтобы подмешать в очередь.
struct SuggestRequest: Codable, Hashable, Sendable {
    /// Что ещё не предлагать: уже подмешанное и убранное из очереди, до 500.
    var exclude: [String]?
    /// 1–50, по умолчанию 20.
    var limit: Int?
    /// Треки списка, до 500: по их звучанию ищется похожее, сами они не предлагаются.
    var trackIds: [String]

    init(exclude: [String]? = nil, limit: Int? = nil, trackIds: [String] = []) {
        self.exclude = exclude
        self.limit = limit
        self.trackIds = trackIds
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        exclude = try c.decodeIfPresent([String].self, forKey: "exclude")
        limit = try c.decodeIfPresent(Int.self, forKey: "limit")
        trackIds = try c.decodeIfPresent([String].self, forKey: "trackIds") ?? []
    }
}

struct SyncAlbum: Codable, Hashable, Sendable, Identifiable {
    var artistId: String
    var deezerId: Int?
    var durationMs: Int?
    var explicit: Bool
    var genres: [String]
    var id: String
    var image: ImageSet?
    var label: String?
    var palette: [String]?
    var recordType: RecordType
    var releaseDate: String?
    var rev: Int
    var title: String
    var tracksCount: Int?

    init(artistId: String = "", deezerId: Int? = nil, durationMs: Int? = nil, explicit: Bool = false, genres: [String] = [], id: String = "", image: ImageSet? = nil, label: String? = nil, palette: [String]? = nil, recordType: RecordType = .unknown, releaseDate: String? = nil, rev: Int = 0, title: String = "", tracksCount: Int? = nil) {
        self.artistId = artistId
        self.deezerId = deezerId
        self.durationMs = durationMs
        self.explicit = explicit
        self.genres = genres
        self.id = id
        self.image = image
        self.label = label
        self.palette = palette
        self.recordType = recordType
        self.releaseDate = releaseDate
        self.rev = rev
        self.title = title
        self.tracksCount = tracksCount
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId") ?? ""
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        explicit = try c.decodeIfPresent(Bool.self, forKey: "explicit") ?? false
        genres = try c.decodeIfPresent([String].self, forKey: "genres") ?? []
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        label = try c.decodeIfPresent(String.self, forKey: "label")
        palette = try c.decodeIfPresent([String].self, forKey: "palette")
        recordType = try c.decodeIfPresent(RecordType.self, forKey: "recordType") ?? .unknown
        releaseDate = try c.decodeIfPresent(String.self, forKey: "releaseDate")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        tracksCount = try c.decodeIfPresent(Int.self, forKey: "tracksCount")
    }
}

struct SyncArtist: Codable, Hashable, Sendable, Identifiable {
    var deezerId: Int?
    var id: String
    var image: ImageSet?
    var name: String
    var rev: Int

    init(deezerId: Int? = nil, id: String = "", image: ImageSet? = nil, name: String = "", rev: Int = 0) {
        self.deezerId = deezerId
        self.id = id
        self.image = image
        self.name = name
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        id = try c.decode(String.self, forKey: "id")
        image = try c.decodeIfPresent(ImageSet.self, forKey: "image")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

struct SyncBlockedItem: Codable, Hashable, Sendable {
    var createdAt: String
    var kind: BlockedKind
    var refId: String
    var rev: Int

    init(createdAt: String = "", kind: BlockedKind = .unknown, refId: String = "", rev: Int = 0) {
        self.createdAt = createdAt
        self.kind = kind
        self.refId = refId
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        kind = try c.decodeIfPresent(BlockedKind.self, forKey: "kind") ?? .unknown
        refId = try c.decodeIfPresent(String.self, forKey: "refId") ?? ""
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

struct SyncDeviceDownload: Codable, Hashable, Sendable, Identifiable {
    var deviceId: String
    var id: String
    /// `track`, `album`, `playlist`, `artist` или `liked`.
    var kind: String
    var refId: String?
    var rev: Int

    init(deviceId: String = "", id: String = "", kind: String = "", refId: String? = nil, rev: Int = 0) {
        self.deviceId = deviceId
        self.id = id
        self.kind = kind
        self.refId = refId
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId") ?? ""
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(String.self, forKey: "kind") ?? ""
        refId = try c.decodeIfPresent(String.self, forKey: "refId")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

/// Трек набора волны этого устройства: любимое (`favorite`) или новое (`fresh`).
struct SyncDeviceSetItem: Codable, Hashable, Sendable {
    var deviceId: String
    var kind: String
    var rev: Int
    var score: Double
    var trackId: String

    init(deviceId: String = "", kind: String = "", rev: Int = 0, score: Double = 0, trackId: String = "") {
        self.deviceId = deviceId
        self.kind = kind
        self.rev = rev
        self.score = score
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceId = try c.decodeIfPresent(String.self, forKey: "deviceId") ?? ""
        kind = try c.decodeIfPresent(String.self, forKey: "kind") ?? ""
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        score = try c.decodeIfPresent(Double.self, forKey: "score") ?? 0
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Таблица локальной базы.
enum SyncEntity: String, Codable, Hashable, Sendable, CaseIterable {
    case artists = "artists"
    case albums = "albums"
    case tracks = "tracks"
    case recordings = "recordings"
    case likedTracks = "likedTracks"
    case savedAlbums = "savedAlbums"
    case followedArtists = "followedArtists"
    case blockedItems = "blockedItems"
    case playlists = "playlists"
    case playlistItems = "playlistItems"
    case deviceDownloads = "deviceDownloads"
    case deviceSets = "deviceSets"
    case trackFeatures = "trackFeatures"
    case wavePresets = "wavePresets"
    case playlistFolders = "playlistFolders"
    case settings = "settings"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct SyncFollowedArtist: Codable, Hashable, Sendable {
    var artistId: String
    var followedAt: String
    var notify: Bool
    var policy: DownloadPolicy
    var rev: Int

    init(artistId: String = "", followedAt: String = "", notify: Bool = false, policy: DownloadPolicy, rev: Int = 0) {
        self.artistId = artistId
        self.followedAt = followedAt
        self.notify = notify
        self.policy = policy
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId") ?? ""
        followedAt = try c.decodeIfPresent(String.self, forKey: "followedAt") ?? ""
        notify = try c.decodeIfPresent(Bool.self, forKey: "notify") ?? false
        policy = try c.decode(DownloadPolicy.self, forKey: "policy")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

struct SyncLikedTrack: Codable, Hashable, Sendable {
    var likedAt: String
    var rev: Int
    var trackId: String

    init(likedAt: String = "", rev: Int = 0, trackId: String = "") {
        self.likedAt = likedAt
        self.rev = rev
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        likedAt = try c.decodeIfPresent(String.self, forKey: "likedAt") ?? ""
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

struct SyncPage: Codable, Hashable, Sendable {
    var albums: [SyncAlbum]
    var artists: [SyncArtist]
    var blockedItems: [SyncBlockedItem]
    /// Передать в `since` в следующий раз.
    var cursor: String
    var deviceDownloads: [SyncDeviceDownload]
    /// Только этого устройства (вход токеном приложения).
    var deviceSets: [SyncDeviceSetItem]?
    var followedArtists: [SyncFollowedArtist]
    /// Есть ещё изменения: запросить следующую страницу сразу.
    var hasMore: Bool
    var likedTracks: [SyncLikedTrack]
    var playlistFolders: [SyncPlaylistFolder]?
    var playlistItems: [SyncPlaylistItem]
    var playlists: [SyncPlaylist]
    var recordings: [SyncRecording]
    var savedAlbums: [SyncSavedAlbum]
    var settings: SyncSettings?
    var tombstones: [SyncTombstone]
    var trackFeatures: [SyncTrackFeatures]?
    var tracks: [SyncTrack]
    var wavePresets: [SyncWavePreset]?

    init(albums: [SyncAlbum] = [], artists: [SyncArtist] = [], blockedItems: [SyncBlockedItem] = [], cursor: String = "", deviceDownloads: [SyncDeviceDownload] = [], deviceSets: [SyncDeviceSetItem]? = nil, followedArtists: [SyncFollowedArtist] = [], hasMore: Bool = false, likedTracks: [SyncLikedTrack] = [], playlistFolders: [SyncPlaylistFolder]? = nil, playlistItems: [SyncPlaylistItem] = [], playlists: [SyncPlaylist] = [], recordings: [SyncRecording] = [], savedAlbums: [SyncSavedAlbum] = [], settings: SyncSettings? = nil, tombstones: [SyncTombstone] = [], trackFeatures: [SyncTrackFeatures]? = nil, tracks: [SyncTrack] = [], wavePresets: [SyncWavePreset]? = nil) {
        self.albums = albums
        self.artists = artists
        self.blockedItems = blockedItems
        self.cursor = cursor
        self.deviceDownloads = deviceDownloads
        self.deviceSets = deviceSets
        self.followedArtists = followedArtists
        self.hasMore = hasMore
        self.likedTracks = likedTracks
        self.playlistFolders = playlistFolders
        self.playlistItems = playlistItems
        self.playlists = playlists
        self.recordings = recordings
        self.savedAlbums = savedAlbums
        self.settings = settings
        self.tombstones = tombstones
        self.trackFeatures = trackFeatures
        self.tracks = tracks
        self.wavePresets = wavePresets
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albums = try c.decodeIfPresent([SyncAlbum].self, forKey: "albums") ?? []
        artists = try c.decodeIfPresent([SyncArtist].self, forKey: "artists") ?? []
        blockedItems = try c.decodeIfPresent([SyncBlockedItem].self, forKey: "blockedItems") ?? []
        cursor = try c.decodeIfPresent(String.self, forKey: "cursor") ?? ""
        deviceDownloads = try c.decodeIfPresent([SyncDeviceDownload].self, forKey: "deviceDownloads") ?? []
        deviceSets = try c.decodeIfPresent([SyncDeviceSetItem].self, forKey: "deviceSets")
        followedArtists = try c.decodeIfPresent([SyncFollowedArtist].self, forKey: "followedArtists") ?? []
        hasMore = try c.decodeIfPresent(Bool.self, forKey: "hasMore") ?? false
        likedTracks = try c.decodeIfPresent([SyncLikedTrack].self, forKey: "likedTracks") ?? []
        playlistFolders = try c.decodeIfPresent([SyncPlaylistFolder].self, forKey: "playlistFolders")
        playlistItems = try c.decodeIfPresent([SyncPlaylistItem].self, forKey: "playlistItems") ?? []
        playlists = try c.decodeIfPresent([SyncPlaylist].self, forKey: "playlists") ?? []
        recordings = try c.decodeIfPresent([SyncRecording].self, forKey: "recordings") ?? []
        savedAlbums = try c.decodeIfPresent([SyncSavedAlbum].self, forKey: "savedAlbums") ?? []
        settings = try c.decodeIfPresent(SyncSettings.self, forKey: "settings")
        tombstones = try c.decodeIfPresent([SyncTombstone].self, forKey: "tombstones") ?? []
        trackFeatures = try c.decodeIfPresent([SyncTrackFeatures].self, forKey: "trackFeatures")
        tracks = try c.decodeIfPresent([SyncTrack].self, forKey: "tracks") ?? []
        wavePresets = try c.decodeIfPresent([SyncWavePreset].self, forKey: "wavePresets")
    }
}

struct SyncPlaylist: Codable, Hashable, Sendable, Identifiable {
    /// Совместный плейлист.
    var collaborative: Bool?
    var createdAt: String
    var description: String
    var folderId: String?
    var friendsCanSee: Bool?
    var id: String
    var kind: PlaylistKind
    /// Участники совместного (без владельца): имена и аватары для «кто добавил».
    var members: [PersonRef]?
    var owner: PersonRef?
    var pinned: Bool
    var position: Double?
    var rev: Int
    var title: String
    var updatedAt: String

    init(collaborative: Bool? = nil, createdAt: String = "", description: String = "", folderId: String? = nil, friendsCanSee: Bool? = nil, id: String = "", kind: PlaylistKind = .unknown, members: [PersonRef]? = nil, owner: PersonRef? = nil, pinned: Bool = false, position: Double? = nil, rev: Int = 0, title: String = "", updatedAt: String = "") {
        self.collaborative = collaborative
        self.createdAt = createdAt
        self.description = description
        self.folderId = folderId
        self.friendsCanSee = friendsCanSee
        self.id = id
        self.kind = kind
        self.members = members
        self.owner = owner
        self.pinned = pinned
        self.position = position
        self.rev = rev
        self.title = title
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        collaborative = try c.decodeIfPresent(Bool.self, forKey: "collaborative")
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        description = try c.decodeIfPresent(String.self, forKey: "description") ?? ""
        folderId = try c.decodeIfPresent(String.self, forKey: "folderId")
        friendsCanSee = try c.decodeIfPresent(Bool.self, forKey: "friendsCanSee")
        id = try c.decode(String.self, forKey: "id")
        kind = try c.decodeIfPresent(PlaylistKind.self, forKey: "kind") ?? .unknown
        members = try c.decodeIfPresent([PersonRef].self, forKey: "members")
        owner = try c.decodeIfPresent(PersonRef.self, forKey: "owner")
        pinned = try c.decodeIfPresent(Bool.self, forKey: "pinned") ?? false
        position = try c.decodeIfPresent(Double.self, forKey: "position")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

/// Папка плейлистов.
struct SyncPlaylistFolder: Codable, Hashable, Sendable, Identifiable {
    var collapsed: Bool
    var createdAt: String
    var id: String
    var position: Double
    var rev: Int
    var title: String
    var updatedAt: String

    init(collapsed: Bool = false, createdAt: String = "", id: String = "", position: Double = 0, rev: Int = 0, title: String = "", updatedAt: String = "") {
        self.collapsed = collapsed
        self.createdAt = createdAt
        self.id = id
        self.position = position
        self.rev = rev
        self.title = title
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        collapsed = try c.decodeIfPresent(Bool.self, forKey: "collapsed") ?? false
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        id = try c.decode(String.self, forKey: "id")
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

struct SyncPlaylistItem: Codable, Hashable, Sendable, Identifiable {
    var addedAt: String
    /// Кто добавил (в совместном плейлисте).
    var addedBy: String?
    var id: String
    var playlistId: String
    var position: Double
    var rev: Int
    var trackId: String

    init(addedAt: String = "", addedBy: String? = nil, id: String = "", playlistId: String = "", position: Double = 0, rev: Int = 0, trackId: String = "") {
        self.addedAt = addedAt
        self.addedBy = addedBy
        self.id = id
        self.playlistId = playlistId
        self.position = position
        self.rev = rev
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        addedAt = try c.decodeIfPresent(String.self, forKey: "addedAt") ?? ""
        addedBy = try c.decodeIfPresent(String.self, forKey: "addedBy")
        id = try c.decode(String.self, forKey: "id")
        playlistId = try c.decodeIfPresent(String.self, forKey: "playlistId") ?? ""
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

struct SyncRecording: Codable, Hashable, Sendable, Identifiable {
    var audioStatus: AudioStatus
    var durationMs: Int
    var id: String
    var isrc: String?
    var primaryFileId: String?
    var rev: Int

    init(audioStatus: AudioStatus = .unknown, durationMs: Int = 0, id: String = "", isrc: String? = nil, primaryFileId: String? = nil, rev: Int = 0) {
        self.audioStatus = audioStatus
        self.durationMs = durationMs
        self.id = id
        self.isrc = isrc
        self.primaryFileId = primaryFileId
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        audioStatus = try c.decodeIfPresent(AudioStatus.self, forKey: "audioStatus") ?? .unknown
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        id = try c.decode(String.self, forKey: "id")
        isrc = try c.decodeIfPresent(String.self, forKey: "isrc")
        primaryFileId = try c.decodeIfPresent(String.self, forKey: "primaryFileId")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

struct SyncSavedAlbum: Codable, Hashable, Sendable {
    var albumId: String
    var rev: Int
    var savedAt: String

    init(albumId: String = "", rev: Int = 0, savedAt: String = "") {
        self.albumId = albumId
        self.rev = rev
        self.savedAt = savedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albumId = try c.decodeIfPresent(String.self, forKey: "albumId") ?? ""
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        savedAt = try c.decodeIfPresent(String.self, forKey: "savedAt") ?? ""
    }
}

/// Настройки в синхронизации приложений: одна строка, `rev` — как у строк медиатеки.
struct SyncSettings: Codable, Hashable, Sendable {
    /// Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`).
    var handoff: HandoffMode?
    /// «Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым;
    /// если в каталоге есть чистая версия, играет она.
    var hideExplicit: Bool
    var playlistSort: PlaylistSort
    var qualityCellular: CellularQuality
    var qualityDownload: DownloadQuality
    var qualityWifi: WifiQuality
    /// «Сообщить о проблеме» уходит и разработчикам, а не только администратору.
    var shareProblems: Bool?
    /// `null` — ни разу не меняли (всё по умолчанию).
    var updatedAt: String?
    var rev: Int

    init(handoff: HandoffMode? = nil, hideExplicit: Bool = false, playlistSort: PlaylistSort = .unknown, qualityCellular: CellularQuality = .unknown, qualityDownload: DownloadQuality = .unknown, qualityWifi: WifiQuality = .unknown, shareProblems: Bool? = nil, updatedAt: String? = nil, rev: Int = 0) {
        self.handoff = handoff
        self.hideExplicit = hideExplicit
        self.playlistSort = playlistSort
        self.qualityCellular = qualityCellular
        self.qualityDownload = qualityDownload
        self.qualityWifi = qualityWifi
        self.shareProblems = shareProblems
        self.updatedAt = updatedAt
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        handoff = try c.decodeIfPresent(HandoffMode.self, forKey: "handoff")
        hideExplicit = try c.decodeIfPresent(Bool.self, forKey: "hideExplicit") ?? false
        playlistSort = try c.decodeIfPresent(PlaylistSort.self, forKey: "playlistSort") ?? .unknown
        qualityCellular = try c.decodeIfPresent(CellularQuality.self, forKey: "qualityCellular") ?? .unknown
        qualityDownload = try c.decodeIfPresent(DownloadQuality.self, forKey: "qualityDownload") ?? .unknown
        qualityWifi = try c.decodeIfPresent(WifiQuality.self, forKey: "qualityWifi") ?? .unknown
        shareProblems = try c.decodeIfPresent(Bool.self, forKey: "shareProblems")
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

/// Удаление строки. `key` — ключ строки в camelCase, например `{ "trackId": … }` у `likedTracks`.
struct SyncTombstone: Codable, Hashable, Sendable {
    var deletedAt: String
    var entity: SyncEntity
    var key: JSON
    var rev: Int

    init(deletedAt: String = "", entity: SyncEntity = .unknown, key: JSON = .null, rev: Int = 0) {
        self.deletedAt = deletedAt
        self.entity = entity
        self.key = key
        self.rev = rev
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deletedAt = try c.decodeIfPresent(String.self, forKey: "deletedAt") ?? ""
        entity = try c.decodeIfPresent(SyncEntity.self, forKey: "entity") ?? .unknown
        key = try c.decodeIfPresent(JSON.self, forKey: "key") ?? .null
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
    }
}

struct SyncTrack: Codable, Hashable, Sendable, Identifiable {
    var albumId: String?
    /// По порядку: основные, затем приглашённые.
    var artists: [SyncTrackArtist]
    var deezerId: Int?
    var discNumber: Int
    var durationMs: Int
    var explicit: Bool
    var id: String
    var isrc: String?
    var recordingId: String?
    var rev: Int
    var title: String
    var trackPosition: Int?
    var version: String

    init(albumId: String? = nil, artists: [SyncTrackArtist] = [], deezerId: Int? = nil, discNumber: Int = 0, durationMs: Int = 0, explicit: Bool = false, id: String = "", isrc: String? = nil, recordingId: String? = nil, rev: Int = 0, title: String = "", trackPosition: Int? = nil, version: String = "") {
        self.albumId = albumId
        self.artists = artists
        self.deezerId = deezerId
        self.discNumber = discNumber
        self.durationMs = durationMs
        self.explicit = explicit
        self.id = id
        self.isrc = isrc
        self.recordingId = recordingId
        self.rev = rev
        self.title = title
        self.trackPosition = trackPosition
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        albumId = try c.decodeIfPresent(String.self, forKey: "albumId")
        artists = try c.decodeIfPresent([SyncTrackArtist].self, forKey: "artists") ?? []
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        discNumber = try c.decodeIfPresent(Int.self, forKey: "discNumber") ?? 0
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        explicit = try c.decodeIfPresent(Bool.self, forKey: "explicit") ?? false
        id = try c.decode(String.self, forKey: "id")
        isrc = try c.decodeIfPresent(String.self, forKey: "isrc")
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackPosition = try c.decodeIfPresent(Int.self, forKey: "trackPosition")
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

struct SyncTrackArtist: Codable, Hashable, Sendable {
    var artistId: String
    var role: ArtistRole

    init(artistId: String = "", role: ArtistRole = .unknown) {
        self.artistId = artistId
        self.role = role
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId") ?? ""
        role = try c.decodeIfPresent(ArtistRole.self, forKey: "role") ?? .unknown
    }
}

/// Признаки звучания записи из анализа: по ним волна подбирает треки без сети.
struct SyncTrackFeatures: Codable, Hashable, Sendable {
    var approachability: Double?
    var bpm: Double?
    var danceability: Double?
    var energy: Double?
    var keyCamelot: String?
    var language: String?
    var party: Double?
    var recordingId: String
    var relaxed: Double?
    var rev: Int
    var valence: Double?
    var voice: Double?

    init(approachability: Double? = nil, bpm: Double? = nil, danceability: Double? = nil, energy: Double? = nil, keyCamelot: String? = nil, language: String? = nil, party: Double? = nil, recordingId: String = "", relaxed: Double? = nil, rev: Int = 0, valence: Double? = nil, voice: Double? = nil) {
        self.approachability = approachability
        self.bpm = bpm
        self.danceability = danceability
        self.energy = energy
        self.keyCamelot = keyCamelot
        self.language = language
        self.party = party
        self.recordingId = recordingId
        self.relaxed = relaxed
        self.rev = rev
        self.valence = valence
        self.voice = voice
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        approachability = try c.decodeIfPresent(Double.self, forKey: "approachability")
        bpm = try c.decodeIfPresent(Double.self, forKey: "bpm")
        danceability = try c.decodeIfPresent(Double.self, forKey: "danceability")
        energy = try c.decodeIfPresent(Double.self, forKey: "energy")
        keyCamelot = try c.decodeIfPresent(String.self, forKey: "keyCamelot")
        language = try c.decodeIfPresent(String.self, forKey: "language")
        party = try c.decodeIfPresent(Double.self, forKey: "party")
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId") ?? ""
        relaxed = try c.decodeIfPresent(Double.self, forKey: "relaxed")
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        valence = try c.decodeIfPresent(Double.self, forKey: "valence")
        voice = try c.decodeIfPresent(Double.self, forKey: "voice")
    }
}

/// Сохранённое сочетание настроек волны.
struct SyncWavePreset: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    var icon: String
    var id: String
    var name: String
    var position: Double
    var rev: Int
    var settings: WaveSettings

    init(createdAt: String = "", icon: String = "", id: String = "", name: String = "", position: Double = 0, rev: Int = 0, settings: WaveSettings) {
        self.createdAt = createdAt
        self.icon = icon
        self.id = id
        self.name = name
        self.position = position
        self.rev = rev
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        icon = try c.decodeIfPresent(String.self, forKey: "icon") ?? ""
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        rev = try c.decodeIfPresent(Int.self, forKey: "rev") ?? 0
        settings = try c.decode(WaveSettings.self, forKey: "settings")
    }
}

/// «Меньше такого»: приглушённое направление звучания. Переживает ночной пересчёт граней.
struct TasteDamper: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    /// До трёх треков, по которым понятно, о чём речь.
    var examples: [Track]
    var id: String
    var label: String
    /// Сила, 0..1: первое нажатие — 0,5, каждое следующее — сильнее, до 1.
    var strength: Double
    var updatedAt: String

    init(createdAt: String = "", examples: [Track] = [], id: String = "", label: String = "", strength: Double = 0, updatedAt: String = "") {
        self.createdAt = createdAt
        self.examples = examples
        self.id = id
        self.label = label
        self.strength = strength
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        examples = try c.decodeIfPresent([Track].self, forKey: "examples") ?? []
        id = try c.decode(String.self, forKey: "id")
        label = try c.decodeIfPresent(String.self, forKey: "label") ?? ""
        strength = try c.decodeIfPresent(Double.self, forKey: "strength") ?? 0
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

/// Грань вкуса глазами слушателя.
struct TasteFacet: Codable, Hashable, Sendable, Identifiable {
    /// Главные артисты грани (до трёх).
    var artists: [ArtistSummary]
    /// Насколько грань приглушена «меньше такого», 0..1.
    var damped: Double
    /// «Меньше такого», которое её приглушает: отмена — `DELETE /api/taste/dampers/{id}`.
    var damperId: String?
    /// Треки-примеры (до шести), самые характерные первыми.
    var examples: [Track]
    var id: String
    /// «Трэп · Lowborn, Mzlff»
    var label: String
    /// Когда эту грань слушают заметно чаще остальных: `morning`, `day`, `evening`, `night`.
    var peak: String?
    /// Доля во вкусе, 0..1, с учётом «меньше такого»; сумма по граням — 1.
    var share: Double
    var tracks: Int
    var updatedAt: String

    init(artists: [ArtistSummary] = [], damped: Double = 0, damperId: String? = nil, examples: [Track] = [], id: String = "", label: String = "", peak: String? = nil, share: Double = 0, tracks: Int = 0, updatedAt: String = "") {
        self.artists = artists
        self.damped = damped
        self.damperId = damperId
        self.examples = examples
        self.id = id
        self.label = label
        self.peak = peak
        self.share = share
        self.tracks = tracks
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent([ArtistSummary].self, forKey: "artists") ?? []
        damped = try c.decodeIfPresent(Double.self, forKey: "damped") ?? 0
        damperId = try c.decodeIfPresent(String.self, forKey: "damperId")
        examples = try c.decodeIfPresent([Track].self, forKey: "examples") ?? []
        id = try c.decode(String.self, forKey: "id")
        label = try c.decodeIfPresent(String.self, forKey: "label") ?? ""
        peak = try c.decodeIfPresent(String.self, forKey: "peak")
        share = try c.decodeIfPresent(Double.self, forKey: "share") ?? 0
        tracks = try c.decodeIfPresent(Int.self, forKey: "tracks") ?? 0
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt") ?? ""
    }
}

/// Из чего волна знает вкус.
struct TasteKnowledge: Codable, Hashable, Sendable {
    /// Из лайкнутого и дослушанного разобрано по звучанию.
    var analyzed: Int
    var blocked: Int
    var dislikes: Int
    var likes: Int
    /// Треков, которые слушатель дослушивал.
    var listened: Int
    /// Реакций в волне (лайк, пропуск, «не сейчас»…) за 30 дней.
    var reactions: Int
    /// Последний сброс вкуса: прослушивания до него грани не строят.
    var resetAt: String?
    /// Когда грани собирались в последний раз.
    var updatedAt: String?

    init(analyzed: Int = 0, blocked: Int = 0, dislikes: Int = 0, likes: Int = 0, listened: Int = 0, reactions: Int = 0, resetAt: String? = nil, updatedAt: String? = nil) {
        self.analyzed = analyzed
        self.blocked = blocked
        self.dislikes = dislikes
        self.likes = likes
        self.listened = listened
        self.reactions = reactions
        self.resetAt = resetAt
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        analyzed = try c.decodeIfPresent(Int.self, forKey: "analyzed") ?? 0
        blocked = try c.decodeIfPresent(Int.self, forKey: "blocked") ?? 0
        dislikes = try c.decodeIfPresent(Int.self, forKey: "dislikes") ?? 0
        likes = try c.decodeIfPresent(Int.self, forKey: "likes") ?? 0
        listened = try c.decodeIfPresent(Int.self, forKey: "listened") ?? 0
        reactions = try c.decodeIfPresent(Int.self, forKey: "reactions") ?? 0
        resetAt = try c.decodeIfPresent(String.self, forKey: "resetAt")
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt")
    }
}

/// Совпадение вкусов. Честная метрика из двух частей (каждая 0…1):
/// - `artists` — пересечение долей прослушиваний по артистам за полгода: сумма по общим артистам
///   меньшей из двух долей (1 — слушаете одних и тех же в тех же пропорциях);
/// - `sound` — насколько близки грани вкуса по звучанию (взвешенная лучшая пара граней, косинус
///   приведён к шкале, где «случайные треки» — около нуля).
///
/// `percent` — среднее двух частей (или одна, если второй нет).
struct TasteMatch: Codable, Hashable, Sendable {
    var artists: Double?
    var percent: Int
    var sound: Double?

    init(artists: Double? = nil, percent: Int = 0, sound: Double? = nil) {
        self.artists = artists
        self.percent = percent
        self.sound = sound
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artists = try c.decodeIfPresent(Double.self, forKey: "artists")
        percent = try c.decodeIfPresent(Int.self, forKey: "percent") ?? 0
        sound = try c.decodeIfPresent(Double.self, forKey: "sound")
    }
}

/// `GET /api/taste`.
struct TasteOverview: Codable, Hashable, Sendable {
    var dampers: [TasteDamper]
    var facets: [TasteFacet]
    var knows: TasteKnowledge
    var stats: ListeningStats

    init(dampers: [TasteDamper] = [], facets: [TasteFacet] = [], knows: TasteKnowledge, stats: ListeningStats) {
        self.dampers = dampers
        self.facets = facets
        self.knows = knows
        self.stats = stats
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        dampers = try c.decodeIfPresent([TasteDamper].self, forKey: "dampers") ?? []
        facets = try c.decodeIfPresent([TasteFacet].self, forKey: "facets") ?? []
        knows = try c.decode(TasteKnowledge.self, forKey: "knows")
        stats = try c.decode(ListeningStats.self, forKey: "stats")
    }
}

/// `POST /api/taste/reset`: подтверждение обязательно — сброс не отменить.
struct TasteReset: Codable, Hashable, Sendable {
    var confirm: Bool

    init(confirm: Bool = false) {
        self.confirm = confirm
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        confirm = try c.decodeIfPresent(Bool.self, forKey: "confirm") ?? false
    }
}

struct TopArtist: Codable, Hashable, Sendable {
    var artist: ArtistSummary
    var minutes: Int
    var plays: Int

    init(artist: ArtistSummary, minutes: Int = 0, plays: Int = 0) {
        self.artist = artist
        self.minutes = minutes
        self.plays = plays
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artist = try c.decode(ArtistSummary.self, forKey: "artist")
        minutes = try c.decodeIfPresent(Int.self, forKey: "minutes") ?? 0
        plays = try c.decodeIfPresent(Int.self, forKey: "plays") ?? 0
    }
}

struct TopGenre: Codable, Hashable, Sendable, Identifiable {
    /// Жанр Deezer как есть («Rap/Hip Hop») — английский интерфейс показывает его.
    var id: String
    /// По-русски («Рэп и хип-хоп»).
    var name: String
    /// Доля времени прослушивания, 0..1.
    var share: Double

    init(id: String = "", name: String = "", share: Double = 0) {
        self.id = id
        self.name = name
        self.share = share
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        share = try c.decodeIfPresent(Double.self, forKey: "share") ?? 0
    }
}

/// Трек каталога — позиция в альбоме. Одна запись (ISRC) может быть у нескольких треков.
struct Track: Codable, Hashable, Sendable, Identifiable {
    var album: AlbumRef?
    /// Сначала основные артисты, затем приглашённые.
    var artists: [TrackArtist]
    var audioStatus: AudioStatus
    /// У explicit-трека — чистая версия той же песни в каталоге: её играет фильтр «Без нецензурного».
    var cleanId: String?
    var deezerId: Int?
    var discNumber: Int
    var durationMs: Int
    var explicit: Bool
    var id: String
    var isrc: String?
    var liked: Bool
    /// `null`, пока ISRC трека неизвестен.
    var recordingId: String?
    var title: String
    var trackPosition: Int?
    /// Версия из названия у Deezer: «Slowed», «Remastered 2011». Пустая строка, если её нет.
    var version: String

    init(album: AlbumRef? = nil, artists: [TrackArtist] = [], audioStatus: AudioStatus = .unknown, cleanId: String? = nil, deezerId: Int? = nil, discNumber: Int = 0, durationMs: Int = 0, explicit: Bool = false, id: String = "", isrc: String? = nil, liked: Bool = false, recordingId: String? = nil, title: String = "", trackPosition: Int? = nil, version: String = "") {
        self.album = album
        self.artists = artists
        self.audioStatus = audioStatus
        self.cleanId = cleanId
        self.deezerId = deezerId
        self.discNumber = discNumber
        self.durationMs = durationMs
        self.explicit = explicit
        self.id = id
        self.isrc = isrc
        self.liked = liked
        self.recordingId = recordingId
        self.title = title
        self.trackPosition = trackPosition
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decodeIfPresent(AlbumRef.self, forKey: "album")
        artists = try c.decodeIfPresent([TrackArtist].self, forKey: "artists") ?? []
        audioStatus = try c.decodeIfPresent(AudioStatus.self, forKey: "audioStatus") ?? .unknown
        cleanId = try c.decodeIfPresent(String.self, forKey: "cleanId")
        deezerId = try c.decodeIfPresent(Int.self, forKey: "deezerId")
        discNumber = try c.decodeIfPresent(Int.self, forKey: "discNumber") ?? 0
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs") ?? 0
        explicit = try c.decodeIfPresent(Bool.self, forKey: "explicit") ?? false
        id = try c.decode(String.self, forKey: "id")
        isrc = try c.decodeIfPresent(String.self, forKey: "isrc")
        liked = try c.decodeIfPresent(Bool.self, forKey: "liked") ?? false
        recordingId = try c.decodeIfPresent(String.self, forKey: "recordingId")
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
        trackPosition = try c.decodeIfPresent(Int.self, forKey: "trackPosition")
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

/// Ответ `GET /api/tracks/{id}/analysis`. Списки — пустые, а не `null`, если данных нет.
struct TrackAnalysis: Codable, Hashable, Sendable {
    var beatsMs: [Int]
    var bpm: Double?
    /// Уверенность модели в сетке долей, 0…1.
    var bpmConfidence: Double?
    var cues: AnalysisCues?
    var downbeatsMs: [Int]
    var durationMs: Int?
    var energy: Double?
    /// Энергия по секундам, 0…1000.
    var energyCurve: [Int]
    /// Файл, к которому привязана сетка: не совпал с `fileId` потока — сетка от другого файла.
    var fileId: String?
    var introEndMs: Int?
    /// 8A, 11B …
    var keyCamelot: String?
    var keyConfidence: Double?
    /// Начала фраз по 16 тактов (подмножество `phrasesMs`).
    var majorPhrasesMs: [Int]
    var outroStartMs: Int?
    /// Начала фраз по 8 тактов.
    var phrasesMs: [Int]
    var trackId: String
    /// Участки с вокалом: `[начало, конец]` в мс.
    var vocalSegments: [[Int]]

    init(beatsMs: [Int] = [], bpm: Double? = nil, bpmConfidence: Double? = nil, cues: AnalysisCues? = nil, downbeatsMs: [Int] = [], durationMs: Int? = nil, energy: Double? = nil, energyCurve: [Int] = [], fileId: String? = nil, introEndMs: Int? = nil, keyCamelot: String? = nil, keyConfidence: Double? = nil, majorPhrasesMs: [Int] = [], outroStartMs: Int? = nil, phrasesMs: [Int] = [], trackId: String = "", vocalSegments: [[Int]] = []) {
        self.beatsMs = beatsMs
        self.bpm = bpm
        self.bpmConfidence = bpmConfidence
        self.cues = cues
        self.downbeatsMs = downbeatsMs
        self.durationMs = durationMs
        self.energy = energy
        self.energyCurve = energyCurve
        self.fileId = fileId
        self.introEndMs = introEndMs
        self.keyCamelot = keyCamelot
        self.keyConfidence = keyConfidence
        self.majorPhrasesMs = majorPhrasesMs
        self.outroStartMs = outroStartMs
        self.phrasesMs = phrasesMs
        self.trackId = trackId
        self.vocalSegments = vocalSegments
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        beatsMs = try c.decodeIfPresent([Int].self, forKey: "beatsMs") ?? []
        bpm = try c.decodeIfPresent(Double.self, forKey: "bpm")
        bpmConfidence = try c.decodeIfPresent(Double.self, forKey: "bpmConfidence")
        cues = try c.decodeIfPresent(AnalysisCues.self, forKey: "cues")
        downbeatsMs = try c.decodeIfPresent([Int].self, forKey: "downbeatsMs") ?? []
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        energy = try c.decodeIfPresent(Double.self, forKey: "energy")
        energyCurve = try c.decodeIfPresent([Int].self, forKey: "energyCurve") ?? []
        fileId = try c.decodeIfPresent(String.self, forKey: "fileId")
        introEndMs = try c.decodeIfPresent(Int.self, forKey: "introEndMs")
        keyCamelot = try c.decodeIfPresent(String.self, forKey: "keyCamelot")
        keyConfidence = try c.decodeIfPresent(Double.self, forKey: "keyConfidence")
        majorPhrasesMs = try c.decodeIfPresent([Int].self, forKey: "majorPhrasesMs") ?? []
        outroStartMs = try c.decodeIfPresent(Int.self, forKey: "outroStartMs")
        phrasesMs = try c.decodeIfPresent([Int].self, forKey: "phrasesMs") ?? []
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        vocalSegments = try c.decodeIfPresent([[Int]].self, forKey: "vocalSegments") ?? []
    }
}

struct TrackArtist: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String
    var role: ArtistRole

    init(id: String = "", name: String = "", role: ArtistRole = .unknown) {
        self.id = id
        self.name = name
        self.role = role
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        role = try c.decodeIfPresent(ArtistRole.self, forKey: "role") ?? .unknown
    }
}

/// Клип трека для ленты открытий.
struct TrackClip: Codable, Hashable, Sendable {
    /// Длина отрывка, мс.
    var durationMs: Int?
    var motion: AlbumMotion?
    var state: VideoState
    var sync: ClipSync?
    var trackId: String
    /// MP4 (H.264, 480p, без звука), подписанная ссылка на несколько часов.
    var url: String?

    init(durationMs: Int? = nil, motion: AlbumMotion? = nil, state: VideoState = .unknown, sync: ClipSync? = nil, trackId: String = "", url: String? = nil) {
        self.durationMs = durationMs
        self.motion = motion
        self.state = state
        self.sync = sync
        self.trackId = trackId
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        durationMs = try c.decodeIfPresent(Int.self, forKey: "durationMs")
        motion = try c.decodeIfPresent(AlbumMotion.self, forKey: "motion")
        state = try c.decodeIfPresent(VideoState.self, forKey: "state") ?? .unknown
        sync = try c.decodeIfPresent(ClipSync.self, forKey: "sync")
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        url = try c.decodeIfPresent(String.self, forKey: "url")
    }
}

/// Ответ `GET /api/tracks/{id}/credits`.
struct TrackCredits: Codable, Hashable, Sendable {
    var label: String?
    /// Продюсеры и звукорежиссёры.
    var production: [CreditPerson]
    /// Страницы людей ещё ищутся: через несколько секунд у части имён появятся ссылки.
    var resolving: Bool
    var trackId: String
    /// Авторы музыки и слов.
    var writing: [CreditPerson]
    var year: Int?

    init(label: String? = nil, production: [CreditPerson] = [], resolving: Bool = false, trackId: String = "", writing: [CreditPerson] = [], year: Int? = nil) {
        self.label = label
        self.production = production
        self.resolving = resolving
        self.trackId = trackId
        self.writing = writing
        self.year = year
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        label = try c.decodeIfPresent(String.self, forKey: "label")
        production = try c.decodeIfPresent([CreditPerson].self, forKey: "production") ?? []
        resolving = try c.decodeIfPresent(Bool.self, forKey: "resolving") ?? false
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
        writing = try c.decodeIfPresent([CreditPerson].self, forKey: "writing") ?? []
        year = try c.decodeIfPresent(Int.self, forKey: "year")
    }
}

/// Ответ `GET /api/tracks/{id}/hook`: что играть ~15 секунд перед включением, не трогая очередь.
struct TrackHook: Codable, Hashable, Sendable {
    var from: HookFrom
    /// Сколько звучит отрывок, мс.
    var lengthMs: Int
    /// Звука на сервере нет — подписанная ссылка на MP3-превью Deezer (живёт недолго, не хранить).
    /// `null` вместе с `ready: false` — послушать нечего.
    var previewUrl: String?
    /// Звук трека на сервере: отрывок — из него, с `startMs` (ссылку плеер берёт как обычно).
    var ready: Bool
    /// Начало отрывка от начала звука, мс. У превью — 0: Deezer сам режет его с припева.
    var startMs: Int
    var trackId: String

    init(from: HookFrom = .unknown, lengthMs: Int = 0, previewUrl: String? = nil, ready: Bool = false, startMs: Int = 0, trackId: String = "") {
        self.from = from
        self.lengthMs = lengthMs
        self.previewUrl = previewUrl
        self.ready = ready
        self.startMs = startMs
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        from = try c.decodeIfPresent(HookFrom.self, forKey: "from") ?? .unknown
        lengthMs = try c.decodeIfPresent(Int.self, forKey: "lengthMs") ?? 0
        previewUrl = try c.decodeIfPresent(String.self, forKey: "previewUrl")
        ready = try c.decodeIfPresent(Bool.self, forKey: "ready") ?? false
        startMs = try c.decodeIfPresent(Int.self, forKey: "startMs") ?? 0
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

struct TrackList: Codable, Hashable, Sendable {
    var items: [Track]

    init(items: [Track] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([Track].self, forKey: "items") ?? []
    }
}

struct TrackLookup: Codable, Hashable, Sendable {
    /// До 500 id; неизвестные пропускаются.
    var ids: [String]

    init(ids: [String] = []) {
        self.ids = ids
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        ids = try c.decodeIfPresent([String].self, forKey: "ids") ?? []
    }
}

/// Ответ `GET /api/tracks/{id}/lyrics`.
struct TrackLyrics: Codable, Hashable, Sendable {
    var kind: LyricsKind
    /// Строки по возрастанию времени — только у `synced`, иначе пусто.
    var lines: [LyricsLine]
    /// Текст целиком — у `plain` (и у `synced`, если источник его дал).
    var plain: String?
    /// Откуда текст: `lrclib`.
    var source: String?
    var trackId: String

    init(kind: LyricsKind = .unknown, lines: [LyricsLine] = [], plain: String? = nil, source: String? = nil, trackId: String = "") {
        self.kind = kind
        self.lines = lines
        self.plain = plain
        self.source = source
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(LyricsKind.self, forKey: "kind") ?? .unknown
        lines = try c.decodeIfPresent([LyricsLine].self, forKey: "lines") ?? []
        plain = try c.decodeIfPresent(String.self, forKey: "plain")
        source = try c.decodeIfPresent(String.self, forKey: "source")
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Ответ `GET /api/tracks/{id}/stream`; поле `status` говорит, какой.
enum TrackStream: Codable, Hashable, Sendable {
    /// 200: можно играть.
    case ready(StreamReady)
    /// 202: скачивается или скоро начнётся.
    case acquiring(StreamPending)
    /// 202: в очереди, но качать некому — загрузчик на Mac не на связи, серверный fetcher выключен.
    case waitingForDownloader(StreamPending)
    /// 202: файл есть, но в нужном формате его ещё делают (`aac=true`) — спросить снова через пару секунд.
    case preparing(StreamPreparing)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "status")
        switch tag {
        case "ready": self = .ready(try StreamReady(from: decoder))
        case "acquiring": self = .acquiring(try StreamPending(from: decoder))
        case "waiting_for_downloader": self = .waitingForDownloader(try StreamPending(from: decoder))
        case "preparing": self = .preparing(try StreamPreparing(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .ready(let v):
            try c.encode("ready", forKey: "status")
            try v.encode(to: encoder)
        case .acquiring(let v):
            try c.encode("acquiring", forKey: "status")
            try v.encode(to: encoder)
        case .waitingForDownloader(let v):
            try c.encode("waiting_for_downloader", forKey: "status")
            try v.encode(to: encoder)
        case .preparing(let v):
            try c.encode("preparing", forKey: "status")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "status")
        }
    }
}

/// Одна версия песни: по одной на вид.
struct TrackVersion: Codable, Hashable, Sendable {
    var kind: VersionKind
    var track: Track

    init(kind: VersionKind = .unknown, track: Track) {
        self.kind = kind
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(VersionKind.self, forKey: "kind") ?? .unknown
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Версии песни трека. В `items` — и сам трек; версий нет — в `items` только он.
struct TrackVersions: Codable, Hashable, Sendable {
    /// По порядку: оригинал, slowed, super slowed, sped up.
    var items: [TrackVersion]
    /// Вид этого трека.
    var kind: VersionKind
    var preferred: VersionKind?
    var trackId: String

    init(items: [TrackVersion] = [], kind: VersionKind = .unknown, preferred: VersionKind? = nil, trackId: String = "") {
        self.items = items
        self.kind = kind
        self.preferred = preferred
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([TrackVersion].self, forKey: "items") ?? []
        kind = try c.decodeIfPresent(VersionKind.self, forKey: "kind") ?? .unknown
        preferred = try c.decodeIfPresent(VersionKind.self, forKey: "preferred")
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Задание компьютеру: набор и описание обучения (`dalywave-taste`, `wire::Package`). Отложенной части
/// в наборе нет — её проверяет сервер.
struct TrainClaim: Codable, Hashable, Sendable {
    var package: JSON
    var rows: Int
    /// `global` или `personal`.
    var scope: TrainScope
    var taskId: String

    init(package: JSON = .null, rows: Int = 0, scope: TrainScope = .unknown, taskId: String = "") {
        self.package = package
        self.rows = rows
        self.scope = scope
        self.taskId = taskId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        package = try c.decodeIfPresent(JSON.self, forKey: "package") ?? .null
        rows = try c.decodeIfPresent(Int.self, forKey: "rows") ?? 0
        scope = try c.decodeIfPresent(TrainScope.self, forKey: "scope") ?? .unknown
        taskId = try c.decodeIfPresent(String.self, forKey: "taskId") ?? ""
    }
}

struct TrainClaimBody: Codable, Hashable, Sendable {
    var scope: TrainScope?

    init(scope: TrainScope? = nil) {
        self.scope = scope
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        scope = try c.decodeIfPresent(TrainScope.self, forKey: "scope")
    }
}

/// Обучение на компьютере не удалось.
struct TrainFailure: Codable, Hashable, Sendable {
    var message: String

    init(message: String = "") {
        self.message = message
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        message = try c.decodeIfPresent(String.self, forKey: "message") ?? ""
    }
}

/// Что сервер решил о присланных весах.
struct TrainOutcome: Codable, Hashable, Sendable {
    /// Собирает ли поток теперь эта версия.
    var active: Bool
    var note: String
    var version: String

    init(active: Bool = false, note: String = "", version: String = "") {
        self.active = active
        self.note = note
        self.version = version
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        active = try c.decodeIfPresent(Bool.self, forKey: "active") ?? false
        note = try c.decodeIfPresent(String.self, forKey: "note") ?? ""
        version = try c.decodeIfPresent(String.self, forKey: "version") ?? ""
    }
}

/// Чью сеть учить на этом компьютере.
enum TrainScope: String, Codable, Hashable, Sendable, CaseIterable {
    case auto = "auto"
    case global = "global"
    case personal = "personal"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Веса и как шло обучение (`dalywave-taste`: `wire::WireParams`, `TrainReport`).
struct TrainSubmit: Codable, Hashable, Sendable {
    var params: JSON
    var report: JSON

    init(params: JSON = .null, report: JSON = .null) {
        self.params = params
        self.report = report
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        params = try c.decodeIfPresent(JSON.self, forKey: "params") ?? .null
        report = try c.decodeIfPresent(JSON.self, forKey: "report") ?? .null
    }
}

/// Режим переходов между треками.
enum TransitionMode: String, Codable, Hashable, Sendable, CaseIterable {
    case gapless = "gapless"
    case smooth = "smooth"
    case smart = "smart"
    case dj = "dj"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// `POST /api/auth/tv/approve`.
struct TvApprove: Codable, Hashable, Sendable {
    /// Код с экрана; регистр, пробелы и дефис не важны.
    var userCode: String

    init(userCode: String = "") {
        self.userCode = userCode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        userCode = try c.decodeIfPresent(String.self, forKey: "userCode") ?? ""
    }
}

/// Код для экрана телевизора.
struct TvCode: Codable, Hashable, Sendable {
    /// Секрет телевизора для `POST /api/auth/tv/token`; на экран не выводится.
    var deviceCode: String
    var expiresAt: String
    /// Не спрашивать чаще, секунд.
    var intervalSecs: Int
    /// Короткий код для экрана, например `KQ7M-4TXP`.
    var userCode: String
    /// Куда идти подтверждать: `https://wave.daly.rest/tv`.
    var verificationUrl: String
    /// То же с кодом — для QR.
    var verificationUrlComplete: String

    init(deviceCode: String = "", expiresAt: String = "", intervalSecs: Int = 0, userCode: String = "", verificationUrl: String = "", verificationUrlComplete: String = "") {
        self.deviceCode = deviceCode
        self.expiresAt = expiresAt
        self.intervalSecs = intervalSecs
        self.userCode = userCode
        self.verificationUrl = verificationUrl
        self.verificationUrlComplete = verificationUrlComplete
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceCode = try c.decodeIfPresent(String.self, forKey: "deviceCode") ?? ""
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        intervalSecs = try c.decodeIfPresent(Int.self, forKey: "intervalSecs") ?? 0
        userCode = try c.decodeIfPresent(String.self, forKey: "userCode") ?? ""
        verificationUrl = try c.decodeIfPresent(String.self, forKey: "verificationUrl") ?? ""
        verificationUrlComplete = try c.decodeIfPresent(String.self, forKey: "verificationUrlComplete") ?? ""
    }
}

/// `POST /api/auth/tv/code`: телевизор просит код.
struct TvCodeRequest: Codable, Hashable, Sendable {
    /// Имя для «Доступа»; по умолчанию «Apple TV» или «Телевизор».
    var deviceName: String?
    /// `tvos` — приложение Apple TV (получит токен `dwd_…`), `web` — браузер телевизора (получит cookie).
    var platform: Platform

    init(deviceName: String? = nil, platform: Platform = .unknown) {
        self.deviceName = deviceName
        self.platform = platform
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceName = try c.decodeIfPresent(String.self, forKey: "deviceName")
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
    }
}

/// `GET /api/auth/tv/{code}`: что подтверждает человек.
struct TvLogin: Codable, Hashable, Sendable {
    var deviceName: String
    var expiresAt: String
    var platform: Platform
    var userCode: String

    init(deviceName: String = "", expiresAt: String = "", platform: Platform = .unknown, userCode: String = "") {
        self.deviceName = deviceName
        self.expiresAt = expiresAt
        self.platform = platform
        self.userCode = userCode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        deviceName = try c.decodeIfPresent(String.self, forKey: "deviceName") ?? ""
        expiresAt = try c.decodeIfPresent(String.self, forKey: "expiresAt") ?? ""
        platform = try c.decodeIfPresent(Platform.self, forKey: "platform") ?? .unknown
        userCode = try c.decodeIfPresent(String.self, forKey: "userCode") ?? ""
    }
}

/// Браузер телевизора вошёл: cookie `dw_session` уже стоит.
struct TvSignedIn: Codable, Hashable, Sendable {
    var user: User

    init(user: User) {
        self.user = user
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        user = try c.decode(User.self, forKey: "user")
    }
}

/// Ответ `POST /api/auth/tv/token`; поле `status` говорит, какой.
enum TvToken: Codable, Hashable, Sendable {
    /// Ещё не подтвердили: спросить через `intervalSecs`.
    case pending
    /// Приложение Apple TV: токен устройства (показывается один раз).
    case ready(AppToken)
    /// Браузер телевизора: сессия сайта в cookie.
    case signedIn(TvSignedIn)
    case unknown(String)

    init(from decoder: any Decoder) throws {
        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "status")
        switch tag {
        case "pending": self = .pending
        case "ready": self = .ready(try AppToken(from: decoder))
        case "signed_in": self = .signedIn(try TvSignedIn(from: decoder))
        default: self = .unknown(tag)
        }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .pending:
            try c.encode("pending", forKey: "status")
        case .ready(let v):
            try c.encode("ready", forKey: "status")
            try v.encode(to: encoder)
        case .signedIn(let v):
            try c.encode("signed_in", forKey: "status")
            try v.encode(to: encoder)
        case .unknown(let tag): try c.encode(tag, forKey: "status")
        }
    }
}

/// `POST /api/auth/tv/token`.
struct TvTokenRequest: Codable, Hashable, Sendable {
    var appVersion: String?
    var deviceCode: String

    init(appVersion: String? = nil, deviceCode: String = "") {
        self.appVersion = appVersion
        self.deviceCode = deviceCode
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        appVersion = try c.decodeIfPresent(String.self, forKey: "appVersion")
        deviceCode = try c.decodeIfPresent(String.self, forKey: "deviceCode") ?? ""
    }
}

/// «Скоро выйдет»: сохранённое заранее и анонсы артистов из подписок, ближайшие первыми.
struct UpcomingList: Codable, Hashable, Sendable {
    var items: [UpcomingRelease]

    init(items: [UpcomingRelease] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([UpcomingRelease].self, forKey: "items") ?? []
    }
}

/// Анонсированный релиз: дата выхода ещё не наступила (по часовому поясу слушателя).
struct UpcomingRelease: Codable, Hashable, Sendable {
    /// Дата выхода — `album.releaseDate`.
    var album: AlbumSummary
    /// Артист релиза — в подписках.
    var followed: Bool
    /// Сохранён заранее: в день выхода сервер положит его в медиатеку и пришлёт уведомление.
    var presaved: Bool

    init(album: AlbumSummary, followed: Bool = false, presaved: Bool = false) {
        self.album = album
        self.followed = followed
        self.presaved = presaved
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        album = try c.decode(AlbumSummary.self, forKey: "album")
        followed = try c.decodeIfPresent(Bool.self, forKey: "followed") ?? false
        presaved = try c.decodeIfPresent(Bool.self, forKey: "presaved") ?? false
    }
}

/// Человек в DalyWave.
struct User: Codable, Hashable, Sendable, Identifiable {
    var avatarUrl: String?
    var email: String?
    var id: String
    var name: String

    init(avatarUrl: String? = nil, email: String? = nil, id: String = "", name: String = "") {
        self.avatarUrl = avatarUrl
        self.email = email
        self.id = id
        self.name = name
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        avatarUrl = try c.decodeIfPresent(String.self, forKey: "avatarUrl")
        email = try c.decodeIfPresent(String.self, forKey: "email")
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
    }
}

struct UserSettings: Codable, Hashable, Sendable {
    /// Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`).
    var handoff: HandoffMode?
    /// «Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым;
    /// если в каталоге есть чистая версия, играет она.
    var hideExplicit: Bool
    var playlistSort: PlaylistSort
    var qualityCellular: CellularQuality
    var qualityDownload: DownloadQuality
    var qualityWifi: WifiQuality
    /// «Сообщить о проблеме» уходит и разработчикам, а не только администратору.
    var shareProblems: Bool?
    /// `null` — ни разу не меняли (всё по умолчанию).
    var updatedAt: String?

    init(handoff: HandoffMode? = nil, hideExplicit: Bool = false, playlistSort: PlaylistSort = .unknown, qualityCellular: CellularQuality = .unknown, qualityDownload: DownloadQuality = .unknown, qualityWifi: WifiQuality = .unknown, shareProblems: Bool? = nil, updatedAt: String? = nil) {
        self.handoff = handoff
        self.hideExplicit = hideExplicit
        self.playlistSort = playlistSort
        self.qualityCellular = qualityCellular
        self.qualityDownload = qualityDownload
        self.qualityWifi = qualityWifi
        self.shareProblems = shareProblems
        self.updatedAt = updatedAt
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        handoff = try c.decodeIfPresent(HandoffMode.self, forKey: "handoff")
        hideExplicit = try c.decodeIfPresent(Bool.self, forKey: "hideExplicit") ?? false
        playlistSort = try c.decodeIfPresent(PlaylistSort.self, forKey: "playlistSort") ?? .unknown
        qualityCellular = try c.decodeIfPresent(CellularQuality.self, forKey: "qualityCellular") ?? .unknown
        qualityDownload = try c.decodeIfPresent(DownloadQuality.self, forKey: "qualityDownload") ?? .unknown
        qualityWifi = try c.decodeIfPresent(WifiQuality.self, forKey: "qualityWifi") ?? .unknown
        shareProblems = try c.decodeIfPresent(Bool.self, forKey: "shareProblems")
        updatedAt = try c.decodeIfPresent(String.self, forKey: "updatedAt")
    }
}

/// Изменить часть настроек; не названные поля остаются как были.
struct UserSettingsPatch: Codable, Hashable, Sendable {
    var handoff: HandoffMode?
    var hideExplicit: Bool?
    var playlistSort: PlaylistSort?
    var qualityCellular: CellularQuality?
    var qualityDownload: DownloadQuality?
    var qualityWifi: WifiQuality?
    var shareProblems: Bool?

    init(handoff: HandoffMode? = nil, hideExplicit: Bool? = nil, playlistSort: PlaylistSort? = nil, qualityCellular: CellularQuality? = nil, qualityDownload: DownloadQuality? = nil, qualityWifi: WifiQuality? = nil, shareProblems: Bool? = nil) {
        self.handoff = handoff
        self.hideExplicit = hideExplicit
        self.playlistSort = playlistSort
        self.qualityCellular = qualityCellular
        self.qualityDownload = qualityDownload
        self.qualityWifi = qualityWifi
        self.shareProblems = shareProblems
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        handoff = try c.decodeIfPresent(HandoffMode.self, forKey: "handoff")
        hideExplicit = try c.decodeIfPresent(Bool.self, forKey: "hideExplicit")
        playlistSort = try c.decodeIfPresent(PlaylistSort.self, forKey: "playlistSort")
        qualityCellular = try c.decodeIfPresent(CellularQuality.self, forKey: "qualityCellular")
        qualityDownload = try c.decodeIfPresent(DownloadQuality.self, forKey: "qualityDownload")
        qualityWifi = try c.decodeIfPresent(WifiQuality.self, forKey: "qualityWifi")
        shareProblems = try c.decodeIfPresent(Bool.self, forKey: "shareProblems")
    }
}

/// Исполнитель, у которого человек выбрал не оригинал.
struct VersionChoice: Codable, Hashable, Sendable {
    var artistId: String
    var kind: VersionKind

    init(artistId: String = "", kind: VersionKind = .unknown) {
        self.artistId = artistId
        self.kind = kind
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        artistId = try c.decodeIfPresent(String.self, forKey: "artistId") ?? ""
        kind = try c.decodeIfPresent(VersionKind.self, forKey: "kind") ?? .unknown
    }
}

/// Выбор версии: в следующий раз у этого исполнителя играет та же.
struct VersionChoiceBody: Codable, Hashable, Sendable {
    var kind: VersionKind

    init(kind: VersionKind = .unknown) {
        self.kind = kind
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(VersionKind.self, forKey: "kind") ?? .unknown
    }
}

struct VersionChoices: Codable, Hashable, Sendable {
    var items: [VersionChoice]

    init(items: [VersionChoice] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([VersionChoice].self, forKey: "items") ?? []
    }
}

/// Вид версии по названию релиза: «(Slowed + Reverb)» — slowed, «(Ultra Slowed)» — super slowed,
/// «(Nightcore)» — sped up. Ремиксы, 8D и концертные записи версиями не считаются.
enum VersionKind: String, Codable, Hashable, Sendable, CaseIterable {
    case original = "original"
    case slowed = "slowed"
    case superSlowed = "super_slowed"
    case spedUp = "sped_up"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Есть ли видео.
enum VideoState: String, Codable, Hashable, Sendable, CaseIterable {
    case ready = "ready"
    case pending = "pending"
    case none = "none"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Занятие: задаёт границы энергии и темпа и ход сессии («Засыпаю» снижает энергию, «Просыпаюсь» — поднимает).
enum WaveActivity: String, Codable, Hashable, Sendable, CaseIterable {
    case any = "any"
    case wake = "wake"
    case road = "road"
    case work = "work"
    case sport = "sport"
    case rest = "rest"
    case sleep = "sleep"
    case party = "party"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Характер: сколько знакомого и нового, популярное или редкое.
enum WaveCharacter: String, Codable, Hashable, Sendable, CaseIterable {
    case fav = "fav"
    case mix = "mix"
    case new = "new"
    case pop = "pop"
    case rare = "rare"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// «Как подобран»: всё для карты вкуса у трека, который подобрала волна.
struct WaveExplain: Codable, Hashable, Sendable {
    /// Варианты подбора с координатами; следа нет (старый показ) — пусто.
    var candidates: [ExplainCandidate]
    /// Сколько вариантов рассматривал подбор (с отсеянными); следа нет — `null`.
    var considered: Int?
    /// Остальной каталог вокруг — «пыль» карты: x0, y0, x1, y1, …
    var dust: [Double]
    /// Грань, из которой пришёл трек (номер в `facets`).
    var facet: Int?
    var facets: [ExplainFacet]
    /// Причины коротко — для чипов: главное первым.
    var reasons: [WhyLine]
    var rivals: [ExplainRival]
    /// Последние треки сессии до этого, по порядку.
    var session: [ExplainStep]
    var track: Track
    var x: Double
    var y: Double

    init(candidates: [ExplainCandidate] = [], considered: Int? = nil, dust: [Double] = [], facet: Int? = nil, facets: [ExplainFacet] = [], reasons: [WhyLine] = [], rivals: [ExplainRival] = [], session: [ExplainStep] = [], track: Track, x: Double = 0, y: Double = 0) {
        self.candidates = candidates
        self.considered = considered
        self.dust = dust
        self.facet = facet
        self.facets = facets
        self.reasons = reasons
        self.rivals = rivals
        self.session = session
        self.track = track
        self.x = x
        self.y = y
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        candidates = try c.decodeIfPresent([ExplainCandidate].self, forKey: "candidates") ?? []
        considered = try c.decodeIfPresent(Int.self, forKey: "considered")
        dust = try c.decodeIfPresent([Double].self, forKey: "dust") ?? []
        facet = try c.decodeIfPresent(Int.self, forKey: "facet")
        facets = try c.decodeIfPresent([ExplainFacet].self, forKey: "facets") ?? []
        reasons = try c.decodeIfPresent([WhyLine].self, forKey: "reasons") ?? []
        rivals = try c.decodeIfPresent([ExplainRival].self, forKey: "rivals") ?? []
        session = try c.decodeIfPresent([ExplainStep].self, forKey: "session") ?? []
        track = try c.decode(Track.self, forKey: "track")
        x = try c.decodeIfPresent(Double.self, forKey: "x") ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: "y") ?? 0
    }
}

struct WaveFeedback: Codable, Hashable, Sendable {
    var kind: WaveFeedbackKind
    /// Где был трек в момент реакции: ранний пропуск весит больше позднего.
    var positionMs: Int?
    var trackId: String

    init(kind: WaveFeedbackKind = .unknown, positionMs: Int? = nil, trackId: String = "") {
        self.kind = kind
        self.positionMs = positionMs
        self.trackId = trackId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(WaveFeedbackKind.self, forKey: "kind") ?? .unknown
        positionMs = try c.decodeIfPresent(Int.self, forKey: "positionMs")
        trackId = try c.decodeIfPresent(String.self, forKey: "trackId") ?? ""
    }
}

/// Реакция на трек волны.
enum WaveFeedbackKind: String, Codable, Hashable, Sendable, CaseIterable {
    case like = "like"
    case dislike = "dislike"
    case skip = "skip"
    case notNow = "not_now"
    case moreLikeThis = "more_like_this"
    case completed = "completed"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Трек выдачи: почему он здесь и данные для стыков (темп, тональность по Камелоту, энергия).
struct WaveItem: Codable, Hashable, Sendable {
    var bpm: Double?
    /// 0..1.
    var energy: Double?
    /// 8A, 11B …
    var keyCamelot: String?
    var reason: Reason
    var track: Track

    init(bpm: Double? = nil, energy: Double? = nil, keyCamelot: String? = nil, reason: Reason, track: Track) {
        self.bpm = bpm
        self.energy = energy
        self.keyCamelot = keyCamelot
        self.reason = reason
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        bpm = try c.decodeIfPresent(Double.self, forKey: "bpm")
        energy = try c.decodeIfPresent(Double.self, forKey: "energy")
        keyCamelot = try c.decodeIfPresent(String.self, forKey: "keyCamelot")
        reason = try c.decode(Reason.self, forKey: "reason")
        track = try c.decode(Track.self, forKey: "track")
    }
}

struct WaveItems: Codable, Hashable, Sendable {
    var items: [WaveItem]

    init(items: [WaveItem] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([WaveItem].self, forKey: "items") ?? []
    }
}

enum WaveLanguage: String, Codable, Hashable, Sendable, CaseIterable {
    case any = "any"
    case ru = "ru"
    case foreign = "foreign"
    case none = "none"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

enum WaveMood: String, Codable, Hashable, Sendable, CaseIterable {
    case any = "any"
    case energetic = "energetic"
    case happy = "happy"
    case calm = "calm"
    case sad = "sad"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Готова ли волна к запуску.
enum WavePrepState: String, Codable, Hashable, Sendable, CaseIterable {
    case preparing = "preparing"
    case ready = "ready"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// Сохранённое сочетание настроек волны: запускает волну в одно нажатие.
struct WavePreset: Codable, Hashable, Sendable, Identifiable {
    var createdAt: String
    /// Имя иконки Phosphor без префикса: `laptop`, `moon-stars`.
    var icon: String
    var id: String
    var name: String
    /// Порядок карточек — по возрастанию.
    var position: Double
    /// Без затравки: радио не сохраняется.
    var settings: WaveSettings

    init(createdAt: String = "", icon: String = "", id: String = "", name: String = "", position: Double = 0, settings: WaveSettings) {
        self.createdAt = createdAt
        self.icon = icon
        self.id = id
        self.name = name
        self.position = position
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        createdAt = try c.decodeIfPresent(String.self, forKey: "createdAt") ?? ""
        icon = try c.decodeIfPresent(String.self, forKey: "icon") ?? ""
        id = try c.decode(String.self, forKey: "id")
        name = try c.decodeIfPresent(String.self, forKey: "name") ?? ""
        position = try c.decodeIfPresent(Double.self, forKey: "position") ?? 0
        settings = try c.decode(WaveSettings.self, forKey: "settings")
    }
}

/// Сочетания по порядку карточек.
struct WavePresetList: Codable, Hashable, Sendable {
    var items: [WavePreset]

    init(items: [WavePreset] = []) {
        self.items = items
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        items = try c.decodeIfPresent([WavePreset].self, forKey: "items") ?? []
    }
}

/// Новый порядок: названные сочетания — первыми в этом порядке, остальные — после, как были.
struct WavePresetOrder: Codable, Hashable, Sendable {
    var ids: [String]

    init(ids: [String] = []) {
        self.ids = ids
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        ids = try c.decodeIfPresent([String].self, forKey: "ids") ?? []
    }
}

/// Правка сочетания: переданные поля меняются.
struct WavePresetPatch: Codable, Hashable, Sendable {
    var icon: String?
    var name: String?
    var settings: WaveSettings?

    init(icon: String? = nil, name: String? = nil, settings: WaveSettings? = nil) {
        self.icon = icon
        self.name = name
        self.settings = settings
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        icon = try c.decodeIfPresent(String.self, forKey: "icon")
        name = try c.decodeIfPresent(String.self, forKey: "name")
        settings = try c.decodeIfPresent(WaveSettings.self, forKey: "settings")
    }
}

/// Затравка: `id` — для трека, артиста, альбома и плейлиста, `text` — для описания словами и года.
struct WaveSeed: Codable, Hashable, Sendable, Identifiable {
    var id: String?
    var text: String?
    var type: SeedKind

    init(id: String? = nil, text: String? = nil, type: SeedKind = .unknown) {
        self.id = id
        self.text = text
        self.type = type
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decodeIfPresent(String.self, forKey: "id")
        text = try c.decodeIfPresent(String.self, forKey: "text")
        type = try c.decodeIfPresent(SeedKind.self, forKey: "type") ?? .unknown
    }
}

/// Сессия волны (или радио — с затравкой).
struct WaveSession: Codable, Hashable, Sendable, Identifiable {
    var id: String
    /// … и сколько нужно, чтобы начать.
    var need: Int
    /// Начало волны в порядке игры: подобрано под настройки, готовое — первым. Дальше — `next`.
    var queue: [WaveItem]
    /// Сколько треков начала уже на сервере …
    var ready: Int
    /// Сколько треков уже выдано.
    var served: Int
    var settings: WaveSettings
    var startedAt: String
    /// `preparing` — первые треки под настройки ещё скачиваются; `ready` — очередь можно играть.
    var state: WavePrepState
    /// Подпись: «Моя волна», «Радио: Lowborn», «По запросу «…»».
    var title: String

    init(id: String = "", need: Int = 0, queue: [WaveItem] = [], ready: Int = 0, served: Int = 0, settings: WaveSettings, startedAt: String = "", state: WavePrepState = .unknown, title: String = "") {
        self.id = id
        self.need = need
        self.queue = queue
        self.ready = ready
        self.served = served
        self.settings = settings
        self.startedAt = startedAt
        self.state = state
        self.title = title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        id = try c.decode(String.self, forKey: "id")
        need = try c.decodeIfPresent(Int.self, forKey: "need") ?? 0
        queue = try c.decodeIfPresent([WaveItem].self, forKey: "queue") ?? []
        ready = try c.decodeIfPresent(Int.self, forKey: "ready") ?? 0
        served = try c.decodeIfPresent(Int.self, forKey: "served") ?? 0
        settings = try c.decode(WaveSettings.self, forKey: "settings")
        startedAt = try c.decodeIfPresent(String.self, forKey: "startedAt") ?? ""
        state = try c.decodeIfPresent(WavePrepState.self, forKey: "state") ?? .unknown
        title = try c.decodeIfPresent(String.self, forKey: "title") ?? ""
    }
}

/// Настройки волны; не переданные — по умолчанию: любое занятие, знакомое и новое, любое настроение и язык.
struct WaveSettings: Codable, Hashable, Sendable {
    var activity: WaveActivity?
    var character: WaveCharacter?
    var language: WaveLanguage?
    var mood: WaveMood?
    var seed: WaveSeed?
    /// Темп бега, шагов в минуту (140–200), для «Тренируюсь»: темп треков подстраивается под него.
    var tempo: Int?

    init(activity: WaveActivity? = nil, character: WaveCharacter? = nil, language: WaveLanguage? = nil, mood: WaveMood? = nil, seed: WaveSeed? = nil, tempo: Int? = nil) {
        self.activity = activity
        self.character = character
        self.language = language
        self.mood = mood
        self.seed = seed
        self.tempo = tempo
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        activity = try c.decodeIfPresent(WaveActivity.self, forKey: "activity")
        character = try c.decodeIfPresent(WaveCharacter.self, forKey: "character")
        language = try c.decodeIfPresent(WaveLanguage.self, forKey: "language")
        mood = try c.decodeIfPresent(WaveMood.self, forKey: "mood")
        seed = try c.decodeIfPresent(WaveSeed.self, forKey: "seed")
        tempo = try c.decodeIfPresent(Int.self, forKey: "tempo")
    }
}

struct WebPushKeys: Codable, Hashable, Sendable {
    /// Секрет аутентификации, base64url.
    var auth: String
    /// Открытый ключ браузера P-256, base64url.
    var p256dh: String

    init(auth: String = "", p256dh: String = "") {
        self.auth = auth
        self.p256dh = p256dh
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        auth = try c.decodeIfPresent(String.self, forKey: "auth") ?? ""
        p256dh = try c.decodeIfPresent(String.self, forKey: "p256dh") ?? ""
    }
}

/// Подписка браузера — `PushSubscription.toJSON()`.
struct WebPushSubscription: Codable, Hashable, Sendable {
    var endpoint: String
    var keys: WebPushKeys

    init(endpoint: String = "", keys: WebPushKeys) {
        self.endpoint = endpoint
        self.keys = keys
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        endpoint = try c.decodeIfPresent(String.self, forKey: "endpoint") ?? ""
        keys = try c.decode(WebPushKeys.self, forKey: "keys")
    }
}

/// О чём строка объяснения — для значка.
enum WhyKind: String, Codable, Hashable, Sendable, CaseIterable {
    case artist = "artist"
    case recent = "recent"
    case facet = "facet"
    case familiar = "familiar"
    case new = "new"
    case moment = "moment"
    case seed = "seed"
    case release = "release"
    case explore = "explore"
    case learned = "learned"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct WhyLine: Codable, Hashable, Sendable {
    var kind: WhyKind
    /// Готовый текст по-русски: «Похоже на Rushex, которого ты часто слушаешь».
    var text: String

    init(kind: WhyKind = .unknown, text: String = "") {
        self.kind = kind
        self.text = text
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        kind = try c.decodeIfPresent(WhyKind.self, forKey: "kind") ?? .unknown
        text = try c.decodeIfPresent(String.self, forKey: "text") ?? ""
    }
}

/// «Почему этот трек» — понятными словами, по тому, что на самом деле повлияло на выбор.
struct WhyTrack: Codable, Hashable, Sendable {
    /// Только администратору: оценки и сходства, версия сети, грань — как в разделе «Рекомендации».
    var details: JSON?
    /// Главное — первым.
    var lines: [WhyLine]
    var track: Track

    init(details: JSON? = nil, lines: [WhyLine] = [], track: Track) {
        self.details = details
        self.lines = lines
        self.track = track
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        details = try c.decodeIfPresent(JSON.self, forKey: "details")
        lines = try c.decodeIfPresent([WhyLine].self, forKey: "lines") ?? []
        track = try c.decode(Track.self, forKey: "track")
    }
}

/// Качество по Wi-Fi: «Высокое» — lossless, если он есть у записи, иначе лучший файл; «Обычное» — Opus
/// 130–160 кбит/с.
enum WifiQuality: String, Codable, Hashable, Sendable, CaseIterable {
    case high = "high"
    case normal = "normal"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// «Неверная запись»: что не так с тем, что играет.
enum WrongRecordingReason: String, Codable, Hashable, Sendable, CaseIterable {
    case wrongSong = "wrong_song"
    case wrongVersion = "wrong_version"
    case badQuality = "bad_quality"
    case cut = "cut"
    /// Значение, которого это приложение ещё не знает.
    case unknown

    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

struct WrongRecordingReport: Codable, Hashable, Sendable {
    /// Необязательный комментарий, до 500 символов.
    var comment: String?
    var reason: WrongRecordingReason

    init(comment: String? = nil, reason: WrongRecordingReason = .unknown) {
        self.comment = comment
        self.reason = reason
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        comment = try c.decodeIfPresent(String.self, forKey: "comment")
        reason = try c.decodeIfPresent(WrongRecordingReason.self, forKey: "reason") ?? .unknown
    }
}

/// Жалоба принята: спорная запись в админке и новое скачивание без этой записи.
struct WrongRecordingResult: Codable, Hashable, Sendable {
    /// Новое скачивание; нет — у записи уже идёт скачивание или её не скачать заново.
    var acquisitionId: String?
    /// Скачивание со статусом `disputed` — в разделе «Спорные».
    var disputeId: String

    init(acquisitionId: String? = nil, disputeId: String = "") {
        self.acquisitionId = acquisitionId
        self.disputeId = disputeId
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        acquisitionId = try c.decodeIfPresent(String.self, forKey: "acquisitionId")
        disputeId = try c.decodeIfPresent(String.self, forKey: "disputeId") ?? ""
    }
}

/// Перенос из «Яндекс Музыки». Ссылка — на плейлист (`music.yandex.ru/users/<логин>/playlists/<номер>`,
/// `music.yandex.ru/playlists/<id>`) или на «Мне нравится» открытого профиля (`…/users/<логин>/tracks`).
/// Ключ входа (OAuth-токен «Яндекс Музыки») нужен, если Яндекс не отдаёт данные без входа; с ним и без
/// ссылки переносятся «Мне нравится» и все плейлисты аккаунта. Ключ используется только в этом
/// запросе: не сохраняется и не пишется в журналы.
struct YandexImportRequest: Codable, Hashable, Sendable {
    var token: String?
    var url: String?

    init(token: String? = nil, url: String? = nil) {
        self.token = token
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        token = try c.decodeIfPresent(String.self, forKey: "token")
        url = try c.decodeIfPresent(String.self, forKey: "url")
    }
}

/// Плейлист YouTube или YouTube Music по ссылке (`…?list=PL…`).
struct YoutubeImportRequest: Codable, Hashable, Sendable {
    var url: String

    init(url: String = "") {
        self.url = url
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        url = try c.decodeIfPresent(String.self, forKey: "url") ?? ""
    }
}

