// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.
@file:Suppress("unused", "RedundantVisibilityModifier")

package rest.daly.wave.api

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject

/** Свой аккаунт в настройках: логин, пароль, привязанные входы. */
@Serializable data class Account(
    val hasPassword: Boolean = false,
    val identities: List<LinkedIdentity> = emptyList(),
    /** Провайдеры, которые ещё можно привязать. */
    val linkable: List<OidcProvider> = emptyList(),
    /** Можно ли задать логин и пароль (свои аккаунты включены на сервере). */
    val local: Boolean = false,
    val username: String? = null,
)

/** Зачем скачивается запись. Хранится в `acquisitions.reason`. */
@Serializable(with = AcquireReason.S::class)
enum class AcquireReason(override val raw: String) : Raw {
    Play("play"), Wave("wave"), Like("like"), Playlist("playlist"), Album("album"), Subscription("subscription"), Discovery("discovery"), Import("import"), Manual("manual"), Upgrade("upgrade"), Unknown("unknown");
    object S : RawSerializer<AcquireReason>("AcquireReason", entries, Unknown)
}

/** Скачивание записи: шаг, место в очереди, есть ли кому качать. */
@Serializable data class Acquisition(
    /** Сколько раз задачу брали в работу. */
    val attempts: Int = 0,
    val audioStatus: AudioStatus = AudioStatus.Unknown,
    val createdAt: String = "",
    /** Загрузчики на связи (обращались в последние две минуты). */
    val downloadersOnline: Int = 0,
    val error: String? = null,
    val finishedAt: String? = null,
    val id: String,
    val lane: String = "",
    /** Сколько скачиваний впереди; 0 — следующее или уже идёт; `null`, если скачивание закончилось. */
    val queuePosition: Int? = null,
    val reason: AcquireReason = AcquireReason.Unknown,
    val recordingId: String = "",
    val status: AcquisitionStatus = AcquisitionStatus.Unknown,
    val trackId: String = "",
    val updatedAt: String = "",
    /** В очереди, но качать некому: загрузчиков на связи нет, серверный fetcher выключен. */
    val waitingForDownloader: Boolean = false,
)

/** Шаг поиска и скачивания одной записи. Хранится в `acquisitions.status`. */
@Serializable(with = AcquisitionStatus.S::class)
enum class AcquisitionStatus(override val raw: String) : Raw {
    Queued("queued"), Matching("matching"), Downloading("downloading"), Verifying("verifying"), Processing("processing"), Ready("ready"), Disputed("disputed"), Unavailable("unavailable"), Failed("failed"), Cancelled("cancelled"), Unknown("unknown");
    object S : RawSerializer<AcquisitionStatus>("AcquisitionStatus", entries, Unknown)
}

@Serializable data class AcquisitionUpdate(
    val audioStatus: AudioStatus = AudioStatus.Unknown,
    val error: String? = null,
    val id: String,
    val recordingId: String = "",
    val status: AcquisitionStatus = AcquisitionStatus.Unknown,
    val trackId: String = "",
)

/** Годы на сцене. `to: null` — по сей день. */
@Serializable data class ActiveYears(
    val from: Int = 0,
    val to: Int? = null,
)

/** Откуда играет: альбом, плейлист, артист — нажатие открывает его. */
@Serializable data class ActivityContext(
    val id: String,
    val title: String = "",
    val type: ContextType = ContextType.Unknown,
)

/** Добавить треки: в конец, в начало или после позиции. */
@Serializable data class AddPlaylistItems(
    /** После этой позиции; без неё — в конец (или в начало при `atStart`). */
    val afterItemId: String? = null,
    val atStart: Boolean? = null,
    val trackIds: List<String> = emptyList(),
)

/** Пригласить друзей в совместный плейлист. */
@Serializable data class AddPlaylistMembers(
    val userIds: List<String> = emptyList(),
)

@Serializable data class AddedPlaylistItems(
    val items: List<PlaylistItem> = emptyList(),
    /** Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист. */
    val rebalanced: Boolean = false,
)

/** Живое событие админке: у человека сменилось, что играет, или устройства. */
@Serializable data class AdminPresence(
    val userId: String = "",
)

@Serializable data class AgentComputer(
    /** Владелец пустил запросы в домашнюю сеть */
    val homeNetwork: Boolean? = null,
    val name: String = "",
    val online: Boolean = false,
)

/**
 * `GET /api/bridge/agent/status?sub=`: кто сейчас готов сходить по адресу. По нему сервис решает, предлагать ли
 * источник, которому нужен домашний агент, и не ждёт отказа от каждого запроса.
 */
@Serializable data class AgentReady(
    val own: AgentComputer? = null,
    val shared: AgentComputer? = null,
)

/** Страница альбома. */
@Serializable data class AlbumDetail(
    val album: AlbumSummary,
    val fans: Int? = null,
    val genres: List<String> = emptyList(),
    val label: String? = null,
    /** Сколько треков уже на сервере. */
    val readyTracks: Int = 0,
    /** Сумма длительностей треков. */
    val totalDurationMs: Int = 0,
    /** По порядку: диск, затем позиция. */
    val tracks: List<Track> = emptyList(),
    val upc: String? = null,
)

/** Живая обложка альбома. */
@Serializable data class AlbumMotion(
    val albumId: String = "",
    /** Квадратное видео (MP4, H.264, без звука), подписанная ссылка на несколько часов. */
    val square: String? = null,
    val state: VideoState = VideoState.Unknown,
    /** Вертикальное видео для телефона, если у обложки оно есть. */
    val tall: String? = null,
)

@Serializable data class AlbumRef(
    val id: String,
    val image: ImageSet? = null,
    val title: String = "",
)

/** Карточка альбома в списках. */
@Serializable data class AlbumSummary(
    val artist: ArtistRef,
    val deezerId: Long? = null,
    val durationMs: Int? = null,
    val explicit: Boolean = false,
    val id: String,
    val image: ImageSet? = null,
    /** 3–5 основных цветов обложки (`#rrggbb`, самый заметный первым); `null`, пока обложка не скопирована. */
    val palette: List<String>? = null,
    val recordType: RecordType = RecordType.Unknown,
    val releaseDate: String? = null,
    val saved: Boolean = false,
    val title: String = "",
    val tracksCount: Int? = null,
)

/** Предложенные точки сведения: с какой сильной доли входить в трек и где из него выходить. */
@Serializable data class AnalysisCues(
    val mixInMs: Int = 0,
    val mixOutMs: Int = 0,
)

/** Среда APNs: отладочные сборки получают токены песочницы, TestFlight и App Store — боевые. */
@Serializable(with = ApnsEnvironment.S::class)
enum class ApnsEnvironment(override val raw: String) : Raw {
    Sandbox("sandbox"), Production("production"), Unknown("unknown");
    object S : RawSerializer<ApnsEnvironment>("ApnsEnvironment", entries, Unknown)
}

@Serializable data class AppDownload(
    /** `aarch64`, `x86_64` или `universal` (Android и плагин) */
    val arch: String = "",
    /** Под каким именем файл сохранится, например `DalyWave-0.2.0.dmg` */
    val fileName: String = "",
    /** Минимальная версия системы: `13` — macOS 13, `10` — Windows 10, `8` — Android 8.0, `7.6` — Stream Deck */
    val minOsVersion: String = "",
    /** `macos`, `windows`, `android` или `streamdeck` */
    val os: String = "",
    /** `mac` (Apple silicon), `mac-intel`, `windows`, `android`, `streamdeck` (плагин Stream Deck) */
    val platform: String = "",
    val publishedAt: String = "",
    /** Размер установщика */
    val sizeBytes: Long = 0L,
    /** Скачать: редирект на файл этого сервера или прямая ссылка на файл выпуска GitHub */
    val url: String = "",
    val version: String = "",
)

@Serializable data class AppRelease(
    val arch: String = "",
    /** Размер установщика, если он есть в выпуске */
    val installerSizeBytes: Long? = null,
    val notes: String? = null,
    val publishedAt: String = "",
    val sizeBytes: Long = 0L,
    val target: String = "",
    val version: String = "",
)

@Serializable data class AppToken(
    val device: Device,
    /** `dwd_…`: передаётся как `Authorization: Bearer`. Показывается один раз. */
    val token: String = "",
    val user: User,
)

@Serializable data class AppTokenRequest(
    val appVersion: String? = null,
    /** Одноразовый код из адреса возврата, живёт 60 секунд. */
    val code: String = "",
    val codeVerifier: String = "",
)

/** Коротко об артисте из Википедии. */
@Serializable data class ArtistAbout(
    val active: ActiveYears? = null,
    /** До трёх жанров. */
    val genres: List<String> = emptyList(),
    /** Группа, а не человек. */
    val group: Boolean = false,
    /** Язык статьи: `ru` или `en`. */
    val lang: String = "",
    /** Город рождения или основания. */
    val origin: String? = null,
    /** Начало статьи: несколько предложений, без ударений. */
    val summary: String = "",
    /** Статья целиком — «Читать дальше». */
    val url: String = "",
)

/** Страница артиста. */
@Serializable data class ArtistDetail(
    val artist: ArtistSummary,
    val follow: FollowState? = null,
    val related: List<ArtistSummary> = emptyList(),
    val releases: Releases,
    val topTracks: List<Track> = emptyList(),
    /** Сколько треков дискографии уже на сервере («скачано 48 из 132»). */
    val tracksOnServer: Int = 0,
    val tracksTotal: Int = 0,
    /** Анонсированные релизы («Скоро»), ближайшие первыми. В `releases` их нет. */
    val upcoming: List<UpcomingRelease>? = null,
)

/** Ответ `GET /api/artists/{id}/about`. `about: null` — статьи нет, блока нет. */
@Serializable data class ArtistInfo(
    val about: ArtistAbout? = null,
    val artistId: String = "",
)

@Serializable data class ArtistRef(
    val id: String,
    val name: String = "",
)

@Serializable(with = ArtistRole.S::class)
enum class ArtistRole(override val raw: String) : Raw {
    Main("main"), Featured("featured"), Unknown("unknown");
    object S : RawSerializer<ArtistRole>("ArtistRole", entries, Unknown)
}

/** Карточка артиста в списках. */
@Serializable data class ArtistSummary(
    val albumsCount: Int? = null,
    val deezerId: Long? = null,
    val fans: Int? = null,
    val followed: Boolean = false,
    val id: String,
    val image: ImageSet? = null,
    val name: String = "",
)

/** Кодек аудиофайла. Хранится в `audio_files.codec`. */
@Serializable(with = AudioCodec.S::class)
enum class AudioCodec(override val raw: String) : Raw {
    Opus("opus"), Vorbis("vorbis"), Aac("aac"), Mp3("mp3"), Flac("flac"), Alac("alac"), Pcm("pcm"), Unknown("unknown");
    object S : RawSerializer<AudioCodec>("AudioCodec", entries, Unknown)
}

/** Контейнер аудиофайла. Хранится в `audio_files.container`. */
@Serializable(with = AudioContainer.S::class)
enum class AudioContainer(override val raw: String) : Raw {
    Ogg("ogg"), Webm("webm"), Mp4("mp4"), Mp3("mp3"), Flac("flac"), Wav("wav"), Unknown("unknown");
    object S : RawSerializer<AudioContainer>("AudioContainer", entries, Unknown)
}

/** Есть ли аудио записи на сервере. Интерфейс показывает это значками. */
@Serializable(with = AudioStatus.S::class)
enum class AudioStatus(override val raw: String) : Raw {
    None("none"), Queued("queued"), Acquiring("acquiring"), Ready("ready"), Disputed("disputed"), Unavailable("unavailable"), Failed("failed"), Unknown("unknown");
    object S : RawSerializer<AudioStatus>("AudioStatus", entries, Unknown)
}

/** Какие способы входа включены на сервере. */
@Serializable data class AuthProviders(
    /** Публичное демо: на экране входа — «Войти в демо» без пароля (`POST /api/auth/demo`). */
    val demo: Boolean? = null,
    /** Свои аккаунты: форма логина и пароля. */
    val local: Boolean = false,
    val oidc: OidcProvider? = null,
    /** Включён ли аварийный вход паролем из `.env`. */
    val password: Boolean = false,
    /** Провайдеры OIDC в порядке кнопок. */
    val providers: List<OidcProvider> = emptyList(),
    /** Первый запуск: людей ещё нет, экран входа предлагает создать администратора. */
    val setup: Boolean = false,
)

/** Как открыта текущая сессия. */
@Serializable(with = AuthVia.S::class)
enum class AuthVia(override val raw: String) : Raw {
    Oidc("oidc"), Password("password"), Device("device"), Local("local"), Unknown("unknown");
    object S : RawSerializer<AuthVia>("AuthVia", entries, Unknown)
}

/** «Не рекомендовать»: трек или артист. */
@Serializable data class BlockedItem(
    val artist: ArtistSummary? = null,
    val createdAt: String = "",
    val id: String,
    val kind: BlockedKind = BlockedKind.Unknown,
    val track: Track? = null,
)

@Serializable(with = BlockedKind.S::class)
enum class BlockedKind(override val raw: String) : Raw {
    Track("track"), Artist("artist"), Unknown("unknown");
    object S : RawSerializer<BlockedKind>("BlockedKind", entries, Unknown)
}

@Serializable data class BlockedList(
    val items: List<BlockedItem> = emptyList(),
)

/** Артист-ориентир («как Скриптонит») или исключение («без Моргенштерна»). */
@Serializable data class BriefArtist(
    /** Найденный артист каталога; `None` — не нашли. */
    val id: String? = null,
    /** Имя артиста в каталоге (или как написано, если не нашли). */
    val name: String = "",
    /** Как написал человек: «Скриптонита». */
    val said: String = "",
)

/** Адрес для окна браузера: действует один раз и недолго. */
@Serializable data class BrowserTicket(
    /** Путь на этом сервере. */
    val url: String = "",
)

/** Наша сущность для id Deezer: поле `type` говорит, какая. */
@Serializable(with = CatalogEntity.S::class)
sealed interface CatalogEntity {
    data class Artist(val v: rest.daly.wave.api.ArtistSummary) : CatalogEntity
    data class Album(val v: rest.daly.wave.api.AlbumSummary) : CatalogEntity
    data class Track(val v: rest.daly.wave.api.Track) : CatalogEntity
    data class Unknown(val tag: String) : CatalogEntity

    object S : TaggedSerializer<CatalogEntity>("CatalogEntity", "type") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "artist" -> Artist(o.to())
            "album" -> Album(o.to())
            "track" -> Track(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: CatalogEntity) = when (v) {
            is Artist -> "artist" to v.v.json()
            is Album -> "album" to v.v.json()
            is Track -> "track" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

/** Качество по сотовой сети: «Обычное» или «Экономия» — Opus 64 кбит/с. */
@Serializable(with = CellularQuality.S::class)
enum class CellularQuality(override val raw: String) : Raw {
    Normal("normal"), Saver("saver"), Unknown("unknown");
    object S : RawSerializer<CellularQuality>("CellularQuality", entries, Unknown)
}

/** Чарт целиком: треки по местам, альбомы и артисты — по трекам чарта. */
@Serializable data class ChartDetail(
    /** Альбомы и EP, чьи треки стоят выше всего. */
    val albums: List<AlbumSummary> = emptyList(),
    /** Артисты, чьи треки стоят выше всего. */
    val artists: List<ArtistSummary> = emptyList(),
    val chart: ChartSummary,
    /** По местам: первый — №1. */
    val tracks: List<Track> = emptyList(),
    /** Чарт собирается прямо сейчас: стоит спросить ещё раз через несколько секунд. */
    val updating: Boolean = false,
)

@Serializable(with = ChartKind.S::class)
enum class ChartKind(override val raw: String) : Raw {
    Country("country"), World("world"), Genre("genre"), Unknown("unknown");
    object S : RawSerializer<ChartKind>("ChartKind", entries, Unknown)
}

@Serializable data class ChartList(
    val items: List<ChartSummary> = emptyList(),
)

/** Чарт в списке. */
@Serializable data class ChartSummary(
    /** `ru`, `world`, `genre-116`. */
    val id: String,
    val image: ImageSet? = null,
    val kind: ChartKind = ChartKind.Unknown,
    /** По-русски; интерфейс переводит по `id`. */
    val title: String = "",
    /** Когда чарт собран. `null` — ещё ни разу. */
    val updatedAt: String? = null,
)

/** Кандидат в клипы из выдачи YouTube с оценкой загрузчика. */
@Serializable data class ClipCandidate(
    val channel: String? = null,
    val durationS: Double? = null,
    /** Почему не годится; нет — годится. */
    val rejected: List<String>? = null,
    val score: Double? = null,
    /**
     * Чей канал: `artist` (исполнителя), `official` (проверенный, с пометкой клипа), `vevo`,
     * `label` (лейбла альбома); нет — чужой.
     */
    val source: String? = null,
    val title: String? = null,
    val videoId: String = "",
    val views: Long? = null,
)

/** Выбор администратора. */
@Serializable(with = ClipChoice.S::class)
sealed interface ClipChoice {
    /** Закрепить ролик из кандидатов. */
    @Serializable data class Video(
        val videoId: String = "",
    ) : ClipChoice
    /** Закрепить ролик по ссылке YouTube. */
    @Serializable data class Url(
        val url: String = "",
    ) : ClipChoice
    /** Без клипа: показывать обложку и больше не искать. */
    data object None : ClipChoice
    /** Снять выбор и найти лучший заново. */
    data object Auto : ClipChoice
    /** Оставить нынешний клип (жалобы разобраны). */
    data object Keep : ClipChoice
    /** Обновить кандидатов. */
    data object Search : ClipChoice
    data class Unknown(val tag: String) : ClipChoice

    object S : TaggedSerializer<ClipChoice>("ClipChoice", "action") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "video" -> o.to<Video>()
            "url" -> o.to<Url>()
            "none" -> None
            "auto" -> Auto
            "keep" -> Keep
            "search" -> Search
            else -> Unknown(tag)
        }
        override fun write(v: ClipChoice) = when (v) {
            is Video -> "video" to v.json()
            is Url -> "url" to v.json()
            is None -> "none" to null
            is Auto -> "auto" to null
            is Keep -> "keep" to null
            is Search -> "search" to null
            is Unknown -> v.tag to null
        }
    }
}

@Serializable data class ClipList(
    /** В порядке запроса; неизвестные треки пропущены. */
    val items: List<TrackClip> = emptyList(),
)

/** Кусок клипа `[video_start_ms, video_end_ms)` на своей прямой. */
@Serializable data class ClipSegment(
    val offsetMs: Int = 0,
    val rate: Double = 0.0,
    val videoEndMs: Int = 0,
    val videoStartMs: Int = 0,
)

/**
 * Клип целиком в такт с треком: позиция трека = `offset_ms` + позиция видео × `rate`.
 * Сценка посреди клипа или вырезанный куплет сдвигают остаток — тогда кусков несколько
 * (`segments`), у каждого своя прямая; `offset_ms` и `rate` — у самого длинного.
 */
@Serializable data class ClipSync(
    val offsetMs: Int = 0,
    val rate: Double = 0.0,
    /** Пусто — весь клип на одной прямой. */
    val segments: List<ClipSegment>? = null,
)

/** Клип трека для листа «Клип». */
@Serializable data class ClipView(
    /** Может выбирать клип (администратор). Остальные — только «Скрыть клип». */
    val canChoose: Boolean = false,
    /** Администратору: кандидаты последнего поиска (до 8), годные первыми. */
    val candidates: List<ClipCandidate> = emptyList(),
    val channel: String? = null,
    /** Этот человек скрыл нынешний клип у себя. */
    val hidden: Boolean = false,
    /** Выбор администратора: закреплён ролик или «без клипа». Автопоиск его не меняет. */
    val pinned: Boolean = false,
    /** Администратору: сколько человек скрыли нынешний клип. */
    val reports: Int = 0,
    /** Администратору: ищутся кандидаты. */
    val searching: Boolean = false,
    /** Чей канал (см. [`ClipCandidate::source`]); `pinned` — выбрал администратор. */
    val source: String? = null,
    /** `ready` — есть (ссылка в `url`), `pending` — ищется или режется, `none` — нет. */
    val state: VideoState = VideoState.Unknown,
    val trackId: String = "",
    val url: String? = null,
    val videoId: String? = null,
    val videoTitle: String? = null,
)

/**
 * Подготовить видео ленты: клипы и живые обложки этих треков ставятся в очередь, готовые —
 * со ссылками.
 */
@Serializable data class ClipsRequest(
    /** До 20 треков. */
    val trackIds: List<String> = emptyList(),
)

/** Подтверждение команды: клиент шлёт его с `to` (кому), сервер доставляет с `from` (от кого). */
@Serializable data class ConnectAck(
    /** Машинная причина: `offline` (устройства нет в сети), `failed`, `unsupported`. */
    val error: String? = null,
    val from: String? = null,
    val id: String,
    val ok: Boolean = false,
    val to: String? = null,
)

/**
 * Активным стало другое устройство (или то же после переподключения). Прежнее активное
 * останавливает звук и становится пультом; при переносе `to` берёт `state` и продолжает.
 */
@Serializable data class ConnectActive(
    val deviceId: String? = null,
    /** Кто был активным до этого. */
    val from: String? = null,
    val state: PlaybackState? = null,
    /** Перенос воспроизведения: новое активное устройство продолжает `state`. */
    val transfer: Boolean = false,
)

/** Что устройство умеет — пульт прячет то, чего нет. */
@Serializable data class ConnectCapabilities(
    /** Режим переходов «Диджей» (движок приложения). */
    val dj: Boolean? = null,
    /** Только пульт: звук здесь не играет (часы), перенести сюда воспроизведение нельзя. */
    val remote: Boolean? = null,
    /** Громкость меняется из приложения (у Safari на iPhone — только кнопками телефона). */
    val volume: Boolean? = null,
)

/** Команда от устройства `from`: выполнить и ответить `connect.ack`. */
@Serializable data class ConnectCommand(
    val command: RemoteCommand,
    val from: String = "",
    val id: String,
)

/** Устройство в списке «Где играть». */
@Serializable data class ConnectDevice(
    /** Звук играет здесь (даже если устройство пропало из сети). */
    val active: Boolean = false,
    val appVersion: String? = null,
    val capabilities: ConnectCapabilities,
    /** Где играть музыку, выбранную на этом устройстве, пока она играет на другом. */
    val choice: PlayChoice? = null,
    val id: String,
    val kind: ConnectKind = ConnectKind.Unknown,
    val lastSeenAt: String = "",
    /** Медиаплеер (компьютер у колонок): пока звук на нём, выбор на других устройствах идёт сюда. */
    val mediaPlayer: Boolean? = null,
    val name: String = "",
    /** Соединение открыто и устройство напоминало о себе за последние 15 с. */
    val online: Boolean = false,
    val platform: Platform = Platform.Unknown,
)

/** `PATCH /api/devices/{id}`: настройки устройства; не заданное не меняется. */
@Serializable data class ConnectDevicePatch(
    val choice: PlayChoice? = null,
    val mediaPlayer: Boolean? = null,
)

/** Список устройств: активное — первым, затем в сети, затем недавние. */
@Serializable data class ConnectDevices(
    val activeDeviceId: String? = null,
    val devices: List<ConnectDevice> = emptyList(),
)

/** `connect.handoff`: музыку подхватили (`transferred`) или предлагают подхватить на устройстве `to`. */
@Serializable data class ConnectHandoff(
    val from: String = "",
    /** Имя наушников («AirPods Захара»), если причина — они. */
    val output: String? = null,
    /** Продолжить со звуком (на прежнем устройстве музыка играла). */
    val play: Boolean = false,
    val reason: HandoffReason = HandoffReason.Unknown,
    val to: String = "",
    /** Перенос уже сделан (режим «Сразу»); иначе — предложение «Продолжить здесь?». */
    val transferred: Boolean = false,
)

/** Первое сообщение устройства после `hello` сервера: кто оно. Повторяется после каждого переподключения. */
@Serializable data class ConnectHello(
    val appVersion: String? = null,
    val capabilities: ConnectCapabilities? = null,
    /** Постоянный id приложения или id вкладки; до 64 символов. */
    val deviceId: String = "",
    val kind: ConnectKind = ConnectKind.Unknown,
    /** Имя для списка. У приложений сервер берёт имя устройства из входа («MacBook Pro Захара»). */
    val name: String = "",
    val platform: Platform = Platform.Unknown,
)

/** Вид устройства — для значка в списке. */
@Serializable(with = ConnectKind.S::class)
enum class ConnectKind(override val raw: String) : Raw {
    Web("web"), Laptop("laptop"), Desktop("desktop"), Phone("phone"), Tablet("tablet"), Watch("watch"), Tv("tv"), Unknown("unknown");
    object S : RawSerializer<ConnectKind>("ConnectKind", entries, Unknown)
}

/**
 * `connect.learned`: две одинаковые поправки подряд — сервер запомнил, где играть выбранное на `from`,
 * пока звук на `to` (на 12 часов или до обратной поправки).
 */
@Serializable data class ConnectLearned(
    val from: String = "",
    /** Играть на `from` (иначе — на `to`). */
    val here: Boolean = false,
    val to: String = "",
    val until: String = "",
)

/** `GET /api/devices`: устройства и последнее состояние. */
@Serializable data class ConnectOverview(
    val activeDeviceId: String? = null,
    val devices: List<ConnectDevice> = emptyList(),
    val state: PlaybackState? = null,
)

/** Музыку выбрали на этом устройстве — где ей играть, решает сервер ([`ConnectSend::pick`]). */
@Serializable data class ConnectPick(
    /** Здесь подключены наушники. */
    val headphones: Boolean? = null,
)

/**
 * `connect.placed`: где заиграет музыка, выбранная командой с `pick`. `here` — на этом устройстве:
 * пульт включает её сам (активное уже стало им, прежнее остановится).
 */
@Serializable data class ConnectPlaced(
    /** Где заиграет. */
    val deviceId: String = "",
    val here: Boolean = false,
    /** Id команды. */
    val id: String,
    /** Второе устройство пары — для «Включить на …». */
    val other: String = "",
    val reason: PlaceReason = PlaceReason.Unknown,
)

/** Зачем приложение открывает окно провайдера: дать доступ к общему списку друзей или привязать вход. */
@Serializable(with = ConnectPurpose.S::class)
enum class ConnectPurpose(override val raw: String) : Raw {
    Friends("friends"), Link("link"), Unknown("unknown");
    object S : RawSerializer<ConnectPurpose>("ConnectPurpose", entries, Unknown)
}

/** Окно провайдера из приложения, без нового входа и новой сессии. */
@Serializable data class ConnectRequest(
    val purpose: ConnectPurpose = ConnectPurpose.Unknown,
    /** Куда вернуть: `dalywave://auth` или `http://127.0.0.1:<порт>/callback`, как у входа. */
    val redirectUri: String = "",
    /** Возвращается приложению без изменений. */
    val state: String? = null,
)

/** Команда устройству `to`. Ответ — `connect.ack` с тем же `id`. */
@Serializable data class ConnectSend(
    val command: RemoteCommand,
    val id: String,
    val pick: ConnectPick? = null,
    val to: String = "",
)

/** Снимок активного устройства — всем устройствам человека. */
@Serializable data class ConnectState(
    val deviceId: String = "",
    val state: PlaybackState,
)

/** «Перенести воспроизведение»: устройство `to` продолжит с того же места с той же очередью. */
@Serializable data class ConnectTransfer(
    /** Если задан — ответ `connect.ack` с этим `id` (например, `offline`, если устройства нет в сети). */
    val id: String? = null,
    /** Играть ли после переноса; не задано — как было. */
    val play: Boolean? = null,
    val to: String = "",
)

/** Откуда запущено. */
@Serializable(with = ContextType.S::class)
enum class ContextType(override val raw: String) : Raw {
    Album("album"), Playlist("playlist"), Artist("artist"), Wave("wave"), Radio("radio"), Mix("mix"), Search("search"), Library("library"), Queue("queue"), Remote("remote"), Unknown("unknown");
    object S : RawSerializer<ContextType>("ContextType", entries, Unknown)
}

/** Человек и что он делал. Один человек — одна строка, роли по порядку важности. */
@Serializable data class CreditPerson(
    /**
     * Артист каталога, если MusicBrainz знает его страницу в Deezer: нажатие ведёт к его трекам.
     * `null` — просто имя.
     */
    val artistId: String? = null,
    /** id в MusicBrainz. */
    val id: String,
    val name: String = "",
    val roles: List<CreditRole> = emptyList(),
)

/** Роль в работе над треком (отношения MusicBrainz). */
@Serializable(with = CreditRole.S::class)
enum class CreditRole(override val raw: String) : Raw {
    Writer("writer"), Composer("composer"), Lyricist("lyricist"), Arranger("arranger"), Producer("producer"), Engineer("engineer"), Recording("recording"), Mix("mix"), Mastering("mastering"), Programming("programming"), Unknown("unknown");
    object S : RawSerializer<CreditRole>("CreditRole", entries, Unknown)
}

@Serializable data class DayPartShare(
    /** `morning` (5–12), `day` (12–17), `evening` (17–23), `night`. */
    val part: String = "",
    /** Доля времени прослушивания, 0..1. */
    val share: Double = 0.0,
)

/** Что искать в Deezer по его id. */
@Serializable(with = DeezerKind.S::class)
enum class DeezerKind(override val raw: String) : Raw {
    Artist("artist"), Album("album"), Track("track"), Unknown("unknown");
    object S : RawSerializer<DeezerKind>("DeezerKind", entries, Unknown)
}

/** Вход в общий аккаунт публичного демо — без логина и пароля. */
@Serializable data class DemoLogin(
    /** Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения. */
    val app: Boolean? = null,
)

/** Телевизор входит в демо без подтверждения на телефоне: свой код из `/api/auth/tv/code`. */
@Serializable data class DemoTvLogin(
    /** `deviceCode` из `/api/auth/tv/code`; сессию телевизор забирает обычным `/api/auth/tv/token`. */
    val deviceCode: String = "",
)

/**
 * Что понято из описания: по этому собирается плейлист. Отдаётся в предпросмотре и приходит обратно
 * в «Ещё в том же духе» и при сохранении — повторно запрос не разбирается.
 */
@Serializable data class DescribeBrief(
    val activity: WaveActivity? = null,
    /** Жанры, которых не надо («без попсы»). */
    val avoidGenres: List<String>? = null,
    val character: WaveCharacter? = null,
    /** Число треков («20 треков»). */
    val count: Int? = null,
    /**
     * В описании есть конкретика — жанр, ориентир или своё слово о звуке: подбор держится описания,
     * а вкус только подмешивается. Без неё («40 минут для зала») — подбор из своего вкуса под настройки.
     */
    val focused: Boolean? = null,
    /** Жанры: `phonk`, `indie`, `rap` … */
    val genres: List<String>? = null,
    val language: WaveLanguage? = null,
    /** Ориентиры: «как Скриптонит». */
    val like: List<BriefArtist>? = null,
    /** Длительность, минут («40 минут», «на час»). */
    val minutes: Int? = null,
    val mood: WaveMood? = null,
    /** «Без мата». */
    val noExplicit: Boolean? = null,
    /** «Без медляков». */
    val noSlow: Boolean? = null,
    /** Обстановка словами для названия: «для зала», «под дождь». */
    val scene: String? = null,
    /** Текст для поиска по звучанию (CLAP): то, что описывает звук. */
    val sound: String? = null,
    /** Описание как есть. */
    val text: String? = null,
    /** Исключённые артисты: «без Моргенштерна». */
    val without: List<BriefArtist>? = null,
)

/** «Ещё в том же духе» для предпросмотра: следующие треки после `afterTrackId` без уже показанных. */
@Serializable data class DescribeMore(
    /** Последний трек списка — к нему подстраивается начало новых. */
    val afterTrackId: String? = null,
    val brief: DescribeBrief,
    /** 1–30, по умолчанию 10. */
    val count: Int? = null,
    /** Уже показанные треки. */
    val exclude: List<String>? = null,
)

/** Предпросмотр: название, описание и треки по порядку (плавно, как сет). */
@Serializable data class DescribePreview(
    val brief: DescribeBrief,
    /** «Без медляков · только русское»; пустая строка — описывать нечего. */
    val description: String = "",
    /** Длительность всех треков. */
    val durationMs: Int = 0,
    val items: List<WaveItem> = emptyList(),
    /** «Фонк для зала · 40 мин». */
    val title: String = "",
)

/**
 * Собрать плейлист по описанию. `exclude` — треки прошлой сборки («Пересобрать»): их сервер
 * постарается не повторять.
 */
@Serializable data class DescribeRequest(
    val exclude: List<String>? = null,
    /** 2–300 символов. */
    val text: String = "",
)

/** Добавленное «Ещё в том же духе»: id треков по порядку. */
@Serializable data class DescribedAdded(
    val trackIds: List<String> = emptyList(),
)

/** «Ещё в том же духе» для сохранённого плейлиста: сколько добавить в конец. */
@Serializable data class DescribedMore(
    /** 1–30, по умолчанию 10. */
    val count: Int? = null,
)

/** Настройки сохранённого плейлиста по описанию. */
@Serializable data class DescribedPatch(
    val weekly: Boolean = false,
)

/** Плейлист, собранный по описанию. */
@Serializable data class DescribedPlaylist(
    val brief: DescribeBrief,
    val playlistId: String = "",
    /** Когда неделя обновила его в последний раз. */
    val refreshedAt: String? = null,
    val weekly: Boolean = false,
)

/** Устройство с приложением: у каждого свой токен. */
@Serializable data class Device(
    val appVersion: String? = null,
    val createdAt: String = "",
    val id: String,
    val lastSeenAt: String? = null,
    val name: String = "",
    val platform: Platform = Platform.Unknown,
)

/** Закреплённое на устройстве. */
@Serializable data class DeviceDownload(
    val createdAt: String = "",
    val id: String,
    val kind: DownloadKind = DownloadKind.Unknown,
    val refId: String? = null,
    /** Треков в нём на сервере сейчас и всего. */
    val tracksReady: Int = 0,
    val tracksTotal: Int = 0,
)

@Serializable data class DeviceDownloadList(
    val items: List<DeviceDownload> = emptyList(),
)

/** Набор волны устройства после пересборки. Сами строки приходят синхронизацией (`deviceSets`). */
@Serializable data class DeviceSet(
    val builtAt: String = "",
    val favorites: Int = 0,
    val fresh: Int = 0,
    /** Ушло из набора: новое, которое уже сыграно, и то, что больше не подходит. */
    val removed: Int = 0,
)

/** Собрать набор волны для устройства: сколько треков любимого и нового поместится в запас. */
@Serializable data class DeviceSetRequest(
    /** 0–2000. */
    val favorites: Int = 0,
    /** 0–2000. */
    val fresh: Int = 0,
)

/** Что закрепить на устройстве. */
@Serializable(with = DownloadKind.S::class)
enum class DownloadKind(override val raw: String) : Raw {
    Track("track"), Album("album"), Playlist("playlist"), Artist("artist"), Liked("liked"), Unknown("unknown");
    object S : RawSerializer<DownloadKind>("DownloadKind", entries, Unknown)
}

/** Что докачивать на сервер по подписке на артиста. */
@Serializable data class DownloadPolicy(
    val albums: Boolean = false,
    /** Релизы, где главный артист альбома — другой (совместные, «участие»). */
    val appearsOn: Boolean = false,
    val compilations: Boolean = false,
    val eps: Boolean = false,
    /** Концертные записи (по названию релиза). */
    val live: Boolean = false,
    val singles: Boolean = false,
)

/** Качество загрузок на устройство. */
@Serializable(with = DownloadQuality.S::class)
enum class DownloadQuality(override val raw: String) : Raw {
    High("high"), Normal("normal"), Unknown("unknown");
    object S : RawSerializer<DownloadQuality>("DownloadQuality", entries, Unknown)
}

@Serializable data class Downloads(
    /** Платформы, для которых есть установщик; порядок — Mac, Mac Intel, Windows, Stream Deck */
    val apps: List<AppDownload> = emptyList(),
)

/** Копия плейлиста или микса — обычный плейлист человека. */
@Serializable data class DuplicatePlaylist(
    /** Название копии; без него — как у исходного. */
    val title: String? = null,
)

/** Можно ли встраивать плейлист на чужие сайты (`/embed/playlist/{id}`). По умолчанию — нет. */
@Serializable data class EmbedSettings(
    val embeddable: Boolean = false,
)

/** Почему прослушивание закончилось. */
@Serializable(with = EndReason.S::class)
enum class EndReason(override val raw: String) : Raw {
    Completed("completed"), Skipped("skipped"), Previous("previous"), Stopped("stopped"), Error("error"), Interrupted("interrupted"), Transferred("transferred"), Unknown("unknown");
    object S : RawSerializer<EndReason>("EndReason", entries, Unknown)
}

/** Тело любой ошибки API: `{ "error": { "code": "...", "message": "..." } }`. */
@Serializable data class ErrorBody(
    val error: ErrorInfo,
)

@Serializable data class ErrorInfo(
    /** Машинный код в snake_case: по нему интерфейс выбирает текст и действие. */
    val code: String = "",
    /** Понятный текст по-русски. */
    val message: String = "",
)

/** Пачка событий из приложения: до 500 каждого вида. */
@Serializable data class EventBatch(
    val feedback: List<FeedbackEvent>? = null,
    val plays: List<PlayEvent>? = null,
)

/** Итог приёма. Принятые и повторы приложение может удалить у себя; отклонённые повторять бессмысленно. */
@Serializable data class EventResult(
    val accepted: Int = 0,
    /** Уже были приняты раньше. */
    val duplicates: Int = 0,
    val rejected: List<RejectedEvent> = emptyList(),
)

/** Вариант этого подбора. */
@Serializable data class ExplainCandidate(
    /** Номер грани в `facets`, из которой пришёл вариант. */
    val facet: Int? = null,
    /** Оценка подбора (у отсеянных — нет): чем выше, тем ярче точка. */
    val score: Double? = null,
    val stage: ExplainStage = ExplainStage.Unknown,
    val trackId: String = "",
    val x: Double = 0.0,
    val y: Double = 0.0,
)

/** Грань вкуса на карте: облако с подписью. */
@Serializable data class ExplainFacet(
    val id: String,
    val label: String = "",
    /** Радиус облака. */
    val r: Double = 0.0,
    /** Доля вкуса, 0..1. */
    val weight: Double = 0.0,
    val x: Double = 0.0,
    val y: Double = 0.0,
)

/** Ближайший соперник выбранного. */
@Serializable data class ExplainRival(
    val artists: String = "",
    val title: String = "",
    val trackId: String = "",
    val x: Double = 0.0,
    val y: Double = 0.0,
)

/** Что стало с вариантом подбора. */
@Serializable(with = ExplainStage.S::class)
enum class ExplainStage(override val raw: String) : Raw {
    Ranked("ranked"), Picked("picked"), Dropped("dropped"), Unknown("unknown");
    object S : RawSerializer<ExplainStage>("ExplainStage", entries, Unknown)
}

/** Трек сессии до выбранного: линия того, что играло. */
@Serializable data class ExplainStep(
    val artists: String = "",
    val outcome: WaveFeedbackKind? = null,
    val title: String = "",
    val trackId: String = "",
    val x: Double = 0.0,
    val y: Double = 0.0,
)

/**
 * Формат выгрузки.
 *
 * `csv` — таблица «Артист, Трек, Альбом, ISRC, Длительность, Добавлено» (UTF-8 с BOM: её понимают
 * Excel, TuneMyMusic и Soundiiz); `m3u8` — список для плееров со ссылками на страницы треков;
 * `json` — всё с порядком, папками и датами; `zip` — вся медиатека отдельными файлами.
 */
@Serializable(with = ExportFormat.S::class)
enum class ExportFormat(override val raw: String) : Raw {
    Csv("csv"), M3u8("m3u8"), Json("json"), Zip("zip"), Unknown("unknown");
    object S : RawSerializer<ExportFormat>("ExportFormat", entries, Unknown)
}

/** Строка стека. */
@Serializable data class FailureFrame(
    /** Адрес в памяти: у Apple вместо имён, их Sentry находит по dSYM. */
    val address: Int? = null,
    val column: Int? = null,
    /** Файл сборки (`_nuxt/x.js`) или исходника (`Player.kt`). */
    val file: String? = null,
    val function: String? = null,
    val image: FailureImage? = null,
    val line: Int? = null,
    /** Класс: у Kotlin и C#. */
    val module: String? = null,
)

/** Загруженный в память файл программы. */
@Serializable data class FailureImage(
    /** Куда загружен. */
    val base: Int = 0,
    val name: String = "",
    val uuid: String = "",
)

@Serializable data class FeedbackEvent(
    val artistId: String? = null,
    val at: String = "",
    val clientEventId: String = "",
    val contextId: String? = null,
    val contextType: ContextType? = null,
    val kind: FeedbackKind = FeedbackKind.Unknown,
    val trackId: String? = null,
    val waveSessionId: String? = null,
)

@Serializable(with = FeedbackKind.S::class)
enum class FeedbackKind(override val raw: String) : Raw {
    Like("like"), Unlike("unlike"), Dislike("dislike"), Undislike("undislike"), NotNow("not_now"), MoreLikeThis("more_like_this"), PlaylistAdd("playlist_add"), QueueAdd("queue_add"), Replay("replay"), Unknown("unknown");
    object S : RawSerializer<FeedbackKind>("FeedbackKind", entries, Unknown)
}

/** Файл трека для загрузки на устройство. */
@Serializable data class FileLink(
    val codec: AudioCodec = AudioCodec.Unknown,
    val container: AudioContainer = AudioContainer.Unknown,
    val durationMs: Int = 0,
    val expiresAt: String = "",
    val fileId: String = "",
    val loudnessLufs: Double? = null,
    val mimeType: String = "",
    val recordingId: String = "",
    /** SHA-256 в hex, если известен. */
    val sha256: String? = null,
    /** Размер файла: по нему приложение проверяет скачанное. */
    val sizeBytes: Long = 0L,
    val trackId: String = "",
    val truePeakDb: Double? = null,
    /** Подписанная ссылка на файл; поддерживает `Range` — недокачанное продолжается. */
    val url: String = "",
    /** Огибающая для полосы прокрутки: 512 точек, 0..1000. */
    val waveform: List<Int>? = null,
)

@Serializable data class FileLinks(
    val items: List<FileLink> = emptyList(),
    /** Файла на сервере ещё нет: скачивание поставлено в очередь, спросить позже. */
    val pending: List<String> = emptyList(),
)

/** Ссылки на файлы треков: до 200 за раз. */
@Serializable data class FileLinksRequest(
    val trackIds: List<String> = emptyList(),
)

/** Новый импорт файлов: дальше файлы грузятся по одному, затем `finish`. */
@Serializable data class FilesImportRequest(
    val title: String? = null,
)

/** Подписаться или изменить подписку: только переданные поля. */
@Serializable data class FollowRequest(
    val downloadPolicy: DownloadPolicy? = null,
    /** Сообщать о новых релизах. */
    val notify: Boolean? = null,
)

/** Подписка на артиста. */
@Serializable data class FollowState(
    val followedAt: String = "",
    val notify: Boolean = false,
    val policy: DownloadPolicy,
)

@Serializable data class FollowedArtist(
    val artist: ArtistSummary,
    val followedAt: String = "",
    val notify: Boolean = false,
    val policy: DownloadPolicy,
    /** Сколько треков дискографии на сервере и сколько всего. */
    val tracksOnServer: Int = 0,
    val tracksTotal: Int = 0,
)

@Serializable data class FollowedArtistPage(
    val items: List<FollowedArtist> = emptyList(),
    val nextCursor: String? = null,
)

@Serializable data class Friend(
    val activity: FriendActivity? = null,
    val person: PersonRef,
    val since: String = "",
)

/** Что слушает (или слушал последним) друг. */
@Serializable data class FriendActivity(
    /** Сейчас — когда начался трек; последнее — когда слушал. */
    val at: String = "",
    val context: ActivityContext? = null,
    /** У друга открыто «Слушать вместе»: код для `/jam/{code}`. */
    val jamCode: String? = null,
    /** Играет прямо сейчас; иначе — последнее, что слушал, в `at`. */
    val now: Boolean = false,
    val track: Track,
)

/** Друг начал слушать другое (или перестал). */
@Serializable data class FriendActivityEvent(
    val activity: FriendActivity? = null,
    val userId: String = "",
)

/** Друзья (слушающие сейчас — первыми) и запросы. */
@Serializable data class FriendList(
    val friends: List<Friend> = emptyList(),
    /** Ждут моего ответа. */
    val incoming: List<FriendRequest> = emptyList(),
    /** Я отправил, ответа нет. */
    val outgoing: List<FriendRequest> = emptyList(),
    /** Люди из общего списка, которых в этом DalyWave нет. Действия с ними — по тем же адресам. */
    val outside: List<OutsideFriend> = emptyList(),
    val shared: SharedFriends,
)

/** Страница друга. */
@Serializable data class FriendProfile(
    val activity: FriendActivity? = null,
    /** Ваши общие артисты: кого слушаете оба, самые общие первыми. */
    val commonArtists: List<ArtistSummary> = emptyList(),
    val person: PersonRef,
    /** Его плейлисты, открытые друзьям. */
    val playlists: List<PlaylistSummary> = emptyList(),
    val relation: Relation = Relation.Unknown,
    /** Друзья с этого момента (только у друзей). */
    val since: String? = null,
    val tasteMatch: TasteMatch? = null,
    /** Топ артистов за 30 дней. */
    val topArtists: List<FriendTopArtist> = emptyList(),
)

@Serializable data class FriendRequest(
    val createdAt: String = "",
    val person: PersonRef,
)

/** Чем закончился запрос: отправлен или (встречный уже был) — сразу друзья. */
@Serializable data class FriendRequestResult(
    val relation: Relation = Relation.Unknown,
)

/** Артист в топе друга за месяц. */
@Serializable data class FriendTopArtist(
    val artist: ArtistSummary,
    val plays: Int = 0,
)

/** Друзья или запросы изменились: перечитать список. */
@Serializable data class FriendsChange(
    /** Что поменялось: `requests`, `friends`, `privacy`. */
    val what: String = "",
)

/**
 * «Подхват на другом устройстве»: наушники перешли с компьютера на телефон (или телефон открыли, пока
 * компьютер заблокирован) — музыка за ними. По умолчанию — предложение: ложный перенос (наушники просто
 * сели) останавливает музыку там, где её слушали, а предложение стоит одного нажатия.
 */
@Serializable(with = HandoffMode.S::class)
enum class HandoffMode(override val raw: String) : Raw {
    Off("off"), Suggest("suggest"), Auto("auto"), Unknown("unknown");
    object S : RawSerializer<HandoffMode>("HandoffMode", entries, Unknown)
}

/** Почему музыка переходит. */
@Serializable(with = HandoffReason.S::class)
enum class HandoffReason(override val raw: String) : Raw {
    Headphones("headphones"), Away("away"), Unknown("unknown");
    object S : RawSerializer<HandoffReason>("HandoffReason", entries, Unknown)
}

@Serializable data class Health(
    val db: HealthStatus = HealthStatus.Unknown,
    val status: HealthStatus = HealthStatus.Unknown,
    /** Сколько секунд работает процесс API. */
    val uptimeS: Int = 0,
    val version: String = "",
)

@Serializable(with = HealthStatus.S::class)
enum class HealthStatus(override val raw: String) : Raw {
    Ok("ok"), Error("error"), Unknown("unknown");
    object S : RawSerializer<HealthStatus>("HealthStatus", entries, Unknown)
}

@Serializable data class Hello(
    /** Как часто сервер шлёт ping-кадры WebSocket. Без ответа за два интервала соединение закрывается. */
    val heartbeatMs: Int = 0,
    val serverTime: String = "",
    val sessionId: String = "",
    val userId: String = "",
)

@Serializable data class HistoryDay(
    val day: String = "",
    val plays: Int = 0,
)

/** Дни с прослушиваниями, новые первыми. */
@Serializable data class HistoryDays(
    val days: List<HistoryDay> = emptyList(),
)

@Serializable data class HistoryItem(
    val contextId: String? = null,
    /** Название источника: альбом, плейлист, артист; у волны, радио и поиска — нет. */
    val contextTitle: String? = null,
    val contextType: ContextType? = null,
    val endReason: EndReason = EndReason.Unknown,
    val id: String,
    /** Из истории Spotify (импорт архива). */
    val imported: Boolean? = null,
    val playedMs: Int = 0,
    val startedAt: String = "",
    val track: Track,
)

@Serializable data class HistoryPage(
    val items: List<HistoryItem> = emptyList(),
    val nextCursor: String? = null,
)

/** Пустые полки не приходят. */
@Serializable data class Home(
    val generatedAt: String = "",
    val shelves: List<Shelf> = emptyList(),
)

/** Откуда место отрывка. */
@Serializable(with = HookFrom.S::class)
enum class HookFrom(override val raw: String) : Raw {
    Analysis("analysis"), Estimate("estimate"), Preview("preview"), Unknown("unknown");
    object S : RawSerializer<HookFrom>("HookFrom", entries, Unknown)
}

@Serializable data class HubCodeRequest(
    /** Код авторизации, который телевизор получил от Хаба */
    val code: String = "",
    val codeVerifier: String = "",
    /** Имя устройства в «Доступе» */
    val name: String = "",
    val platform: Platform = Platform.Unknown,
)

@Serializable data class HubComputer(
    val hubUrl: String = "",
    val machineId: String = "",
    val sub: String = "",
    /** Токен агента; показывается один раз */
    val token: String = "",
    val tunnelUrl: String = "",
)

@Serializable data class HubComputerRequest(
    /** Постоянный номер установки: повторная привязка обновит компьютер, а не добавит второй */
    val fingerprint: String = "",
    val name: String = "",
    val os: String = "",
)

@Serializable data class HubToken(
    /** `dwd_…`; показывается один раз */
    val token: String = "",
)

/** Картинка в трёх размерах. */
@Serializable data class ImageSet(
    /** 1000×1000. */
    val large: String = "",
    /** 500×500. */
    val medium: String = "",
    /** 250×250. */
    val small: String = "",
)

/** Кандидат Deezer для позиции, которая нашлась неуверенно. */
@Serializable data class ImportCandidate(
    val album: String? = null,
    val artist: String = "",
    val deezerId: Long = 0L,
    val durationMs: Int? = null,
    /** Оценка совпадения 0..1. */
    val score: Double = 0.0,
    val title: String = "",
)

/** Загруженный файл: формат и что с ним стало. */
@Serializable data class ImportFileInfo(
    val bitDepth: Int? = null,
    val bitrateKbps: Int? = null,
    val codec: String? = null,
    /** Файл не прочитался: почему. */
    val error: String? = null,
    val lossless: Boolean? = null,
    val name: String? = null,
    val sampleRate: Int? = null,
    val sizeBytes: Long? = null,
    /** Стал основным файлом записи (лучше прежнего). */
    val upgraded: Boolean? = null,
    /** Отпечаток совпал с превью Deezer; `null` — сравнить было не с чем. */
    val verified: Boolean? = null,
)

@Serializable data class ImportItem(
    val album: String? = null,
    /** Как позиция называлась в источнике. */
    val artist: String = "",
    /** Лучшие кандидаты, если найти уверенно не вышло. */
    val candidates: List<ImportCandidate> = emptyList(),
    val confidence: Double? = null,
    val file: ImportFileInfo? = null,
    val id: String,
    val kind: ImportItemKind = ImportItemKind.Unknown,
    val liked: Boolean = false,
    /** Сколько раз позиция встречается в истории прослушиваний. */
    val plays: Int = 0,
    val position: Int = 0,
    val status: ImportItemStatus = ImportItemStatus.Unknown,
    val title: String = "",
    val track: Track? = null,
)

/** Исправить позицию: выбрать трек (наш id из поиска или кандидат Deezer) или пропустить. */
@Serializable data class ImportItemFix(
    val albumId: String? = null,
    val artistId: String? = null,
    val deezerId: Long? = null,
    /** Не искать больше: позиция пропускается. */
    val skip: Boolean? = null,
    val trackId: String? = null,
)

@Serializable(with = ImportItemKind.S::class)
enum class ImportItemKind(override val raw: String) : Raw {
    Track("track"), Album("album"), Artist("artist"), File("file"), Unknown("unknown");
    object S : RawSerializer<ImportItemKind>("ImportItemKind", entries, Unknown)
}

@Serializable data class ImportItemPage(
    val items: List<ImportItem> = emptyList(),
    val nextCursor: String? = null,
)

@Serializable(with = ImportItemStatus.S::class)
enum class ImportItemStatus(override val raw: String) : Raw {
    Pending("pending"), Matched("matched"), Unmatched("unmatched"), Skipped("skipped"), Unknown("unknown");
    object S : RawSerializer<ImportItemStatus>("ImportItemStatus", entries, Unknown)
}

/** Что импортируется. Хранится в `imports.kind`. */
@Serializable(with = ImportKind.S::class)
enum class ImportKind(override val raw: String) : Raw {
    Text("text"), Csv("csv"), M3u("m3u"), Files("files"), SpotifyArchive("spotify_archive"), Yandex("yandex"), YoutubePlaylist("youtube_playlist"), YoutubeTakeout("youtube_takeout"), Unknown("unknown");
    object S : RawSerializer<ImportKind>("ImportKind", entries, Unknown)
}

@Serializable data class ImportList(
    val items: List<ImportSummary> = emptyList(),
)

/** Шаг импорта: файлы ещё грузятся → сопоставление с каталогом → раскладка в медиатеку → готово. */
@Serializable(with = ImportPhase.S::class)
enum class ImportPhase(override val raw: String) : Raw {
    Uploading("uploading"), Matching("matching"), Applying("applying"), Done("done"), Unknown("unknown");
    object S : RawSerializer<ImportPhase>("ImportPhase", entries, Unknown)
}

/** Что добавилось в медиатеку. */
@Serializable data class ImportStats(
    val albums: Int? = null,
    val artists: Int? = null,
    /** Принятых файлов. */
    val files: Int? = null,
    val likes: Int? = null,
    val playlistTracks: Int? = null,
    val playlists: Int? = null,
    /** Прослушиваний из истории. */
    val plays: Int? = null,
    /** Файлов, заменивших копию хуже качеством. */
    val upgraded: Int? = null,
)

@Serializable(with = ImportStatus.S::class)
enum class ImportStatus(override val raw: String) : Raw {
    Running("running"), Done("done"), Failed("failed"), Cancelled("cancelled"), Unknown("unknown");
    object S : RawSerializer<ImportStatus>("ImportStatus", entries, Unknown)
}

@Serializable data class ImportSummary(
    val createdAt: String = "",
    val error: String? = null,
    val finishedAt: String? = null,
    val id: String,
    val kind: ImportKind = ImportKind.Unknown,
    val matched: Int = 0,
    val phase: ImportPhase = ImportPhase.Unknown,
    /** Плейлист, куда легли треки списка. */
    val playlistId: String? = null,
    /** Разобрано (найдено, не найдено или пропущено). */
    val processed: Int = 0,
    val stats: ImportStats,
    val status: ImportStatus = ImportStatus.Unknown,
    val title: String = "",
    /** Позиций для сопоставления. */
    val total: Int = 0,
    /** Ждут проверки. */
    val unmatched: Int = 0,
)

/** Куда кладётся найденное из списка. */
@Serializable(with = ImportTarget.S::class)
enum class ImportTarget(override val raw: String) : Raw {
    Likes("likes"), Playlist("playlist"), Library("library"), Unknown("unknown");
    object S : RawSerializer<ImportTarget>("ImportTarget", entries, Unknown)
}

/** Приглашение по ссылке: что оно даст. */
@Serializable data class InviteInfo(
    val expiresAt: String = "",
    val roles: List<Role> = emptyList(),
)

/**
 * Ссылка «Добавить в друзья»: кто откроет её, станет другом сразу. Если список общий, ссылка ведёт к
 * провайдеру и годится для всех его приложений.
 */
@Serializable data class InviteLink(
    val code: String = "",
    /** Полный адрес для QR-кода и «Поделиться». */
    val url: String = "",
)

/** Сессия глазами хозяина. */
@Serializable data class Jam(
    val code: String = "",
    val createdAt: String = "",
    /** Закроется сама, если до этого времени ничего не произойдёт. */
    val expiresAt: String = "",
    val guests: List<JamGuest> = emptyList(),
    val id: String,
    /** Ждущие одобрения и добавленные (для подписи «добавил Миша» в очереди), новые первыми. */
    val requests: List<JamRequest> = emptyList(),
    val settings: JamSettings,
    /** Ссылка для гостей (и QR-кода). */
    val url: String = "",
)

/** `POST /api/jam/guest/queue`. */
@Serializable data class JamAdd(
    val trackId: String = "",
)

/**
 * `jam.changed`: участники, настройки или треки гостей изменились — перечитать. `ended` — сессия
 * закрыта; `removed` — этого гостя убрал хозяин.
 */
@Serializable data class JamChanged(
    val ended: Boolean? = null,
    val jamId: String = "",
    val removed: String? = null,
)

/** Участник сессии. */
@Serializable data class JamGuest(
    val id: String,
    val joinedAt: String = "",
    /** Вошёл со своим аккаунтом DalyWave. */
    val member: Boolean = false,
    val name: String = "",
    /** Страница гостя открыта (был на связи последние 2 минуты). */
    val online: Boolean = false,
)

/** `GET /api/jam/guest`: всё для страницы гостя. */
@Serializable data class JamGuestView(
    val expiresAt: String = "",
    val guests: List<JamGuest> = emptyList(),
    val hostName: String = "",
    val jamId: String = "",
    val me: JamGuest,
    /** Свои треки (ждут одобрения, добавлены, отклонены), новые первыми. */
    val mine: List<JamRequest> = emptyList(),
    val now: JamNow? = null,
    val settings: JamSettings,
    /** Сколько голосов «пропустить» уже за текущий трек и сколько нужно. */
    val skip: JamSkip,
)

/** `GET /api/jam/join/{code}`: что показать на странице входа гостя. */
@Serializable data class JamInvite(
    val current: JamTrack? = null,
    val guests: Int = 0,
    val hostAvatar: String? = null,
    val hostName: String = "",
    /** Ссылку открыл человек со своим аккаунтом: имя возьмётся оттуда. */
    val memberName: String? = null,
)

/** `POST /api/jam/join/{code}`. */
@Serializable data class JamJoin(
    /** Имя гостя, 1–32 символа. Со своим аккаунтом можно не указывать. */
    val name: String? = null,
)

/** Гость вошёл. Токен показывается один раз: на сервере только его хеш. */
@Serializable data class JamJoined(
    val guest: JamGuest,
    /** `dwj_…` для `Authorization: Bearer` на `/api/jam/guest/ *`. */
    val token: String = "",
)

/** Что играет у хозяина: трек, позиция и ближайшая очередь — без остального его состояния. */
@Serializable data class JamNow(
    /** Время сервера, к которому относится позиция. */
    val at: String = "",
    val current: JamQueueItem? = null,
    val durationMs: Int = 0,
    /** Активное устройство хозяина на связи. */
    val live: Boolean = false,
    val playing: Boolean = false,
    /** Позиция на момент `at`. */
    val positionMs: Int = 0,
    /** Ближайшие треки: добавленные вручную, затем остальное (до 30). */
    val queue: List<JamQueueItem> = emptyList(),
)

/** `jam.now` — гостям: что играет у хозяина (при каждом снимке его активного устройства). */
@Serializable data class JamNowEvent(
    val jamId: String = "",
    val now: JamNow,
)

/** `GET /api/jam`: открытая сессия хозяина или `null`. */
@Serializable data class JamOverview(
    val jam: Jam? = null,
)

/** `PATCH /api/jam`. */
@Serializable data class JamPatch(
    val approval: Boolean? = null,
    val guestsCanAdd: Boolean? = null,
    val guestsCanListen: Boolean? = null,
)

/** Элемент очереди для гостя. */
@Serializable data class JamQueueItem(
    /** Имя гостя, который добавил трек. */
    val addedBy: String? = null,
    val track: JamTrack,
)

/** `POST /api/jam/guest/react`. */
@Serializable data class JamReact(
    val kind: JamReactionKind = JamReactionKind.Unknown,
)

/** `jam.reaction` — всем в сессии: кто-то поставил ❤ текущему треку. */
@Serializable data class JamReaction(
    val guestName: String = "",
    val jamId: String = "",
    val kind: JamReactionKind = JamReactionKind.Unknown,
    val trackId: String? = null,
)

@Serializable(with = JamReactionKind.S::class)
enum class JamReactionKind(override val raw: String) : Raw {
    Heart("heart"), Unknown("unknown");
    object S : RawSerializer<JamReactionKind>("JamReactionKind", entries, Unknown)
}

/** Трек от гостя. */
@Serializable data class JamRequest(
    val createdAt: String = "",
    val guestId: String = "",
    val guestName: String = "",
    val id: String,
    val status: JamRequestStatus = JamRequestStatus.Unknown,
    val track: JamTrack,
)

@Serializable(with = JamRequestStatus.S::class)
enum class JamRequestStatus(override val raw: String) : Raw {
    Pending("pending"), Added("added"), Declined("declined"), Unknown("unknown");
    object S : RawSerializer<JamRequestStatus>("JamRequestStatus", entries, Unknown)
}

@Serializable data class JamSearchResults(
    val items: List<JamTrack> = emptyList(),
)

/** Настройки сессии. */
@Serializable data class JamSettings(
    /** Добавленное гостями ждёт одобрения хозяина. */
    val approval: Boolean = false,
    /** «Гости могут добавлять». */
    val guestsCanAdd: Boolean = false,
    /** Гости могут слушать у себя. */
    val guestsCanListen: Boolean = false,
)

@Serializable data class JamSkip(
    val needed: Int = 0,
    /** Этот гость уже голосовал за текущий трек. */
    val voted: Boolean = false,
    val votes: Int = 0,
)

/** Ссылка на аудио для «Слушать у себя»: только текущий и следующий трек хозяина. */
@Serializable data class JamStream(
    val durationMs: Int = 0,
    val expiresAt: String = "",
    val loudnessLufs: Double? = null,
    val mimeType: String = "",
    val trackId: String = "",
    val truePeakDb: Double? = null,
    val url: String = "",
)

/** Трек для гостя: только то, что видно на экране (без медиатеки хозяина). */
@Serializable data class JamTrack(
    val album: String? = null,
    val artists: List<String> = emptyList(),
    val durationMs: Int = 0,
    val explicit: Boolean = false,
    val id: String,
    val image: ImageSet? = null,
    val title: String = "",
    /** «Slowed», «Remastered 2011»; пустая строка, если версии нет. */
    val version: String = "",
)

@Serializable(with = JobStatus.S::class)
enum class JobStatus(override val raw: String) : Raw {
    Queued("queued"), Running("running"), Done("done"), Failed("failed"), Cancelled("cancelled"), Unknown("unknown");
    object S : RawSerializer<JobStatus>("JobStatus", entries, Unknown)
}

@Serializable data class JobUpdate(
    val attempts: Int = 0,
    val id: String,
    val kind: String = "",
    val lane: String = "",
    val lastError: String? = null,
    val maxAttempts: Int = 0,
    val runAfter: String = "",
    val status: JobStatus = JobStatus.Unknown,
)

@Serializable data class LibraryChange(
    /** Какие таблицы локальной базы затронуты. */
    val entities: List<SyncEntity> = emptyList(),
)

@Serializable data class LibraryCounts(
    val followedArtists: Int = 0,
    val likedTracks: Int = 0,
    val playlists: Int = 0,
    /** Треки медиатеки, которые уже на сервере. */
    val readyTracks: Int = 0,
    val savedAlbums: Int = 0,
)

/** Начальный экран медиатеки. */
@Serializable data class LibraryOverview(
    val counts: LibraryCounts,
    /** Подписки, недавние первыми (до 50). */
    val followedArtists: List<FollowedArtist> = emptyList(),
    val pinnedPlaylists: List<PlaylistSummary> = emptyList(),
)

@Serializable data class LikedTrack(
    val likedAt: String = "",
    val track: Track,
)

@Serializable data class LikedTrackPage(
    val items: List<LikedTrack> = emptyList(),
    val nextCursor: String? = null,
)

/** Откуда ссылка. */
@Serializable(with = LinkSource.S::class)
enum class LinkSource(override val raw: String) : Raw {
    Dalywave("dalywave"), Deezer("deezer"), Spotify("spotify"), Apple("apple"), Youtube("youtube"), Soundcloud("soundcloud"), Bandcamp("bandcamp"), Unknown("unknown");
    object S : RawSerializer<LinkSource>("LinkSource", entries, Unknown)
}

/** Вход через провайдера, привязанный к аккаунту. */
@Serializable data class LinkedIdentity(
    val createdAt: String = "",
    val email: String? = null,
    val icon: String? = null,
    val id: String,
    val lastLoginAt: String? = null,
    /** id провайдера из настроек; `null` — провайдер больше не подключён. */
    val provider: String? = null,
    /** Название провайдера или его адрес, если он больше не подключён. */
    val title: String = "",
)

@Serializable(with = ListFormat.S::class)
enum class ListFormat(override val raw: String) : Raw {
    Text("text"), Csv("csv"), M3u("m3u"), Unknown("unknown");
    object S : RawSerializer<ListFormat>("ListFormat", entries, Unknown)
}

/** Импорт списка. Формат без указания определяется по тексту. */
@Serializable data class ListImportRequest(
    val format: ListFormat? = null,
    /** Название нового плейлиста; по умолчанию — имя файла или «Импорт от …». */
    val playlistTitle: String? = null,
    val target: ImportTarget? = null,
    val text: String = "",
)

/** Прослушивания за текущий месяц по времени слушателя. */
@Serializable data class ListeningStats(
    val artists: Int = 0,
    val dayParts: List<DayPartShare> = emptyList(),
    val minutes: Int = 0,
    val plays: Int = 0,
    /** Столько же за прошлый месяц — для сравнения. */
    val previousMinutes: Int = 0,
    /** Начало месяца. */
    val since: String = "",
    val topArtists: List<TopArtist> = emptyList(),
    val topGenres: List<TopGenre> = emptyList(),
    val tracks: Int = 0,
)

/** Вход своим аккаунтом. */
@Serializable data class LocalLogin(
    /** Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения. */
    val app: Boolean? = null,
    val password: String = "",
    val username: String = "",
)

/** Трек, в тексте которого нашлась строчка. */
@Serializable data class LyricsHit(
    /** Строка текста, где нашлось. */
    val line: String = "",
    val track: Track,
)

/** Что известно о тексте трека. */
@Serializable(with = LyricsKind.S::class)
enum class LyricsKind(override val raw: String) : Raw {
    Synced("synced"), Plain("plain"), Instrumental("instrumental"), None("none"), Unknown("unknown");
    object S : RawSerializer<LyricsKind>("LyricsKind", entries, Unknown)
}

/** Строка синхронного текста. Пустой `text` — проигрыш без слов. */
@Serializable data class LyricsLine(
    /** Начало строки от начала трека, мс. */
    val tMs: Int = 0,
    val text: String = "",
)

@Serializable data class LyricsSearchResults(
    val items: List<LyricsHit> = emptyList(),
)

/** Кто вошёл. Отвечает и людям без ролей: интерфейс показывает им «ждём доступа». */
@Serializable data class Me(
    /** Общий аккаунт публичного демо: пароль, логин, входы, удаление аккаунта и админка закрыты. */
    val demo: Boolean? = null,
    val device: Device? = null,
    /**
     * Ошибки приложения отправлять через `POST /api/errors`: включил администратор. Действует, пока
     * человек не выключил `shareProblems`.
     */
    val errors: Boolean? = null,
    val permissions: List<Permission> = emptyList(),
    val problems: ProblemReaders? = null,
    val roles: List<Role> = emptyList(),
    val sessionId: String = "",
    val user: User,
    val via: AuthVia = AuthVia.Unknown,
)

/**
 * Переложить плейлист: в папку (`folderId`) или из неё (`null`) и на место среди соседей. Сосед
 * `afterId` — плейлист или (вне папок) папка; без него — в конец, при `atStart` — в начало.
 */
@Serializable data class MovePlaylist(
    val afterId: String? = null,
    val atStart: Boolean? = null,
    val folderId: String? = null,
)

/** Переставить папку среди папок и плейлистов вне папок. */
@Serializable data class MovePlaylistFolder(
    val afterId: String? = null,
    val atStart: Boolean? = null,
)

/** Переставить позицию: после другой или в начало (`afterItemId: null`). */
@Serializable data class MovePlaylistItem(
    val afterItemId: String? = null,
)

@Serializable data class MovedPlaylistItem(
    val id: String,
    val position: Double = 0.0,
    /** Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист. */
    val rebalanced: Boolean = false,
)

@Serializable data class MyHub(
    /** Этот человек входит через Хаб */
    val account: Boolean = false,
    val agent: AgentReady? = null,
    val connected: Boolean = false,
    /** Как хозяин назвал дом */
    val name: String? = null,
    /** `sub` человека в Хабе: по нему приложение узнаёт, чей агент уже привязан на этом компьютере */
    val sub: String? = null,
    val url: String? = null,
)

/** Сеть, по которой играет устройство: качество тогда берётся из настроек слушателя. */
@Serializable(with = NetworkKind.S::class)
enum class NetworkKind(override val raw: String) : Raw {
    Wifi("wifi"), Cellular("cellular"), Unknown("unknown");
    object S : RawSerializer<NetworkKind>("NetworkKind", entries, Unknown)
}

/** Новый аккаунт: мастер первого запуска, приглашение. */
@Serializable data class NewAccount(
    val app: Boolean? = null,
    /** Как показывать человека; пусто — логин. */
    val name: String? = null,
    /** Не короче 10 символов. */
    val password: String = "",
    /** 3–32 символа: буквы, цифры, `.`, `_`, `-`. Регистр не важен. */
    val username: String = "",
)

/** Закрепить на этом устройстве. `refId` — у всех, кроме `liked`. */
@Serializable data class NewDeviceDownload(
    val kind: DownloadKind = DownloadKind.Unknown,
    val refId: String? = null,
)

/** `POST /api/errors`: ошибка приложения. */
@Serializable data class NewFailure(
    val app: String? = null,
    /** Приложение закрылось само. */
    val crash: Boolean? = null,
    /** Стек: первой — строка, где упало. */
    val frames: List<FailureFrame>? = null,
    /** Вид ошибки: `TypeError`. */
    val kind: String = "",
    val message: String? = null,
    val screen: String? = null,
    val system: String? = null,
    val trail: List<ProblemStep>? = null,
)

@Serializable data class NewFriendRequest(
    val userId: String = "",
)

@Serializable data class NewPlaylist(
    val description: String? = null,
    val title: String = "",
    /** Треки в этом порядке. */
    val trackIds: List<String>? = null,
)

/** Новая папка; названные плейлисты сразу переезжают в неё. */
@Serializable data class NewPlaylistFolder(
    val playlistIds: List<String>? = null,
    val title: String = "",
)

/** `POST /api/problems`. */
@Serializable data class NewProblem(
    /** Версия приложения или сайта. */
    val app: String? = null,
    /** Вид экрана, а не адрес: `player`, `album`, `settings`. */
    val screen: String? = null,
    /** Снимок экрана в base64 (JPEG, PNG или WebP), если человек его приложил. */
    val shot: String? = null,
    /** Система приложения: `iOS 27.2`. У сайта сервер определяет браузер сам. */
    val system: String? = null,
    /** До 2000 знаков. */
    val text: String = "",
    /** Последние шаги, старые первыми; сервер берёт не больше 30. */
    val trail: List<ProblemStep>? = null,
)

/** Новое сочетание — в конец ряда. */
@Serializable data class NewWavePreset(
    val icon: String = "",
    /** 1–40 символов. */
    val name: String = "",
    val settings: WaveSettings,
)

@Serializable data class NewWaveSession(
    val settings: WaveSettings? = null,
)

@Serializable data class AppNotification(
    val body: String = "",
    /** Сколько событий собрано в уведомлении. */
    val count: Int = 0,
    val createdAt: String = "",
    val id: String,
    /** Картинка: адрес `/api/images/…`. */
    val image: String? = null,
    /** События по отдельности (пусто, если событие одно и всё сказано в заголовке). */
    val items: List<NotificationItem> = emptyList(),
    val kind: NotificationKind = NotificationKind.Unknown,
    /**
     * Куда ведёт нажатие: путь сайта (`/album/{id}`, `/import`, `/rewind?year=2026`). Приложения
     * открывают его как `dalywave://album/{id}`.
     */
    val link: String? = null,
    val readAt: String? = null,
    val title: String = "",
)

/** Одно событие внутри уведомления: у «3 новых релиза» — три альбома. */
@Serializable data class NotificationItem(
    /** Обложка: адрес `/api/images/…`. */
    val image: String? = null,
    /** Путь сайта, например `/album/{id}`. */
    val link: String? = null,
    val subtitle: String? = null,
    val title: String = "",
)

/** Вид уведомления. */
@Serializable(with = NotificationKind.S::class)
enum class NotificationKind(override val raw: String) : Raw {
    Release("release"), Import("import"), Rewind("rewind"), Review("review"), Sources("sources"), Test("test"), Friends("friends"), SharedPlaylist("shared_playlist"), Unknown("unknown");
    object S : RawSerializer<NotificationKind>("NotificationKind", entries, Unknown)
}

/** Вид уведомлений включён или нет. */
@Serializable data class NotificationKindSetting(
    val enabled: Boolean = false,
    val kind: NotificationKind = NotificationKind.Unknown,
)

/** Страница центра уведомлений: новые первыми. */
@Serializable data class NotificationPage(
    val items: List<AppNotification> = emptyList(),
    /** Курсор следующей страницы (`?before=`); `null` — дальше ничего. */
    val next: String? = null,
    /** Непрочитанных всего. */
    val unread: Int = 0,
)

/** Отметить прочитанными: перечисленные или (пустой список) все. */
@Serializable data class NotificationReadRequest(
    val ids: List<String>? = null,
)

@Serializable data class NotificationSettings(
    /** Виды, доступные этому человеку (админские — только администраторам). */
    val kinds: List<NotificationKindSetting> = emptyList(),
    val quiet: QuietHours,
    /** Часовой пояс для тихих часов: минуты к UTC (Москва — 180). */
    val utcOffsetMin: Int = 0,
)

/** Изменить часть настроек. */
@Serializable data class NotificationSettingsPatch(
    /** Только перечисленные виды; остальные как были. */
    val kinds: List<NotificationKindSetting>? = null,
    val quiet: QuietHours? = null,
    val utcOffsetMin: Int? = null,
)

/** Событие WebSocket `notification.read` и ответ на отметку прочтения. */
@Serializable data class NotificationsRead(
    val all: Boolean = false,
    /** Прочитанные; пусто вместе с `all` — все. */
    val ids: List<String> = emptyList(),
    /** Непрочитанных осталось. */
    val unread: Int = 0,
)

@Serializable data class OidcProvider(
    /** Картинка на кнопке: адрес `https://…` или путь на сайте; `null` — без картинки. */
    val icon: String? = null,
    /** Имя в адресах: `/api/auth/oidc/{id}/start`. */
    val id: String,
    /** Подпись кнопки входа, например `daly.rest`. */
    val title: String = "",
)

/** Страница сайта из приложения, уже со входом (админка). */
@Serializable data class OpenSiteRequest(
    /** Путь на этом же сайте, например `/admin`. */
    val next: String = "",
)

/** Друг или запрос из общего списка без доступа к этому DalyWave: слушать вместе с ним нельзя. */
@Serializable data class OutsideFriend(
    val person: PersonRef,
    val relation: Relation = Relation.Unknown,
    val since: String = "",
)

/**
 * Сессия для сопряжённого устройства (Apple Watch) от уже вошедшего приложения. Это не новый
 * способ входа: человек уже вошёл через daly.rest на iPhone, часы получают дочернюю сессию.
 */
@Serializable data class PairRequest(
    val appVersion: String? = null,
    /** Имя для списка устройств; по умолчанию «Apple Watch». */
    val deviceName: String? = null,
    /** Только `watchos`. */
    val platform: Platform = Platform.Unknown,
)

/** `GET /api/party`; событие `party.changed`. */
@Serializable data class Party(
    /** Вечеринка идёт. */
    val active: Boolean = false,
    val settings: PartySettings,
    /** Закончится сама в это время. */
    val until: String? = null,
)

/** Настройки вечеринки. */
@Serializable data class PartySettings(
    /** Переходы «Диджей» на устройстве, где играет звук. */
    val dj: Boolean = false,
    /** Волна — только энергичное. */
    val energetic: Boolean = false,
    /** Волна не повторяет артистов, которые уже звучали на этой вечеринке. */
    val noArtistRepeat: Boolean = false,
)

/** Смена пароля своего аккаунта. */
@Serializable data class PasswordChange(
    /** Нынешний пароль; не нужен, если пароля ещё нет. */
    val current: String? = null,
    val password: String = "",
    /** Логин, если его ещё нет. */
    val username: String? = null,
)

@Serializable data class PasswordLogin(
    val password: String = "",
)

/** Трек выбран, но файла на сервере ещё нет. */
@Serializable(with = PendingStatus.S::class)
enum class PendingStatus(override val raw: String) : Raw {
    Acquiring("acquiring"), WaitingForDownloader("waiting_for_downloader"), Unknown("unknown");
    object S : RawSerializer<PendingStatus>("PendingStatus", entries, Unknown)
}

@Serializable data class PeopleList(
    val items: List<PersonCard> = emptyList(),
)

@Serializable(with = Permission.S::class)
enum class Permission(override val raw: String) : Raw {
    Play("play"), Library("library"), Admin("admin"), Downloader("downloader"), Unknown("unknown");
    object S : RawSerializer<Permission>("Permission", entries, Unknown)
}

/** Человек в поиске и в приглашении: кем приходится. */
@Serializable data class PersonCard(
    val person: PersonRef,
    val relation: Relation = Relation.Unknown,
)

/** Человек на сервере: имя и аватар из daly.rest. */
@Serializable data class PersonRef(
    val avatarUrl: String? = null,
    val id: String,
    val name: String = "",
)

/** Почему выбранная музыка заиграла там, где заиграла. */
@Serializable(with = PlaceReason.S::class)
enum class PlaceReason(override val raw: String) : Raw {
    Setting("setting"), Headphones("headphones"), Learned("learned"), MediaPlayer("media_player"), Away("away"), InUse("in_use"), Unknown("unknown");
    object S : RawSerializer<PlaceReason>("PlaceReason", entries, Unknown)
}

@Serializable(with = Platform.S::class)
enum class Platform(override val raw: String) : Raw {
    Web("web"), Macos("macos"), Windows("windows"), Linux("linux"), Ios("ios"), Ipados("ipados"), Android("android"), Watchos("watchos"), Tvos("tvos"), Streamdeck("streamdeck"), Unknown("unknown");
    object S : RawSerializer<Platform>("Platform", entries, Unknown)
}

/** «Когда выбираю музыку здесь» — настройка устройства, где выбирают. */
@Serializable(with = PlayChoice.S::class)
enum class PlayChoice(override val raw: String) : Raw {
    Auto("auto"), Here("here"), There("there"), Unknown("unknown");
    object S : RawSerializer<PlayChoice>("PlayChoice", entries, Unknown)
}

/** Что играет: альбом, плейлист, волна… */
@Serializable data class PlayContext(
    val id: String? = null,
    val title: String = "",
    val type: ContextType = ContextType.Unknown,
)

/** Одно прослушивание. */
@Serializable data class PlayEvent(
    val clientEventId: String = "",
    val contextId: String? = null,
    val contextType: ContextType? = null,
    /** Длительность трека у плеера. */
    val durationMs: Int = 0,
    val endReason: EndReason = EndReason.Unknown,
    /** Выход звука: `headphones`, `speaker`, `bluetooth`, `airplay`. */
    val output: String? = null,
    /** Сколько реально сыграно, без перемоток. */
    val playedMs: Int = 0,
    /** С какой позиции началось. */
    val positionStartMs: Int? = null,
    val source: PlaySource? = null,
    val startedAt: String = "",
    val trackId: String = "",
    /** Режим перехода к следующему треку: `gapless`, `crossfade`, `smart`, `dj`. */
    val transition: String? = null,
    val waveSessionId: String? = null,
)

@Serializable(with = PlaySource.S::class)
enum class PlaySource(override val raw: String) : Raw {
    Stream("stream"), Offline("offline"), Unknown("unknown");
    object S : RawSerializer<PlaySource>("PlaySource", entries, Unknown)
}

/** Снимок состояния активного устройства. Очередь — окно: ближайшие треки и немного истории. */
@Serializable data class PlaybackState(
    /** Когда снят снимок — время сервера (его ставит сервер при приёме). */
    val at: String? = null,
    val context: PlayContext? = null,
    val current: QueueItem? = null,
    val durationMs: Int? = null,
    val history: List<QueueItem>? = null,
    val manual: List<QueueItem>? = null,
    val muted: Boolean? = null,
    /** Форма волны текущего трека, 0…1 — для полосы прокрутки на пульте. */
    val peaks: List<Double>? = null,
    val pending: PendingStatus? = null,
    val playing: Boolean? = null,
    /** Позиция на момент `at`. */
    val positionMs: Int? = null,
    val repeat: RepeatMode? = null,
    /** Перемешивание очереди альбома или плейлиста. */
    val shuffle: Boolean? = null,
    val transition: TransitionMode? = null,
    val upcoming: List<QueueItem>? = null,
    /** 0…1 */
    val volume: Double? = null,
    val wave: WaveSettings? = null,
    val waveSessionId: String? = null,
)

/** Кем человек приходится плейлисту. */
@Serializable(with = PlaylistAccess.S::class)
enum class PlaylistAccess(override val raw: String) : Raw {
    Owner("owner"), Member("member"), Viewer("viewer"), Unknown("unknown");
    object S : RawSerializer<PlaylistAccess>("PlaylistAccess", entries, Unknown)
}

@Serializable data class PlaylistDetail(
    val items: List<PlaylistItem> = emptyList(),
    val playlist: PlaylistSummary,
)

/** Папка плейлистов в медиатеке и боковой панели. Вложенных папок нет. */
@Serializable data class PlaylistFolder(
    /** Свёрнута ли — общее для всех устройств. */
    val collapsed: Boolean = false,
    val createdAt: String = "",
    val id: String,
    /** Место в «Своём порядке» среди папок и плейлистов вне папок. */
    val position: Double = 0.0,
    val title: String = "",
    val updatedAt: String = "",
)

@Serializable data class PlaylistFolderPatch(
    val collapsed: Boolean? = null,
    val title: String? = null,
)

/** Приглашение в совместный плейлист по ссылке: что за плейлист, чей и вошёл ли уже. */
@Serializable data class PlaylistInvite(
    /** Уже участник (или владелец): ссылка просто открывает плейлист. */
    val joined: Boolean = false,
    val owner: PersonRef,
    val playlist: PlaylistSummary,
)

@Serializable data class PlaylistItem(
    val addedAt: String = "",
    /** Кто добавил трек (видно в совместном плейлисте). */
    val addedBy: String? = null,
    val id: String,
    /** Дробная позиция: порядок — по возрастанию. */
    val position: Double = 0.0,
    val track: Track,
)

@Serializable(with = PlaylistKind.S::class)
enum class PlaylistKind(override val raw: String) : Raw {
    User("user"), Smart("smart"), Mix("mix"), System("system"), Unknown("unknown");
    object S : RawSerializer<PlaylistKind>("PlaylistKind", entries, Unknown)
}

@Serializable data class PlaylistList(
    /** Папки по «Своему порядку»; плейлисты ссылаются на них `folderId`. */
    val folders: List<PlaylistFolder>? = null,
    val items: List<PlaylistSummary> = emptyList(),
)

/**
 * Порядок плейлиста целиком: названные позиции — в этом порядке, остальные (добавленные тем
 * временем) — за ними в прежнем порядке. Так «Отменить» возвращает порядок до сборки сета.
 */
@Serializable data class PlaylistOrder(
    val itemIds: List<String> = emptyList(),
)

@Serializable data class PlaylistPatch(
    val description: String? = null,
    val title: String? = null,
)

/** Порядок плейлистов в медиатеке и боковой панели. Закреплённые — всегда первыми. */
@Serializable(with = PlaylistSort.S::class)
enum class PlaylistSort(override val raw: String) : Raw {
    Recent("recent"), Title("title"), Custom("custom"), Unknown("unknown");
    object S : RawSerializer<PlaylistSort>("PlaylistSort", entries, Unknown)
}

@Serializable data class PlaylistSummary(
    /** Кем плейлист приходится смотрящему: свой, участник совместного, плейлист друга. */
    val access: PlaylistAccess? = null,
    /** Совместный: участники добавляют и переставляют треки. */
    val collaborative: Boolean? = null,
    /** Обложки первых альбомов плейлиста (до четырёх) — для мозаики. */
    val covers: List<ImageSet> = emptyList(),
    val createdAt: String = "",
    val description: String = "",
    val durationMs: Int = 0,
    /** Папка, в которой лежит плейлист; `null` — вне папок. */
    val folderId: String? = null,
    /** Друзья видят плейлист на странице владельца. */
    val friendsCanSee: Boolean? = null,
    /** Кто собрал плейлист вида `mix`: `daily_mix`, `discover_weekly`, `on_repeat`, `repeat_rewind`, `rewind`… */
    val generator: String? = null,
    val id: String,
    val image: ImageSet? = null,
    val kind: PlaylistKind = PlaylistKind.Unknown,
    /** Участники совместного (без владельца). */
    val members: List<PersonRef>? = null,
    val owner: PersonRef? = null,
    val pinned: Boolean = false,
    /** Когда плейлист в последний раз играл — для порядка «Недавние». */
    val playedAt: String? = null,
    /** Место в «Своём порядке» (дробное, по возрастанию): вне папок — общая шкала с папками. */
    val position: Double? = null,
    val title: String = "",
    val tracksCount: Int = 0,
    val updatedAt: String = "",
)

/** Открыть или скрыть плейлист от друзей. */
@Serializable data class PlaylistVisibility(
    val friendsCanSee: Boolean = false,
)

@Serializable data class Pong(
    val id: String? = null,
)

/** Ответ «Сохранить заранее». */
@Serializable data class PresaveResult(
    /** Релиз уже вышел — альбом сразу сохранён в медиатеку (предсохранения нет). */
    val savedNow: Boolean = false,
)

/** Приватность прослушиваний. */
@Serializable data class Privacy(
    /**
     * Приватная сессия идёт: друзья не видят, что играет, а сыгранное в ней не попадает в
     * «последнее» и в топ на странице друга.
     */
    val privateSession: Boolean = false,
    /** Когда сессия закончится сама; `null` — до выключения (или сессии нет). */
    val privateUntil: String? = null,
    /** «Показывать друзьям, что я слушаю». */
    val shareListening: Boolean = false,
)

@Serializable data class PrivacyPatch(
    val privateSession: PrivateSessionMode? = null,
    val shareListening: Boolean? = null,
)

/** Приватная сессия: на 6 часов или до выключения. */
@Serializable(with = PrivateSessionMode.S::class)
enum class PrivateSessionMode(override val raw: String) : Raw {
    Off("off"), Hours6("hours6"), UntilOff("until_off"), Unknown("unknown");
    object S : RawSerializer<PrivateSessionMode>("PrivateSessionMode", entries, Unknown)
}

/** Кто прочтёт сообщение. */
@Serializable(with = ProblemReaders.S::class)
enum class ProblemReaders(override val raw: String) : Raw {
    Server("server"), Developers("developers"), Unknown("unknown");
    object S : RawSerializer<ProblemReaders>("ProblemReaders", entries, Unknown)
}

/** Шаг перед проблемой. */
@Serializable data class ProblemStep(
    /** Сколько секунд назад. */
    val ago: Int = 0,
    val kind: ProblemStepKind = ProblemStepKind.Unknown,
    /**
     * Вид экрана (`player`) или отказ сервера (`GET /api/albums/42 502`; `0` — нет связи). Номера и
     * названия из адреса сервер убирает.
     */
    val what: String = "",
)

@Serializable(with = ProblemStepKind.S::class)
enum class ProblemStepKind(override val raw: String) : Raw {
    Screen("screen"), Api("api"), Unknown("unknown");
    object S : RawSerializer<ProblemStepKind>("ProblemStepKind", entries, Unknown)
}

/** Канал доставки push. */
@Serializable(with = PushChannel.S::class)
enum class PushChannel(override val raw: String) : Raw {
    Apns("apns"), Webpush("webpush"), Fcm("fcm"), Unknown("unknown");
    object S : RawSerializer<PushChannel>("PushChannel", entries, Unknown)
}

/** Устройство, подписанное на push. */
@Serializable data class PushDevice(
    val channel: PushChannel = PushChannel.Unknown,
    val createdAt: String = "",
    /** Подписка этой сессии (этого браузера или приложения). */
    val current: Boolean = false,
    val id: String,
    val lastSentAt: String? = null,
    val name: String = "",
)

/** Какие каналы push есть на сервере и какие устройства человека подписаны. */
@Serializable data class PushInfo(
    /** APNs настроен: приложению на iPhone и iPad есть смысл просить разрешение. */
    val apns: Boolean = false,
    val devices: List<PushDevice> = emptyList(),
    val fcm: Boolean = false,
    /** Открытый ключ VAPID (base64url) для `pushManager.subscribe`; `null` — Web Push на сервере выключен. */
    val webPushKey: String? = null,
)

@Serializable data class PushRegistered(
    val id: String,
)

/**
 * Подписать это устройство на push. Повтор с тем же токеном обновляет подписку (токен APNs стоит
 * присылать при каждом запуске приложения).
 */
@Serializable data class PushRegistration(
    val channel: PushChannel = PushChannel.Unknown,
    val environment: ApnsEnvironment? = null,
    /** Как назвать устройство в списке («iPhone», «Chrome»). По умолчанию — по сессии. */
    val name: String? = null,
    val subscription: WebPushSubscription? = null,
    /** APNs и FCM: токен устройства (у APNs — hex). */
    val token: String? = null,
    /** Часовой пояс устройства (минуты к UTC) — для тихих часов. */
    val utcOffsetMin: Int? = null,
)

/** Ответ на пробное уведомление. */
@Serializable data class PushTest(
    /** На сколько устройств ушёл push. */
    val devices: Int = 0,
)

/** Отписать устройство: токен APNs/FCM или адрес подписки браузера. */
@Serializable data class PushUnregister(
    val endpoint: String? = null,
    val token: String? = null,
)

/** Элемент очереди: `uid` — id элемента у активного устройства (команды ссылаются на него). */
@Serializable data class QueueItem(
    /** «Почему этот трек» у волны. */
    val reason: String? = null,
    val source: QueueSource = QueueSource.Unknown,
    val track: Track,
    val uid: String = "",
)

/** Откуда элемент очереди. */
@Serializable(with = QueueSource.S::class)
enum class QueueSource(override val raw: String) : Raw {
    Manual("manual"), Context("context"), Wave("wave"), Unknown("unknown");
    object S : RawSerializer<QueueSource>("QueueSource", entries, Unknown)
}

/**
 * Тихие часы: в это время push не приходят — они ждут утра (центр уведомлений и окно приложения
 * получают их сразу). Время — минуты от полуночи по часовому поясу человека; `from > to` — через полночь.
 */
@Serializable data class QuietHours(
    val enabled: Boolean = false,
    /** 0…1439, например 1380 — 23:00. */
    val from: Int = 0,
    /** 0…1439, например 480 — 08:00. */
    val to: Int = 0,
)

/** Подпись под названием трека: вид для иконки и готовый текст по-русски. */
@Serializable data class Reason(
    val kind: ReasonKind = ReasonKind.Unknown,
    val text: String = "",
)

/** Почему трек здесь. */
@Serializable(with = ReasonKind.S::class)
enum class ReasonKind(override val raw: String) : Raw {
    Similar("similar"), Session("session"), Seed("seed"), Query("query"), NewToYou("new_to_you"), Forgotten("forgotten"), Favorite("favorite"), Often("often"), NewRelease("new_release"), Popular("popular"), Rare("rare"), Unknown("unknown");
    object S : RawSerializer<ReasonKind>("ReasonKind", entries, Unknown)
}

/** Распознанная песня из истории. */
@Serializable data class Recognition(
    val artist: String = "",
    val artworkUrl: String? = null,
    val id: String,
    val isrc: String? = null,
    val recognizedAt: String = "",
    /** Как прислал Shazam. */
    val title: String = "",
    val track: Track? = null,
)

@Serializable data class RecognitionPage(
    val items: List<Recognition> = emptyList(),
    val nextCursor: String? = null,
)

/** Что узнал Shazam. */
@Serializable data class RecognizeRequest(
    val appleMusicId: String? = null,
    /** Артист (до 300 символов). */
    val artist: String = "",
    /** Обложка от Shazam, только `https://`. */
    val artworkUrl: String? = null,
    /** ISRC записи: по нему трек находится точнее всего. */
    val isrc: String? = null,
    val shazamId: String? = null,
    /** Название (до 300 символов). */
    val title: String = "",
)

/** Тип релиза у Deezer. */
@Serializable(with = RecordType.S::class)
enum class RecordType(override val raw: String) : Raw {
    Album("album"), Ep("ep"), Single("single"), Compile("compile"), Unknown("unknown");
    object S : RawSerializer<RecordType>("RecordType", entries, Unknown)
}

@Serializable data class RejectedEvent(
    val clientEventId: String = "",
    /** Машинная причина: `unknown_track`, `unknown_artist`, `invalid`. */
    val reason: String = "",
)

/** Кем человек приходится тому, кто спрашивает. */
@Serializable(with = Relation.S::class)
enum class Relation(override val raw: String) : Raw {
    Me("me"), None("none"), Friend("friend"), Outgoing("outgoing"), Incoming("incoming"), Unknown("unknown");
    object S : RawSerializer<Relation>("Relation", entries, Unknown)
}

/**
 * Загрузчик бросает задание (приложение закрывают посреди скачивания): задание сразу возвращается
 * в очередь, попытка не тратится.
 */
@Serializable data class ReleaseRequest(
    /** Почему: `quit`, `pause`, `control` — для журнала задачи. */
    val reason: String? = null,
    val workerId: String? = null,
)

@Serializable data class ReleaseUpload(
    val expiresAt: String = "",
    /** Ключ файла в хранилище */
    val key: String = "",
    /** Подписанная ссылка: `PUT` с телом файла */
    val url: String = "",
)

@Serializable data class ReleaseUploadRequest(
    /** `aarch64`, `x86_64`, `i686`, `armv7`; у `streamdeck` — только `universal` */
    val arch: String = "",
    /** Имя файла обновления, например `DalyWave.app.tar.gz` или `DalyWave_0.2.0_x64-setup.exe` */
    val fileName: String = "",
    /** `darwin`, `windows`, `linux`; `streamdeck` — плагин Stream Deck */
    val target: String = "",
    /** SemVer, например `0.2.0` */
    val version: String = "",
)

/** Дискография по типам релизов, новые первыми. */
@Serializable data class Releases(
    val albums: List<AlbumSummary> = emptyList(),
    val compilations: List<AlbumSummary> = emptyList(),
    val eps: List<AlbumSummary> = emptyList(),
    val singles: List<AlbumSummary> = emptyList(),
)

/** Команда пульта. Поле `action`, параметры — рядом с ним. */
@Serializable(with = RemoteCommand.S::class)
sealed interface RemoteCommand {
    data object Play : RemoteCommand
    data object Pause : RemoteCommand
    data object Toggle : RemoteCommand
    data object Next : RemoteCommand
    data object Previous : RemoteCommand
    data class Seek(val v: rest.daly.wave.api.RemoteSeek) : RemoteCommand
    data class SetVolume(val v: rest.daly.wave.api.RemoteVolume) : RemoteCommand
    data class SetMuted(val v: rest.daly.wave.api.RemoteMuted) : RemoteCommand
    data class SetTransition(val v: rest.daly.wave.api.RemoteTransition) : RemoteCommand
    data class SetShuffle(val v: rest.daly.wave.api.RemoteShuffle) : RemoteCommand
    data class SetRepeat(val v: rest.daly.wave.api.RemoteRepeat) : RemoteCommand
    /** «Не нравится» текущему треку — и следующий. */
    data object Dislike : RemoteCommand
    data object NotNow : RemoteCommand
    data object MoreLikeThis : RemoteCommand
    data class PlayTracks(val v: rest.daly.wave.api.RemotePlayTracks) : RemoteCommand
    data class StartWave(val v: rest.daly.wave.api.RemoteWave) : RemoteCommand
    /** Новые настройки идущей волны. */
    data class SetWave(val v: rest.daly.wave.api.RemoteWave) : RemoteCommand
    data class JumpTo(val v: rest.daly.wave.api.RemoteQueueItem) : RemoteCommand
    data class Remove(val v: rest.daly.wave.api.RemoteQueueItem) : RemoteCommand
    data class PlayNext(val v: rest.daly.wave.api.RemoteTrack) : RemoteCommand
    data class Enqueue(val v: rest.daly.wave.api.RemoteTrack) : RemoteCommand
    data object ClearManual : RemoteCommand
    /** Перестановка в «добавлено вручную». */
    data class MoveManual(val v: rest.daly.wave.api.RemoteMove) : RemoteCommand
    data class Unknown(val tag: String) : RemoteCommand

    object S : TaggedSerializer<RemoteCommand>("RemoteCommand", "action") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "play" -> Play
            "pause" -> Pause
            "toggle" -> Toggle
            "next" -> Next
            "previous" -> Previous
            "seek" -> Seek(o.to())
            "setVolume" -> SetVolume(o.to())
            "setMuted" -> SetMuted(o.to())
            "setTransition" -> SetTransition(o.to())
            "setShuffle" -> SetShuffle(o.to())
            "setRepeat" -> SetRepeat(o.to())
            "dislike" -> Dislike
            "notNow" -> NotNow
            "moreLikeThis" -> MoreLikeThis
            "playTracks" -> PlayTracks(o.to())
            "startWave" -> StartWave(o.to())
            "setWave" -> SetWave(o.to())
            "jumpTo" -> JumpTo(o.to())
            "remove" -> Remove(o.to())
            "playNext" -> PlayNext(o.to())
            "enqueue" -> Enqueue(o.to())
            "clearManual" -> ClearManual
            "moveManual" -> MoveManual(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: RemoteCommand) = when (v) {
            is Play -> "play" to null
            is Pause -> "pause" to null
            is Toggle -> "toggle" to null
            is Next -> "next" to null
            is Previous -> "previous" to null
            is Seek -> "seek" to v.v.json()
            is SetVolume -> "setVolume" to v.v.json()
            is SetMuted -> "setMuted" to v.v.json()
            is SetTransition -> "setTransition" to v.v.json()
            is SetShuffle -> "setShuffle" to v.v.json()
            is SetRepeat -> "setRepeat" to v.v.json()
            is Dislike -> "dislike" to null
            is NotNow -> "notNow" to null
            is MoreLikeThis -> "moreLikeThis" to null
            is PlayTracks -> "playTracks" to v.v.json()
            is StartWave -> "startWave" to v.v.json()
            is SetWave -> "setWave" to v.v.json()
            is JumpTo -> "jumpTo" to v.v.json()
            is Remove -> "remove" to v.v.json()
            is PlayNext -> "playNext" to v.v.json()
            is Enqueue -> "enqueue" to v.v.json()
            is ClearManual -> "clearManual" to null
            is MoveManual -> "moveManual" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

@Serializable data class RemoteMove(
    val from: Int = 0,
    val to: Int = 0,
)

@Serializable data class RemoteMuted(
    val muted: Boolean = false,
)

/** Играть список на устройстве: треки — по id (устройство загрузит их само). */
@Serializable data class RemotePlayTracks(
    val context: PlayContext,
    val index: Int? = null,
    val shuffle: Boolean? = null,
    val trackIds: List<String> = emptyList(),
)

@Serializable data class RemoteQueueItem(
    val uid: String = "",
)

@Serializable data class RemoteRepeat(
    val mode: RepeatMode = RepeatMode.Unknown,
)

@Serializable data class RemoteSeek(
    val positionMs: Int = 0,
)

@Serializable data class RemoteShuffle(
    val shuffle: Boolean = false,
)

@Serializable data class RemoteTrack(
    val track: Track,
)

@Serializable data class RemoteTransition(
    val mode: TransitionMode = TransitionMode.Unknown,
)

@Serializable data class RemoteVolume(
    /** 0…1 */
    val volume: Double = 0.0,
)

@Serializable data class RemoteWave(
    val settings: WaveSettings? = null,
)

/** Убрать несколько позиций разом (выбранные в списке). */
@Serializable data class RemovePlaylistItems(
    val itemIds: List<String> = emptyList(),
)

/** Повтор: выключен, вся очередь по кругу (альбом, плейлист) или один трек. */
@Serializable(with = RepeatMode.S::class)
enum class RepeatMode(override val raw: String) : Raw {
    Off("off"), All("all"), One("one"), Unknown("unknown");
    object S : RawSerializer<RepeatMode>("RepeatMode", entries, Unknown)
}

/** Одноразовая ссылка сброса пароля: для кого она. */
@Serializable data class ResetInfo(
    val expiresAt: String = "",
    val name: String = "",
    /** `null` — логина ещё нет, его надо придумать. */
    val username: String? = null,
)

@Serializable data class ResetPassword(
    val password: String = "",
    /** Только если логина ещё нет. */
    val username: String? = null,
)

/** Ссылка или текст, в котором она есть (так приходит «Поделиться» из других приложений). */
@Serializable data class ResolveLinkRequest(
    val url: String = "",
)

/** Найденное по ссылке: заполнено поле своего вида (`track`, `album`, `artist` или `playlistId`). */
@Serializable data class ResolvedLink(
    val album: AlbumSummary? = null,
    val artist: ArtistSummary? = null,
    val kind: ShareKind = ShareKind.Unknown,
    val playlistId: String? = null,
    /** Текст, по которому искали в каталоге (для ссылок не на Deezer и не на DalyWave). */
    val query: String? = null,
    val source: LinkSource = LinkSource.Unknown,
    val track: Track? = null,
)

@Serializable data class Resync(
    /** Почему: `lagged` — клиент не успевал читать события. */
    val reason: String = "",
)

/** `GET /api/rewind/{year}`. */
@Serializable data class Rewind(
    val artists: Int = 0,
    /** Год закончился: итоги окончательные. Иначе — «по сей день». */
    val complete: Boolean = false,
    val computedAt: String = "",
    /** Дней, когда что-то играло. */
    val days: Int = 0,
    /** Дней в году на сегодня (для «N из M дней»). */
    val daysInRange: Int = 0,
    val discoveries: List<RewindDiscovery> = emptyList(),
    val firstTrack: RewindFirst? = null,
    val genres: List<RewindGenre> = emptyList(),
    /** Лайков за год. */
    val likes: Int = 0,
    val minutes: Int = 0,
    /** Двенадцать месяцев по порядку. */
    val months: List<RewindMonth> = emptyList(),
    val moods: List<RewindMood> = emptyList(),
    /** Артистов, которых до этого года не слушали. */
    val newArtists: Int = 0,
    val personality: RewindPersonality,
    /** Плейлист «Твои лучшие треки {год}», если уже сохранён. */
    val playlistId: String? = null,
    /** Прослушиваний (от 30 секунд или до конца). */
    val plays: Int = 0,
    /** Сезон итогов: с 1 декабря и после конца года — карточка на главной. */
    val season: Boolean = false,
    val streak: RewindStreak? = null,
    val topAlbums: List<RewindAlbum> = emptyList(),
    val topArtists: List<RewindArtist> = emptyList(),
    val topDay: RewindDay? = null,
    val topTracks: List<RewindTrack> = emptyList(),
    val trackOfYear: RewindTrackOfYear? = null,
    val tracks: Int = 0,
    /** Сессий «Моей волны» и радио за год. */
    val waveSessions: Int = 0,
    val year: Int = 0,
)

@Serializable data class RewindAlbum(
    val album: AlbumSummary,
    val minutes: Int = 0,
    val plays: Int = 0,
)

@Serializable data class RewindArtist(
    val artist: ArtistSummary,
    val minutes: Int = 0,
    val plays: Int = 0,
)

/** Звук слайда историй: что играет и с какого места. */
@Serializable data class RewindCue(
    /**
     * Слайд: `intro`, `minutes`, `days`, `first`, `tracks`, `toy`, `artists`, `albums`, `sound`,
     * `discoveries`, `personality`, `summary`. Слайда нет в списке — играет прежний трек.
     */
    val slide: String = "",
    /** Откуда место: `analysis` — по кривой энергии полного анализа, `estimate` — 30 % трека. */
    val startFrom: String = "",
    /** С какого места играть: припев или самая энергичная часть. */
    val startMs: Int = 0,
    val track: Track,
)

/** День, когда слушали больше всего. */
@Serializable data class RewindDay(
    /** Дата по времени слушателя. */
    val date: String = "",
    val minutes: Int = 0,
    val plays: Int = 0,
    val track: Track? = null,
    /** Сколько раз он играл в тот день. */
    val trackPlays: Int = 0,
)

/** Открытие года: артист, которого впервые услышали в этом году, и он стал любимым. */
@Serializable data class RewindDiscovery(
    val artist: ArtistSummary,
    /** Первое прослушивание (дата по времени слушателя). */
    val firstHeard: String = "",
    /** Лайкнутых треков артиста. */
    val likes: Int = 0,
    val plays: Int = 0,
)

@Serializable data class RewindFirst(
    val at: String = "",
    val track: Track,
)

/** Жанр года: стиль Discogs из анализа звука (по-русски), а без анализа — жанр Deezer. */
@Serializable data class RewindGenre(
    /** Как есть: «Hip Hop---Trap» или «Rap/Hip Hop». */
    val id: String,
    /** «Трэп». */
    val name: String = "",
    /** Доля времени прослушивания, 0..1. */
    val share: Double = 0.0,
)

@Serializable data class RewindMonth(
    val minutes: Int = 0,
    /** 1..12 */
    val month: Int = 0,
)

/** Настроение года по анализу звука: `happy`, `sad`, `aggressive`, `relaxed`, `party`. */
@Serializable data class RewindMood(
    val id: String,
    /** Средняя вероятность по времени прослушивания, 0..1. */
    val score: Double = 0.0,
)

/** `GET /api/rewind/{year}/more`: «Ещё послушать» — новое для слушателя, похожее на любимое за год. */
@Serializable data class RewindMore(
    val items: List<Track> = emptyList(),
    /** Плейлист «Ещё послушать {год}», если уже сохранён. */
    val playlistId: String? = null,
)

/**
 * Характер слушателя: `night_owl` (ночной слушатель), `early_bird` (утро), `explorer` (много нового),
 * `loyal` (переслушивает любимое), `wave_rider` (слушает волну), `balanced` (всего понемногу).
 */
@Serializable data class RewindPersonality(
    /** Доля времени по часам суток (24 значения, 0 — с полуночи до часа), по времени слушателя. */
    val hours: List<Double> = emptyList(),
    val id: String,
    /** Доля времени утром (5–12). */
    val morningShare: Double = 0.0,
    /** Доля времени ночью (23–5). */
    val nightShare: Double = 0.0,
    /** Доля треков года, которые до этого года не играли. */
    val noveltyShare: Double = 0.0,
    /** Час, когда слушали больше всего, 0..23. */
    val peakHour: Int = 0,
    /** Время суток с наибольшей долей: `morning`, `day`, `evening`, `night`. */
    val peakPart: String = "",
    /** Доля прослушиваний-повторов: 1 − треков / прослушиваний. */
    val repeatShare: Double = 0.0,
    /** Доля времени в «Моей волне» и радио. */
    val waveShare: Double = 0.0,
)

/**
 * `GET /api/rewind/{year}/soundtrack`: музыка историй. Треки, которых ещё нет на сервере, ставятся
 * на скачивание вне очереди — к своему слайду они успевают.
 */
@Serializable data class RewindSoundtrack(
    /** По порядку слайдов. */
    val cues: List<RewindCue> = emptyList(),
    val year: Int = 0,
)

@Serializable data class RewindStreak(
    /** Дней подряд. */
    val days: Int = 0,
    val from: String = "",
    val to: String = "",
)

/** Стиль историй: `wave` — «Волна года», `spread` — «Разворот», `record` — «Пластинка». */
@Serializable(with = RewindStyle.S::class)
enum class RewindStyle(override val raw: String) : Raw {
    Wave("wave"), Spread("spread"), Record("record"), Unknown("unknown");
    object S : RawSerializer<RewindStyle>("RewindStyle", entries, Unknown)
}

@Serializable data class RewindTrack(
    val minutes: Int = 0,
    /** Прослушиваний (от 30 секунд или до конца). */
    val plays: Int = 0,
    val track: Track,
)

/** Трек года: самый слушаемый, с историей — когда впервые и в каком месяце его было больше всего. */
@Serializable data class RewindTrackOfYear(
    /** Первое прослушивание в году. */
    val firstPlayed: String = "",
    val minutes: Int = 0,
    /** 1..12 */
    val peakMonth: Int = 0,
    val plays: Int = 0,
    val track: Track,
)

@Serializable data class RewindYear(
    val minutes: Int = 0,
    val year: Int = 0,
)

/** `GET /api/rewind`: годы, за которые есть прослушивания (новые первыми), и текущий год слушателя. */
@Serializable data class RewindYears(
    /** Год итогов: открытый событием, а у администратора при закрытом — текущий. */
    val current: Int = 0,
    /** Итоги открыты: карточки и истории видны. Закрытые видит только администратор (предпросмотр). */
    val open: Boolean = false,
    /** Когда итоги откроются сами (режим «Автоматически», пока закрыто) — для напоминания в приложении. */
    val opensAt: String? = null,
    /** Сезон итогов текущего года (с 1 декабря). */
    val season: Boolean = false,
    /** Итоги года `current` уже посмотрены: карточка «Твои итоги готовы» больше не нужна. */
    val seen: Boolean = false,
    /** Стиль историй этого слушателя. */
    val style: RewindStyle = RewindStyle.Unknown,
    val years: List<RewindYear> = emptyList(),
)

/** Роль в DalyWave. Роли совмещаются; человек без ролей видит экран «ждём доступа». */
@Serializable(with = Role.S::class)
enum class Role(override val raw: String) : Raw {
    Admin("admin"), Listener("listener"), Unknown("unknown");
    object S : RawSerializer<Role>("Role", entries, Unknown)
}

/** Сохранить предпросмотр обычным плейлистом. */
@Serializable data class SaveDescribed(
    val brief: DescribeBrief,
    val description: String? = null,
    val title: String = "",
    val trackIds: List<String> = emptyList(),
    /** Раз в неделю менять прослушанное на новое в том же духе. */
    val weekly: Boolean? = null,
)

/** `POST /api/rewind/{year}/more`: сохранить показанное плейлистом. */
@Serializable data class SaveRewindMore(
    /** Треки по порядку, до 100. */
    val trackIds: List<String> = emptyList(),
)

@Serializable data class SavedAlbum(
    val album: AlbumSummary,
    val savedAt: String = "",
)

@Serializable data class SavedAlbumPage(
    val items: List<SavedAlbum> = emptyList(),
    val nextCursor: String? = null,
)

@Serializable data class SearchResults(
    val albums: List<AlbumSummary> = emptyList(),
    val artists: List<ArtistSummary> = emptyList(),
    val scope: SearchScope = SearchScope.Unknown,
    /** «Возможно, вы искали …»: нашлось только похожее (опечатка), уверенного совпадения нет. */
    val suggestion: String? = null,
    val top: SearchTop? = null,
    val tracks: List<Track> = emptyList(),
)

@Serializable(with = SearchScope.S::class)
enum class SearchScope(override val raw: String) : Raw {
    Catalog("catalog"), Library("library"), Unknown("unknown");
    object S : RawSerializer<SearchScope>("SearchScope", entries, Unknown)
}

@Serializable data class SearchTop(
    val id: String,
    /** `artist` или `album` — из тех, что в ответе. */
    val kind: DeezerKind = DeezerKind.Unknown,
)

/** От чего радио. */
@Serializable(with = SeedKind.S::class)
enum class SeedKind(override val raw: String) : Raw {
    Track("track"), Artist("artist"), Album("album"), Playlist("playlist"), Text("text"), Year("year"), Unknown("unknown");
    object S : RawSerializer<SeedKind>("SeedKind", entries, Unknown)
}

/** Что умеет этот сервер: интерфейс прячет выключенное. Отвечает без входа — экрану входа тоже нужно. */
@Serializable data class ServerConfig(
    /** Всегда `dalywave`: по нему приложения узнают, что по адресу именно сервер DalyWave. */
    val app: String = "",
    /** Каталог Deezer: поиск по каталогу, чарты, новинки, похожие, страницы артистов целиком. */
    val deezer: Boolean = false,
    /** Загрузчик: скачивание записей, «Спорные», загрузчик на Mac, подписки с докачкой. */
    val downloader: Boolean = false,
    /** Своя музыка из папок на сервере подключена. */
    val library: Boolean = false,
    /** Название сервера (`DALYWAVE_SERVER_NAME`, по умолчанию «DalyWave»). */
    val name: String = "",
    val storage: StorageKind = StorageKind.Unknown,
    val version: String = "",
)

/** Сообщение сервера. */
@Serializable(with = ServerEvent.S::class)
sealed interface ServerEvent {
    /** Первое сообщение после подключения. */
    data class Hello(val v: rest.daly.wave.api.Hello) : ServerEvent
    /** Ответ на `ping` клиента. */
    data class Pong(val v: rest.daly.wave.api.Pong) : ServerEvent
    /** Сменился шаг скачивания записи (и, возможно, состояние её аудио). */
    data class AcquisitionUpdated(val v: rest.daly.wave.api.AcquisitionUpdate) : ServerEvent
    /** Задача очереди сменила состояние. Только администраторам. */
    data class JobUpdated(val v: rest.daly.wave.api.JobUpdate) : ServerEvent
    /** Медиатека изменилась (возможно, с другого устройства): пора запросить `/api/sync`. */
    data class LibraryChanged(val v: rest.daly.wave.api.LibraryChange) : ServerEvent
    /** Часть событий потеряна: перечитать то, что на экране, и запросить `/api/sync`. */
    data class Resync(val v: rest.daly.wave.api.Resync) : ServerEvent
    /** Управление между устройствами: список устройств изменился. */
    data class ConnectDevices(val v: rest.daly.wave.api.ConnectDevices) : ServerEvent
    /** Снимок состояния активного устройства. */
    data class ConnectState(val v: rest.daly.wave.api.ConnectState) : ServerEvent
    /** Активным стало другое устройство; при переносе — с состоянием, которое надо продолжить. */
    data class ConnectActive(val v: rest.daly.wave.api.ConnectActive) : ServerEvent
    /** Команда этому устройству от пульта. */
    data class ConnectCommand(val v: rest.daly.wave.api.ConnectCommand) : ServerEvent
    /** Ответ устройства на команду этого пульта. */
    data class ConnectAck(val v: rest.daly.wave.api.ConnectAck) : ServerEvent
    /** Подхват на другом устройстве: музыка перешла сюда (или отсюда) или предложение «Продолжить здесь?». */
    data class ConnectHandoff(val v: rest.daly.wave.api.ConnectHandoff) : ServerEvent
    /** Где заиграет музыка, выбранная на этом пульте (ответ на `connect.command` с `pick`). */
    data class ConnectPlaced(val v: rest.daly.wave.api.ConnectPlaced) : ServerEvent
    /** После двух одинаковых поправок сервер запомнил, где играть выбранное на устройстве. */
    data class ConnectLearned(val v: rest.daly.wave.api.ConnectLearned) : ServerEvent
    /** «Слушать вместе»: участники, настройки или треки гостей изменились (хозяину и гостям). */
    data class JamChanged(val v: rest.daly.wave.api.JamChanged) : ServerEvent
    /** «Слушать вместе»: что играет у хозяина — только гостям. */
    data class JamNow(val v: rest.daly.wave.api.JamNowEvent) : ServerEvent
    /** «Слушать вместе»: ❤ от участника (хозяину и гостям). */
    data class JamReaction(val v: rest.daly.wave.api.JamReaction) : ServerEvent
    /** Новое уведомление (или собранное из нескольких событий): тост и центр уведомлений. */
    data class NotificationNew(val v: rest.daly.wave.api.AppNotification) : ServerEvent
    /** Уведомления прочитаны (на этом или другом устройстве). */
    data class NotificationRead(val v: rest.daly.wave.api.NotificationsRead) : ServerEvent
    /** Друзья или запросы в друзья изменились (и приватность — на других устройствах). */
    data class FriendsChanged(val v: rest.daly.wave.api.FriendsChange) : ServerEvent
    /** Друг начал слушать другое или перестал. */
    data class FriendsActivity(val v: rest.daly.wave.api.FriendActivityEvent) : ServerEvent
    /** Режим вечеринки включён, выключен или сменились его настройки. */
    data class PartyChanged(val v: rest.daly.wave.api.Party) : ServerEvent
    /** У человека сменилось, что играет, или устройства на связи. Только администраторам. */
    data class AdminPresence(val v: rest.daly.wave.api.AdminPresence) : ServerEvent
    data class Unknown(val tag: String) : ServerEvent

    object S : TaggedSerializer<ServerEvent>("ServerEvent", "type") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "hello" -> Hello(o.to())
            "pong" -> Pong(o.to())
            "acquisition.updated" -> AcquisitionUpdated(o.to())
            "job.updated" -> JobUpdated(o.to())
            "library.changed" -> LibraryChanged(o.to())
            "resync" -> Resync(o.to())
            "connect.devices" -> ConnectDevices(o.to())
            "connect.state" -> ConnectState(o.to())
            "connect.active" -> ConnectActive(o.to())
            "connect.command" -> ConnectCommand(o.to())
            "connect.ack" -> ConnectAck(o.to())
            "connect.handoff" -> ConnectHandoff(o.to())
            "connect.placed" -> ConnectPlaced(o.to())
            "connect.learned" -> ConnectLearned(o.to())
            "jam.changed" -> JamChanged(o.to())
            "jam.now" -> JamNow(o.to())
            "jam.reaction" -> JamReaction(o.to())
            "notification.new" -> NotificationNew(o.to())
            "notification.read" -> NotificationRead(o.to())
            "friends.changed" -> FriendsChanged(o.to())
            "friends.activity" -> FriendsActivity(o.to())
            "party.changed" -> PartyChanged(o.to())
            "admin.presence" -> AdminPresence(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: ServerEvent) = when (v) {
            is Hello -> "hello" to v.v.json()
            is Pong -> "pong" to v.v.json()
            is AcquisitionUpdated -> "acquisition.updated" to v.v.json()
            is JobUpdated -> "job.updated" to v.v.json()
            is LibraryChanged -> "library.changed" to v.v.json()
            is Resync -> "resync" to v.v.json()
            is ConnectDevices -> "connect.devices" to v.v.json()
            is ConnectState -> "connect.state" to v.v.json()
            is ConnectActive -> "connect.active" to v.v.json()
            is ConnectCommand -> "connect.command" to v.v.json()
            is ConnectAck -> "connect.ack" to v.v.json()
            is ConnectHandoff -> "connect.handoff" to v.v.json()
            is ConnectPlaced -> "connect.placed" to v.v.json()
            is ConnectLearned -> "connect.learned" to v.v.json()
            is JamChanged -> "jam.changed" to v.v.json()
            is JamNow -> "jam.now" to v.v.json()
            is JamReaction -> "jam.reaction" to v.v.json()
            is NotificationNew -> "notification.new" to v.v.json()
            is NotificationRead -> "notification.read" to v.v.json()
            is FriendsChanged -> "friends.changed" to v.v.json()
            is FriendsActivity -> "friends.activity" to v.v.json()
            is PartyChanged -> "party.changed" to v.v.json()
            is AdminPresence -> "admin.presence" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

/** Сет применён: новый порядок и прежний — для «Отменить». */
@Serializable data class SetApplied(
    /** Порядок позиций до сборки: вернуть — `PUT /api/playlists/{id}/order`. */
    val previousItemIds: List<String> = emptyList(),
    val set: SetPreview,
)

/** «Собрать как сет»: как идёт энергия. */
@Serializable(with = SetCurve.S::class)
enum class SetCurve(override val raw: String) : Raw {
    Rise("rise"), Wave("wave"), Flat("flat"), Unknown("unknown");
    object S : RawSerializer<SetCurve>("SetCurve", entries, Unknown)
}

@Serializable data class SetEntry(
    /** Энергия трека 0…1 — для линии энергии сета. */
    val energy: Double? = null,
    val fit: SetFit? = null,
    val itemId: String = "",
    /** Поставлен по анализу; `false` — анализа нет, трек в конце в прежнем порядке. */
    val placed: Boolean = false,
    val trackId: String = "",
)

/** Как трек переходит из предыдущего — мягкая подсказка в списке. */
@Serializable(with = SetFit.S::class)
enum class SetFit(override val raw: String) : Raw {
    InKey("in_key"), Smooth("smooth"), Lift("lift"), Calm("calm"), Switch("switch"), Unknown("unknown");
    object S : RawSerializer<SetFit>("SetFit", entries, Unknown)
}

/** Настройки сборки сета. */
@Serializable data class SetOptions(
    val curve: SetCurve? = null,
    /** Позиция, с которой начать сет; без неё первый выбирается сам. */
    val firstItemId: String? = null,
    /** Не ставить подряд треки одного исполнителя. */
    val spreadArtists: Boolean? = null,
)

/** Порядок сета: новый порядок позиций и что изменится. */
@Serializable data class SetPreview(
    /** Новый порядок отличается от нынешнего. */
    val changed: Boolean = false,
    val curve: SetCurve = SetCurve.Unknown,
    /** Все позиции плейлиста в новом порядке. */
    val entries: List<SetEntry> = emptyList(),
    /** Плейлист собирается сам (микс): применить можно к своей копии. */
    val readOnly: Boolean = false,
    val smoothAfter: Int = 0,
    /** Переходов, которые сводятся плавно: сейчас и в новом порядке. */
    val smoothBefore: Int = 0,
    /** Треков без анализа (они в конце). */
    val unplaced: Int = 0,
)

/** Карточка для ссылки: то же видят превью в мессенджерах и статус в Discord. */
@Serializable data class ShareCard(
    val id: String,
    /** Публичный адрес обложки (у Deezer), который открывается без входа; `null` — обложки нет. */
    val image: String? = null,
    val kind: ShareKind = ShareKind.Unknown,
    /**
     * Трек — исполнители через запятую, альбом — главный исполнитель, плейлист — описание,
     * артист — пусто.
     */
    val subtitle: String = "",
    val title: String = "",
    /** Ссылка на страницу в DalyWave. */
    val url: String = "",
)

/** Что открывает ссылка `https://wave.daly.rest/{kind}/{id}`. */
@Serializable(with = ShareKind.S::class)
enum class ShareKind(override val raw: String) : Raw {
    Track("track"), Album("album"), Artist("artist"), Playlist("playlist"), Unknown("unknown");
    object S : RawSerializer<ShareKind>("ShareKind", entries, Unknown)
}

/** Общий список друзей у провайдера входа: один на все его приложения. */
@Serializable data class SharedFriends(
    val provider: OidcProvider? = null,
    val state: SharedState = SharedState.Unknown,
)

@Serializable(with = SharedState.S::class)
enum class SharedState(override val raw: String) : Raw {
    On("on"), Login("login"), Down("down"), Off("off"), Unknown("unknown");
    object S : RawSerializer<SharedState>("SharedState", entries, Unknown)
}

@Serializable data class Shelf(
    /**
     * Постоянный id полки: `continue`, `daily-mixes`, `new-releases`, `discover-weekly`, `recent-likes`,
     * `forgotten-favorites`, `top-artists`, `release-radar`, `recently-added`.
     */
    val id: String,
    val items: List<ShelfItem> = emptyList(),
    val kind: ShelfKind = ShelfKind.Unknown,
    /** Заголовок по-русски; английский интерфейс берёт свой по `id`. */
    val title: String = "",
)

/** Элемент полки: поле `type` говорит, что внутри. */
@Serializable(with = ShelfItem.S::class)
sealed interface ShelfItem {
    data class Track(val v: rest.daly.wave.api.Track) : ShelfItem
    data class Album(val v: rest.daly.wave.api.AlbumSummary) : ShelfItem
    data class Artist(val v: rest.daly.wave.api.ArtistSummary) : ShelfItem
    data class Playlist(val v: rest.daly.wave.api.PlaylistSummary) : ShelfItem
    data class Unknown(val tag: String) : ShelfItem

    object S : TaggedSerializer<ShelfItem>("ShelfItem", "type") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "track" -> Track(o.to())
            "album" -> Album(o.to())
            "artist" -> Artist(o.to())
            "playlist" -> Playlist(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: ShelfItem) = when (v) {
            is Track -> "track" to v.v.json()
            is Album -> "album" to v.v.json()
            is Artist -> "artist" to v.v.json()
            is Playlist -> "playlist" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

@Serializable(with = ShelfKind.S::class)
enum class ShelfKind(override val raw: String) : Raw {
    Continue("continue"), NewReleases("new_releases"), RecentLikes("recent_likes"), TopArtists("top_artists"), DailyMixes("daily_mixes"), DiscoverWeekly("discover_weekly"), ForgottenFavorites("forgotten_favorites"), ReleaseRadar("release_radar"), RecentlyAdded("recently_added"), Unknown("unknown");
    object S : RawSerializer<ShelfKind>("ShelfKind", entries, Unknown)
}

/** Итог входа без провайдера: сессия сайта (`me`) или адрес возврата в приложение с кодом. */
@Serializable data class SignInResult(
    val me: Me? = null,
    /** Вход приложения: браузер переходит сюда, приложение меняет код на токен. */
    val redirect: String? = null,
)

/** Поиск словами по звучанию: «грустный инди под дождь». */
@Serializable data class SoundSearch(
    /** Сколько треков в каждом списке: 1–50, по умолчанию 20. */
    val limit: Int? = null,
    val text: String = "",
)

@Serializable data class SoundSearchResults(
    /** Ближайшее из индекса каталога: то, что ещё не слушал. */
    val catalog: List<Track> = emptyList(),
    /** Ближайшее по звучанию из медиатеки: лайки, плейлисты, прослушанное, скачанное. */
    val library: List<Track> = emptyList(),
    /** Запрос, как его понял сервис анализа (английский для CLAP). */
    val query: String = "",
    /** Запрос переведён словарём. */
    val translated: Boolean = false,
    /** Незнакомые словарю слова: в поиск они не попали. */
    val unknownWords: List<String> = emptyList(),
)

/** Где сервер хранит файлы. */
@Serializable(with = StorageKind.S::class)
enum class StorageKind(override val raw: String) : Raw {
    S3("s3"), Fs("fs"), Memory("memory"), Unknown("unknown");
    object S : RawSerializer<StorageKind>("StorageKind", entries, Unknown)
}

/** Аудио ещё нет: скачивание стоит в очереди или идёт. */
@Serializable data class StreamPending(
    /** Следить за ним — `GET /api/acquisitions/{id}` или событие `acquisition.updated`. */
    val acquisitionId: String = "",
    /** Загрузчики на связи. */
    val downloadersOnline: Int = 0,
    /** Сколько скачиваний впереди; 0 — следующее или уже идёт. */
    val queuePosition: Int = 0,
)

/** Копию в нужном формате делают. */
@Serializable data class StreamPreparing(
    /** Спросить снова не раньше, мс. */
    val retryAfterMs: Int = 0,
)

/** Какой файл записи отдать. */
@Serializable(with = StreamQuality.S::class)
enum class StreamQuality(override val raw: String) : Raw {
    High("high"), Normal("normal"), Saver("saver"), Unknown("unknown");
    object S : RawSerializer<StreamQuality>("StreamQuality", entries, Unknown)
}

/** Аудио готово: ссылка на файл и всё, что нужно плееру без лишних запросов. */
@Serializable data class StreamReady(
    val bitrateKbps: Int? = null,
    val codec: AudioCodec = AudioCodec.Unknown,
    val container: AudioContainer = AudioContainer.Unknown,
    val durationMs: Int = 0,
    /** Ссылка перестаёт работать в это время (через 6 часов): потом — запросить поток снова. */
    val expiresAt: String = "",
    val fileId: String = "",
    val lossless: Boolean? = null,
    /** Интегральная громкость (EBU R128) — для выравнивания. */
    val loudnessLufs: Double? = null,
    /** Для `<audio>` и `MediaSource`: `audio/mp4; codecs="opus"`. */
    val mimeType: String = "",
    /** Какое качество отдано: при `saver` до готовности копии — `normal`. */
    val quality: StreamQuality? = null,
    val truePeakDb: Double? = null,
    /** Подписанная ссылка на файл в хранилище. */
    val url: String = "",
    /** Огибающая для полосы прокрутки: 512 точек, 0..1000. */
    val waveform: List<Int>? = null,
)

/** «Умное перемешивание»: похожее на весь список (альбом, плейлист), чтобы подмешать в очередь. */
@Serializable data class SuggestRequest(
    /** Что ещё не предлагать: уже подмешанное и убранное из очереди, до 500. */
    val exclude: List<String>? = null,
    /** 1–50, по умолчанию 20. */
    val limit: Int? = null,
    /** Треки списка, до 500: по их звучанию ищется похожее, сами они не предлагаются. */
    val trackIds: List<String> = emptyList(),
)

@Serializable data class SyncAlbum(
    val artistId: String = "",
    val deezerId: Long? = null,
    val durationMs: Int? = null,
    val explicit: Boolean = false,
    val genres: List<String> = emptyList(),
    val id: String,
    val image: ImageSet? = null,
    val label: String? = null,
    val palette: List<String>? = null,
    val recordType: RecordType = RecordType.Unknown,
    val releaseDate: String? = null,
    val rev: Long = 0L,
    val title: String = "",
    val tracksCount: Int? = null,
)

@Serializable data class SyncArtist(
    val deezerId: Long? = null,
    val id: String,
    val image: ImageSet? = null,
    val name: String = "",
    val rev: Long = 0L,
)

@Serializable data class SyncBlockedItem(
    val createdAt: String = "",
    val kind: BlockedKind = BlockedKind.Unknown,
    val refId: String = "",
    val rev: Long = 0L,
)

@Serializable data class SyncDeviceDownload(
    val deviceId: String = "",
    val id: String,
    /** `track`, `album`, `playlist`, `artist` или `liked`. */
    val kind: String = "",
    val refId: String? = null,
    val rev: Long = 0L,
)

/** Трек набора волны этого устройства: любимое (`favorite`) или новое (`fresh`). */
@Serializable data class SyncDeviceSetItem(
    val deviceId: String = "",
    val kind: String = "",
    val rev: Long = 0L,
    val score: Double = 0.0,
    val trackId: String = "",
)

/** Таблица локальной базы. */
@Serializable(with = SyncEntity.S::class)
enum class SyncEntity(override val raw: String) : Raw {
    Artists("artists"), Albums("albums"), Tracks("tracks"), Recordings("recordings"), LikedTracks("likedTracks"), SavedAlbums("savedAlbums"), FollowedArtists("followedArtists"), BlockedItems("blockedItems"), Playlists("playlists"), PlaylistItems("playlistItems"), DeviceDownloads("deviceDownloads"), DeviceSets("deviceSets"), TrackFeatures("trackFeatures"), WavePresets("wavePresets"), PlaylistFolders("playlistFolders"), Settings("settings"), Unknown("unknown");
    object S : RawSerializer<SyncEntity>("SyncEntity", entries, Unknown)
}

@Serializable data class SyncFollowedArtist(
    val artistId: String = "",
    val followedAt: String = "",
    val notify: Boolean = false,
    val policy: DownloadPolicy,
    val rev: Long = 0L,
)

@Serializable data class SyncLikedTrack(
    val likedAt: String = "",
    val rev: Long = 0L,
    val trackId: String = "",
)

@Serializable data class SyncPage(
    val albums: List<SyncAlbum> = emptyList(),
    val artists: List<SyncArtist> = emptyList(),
    val blockedItems: List<SyncBlockedItem> = emptyList(),
    /** Передать в `since` в следующий раз. */
    val cursor: String = "",
    val deviceDownloads: List<SyncDeviceDownload> = emptyList(),
    /** Только этого устройства (вход токеном приложения). */
    val deviceSets: List<SyncDeviceSetItem>? = null,
    val followedArtists: List<SyncFollowedArtist> = emptyList(),
    /** Есть ещё изменения: запросить следующую страницу сразу. */
    val hasMore: Boolean = false,
    val likedTracks: List<SyncLikedTrack> = emptyList(),
    val playlistFolders: List<SyncPlaylistFolder>? = null,
    val playlistItems: List<SyncPlaylistItem> = emptyList(),
    val playlists: List<SyncPlaylist> = emptyList(),
    val recordings: List<SyncRecording> = emptyList(),
    val savedAlbums: List<SyncSavedAlbum> = emptyList(),
    val settings: SyncSettings? = null,
    val tombstones: List<SyncTombstone> = emptyList(),
    val trackFeatures: List<SyncTrackFeatures>? = null,
    val tracks: List<SyncTrack> = emptyList(),
    val wavePresets: List<SyncWavePreset>? = null,
)

@Serializable data class SyncPlaylist(
    /** Совместный плейлист. */
    val collaborative: Boolean? = null,
    val createdAt: String = "",
    val description: String = "",
    val folderId: String? = null,
    val friendsCanSee: Boolean? = null,
    val id: String,
    val kind: PlaylistKind = PlaylistKind.Unknown,
    /** Участники совместного (без владельца): имена и аватары для «кто добавил». */
    val members: List<PersonRef>? = null,
    val owner: PersonRef? = null,
    val pinned: Boolean = false,
    val position: Double? = null,
    val rev: Long = 0L,
    val title: String = "",
    val updatedAt: String = "",
)

/** Папка плейлистов. */
@Serializable data class SyncPlaylistFolder(
    val collapsed: Boolean = false,
    val createdAt: String = "",
    val id: String,
    val position: Double = 0.0,
    val rev: Long = 0L,
    val title: String = "",
    val updatedAt: String = "",
)

@Serializable data class SyncPlaylistItem(
    val addedAt: String = "",
    /** Кто добавил (в совместном плейлисте). */
    val addedBy: String? = null,
    val id: String,
    val playlistId: String = "",
    val position: Double = 0.0,
    val rev: Long = 0L,
    val trackId: String = "",
)

@Serializable data class SyncRecording(
    val audioStatus: AudioStatus = AudioStatus.Unknown,
    val durationMs: Int = 0,
    val id: String,
    val isrc: String? = null,
    val primaryFileId: String? = null,
    val rev: Long = 0L,
)

@Serializable data class SyncSavedAlbum(
    val albumId: String = "",
    val rev: Long = 0L,
    val savedAt: String = "",
)

/** Настройки в синхронизации приложений: одна строка, `rev` — как у строк медиатеки. */
@Serializable data class SyncSettings(
    /** Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`). */
    val handoff: HandoffMode? = null,
    /**
     * «Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым;
     * если в каталоге есть чистая версия, играет она.
     */
    val hideExplicit: Boolean = false,
    val playlistSort: PlaylistSort = PlaylistSort.Unknown,
    val qualityCellular: CellularQuality = CellularQuality.Unknown,
    val qualityDownload: DownloadQuality = DownloadQuality.Unknown,
    val qualityWifi: WifiQuality = WifiQuality.Unknown,
    /** «Сообщить о проблеме» уходит и разработчикам, а не только администратору. */
    val shareProblems: Boolean? = null,
    /** `null` — ни разу не меняли (всё по умолчанию). */
    val updatedAt: String? = null,
    val rev: Long = 0L,
)

/** Удаление строки. `key` — ключ строки в camelCase, например `{ "trackId": … }` у `likedTracks`. */
@Serializable data class SyncTombstone(
    val deletedAt: String = "",
    val entity: SyncEntity = SyncEntity.Unknown,
    val key: JsonElement = JsonNull,
    val rev: Long = 0L,
)

@Serializable data class SyncTrack(
    val albumId: String? = null,
    /** По порядку: основные, затем приглашённые. */
    val artists: List<SyncTrackArtist> = emptyList(),
    val deezerId: Long? = null,
    val discNumber: Int = 0,
    val durationMs: Int = 0,
    val explicit: Boolean = false,
    val id: String,
    val isrc: String? = null,
    val recordingId: String? = null,
    val rev: Long = 0L,
    val title: String = "",
    val trackPosition: Int? = null,
    val version: String = "",
)

@Serializable data class SyncTrackArtist(
    val artistId: String = "",
    val role: ArtistRole = ArtistRole.Unknown,
)

/** Признаки звучания записи из анализа: по ним волна подбирает треки без сети. */
@Serializable data class SyncTrackFeatures(
    val approachability: Double? = null,
    val bpm: Double? = null,
    val danceability: Double? = null,
    val energy: Double? = null,
    val keyCamelot: String? = null,
    val language: String? = null,
    val party: Double? = null,
    val recordingId: String = "",
    val relaxed: Double? = null,
    val rev: Long = 0L,
    val valence: Double? = null,
    val voice: Double? = null,
)

/** Сохранённое сочетание настроек волны. */
@Serializable data class SyncWavePreset(
    val createdAt: String = "",
    val icon: String = "",
    val id: String,
    val name: String = "",
    val position: Double = 0.0,
    val rev: Long = 0L,
    val settings: WaveSettings,
)

/** «Меньше такого»: приглушённое направление звучания. Переживает ночной пересчёт граней. */
@Serializable data class TasteDamper(
    val createdAt: String = "",
    /** До трёх треков, по которым понятно, о чём речь. */
    val examples: List<Track> = emptyList(),
    val id: String,
    val label: String = "",
    /** Сила, 0..1: первое нажатие — 0,5, каждое следующее — сильнее, до 1. */
    val strength: Double = 0.0,
    val updatedAt: String = "",
)

/** Грань вкуса глазами слушателя. */
@Serializable data class TasteFacet(
    /** Главные артисты грани (до трёх). */
    val artists: List<ArtistSummary> = emptyList(),
    /** Насколько грань приглушена «меньше такого», 0..1. */
    val damped: Double = 0.0,
    /** «Меньше такого», которое её приглушает: отмена — `DELETE /api/taste/dampers/{id}`. */
    val damperId: String? = null,
    /** Треки-примеры (до шести), самые характерные первыми. */
    val examples: List<Track> = emptyList(),
    val id: String,
    /** «Трэп · Lowborn, Mzlff» */
    val label: String = "",
    /** Когда эту грань слушают заметно чаще остальных: `morning`, `day`, `evening`, `night`. */
    val peak: String? = null,
    /** Доля во вкусе, 0..1, с учётом «меньше такого»; сумма по граням — 1. */
    val share: Double = 0.0,
    val tracks: Int = 0,
    val updatedAt: String = "",
)

/** Из чего волна знает вкус. */
@Serializable data class TasteKnowledge(
    /** Из лайкнутого и дослушанного разобрано по звучанию. */
    val analyzed: Int = 0,
    val blocked: Int = 0,
    val dislikes: Int = 0,
    val likes: Int = 0,
    /** Треков, которые слушатель дослушивал. */
    val listened: Int = 0,
    /** Реакций в волне (лайк, пропуск, «не сейчас»…) за 30 дней. */
    val reactions: Int = 0,
    /** Последний сброс вкуса: прослушивания до него грани не строят. */
    val resetAt: String? = null,
    /** Когда грани собирались в последний раз. */
    val updatedAt: String? = null,
)

/**
 * Совпадение вкусов. Честная метрика из двух частей (каждая 0…1):
 * - `artists` — пересечение долей прослушиваний по артистам за полгода: сумма по общим артистам
 *   меньшей из двух долей (1 — слушаете одних и тех же в тех же пропорциях);
 * - `sound` — насколько близки грани вкуса по звучанию (взвешенная лучшая пара граней, косинус
 *   приведён к шкале, где «случайные треки» — около нуля).
 *
 * `percent` — среднее двух частей (или одна, если второй нет).
 */
@Serializable data class TasteMatch(
    val artists: Double? = null,
    val percent: Int = 0,
    val sound: Double? = null,
)

/** `GET /api/taste`. */
@Serializable data class TasteOverview(
    val dampers: List<TasteDamper> = emptyList(),
    val facets: List<TasteFacet> = emptyList(),
    val knows: TasteKnowledge,
    val stats: ListeningStats,
)

/** `POST /api/taste/reset`: подтверждение обязательно — сброс не отменить. */
@Serializable data class TasteReset(
    val confirm: Boolean = false,
)

@Serializable data class TopArtist(
    val artist: ArtistSummary,
    val minutes: Int = 0,
    val plays: Int = 0,
)

@Serializable data class TopGenre(
    /** Жанр Deezer как есть («Rap/Hip Hop») — английский интерфейс показывает его. */
    val id: String,
    /** По-русски («Рэп и хип-хоп»). */
    val name: String = "",
    /** Доля времени прослушивания, 0..1. */
    val share: Double = 0.0,
)

/** Трек каталога — позиция в альбоме. Одна запись (ISRC) может быть у нескольких треков. */
@Serializable data class Track(
    val album: AlbumRef? = null,
    /** Сначала основные артисты, затем приглашённые. */
    val artists: List<TrackArtist> = emptyList(),
    val audioStatus: AudioStatus = AudioStatus.Unknown,
    /** У explicit-трека — чистая версия той же песни в каталоге: её играет фильтр «Без нецензурного». */
    val cleanId: String? = null,
    val deezerId: Long? = null,
    val discNumber: Int = 0,
    val durationMs: Int = 0,
    val explicit: Boolean = false,
    val id: String,
    val isrc: String? = null,
    val liked: Boolean = false,
    /** `null`, пока ISRC трека неизвестен. */
    val recordingId: String? = null,
    val title: String = "",
    val trackPosition: Int? = null,
    /** Версия из названия у Deezer: «Slowed», «Remastered 2011». Пустая строка, если её нет. */
    val version: String = "",
)

/** Ответ `GET /api/tracks/{id}/analysis`. Списки — пустые, а не `null`, если данных нет. */
@Serializable data class TrackAnalysis(
    val beatsMs: List<Int> = emptyList(),
    val bpm: Double? = null,
    /** Уверенность модели в сетке долей, 0…1. */
    val bpmConfidence: Double? = null,
    val cues: AnalysisCues? = null,
    val downbeatsMs: List<Int> = emptyList(),
    val durationMs: Int? = null,
    val energy: Double? = null,
    /** Энергия по секундам, 0…1000. */
    val energyCurve: List<Int> = emptyList(),
    /** Файл, к которому привязана сетка: не совпал с `fileId` потока — сетка от другого файла. */
    val fileId: String? = null,
    val introEndMs: Int? = null,
    /** 8A, 11B … */
    val keyCamelot: String? = null,
    val keyConfidence: Double? = null,
    /** Начала фраз по 16 тактов (подмножество `phrasesMs`). */
    val majorPhrasesMs: List<Int> = emptyList(),
    val outroStartMs: Int? = null,
    /** Начала фраз по 8 тактов. */
    val phrasesMs: List<Int> = emptyList(),
    val trackId: String = "",
    /** Участки с вокалом: `[начало, конец]` в мс. */
    val vocalSegments: List<List<Int>> = emptyList(),
)

@Serializable data class TrackArtist(
    val id: String,
    val name: String = "",
    val role: ArtistRole = ArtistRole.Unknown,
)

/** Клип трека для ленты открытий. */
@Serializable data class TrackClip(
    /** Длина отрывка, мс. */
    val durationMs: Int? = null,
    val motion: AlbumMotion? = null,
    val state: VideoState = VideoState.Unknown,
    val sync: ClipSync? = null,
    val trackId: String = "",
    /** MP4 (H.264, 480p, без звука), подписанная ссылка на несколько часов. */
    val url: String? = null,
)

/** Ответ `GET /api/tracks/{id}/credits`. */
@Serializable data class TrackCredits(
    val label: String? = null,
    /** Продюсеры и звукорежиссёры. */
    val production: List<CreditPerson> = emptyList(),
    /** Страницы людей ещё ищутся: через несколько секунд у части имён появятся ссылки. */
    val resolving: Boolean = false,
    val trackId: String = "",
    /** Авторы музыки и слов. */
    val writing: List<CreditPerson> = emptyList(),
    val year: Int? = null,
)

/** Ответ `GET /api/tracks/{id}/hook`: что играть ~15 секунд перед включением, не трогая очередь. */
@Serializable data class TrackHook(
    val from: HookFrom = HookFrom.Unknown,
    /** Сколько звучит отрывок, мс. */
    val lengthMs: Int = 0,
    /**
     * Звука на сервере нет — подписанная ссылка на MP3-превью Deezer (живёт недолго, не хранить).
     * `null` вместе с `ready: false` — послушать нечего.
     */
    val previewUrl: String? = null,
    /** Звук трека на сервере: отрывок — из него, с `startMs` (ссылку плеер берёт как обычно). */
    val ready: Boolean = false,
    /** Начало отрывка от начала звука, мс. У превью — 0: Deezer сам режет его с припева. */
    val startMs: Int = 0,
    val trackId: String = "",
)

@Serializable data class TrackList(
    val items: List<Track> = emptyList(),
)

@Serializable data class TrackLookup(
    /** До 500 id; неизвестные пропускаются. */
    val ids: List<String> = emptyList(),
)

/** Ответ `GET /api/tracks/{id}/lyrics`. */
@Serializable data class TrackLyrics(
    val kind: LyricsKind = LyricsKind.Unknown,
    /** Строки по возрастанию времени — только у `synced`, иначе пусто. */
    val lines: List<LyricsLine> = emptyList(),
    /** Текст целиком — у `plain` (и у `synced`, если источник его дал). */
    val plain: String? = null,
    /** Откуда текст: `lrclib`. */
    val source: String? = null,
    val trackId: String = "",
)

/** Ответ `GET /api/tracks/{id}/stream`; поле `status` говорит, какой. */
@Serializable(with = TrackStream.S::class)
sealed interface TrackStream {
    /** 200: можно играть. */
    data class Ready(val v: rest.daly.wave.api.StreamReady) : TrackStream
    /** 202: скачивается или скоро начнётся. */
    data class Acquiring(val v: rest.daly.wave.api.StreamPending) : TrackStream
    /** 202: в очереди, но качать некому — загрузчик на Mac не на связи, серверный fetcher выключен. */
    data class WaitingForDownloader(val v: rest.daly.wave.api.StreamPending) : TrackStream
    /** 202: файл есть, но в нужном формате его ещё делают (`aac=true`) — спросить снова через пару секунд. */
    data class Preparing(val v: rest.daly.wave.api.StreamPreparing) : TrackStream
    data class Unknown(val tag: String) : TrackStream

    object S : TaggedSerializer<TrackStream>("TrackStream", "status") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "ready" -> Ready(o.to())
            "acquiring" -> Acquiring(o.to())
            "waiting_for_downloader" -> WaitingForDownloader(o.to())
            "preparing" -> Preparing(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: TrackStream) = when (v) {
            is Ready -> "ready" to v.v.json()
            is Acquiring -> "acquiring" to v.v.json()
            is WaitingForDownloader -> "waiting_for_downloader" to v.v.json()
            is Preparing -> "preparing" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

/** Одна версия песни: по одной на вид. */
@Serializable data class TrackVersion(
    val kind: VersionKind = VersionKind.Unknown,
    val track: Track,
)

/** Версии песни трека. В `items` — и сам трек; версий нет — в `items` только он. */
@Serializable data class TrackVersions(
    /** По порядку: оригинал, slowed, super slowed, sped up. */
    val items: List<TrackVersion> = emptyList(),
    /** Вид этого трека. */
    val kind: VersionKind = VersionKind.Unknown,
    val preferred: VersionKind? = null,
    val trackId: String = "",
)

/**
 * Задание компьютеру: набор и описание обучения (`dalywave-taste`, `wire::Package`). Отложенной части
 * в наборе нет — её проверяет сервер.
 */
@Serializable data class TrainClaim(
    val `package`: JsonElement = JsonNull,
    val rows: Int = 0,
    /** `global` или `personal`. */
    val scope: TrainScope = TrainScope.Unknown,
    val taskId: String = "",
)

@Serializable data class TrainClaimBody(
    val scope: TrainScope? = null,
)

/** Обучение на компьютере не удалось. */
@Serializable data class TrainFailure(
    val message: String = "",
)

/** Что сервер решил о присланных весах. */
@Serializable data class TrainOutcome(
    /** Собирает ли поток теперь эта версия. */
    val active: Boolean = false,
    val note: String = "",
    val version: String = "",
)

/** Чью сеть учить на этом компьютере. */
@Serializable(with = TrainScope.S::class)
enum class TrainScope(override val raw: String) : Raw {
    Auto("auto"), Global("global"), Personal("personal"), Unknown("unknown");
    object S : RawSerializer<TrainScope>("TrainScope", entries, Unknown)
}

/** Веса и как шло обучение (`dalywave-taste`: `wire::WireParams`, `TrainReport`). */
@Serializable data class TrainSubmit(
    val params: JsonElement = JsonNull,
    val report: JsonElement = JsonNull,
)

/** Режим переходов между треками. */
@Serializable(with = TransitionMode.S::class)
enum class TransitionMode(override val raw: String) : Raw {
    Gapless("gapless"), Smooth("smooth"), Smart("smart"), Dj("dj"), Unknown("unknown");
    object S : RawSerializer<TransitionMode>("TransitionMode", entries, Unknown)
}

/** `POST /api/auth/tv/approve`. */
@Serializable data class TvApprove(
    /** Код с экрана; регистр, пробелы и дефис не важны. */
    val userCode: String = "",
)

/** Код для экрана телевизора. */
@Serializable data class TvCode(
    /** Секрет телевизора для `POST /api/auth/tv/token`; на экран не выводится. */
    val deviceCode: String = "",
    val expiresAt: String = "",
    /** Не спрашивать чаще, секунд. */
    val intervalSecs: Int = 0,
    /** Короткий код для экрана, например `KQ7M-4TXP`. */
    val userCode: String = "",
    /** Куда идти подтверждать: `https://wave.daly.rest/tv`. */
    val verificationUrl: String = "",
    /** То же с кодом — для QR. */
    val verificationUrlComplete: String = "",
)

/** `POST /api/auth/tv/code`: телевизор просит код. */
@Serializable data class TvCodeRequest(
    /** Имя для «Доступа»; по умолчанию «Apple TV» или «Телевизор». */
    val deviceName: String? = null,
    /** `tvos` — приложение Apple TV (получит токен `dwd_…`), `web` — браузер телевизора (получит cookie). */
    val platform: Platform = Platform.Unknown,
)

/** `GET /api/auth/tv/{code}`: что подтверждает человек. */
@Serializable data class TvLogin(
    val deviceName: String = "",
    val expiresAt: String = "",
    val platform: Platform = Platform.Unknown,
    val userCode: String = "",
)

/** Браузер телевизора вошёл: cookie `dw_session` уже стоит. */
@Serializable data class TvSignedIn(
    val user: User,
)

/** Ответ `POST /api/auth/tv/token`; поле `status` говорит, какой. */
@Serializable(with = TvToken.S::class)
sealed interface TvToken {
    /** Ещё не подтвердили: спросить через `intervalSecs`. */
    data object Pending : TvToken
    /** Приложение Apple TV: токен устройства (показывается один раз). */
    data class Ready(val v: rest.daly.wave.api.AppToken) : TvToken
    /** Браузер телевизора: сессия сайта в cookie. */
    data class SignedIn(val v: rest.daly.wave.api.TvSignedIn) : TvToken
    data class Unknown(val tag: String) : TvToken

    object S : TaggedSerializer<TvToken>("TvToken", "status") {
        override fun read(tag: String, o: JsonObject) = when (tag) {
            "pending" -> Pending
            "ready" -> Ready(o.to())
            "signed_in" -> SignedIn(o.to())
            else -> Unknown(tag)
        }
        override fun write(v: TvToken) = when (v) {
            is Pending -> "pending" to null
            is Ready -> "ready" to v.v.json()
            is SignedIn -> "signed_in" to v.v.json()
            is Unknown -> v.tag to null
        }
    }
}

/** `POST /api/auth/tv/token`. */
@Serializable data class TvTokenRequest(
    val appVersion: String? = null,
    val deviceCode: String = "",
)

/** «Скоро выйдет»: сохранённое заранее и анонсы артистов из подписок, ближайшие первыми. */
@Serializable data class UpcomingList(
    val items: List<UpcomingRelease> = emptyList(),
)

/** Анонсированный релиз: дата выхода ещё не наступила (по часовому поясу слушателя). */
@Serializable data class UpcomingRelease(
    /** Дата выхода — `album.releaseDate`. */
    val album: AlbumSummary,
    /** Артист релиза — в подписках. */
    val followed: Boolean = false,
    /** Сохранён заранее: в день выхода сервер положит его в медиатеку и пришлёт уведомление. */
    val presaved: Boolean = false,
)

/** Человек в DalyWave. */
@Serializable data class User(
    val avatarUrl: String? = null,
    val email: String? = null,
    val id: String,
    val name: String = "",
)

@Serializable data class UserSettings(
    /** Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`). */
    val handoff: HandoffMode? = null,
    /**
     * «Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым;
     * если в каталоге есть чистая версия, играет она.
     */
    val hideExplicit: Boolean = false,
    val playlistSort: PlaylistSort = PlaylistSort.Unknown,
    val qualityCellular: CellularQuality = CellularQuality.Unknown,
    val qualityDownload: DownloadQuality = DownloadQuality.Unknown,
    val qualityWifi: WifiQuality = WifiQuality.Unknown,
    /** «Сообщить о проблеме» уходит и разработчикам, а не только администратору. */
    val shareProblems: Boolean? = null,
    /** `null` — ни разу не меняли (всё по умолчанию). */
    val updatedAt: String? = null,
)

/** Изменить часть настроек; не названные поля остаются как были. */
@Serializable data class UserSettingsPatch(
    val handoff: HandoffMode? = null,
    val hideExplicit: Boolean? = null,
    val playlistSort: PlaylistSort? = null,
    val qualityCellular: CellularQuality? = null,
    val qualityDownload: DownloadQuality? = null,
    val qualityWifi: WifiQuality? = null,
    val shareProblems: Boolean? = null,
)

/** Исполнитель, у которого человек выбрал не оригинал. */
@Serializable data class VersionChoice(
    val artistId: String = "",
    val kind: VersionKind = VersionKind.Unknown,
)

/** Выбор версии: в следующий раз у этого исполнителя играет та же. */
@Serializable data class VersionChoiceBody(
    val kind: VersionKind = VersionKind.Unknown,
)

@Serializable data class VersionChoices(
    val items: List<VersionChoice> = emptyList(),
)

/**
 * Вид версии по названию релиза: «(Slowed + Reverb)» — slowed, «(Ultra Slowed)» — super slowed,
 * «(Nightcore)» — sped up. Ремиксы, 8D и концертные записи версиями не считаются.
 */
@Serializable(with = VersionKind.S::class)
enum class VersionKind(override val raw: String) : Raw {
    Original("original"), Slowed("slowed"), SuperSlowed("super_slowed"), SpedUp("sped_up"), Unknown("unknown");
    object S : RawSerializer<VersionKind>("VersionKind", entries, Unknown)
}

/** Есть ли видео. */
@Serializable(with = VideoState.S::class)
enum class VideoState(override val raw: String) : Raw {
    Ready("ready"), Pending("pending"), None("none"), Unknown("unknown");
    object S : RawSerializer<VideoState>("VideoState", entries, Unknown)
}

/** Занятие: задаёт границы энергии и темпа и ход сессии («Засыпаю» снижает энергию, «Просыпаюсь» — поднимает). */
@Serializable(with = WaveActivity.S::class)
enum class WaveActivity(override val raw: String) : Raw {
    Any("any"), Wake("wake"), Road("road"), Work("work"), Sport("sport"), Rest("rest"), Sleep("sleep"), Party("party"), Unknown("unknown");
    object S : RawSerializer<WaveActivity>("WaveActivity", entries, Unknown)
}

/** Характер: сколько знакомого и нового, популярное или редкое. */
@Serializable(with = WaveCharacter.S::class)
enum class WaveCharacter(override val raw: String) : Raw {
    Fav("fav"), Mix("mix"), New("new"), Pop("pop"), Rare("rare"), Unknown("unknown");
    object S : RawSerializer<WaveCharacter>("WaveCharacter", entries, Unknown)
}

/** «Как подобран»: всё для карты вкуса у трека, который подобрала волна. */
@Serializable data class WaveExplain(
    /** Варианты подбора с координатами; следа нет (старый показ) — пусто. */
    val candidates: List<ExplainCandidate> = emptyList(),
    /** Сколько вариантов рассматривал подбор (с отсеянными); следа нет — `null`. */
    val considered: Int? = null,
    /** Остальной каталог вокруг — «пыль» карты: x0, y0, x1, y1, … */
    val dust: List<Double> = emptyList(),
    /** Грань, из которой пришёл трек (номер в `facets`). */
    val facet: Int? = null,
    val facets: List<ExplainFacet> = emptyList(),
    /** Причины коротко — для чипов: главное первым. */
    val reasons: List<WhyLine> = emptyList(),
    val rivals: List<ExplainRival> = emptyList(),
    /** Последние треки сессии до этого, по порядку. */
    val session: List<ExplainStep> = emptyList(),
    val track: Track,
    val x: Double = 0.0,
    val y: Double = 0.0,
)

@Serializable data class WaveFeedback(
    val kind: WaveFeedbackKind = WaveFeedbackKind.Unknown,
    /** Где был трек в момент реакции: ранний пропуск весит больше позднего. */
    val positionMs: Int? = null,
    val trackId: String = "",
)

/** Реакция на трек волны. */
@Serializable(with = WaveFeedbackKind.S::class)
enum class WaveFeedbackKind(override val raw: String) : Raw {
    Like("like"), Dislike("dislike"), Skip("skip"), NotNow("not_now"), MoreLikeThis("more_like_this"), Completed("completed"), Unknown("unknown");
    object S : RawSerializer<WaveFeedbackKind>("WaveFeedbackKind", entries, Unknown)
}

/** Трек выдачи: почему он здесь и данные для стыков (темп, тональность по Камелоту, энергия). */
@Serializable data class WaveItem(
    val bpm: Double? = null,
    /** 0..1. */
    val energy: Double? = null,
    /** 8A, 11B … */
    val keyCamelot: String? = null,
    val reason: Reason,
    val track: Track,
)

@Serializable data class WaveItems(
    val items: List<WaveItem> = emptyList(),
)

@Serializable(with = WaveLanguage.S::class)
enum class WaveLanguage(override val raw: String) : Raw {
    Any("any"), Ru("ru"), Foreign("foreign"), None("none"), Unknown("unknown");
    object S : RawSerializer<WaveLanguage>("WaveLanguage", entries, Unknown)
}

@Serializable(with = WaveMood.S::class)
enum class WaveMood(override val raw: String) : Raw {
    Any("any"), Energetic("energetic"), Happy("happy"), Calm("calm"), Sad("sad"), Unknown("unknown");
    object S : RawSerializer<WaveMood>("WaveMood", entries, Unknown)
}

/** Готова ли волна к запуску. */
@Serializable(with = WavePrepState.S::class)
enum class WavePrepState(override val raw: String) : Raw {
    Preparing("preparing"), Ready("ready"), Unknown("unknown");
    object S : RawSerializer<WavePrepState>("WavePrepState", entries, Unknown)
}

/** Сохранённое сочетание настроек волны: запускает волну в одно нажатие. */
@Serializable data class WavePreset(
    val createdAt: String = "",
    /** Имя иконки Phosphor без префикса: `laptop`, `moon-stars`. */
    val icon: String = "",
    val id: String,
    val name: String = "",
    /** Порядок карточек — по возрастанию. */
    val position: Double = 0.0,
    /** Без затравки: радио не сохраняется. */
    val settings: WaveSettings,
)

/** Сочетания по порядку карточек. */
@Serializable data class WavePresetList(
    val items: List<WavePreset> = emptyList(),
)

/** Новый порядок: названные сочетания — первыми в этом порядке, остальные — после, как были. */
@Serializable data class WavePresetOrder(
    val ids: List<String> = emptyList(),
)

/** Правка сочетания: переданные поля меняются. */
@Serializable data class WavePresetPatch(
    val icon: String? = null,
    val name: String? = null,
    val settings: WaveSettings? = null,
)

/** Затравка: `id` — для трека, артиста, альбома и плейлиста, `text` — для описания словами и года. */
@Serializable data class WaveSeed(
    val id: String? = null,
    val text: String? = null,
    val type: SeedKind = SeedKind.Unknown,
)

/** Сессия волны (или радио — с затравкой). */
@Serializable data class WaveSession(
    val id: String,
    /** … и сколько нужно, чтобы начать. */
    val need: Int = 0,
    /** Начало волны в порядке игры: подобрано под настройки, готовое — первым. Дальше — `next`. */
    val queue: List<WaveItem> = emptyList(),
    /** Сколько треков начала уже на сервере … */
    val ready: Int = 0,
    /** Сколько треков уже выдано. */
    val served: Int = 0,
    val settings: WaveSettings,
    val startedAt: String = "",
    /** `preparing` — первые треки под настройки ещё скачиваются; `ready` — очередь можно играть. */
    val state: WavePrepState = WavePrepState.Unknown,
    /** Подпись: «Моя волна», «Радио: Lowborn», «По запросу «…»». */
    val title: String = "",
)

/** Настройки волны; не переданные — по умолчанию: любое занятие, знакомое и новое, любое настроение и язык. */
@Serializable data class WaveSettings(
    val activity: WaveActivity? = null,
    val character: WaveCharacter? = null,
    val language: WaveLanguage? = null,
    val mood: WaveMood? = null,
    val seed: WaveSeed? = null,
    /** Темп бега, шагов в минуту (140–200), для «Тренируюсь»: темп треков подстраивается под него. */
    val tempo: Int? = null,
)

@Serializable data class WebPushKeys(
    /** Секрет аутентификации, base64url. */
    val auth: String = "",
    /** Открытый ключ браузера P-256, base64url. */
    val p256dh: String = "",
)

/** Подписка браузера — `PushSubscription.toJSON()`. */
@Serializable data class WebPushSubscription(
    val endpoint: String = "",
    val keys: WebPushKeys,
)

/** О чём строка объяснения — для значка. */
@Serializable(with = WhyKind.S::class)
enum class WhyKind(override val raw: String) : Raw {
    Artist("artist"), Recent("recent"), Facet("facet"), Familiar("familiar"), New("new"), Moment("moment"), Seed("seed"), Release("release"), Explore("explore"), Learned("learned"), Unknown("unknown");
    object S : RawSerializer<WhyKind>("WhyKind", entries, Unknown)
}

@Serializable data class WhyLine(
    val kind: WhyKind = WhyKind.Unknown,
    /** Готовый текст по-русски: «Похоже на Rushex, которого ты часто слушаешь». */
    val text: String = "",
)

/** «Почему этот трек» — понятными словами, по тому, что на самом деле повлияло на выбор. */
@Serializable data class WhyTrack(
    /** Только администратору: оценки и сходства, версия сети, грань — как в разделе «Рекомендации». */
    val details: JsonElement? = null,
    /** Главное — первым. */
    val lines: List<WhyLine> = emptyList(),
    val track: Track,
)

/**
 * Качество по Wi-Fi: «Высокое» — lossless, если он есть у записи, иначе лучший файл; «Обычное» — Opus
 * 130–160 кбит/с.
 */
@Serializable(with = WifiQuality.S::class)
enum class WifiQuality(override val raw: String) : Raw {
    High("high"), Normal("normal"), Unknown("unknown");
    object S : RawSerializer<WifiQuality>("WifiQuality", entries, Unknown)
}

/** «Неверная запись»: что не так с тем, что играет. */
@Serializable(with = WrongRecordingReason.S::class)
enum class WrongRecordingReason(override val raw: String) : Raw {
    WrongSong("wrong_song"), WrongVersion("wrong_version"), BadQuality("bad_quality"), Cut("cut"), Unknown("unknown");
    object S : RawSerializer<WrongRecordingReason>("WrongRecordingReason", entries, Unknown)
}

@Serializable data class WrongRecordingReport(
    /** Необязательный комментарий, до 500 символов. */
    val comment: String? = null,
    val reason: WrongRecordingReason = WrongRecordingReason.Unknown,
)

/** Жалоба принята: спорная запись в админке и новое скачивание без этой записи. */
@Serializable data class WrongRecordingResult(
    /** Новое скачивание; нет — у записи уже идёт скачивание или её не скачать заново. */
    val acquisitionId: String? = null,
    /** Скачивание со статусом `disputed` — в разделе «Спорные». */
    val disputeId: String = "",
)

/**
 * Перенос из «Яндекс Музыки». Ссылка — на плейлист (`music.yandex.ru/users/<логин>/playlists/<номер>`,
 * `music.yandex.ru/playlists/<id>`) или на «Мне нравится» открытого профиля (`…/users/<логин>/tracks`).
 * Ключ входа (OAuth-токен «Яндекс Музыки») нужен, если Яндекс не отдаёт данные без входа; с ним и без
 * ссылки переносятся «Мне нравится» и все плейлисты аккаунта. Ключ используется только в этом
 * запросе: не сохраняется и не пишется в журналы.
 */
@Serializable data class YandexImportRequest(
    val token: String? = null,
    val url: String? = null,
)

/** Плейлист YouTube или YouTube Music по ссылке (`…?list=PL…`). */
@Serializable data class YoutubeImportRequest(
    val url: String = "",
)
