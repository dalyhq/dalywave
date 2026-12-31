// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.
#nullable enable
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace DalyWave.Core;

/// <summary>Свой аккаунт в настройках: логин, пароль, привязанные входы.</summary>
public sealed record Account {
    public bool HasPassword { get; init; }
    public Arr<LinkedIdentity> Identities { get; init; } = [];
    /// <summary>Провайдеры, которые ещё можно привязать.</summary>
    public Arr<OidcProvider> Linkable { get; init; } = [];
    /// <summary>Можно ли задать логин и пароль (свои аккаунты включены на сервере).</summary>
    public bool Local { get; init; }
    public string? Username { get; init; }
}

/// <summary>Зачем скачивается запись. Хранится в `acquisitions.reason`.</summary>
[JsonConverter(typeof(Wire<AcquireReason>))]
public enum AcquireReason {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("play")] Play,
    [Word("wave")] Wave,
    [Word("like")] Like,
    [Word("playlist")] Playlist,
    [Word("album")] Album,
    [Word("subscription")] Subscription,
    [Word("discovery")] Discovery,
    [Word("import")] Import,
    [Word("manual")] Manual,
    [Word("upgrade")] Upgrade,
}

/// <summary>Скачивание записи: шаг, место в очереди, есть ли кому качать.</summary>
public sealed record Acquisition {
    /// <summary>Сколько раз задачу брали в работу.</summary>
    public long Attempts { get; init; }
    public AudioStatus AudioStatus { get; init; }
    public string CreatedAt { get; init; } = "";
    /// <summary>Загрузчики на связи (обращались в последние две минуты).</summary>
    public long DownloadersOnline { get; init; }
    public string? Error { get; init; }
    public string? FinishedAt { get; init; }
    public required string Id { get; init; }
    public string Lane { get; init; } = "";
    /// <summary>Сколько скачиваний впереди; 0 — следующее или уже идёт; `null`, если скачивание закончилось.</summary>
    public long? QueuePosition { get; init; }
    public AcquireReason Reason { get; init; }
    public string RecordingId { get; init; } = "";
    public AcquisitionStatus Status { get; init; }
    public string TrackId { get; init; } = "";
    public string UpdatedAt { get; init; } = "";
    /// <summary>В очереди, но качать некому: загрузчиков на связи нет, серверный fetcher выключен.</summary>
    public bool WaitingForDownloader { get; init; }
}

/// <summary>Шаг поиска и скачивания одной записи. Хранится в `acquisitions.status`.</summary>
[JsonConverter(typeof(Wire<AcquisitionStatus>))]
public enum AcquisitionStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("queued")] Queued,
    [Word("matching")] Matching,
    [Word("downloading")] Downloading,
    [Word("verifying")] Verifying,
    [Word("processing")] Processing,
    [Word("ready")] Ready,
    [Word("disputed")] Disputed,
    [Word("unavailable")] Unavailable,
    [Word("failed")] Failed,
    [Word("cancelled")] Cancelled,
}

public sealed record AcquisitionUpdate {
    public AudioStatus AudioStatus { get; init; }
    public string? Error { get; init; }
    public required string Id { get; init; }
    public string RecordingId { get; init; } = "";
    public AcquisitionStatus Status { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Годы на сцене. `to: null` — по сей день.</summary>
public sealed record ActiveYears {
    public long From { get; init; }
    public long? To { get; init; }
}

/// <summary>Откуда играет: альбом, плейлист, артист — нажатие открывает его.</summary>
public sealed record ActivityContext {
    public required string Id { get; init; }
    public string Title { get; init; } = "";
    public ContextType Type { get; init; }
}

/// <summary>Добавить треки: в конец, в начало или после позиции.</summary>
public sealed record AddPlaylistItems {
    /// <summary>После этой позиции; без неё — в конец (или в начало при `atStart`).</summary>
    public string? AfterItemId { get; init; }
    public bool? AtStart { get; init; }
    public Arr<string> TrackIds { get; init; } = [];
}

/// <summary>Пригласить друзей в совместный плейлист.</summary>
public sealed record AddPlaylistMembers {
    public Arr<string> UserIds { get; init; } = [];
}

public sealed record AddedPlaylistItems {
    public Arr<PlaylistItem> Items { get; init; } = [];
    /// <summary>Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист.</summary>
    public bool Rebalanced { get; init; }
}

/// <summary>Живое событие админке: у человека сменилось, что играет, или устройства.</summary>
public sealed record AdminPresence {
    public string UserId { get; init; } = "";
}

public sealed record AgentComputer {
    /// <summary>Владелец пустил запросы в домашнюю сеть</summary>
    public bool? HomeNetwork { get; init; }
    public string Name { get; init; } = "";
    public bool Online { get; init; }
}

/// <summary>`GET /api/bridge/agent/status?sub=`: кто сейчас готов сходить по адресу. По нему сервис решает, предлагать ли источник, которому нужен домашний агент, и не ждёт отказа от каждого запроса.</summary>
public sealed record AgentReady {
    public AgentComputer? Own { get; init; }
    public AgentComputer? Shared { get; init; }
}

/// <summary>Страница альбома.</summary>
public sealed record AlbumDetail {
    public required AlbumSummary Album { get; init; }
    public long? Fans { get; init; }
    public Arr<string> Genres { get; init; } = [];
    public string? Label { get; init; }
    /// <summary>Сколько треков уже на сервере.</summary>
    public long ReadyTracks { get; init; }
    /// <summary>Сумма длительностей треков.</summary>
    public long TotalDurationMs { get; init; }
    /// <summary>По порядку: диск, затем позиция.</summary>
    public Arr<Track> Tracks { get; init; } = [];
    public string? Upc { get; init; }
}

/// <summary>Живая обложка альбома.</summary>
public sealed record AlbumMotion {
    public string AlbumId { get; init; } = "";
    /// <summary>Квадратное видео (MP4, H.264, без звука), подписанная ссылка на несколько часов.</summary>
    public string? Square { get; init; }
    public VideoState State { get; init; }
    /// <summary>Вертикальное видео для телефона, если у обложки оно есть.</summary>
    public string? Tall { get; init; }
}

public sealed record AlbumRef {
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public string Title { get; init; } = "";
}

/// <summary>Карточка альбома в списках.</summary>
public sealed record AlbumSummary {
    public required ArtistRef Artist { get; init; }
    public long? DeezerId { get; init; }
    public long? DurationMs { get; init; }
    public bool Explicit { get; init; }
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    /// <summary>3–5 основных цветов обложки (`#rrggbb`, самый заметный первым); `null`, пока обложка не скопирована.</summary>
    public Arr<string>? Palette { get; init; }
    public RecordType RecordType { get; init; }
    public string? ReleaseDate { get; init; }
    public bool Saved { get; init; }
    public string Title { get; init; } = "";
    public long? TracksCount { get; init; }
}

/// <summary>Предложенные точки сведения: с какой сильной доли входить в трек и где из него выходить.</summary>
public sealed record AnalysisCues {
    public long MixInMs { get; init; }
    public long MixOutMs { get; init; }
}

/// <summary>Среда APNs: отладочные сборки получают токены песочницы, TestFlight и App Store — боевые.</summary>
[JsonConverter(typeof(Wire<ApnsEnvironment>))]
public enum ApnsEnvironment {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("sandbox")] Sandbox,
    [Word("production")] Production,
}

public sealed record AppDownload {
    /// <summary>`aarch64`, `x86_64` или `universal` (Android и плагин)</summary>
    public string Arch { get; init; } = "";
    /// <summary>Под каким именем файл сохранится, например `DalyWave-0.2.0.dmg`</summary>
    public string FileName { get; init; } = "";
    /// <summary>Минимальная версия системы: `13` — macOS 13, `10` — Windows 10, `8` — Android 8.0, `7.6` — Stream Deck</summary>
    public string MinOsVersion { get; init; } = "";
    /// <summary>`macos`, `windows`, `android` или `streamdeck`</summary>
    public string Os { get; init; } = "";
    /// <summary>`mac` (Apple silicon), `mac-intel`, `windows`, `android`, `streamdeck` (плагин Stream Deck)</summary>
    public string Platform { get; init; } = "";
    public string PublishedAt { get; init; } = "";
    /// <summary>Размер установщика</summary>
    public long SizeBytes { get; init; }
    /// <summary>Скачать: редирект на файл этого сервера или прямая ссылка на файл выпуска GitHub</summary>
    public string Url { get; init; } = "";
    public string Version { get; init; } = "";
}

public sealed record AppRelease {
    public string Arch { get; init; } = "";
    /// <summary>Размер установщика, если он есть в выпуске</summary>
    public long? InstallerSizeBytes { get; init; }
    public string? Notes { get; init; }
    public string PublishedAt { get; init; } = "";
    public long SizeBytes { get; init; }
    public string Target { get; init; } = "";
    public string Version { get; init; } = "";
}

public sealed record AppToken {
    public required Device Device { get; init; }
    /// <summary>`dwd_…`: передаётся как `Authorization: Bearer`. Показывается один раз.</summary>
    public string Token { get; init; } = "";
    public required User User { get; init; }
}

public sealed record AppTokenRequest {
    public string? AppVersion { get; init; }
    /// <summary>Одноразовый код из адреса возврата, живёт 60 секунд.</summary>
    public string Code { get; init; } = "";
    public string CodeVerifier { get; init; } = "";
}

/// <summary>Коротко об артисте из Википедии.</summary>
public sealed record ArtistAbout {
    public ActiveYears? Active { get; init; }
    /// <summary>До трёх жанров.</summary>
    public Arr<string> Genres { get; init; } = [];
    /// <summary>Группа, а не человек.</summary>
    public bool Group { get; init; }
    /// <summary>Язык статьи: `ru` или `en`.</summary>
    public string Lang { get; init; } = "";
    /// <summary>Город рождения или основания.</summary>
    public string? Origin { get; init; }
    /// <summary>Начало статьи: несколько предложений, без ударений.</summary>
    public string Summary { get; init; } = "";
    /// <summary>Статья целиком — «Читать дальше».</summary>
    public string Url { get; init; } = "";
}

/// <summary>Страница артиста.</summary>
public sealed record ArtistDetail {
    public required ArtistSummary Artist { get; init; }
    public FollowState? Follow { get; init; }
    public Arr<ArtistSummary> Related { get; init; } = [];
    public required Releases Releases { get; init; }
    public Arr<Track> TopTracks { get; init; } = [];
    /// <summary>Сколько треков дискографии уже на сервере («скачано 48 из 132»).</summary>
    public long TracksOnServer { get; init; }
    public long TracksTotal { get; init; }
    /// <summary>Анонсированные релизы («Скоро»), ближайшие первыми. В `releases` их нет.</summary>
    public Arr<UpcomingRelease>? Upcoming { get; init; }
}

/// <summary>Ответ `GET /api/artists/{id}/about`. `about: null` — статьи нет, блока нет.</summary>
public sealed record ArtistInfo {
    public ArtistAbout? About { get; init; }
    public string ArtistId { get; init; } = "";
}

public sealed record ArtistRef {
    public required string Id { get; init; }
    public string Name { get; init; } = "";
}

[JsonConverter(typeof(Wire<ArtistRole>))]
public enum ArtistRole {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("main")] Main,
    [Word("featured")] Featured,
}

/// <summary>Карточка артиста в списках.</summary>
public sealed record ArtistSummary {
    public long? AlbumsCount { get; init; }
    public long? DeezerId { get; init; }
    public long? Fans { get; init; }
    public bool Followed { get; init; }
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public string Name { get; init; } = "";
}

/// <summary>Кодек аудиофайла. Хранится в `audio_files.codec`.</summary>
[JsonConverter(typeof(Wire<AudioCodec>))]
public enum AudioCodec {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("opus")] Opus,
    [Word("vorbis")] Vorbis,
    [Word("aac")] Aac,
    [Word("mp3")] Mp3,
    [Word("flac")] Flac,
    [Word("alac")] Alac,
    [Word("pcm")] Pcm,
}

/// <summary>Контейнер аудиофайла. Хранится в `audio_files.container`.</summary>
[JsonConverter(typeof(Wire<AudioContainer>))]
public enum AudioContainer {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("ogg")] Ogg,
    [Word("webm")] Webm,
    [Word("mp4")] Mp4,
    [Word("mp3")] Mp3,
    [Word("flac")] Flac,
    [Word("wav")] Wav,
}

/// <summary>Есть ли аудио записи на сервере. Интерфейс показывает это значками.</summary>
[JsonConverter(typeof(Wire<AudioStatus>))]
public enum AudioStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("none")] None,
    [Word("queued")] Queued,
    [Word("acquiring")] Acquiring,
    [Word("ready")] Ready,
    [Word("disputed")] Disputed,
    [Word("unavailable")] Unavailable,
    [Word("failed")] Failed,
}

/// <summary>Какие способы входа включены на сервере.</summary>
public sealed record AuthProviders {
    /// <summary>Публичное демо: на экране входа — «Войти в демо» без пароля (`POST /api/auth/demo`).</summary>
    public bool? Demo { get; init; }
    /// <summary>Свои аккаунты: форма логина и пароля.</summary>
    public bool Local { get; init; }
    public OidcProvider? Oidc { get; init; }
    /// <summary>Включён ли аварийный вход паролем из `.env`.</summary>
    public bool Password { get; init; }
    /// <summary>Провайдеры OIDC в порядке кнопок.</summary>
    public Arr<OidcProvider> Providers { get; init; } = [];
    /// <summary>Первый запуск: людей ещё нет, экран входа предлагает создать администратора.</summary>
    public bool Setup { get; init; }
}

/// <summary>Как открыта текущая сессия.</summary>
[JsonConverter(typeof(Wire<AuthVia>))]
public enum AuthVia {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("oidc")] Oidc,
    [Word("password")] Password,
    [Word("device")] Device,
    [Word("local")] Local,
}

/// <summary>«Не рекомендовать»: трек или артист.</summary>
public sealed record BlockedItem {
    public ArtistSummary? Artist { get; init; }
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    public BlockedKind Kind { get; init; }
    public Track? Track { get; init; }
}

[JsonConverter(typeof(Wire<BlockedKind>))]
public enum BlockedKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("track")] Track,
    [Word("artist")] Artist,
}

public sealed record BlockedList {
    public Arr<BlockedItem> Items { get; init; } = [];
}

/// <summary>Артист-ориентир («как Скриптонит») или исключение («без Моргенштерна»).</summary>
public sealed record BriefArtist {
    /// <summary>Найденный артист каталога; `None` — не нашли.</summary>
    public string? Id { get; init; }
    /// <summary>Имя артиста в каталоге (или как написано, если не нашли).</summary>
    public string Name { get; init; } = "";
    /// <summary>Как написал человек: «Скриптонита».</summary>
    public string Said { get; init; } = "";
}

/// <summary>Адрес для окна браузера: действует один раз и недолго.</summary>
public sealed record BrowserTicket {
    /// <summary>Путь на этом сервере.</summary>
    public string Url { get; init; } = "";
}

/// <summary>Наша сущность для id Deezer: поле `type` говорит, какая.</summary>
[JsonConverter(typeof(Tagged<CatalogEntity>)), Tag("type")]
public abstract record CatalogEntity {
    [Case("artist")] public sealed record ArtistCase(ArtistSummary Value) : CatalogEntity;
    [Case("album")] public sealed record AlbumCase(AlbumSummary Value) : CatalogEntity;
    [Case("track")] public sealed record TrackCase(Track Value) : CatalogEntity;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : CatalogEntity;
}

/// <summary>Качество по сотовой сети: «Обычное» или «Экономия» — Opus 64 кбит/с.</summary>
[JsonConverter(typeof(Wire<CellularQuality>))]
public enum CellularQuality {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("normal")] Normal,
    [Word("saver")] Saver,
}

/// <summary>Чарт целиком: треки по местам, альбомы и артисты — по трекам чарта.</summary>
public sealed record ChartDetail {
    /// <summary>Альбомы и EP, чьи треки стоят выше всего.</summary>
    public Arr<AlbumSummary> Albums { get; init; } = [];
    /// <summary>Артисты, чьи треки стоят выше всего.</summary>
    public Arr<ArtistSummary> Artists { get; init; } = [];
    public required ChartSummary Chart { get; init; }
    /// <summary>По местам: первый — №1.</summary>
    public Arr<Track> Tracks { get; init; } = [];
    /// <summary>Чарт собирается прямо сейчас: стоит спросить ещё раз через несколько секунд.</summary>
    public bool Updating { get; init; }
}

[JsonConverter(typeof(Wire<ChartKind>))]
public enum ChartKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("country")] Country,
    [Word("world")] World,
    [Word("genre")] Genre,
}

public sealed record ChartList {
    public Arr<ChartSummary> Items { get; init; } = [];
}

/// <summary>Чарт в списке.</summary>
public sealed record ChartSummary {
    /// <summary>`ru`, `world`, `genre-116`.</summary>
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public ChartKind Kind { get; init; }
    /// <summary>По-русски; интерфейс переводит по `id`.</summary>
    public string Title { get; init; } = "";
    /// <summary>Когда чарт собран. `null` — ещё ни разу.</summary>
    public string? UpdatedAt { get; init; }
}

/// <summary>Кандидат в клипы из выдачи YouTube с оценкой загрузчика.</summary>
public sealed record ClipCandidate {
    public string? Channel { get; init; }
    public double? DurationS { get; init; }
    /// <summary>Почему не годится; нет — годится.</summary>
    public Arr<string>? Rejected { get; init; }
    public double? Score { get; init; }
    /// <summary>Чей канал: `artist` (исполнителя), `official` (проверенный, с пометкой клипа), `vevo`, `label` (лейбла альбома); нет — чужой.</summary>
    public string? Source { get; init; }
    public string? Title { get; init; }
    public string VideoId { get; init; } = "";
    public long? Views { get; init; }
}

/// <summary>Выбор администратора.</summary>
[JsonConverter(typeof(Tagged<ClipChoice>)), Tag("action")]
public abstract record ClipChoice {
    /// <summary>Закрепить ролик из кандидатов.</summary>
    [Case("video")]
    public sealed record VideoCase : ClipChoice {
        public string VideoId { get; init; } = "";
    }
    /// <summary>Закрепить ролик по ссылке YouTube.</summary>
    [Case("url")]
    public sealed record UrlCase : ClipChoice {
        public string Url { get; init; } = "";
    }
    /// <summary>Без клипа: показывать обложку и больше не искать.</summary>
    [Case("none")]
    public sealed record NoneCase : ClipChoice {
    }
    /// <summary>Снять выбор и найти лучший заново.</summary>
    [Case("auto")]
    public sealed record AutoCase : ClipChoice {
    }
    /// <summary>Оставить нынешний клип (жалобы разобраны).</summary>
    [Case("keep")]
    public sealed record KeepCase : ClipChoice {
    }
    /// <summary>Обновить кандидатов.</summary>
    [Case("search")]
    public sealed record SearchCase : ClipChoice {
    }
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : ClipChoice;
}

public sealed record ClipList {
    /// <summary>В порядке запроса; неизвестные треки пропущены.</summary>
    public Arr<TrackClip> Items { get; init; } = [];
}

/// <summary>Кусок клипа `[video_start_ms, video_end_ms)` на своей прямой.</summary>
public sealed record ClipSegment {
    public long OffsetMs { get; init; }
    public double Rate { get; init; }
    public long VideoEndMs { get; init; }
    public long VideoStartMs { get; init; }
}

/// <summary>Клип целиком в такт с треком: позиция трека = `offset_ms` + позиция видео × `rate`. Сценка посреди клипа или вырезанный куплет сдвигают остаток — тогда кусков несколько (`segments`), у каждого своя прямая; `offset_ms` и `rate` — у самого длинного.</summary>
public sealed record ClipSync {
    public long OffsetMs { get; init; }
    public double Rate { get; init; }
    /// <summary>Пусто — весь клип на одной прямой.</summary>
    public Arr<ClipSegment>? Segments { get; init; }
}

/// <summary>Клип трека для листа «Клип».</summary>
public sealed record ClipView {
    /// <summary>Может выбирать клип (администратор). Остальные — только «Скрыть клип».</summary>
    public bool CanChoose { get; init; }
    /// <summary>Администратору: кандидаты последнего поиска (до 8), годные первыми.</summary>
    public Arr<ClipCandidate> Candidates { get; init; } = [];
    public string? Channel { get; init; }
    /// <summary>Этот человек скрыл нынешний клип у себя.</summary>
    public bool Hidden { get; init; }
    /// <summary>Выбор администратора: закреплён ролик или «без клипа». Автопоиск его не меняет.</summary>
    public bool Pinned { get; init; }
    /// <summary>Администратору: сколько человек скрыли нынешний клип.</summary>
    public long Reports { get; init; }
    /// <summary>Администратору: ищутся кандидаты.</summary>
    public bool Searching { get; init; }
    /// <summary>Чей канал (см. [`ClipCandidate::source`]); `pinned` — выбрал администратор.</summary>
    public string? Source { get; init; }
    /// <summary>`ready` — есть (ссылка в `url`), `pending` — ищется или режется, `none` — нет.</summary>
    public VideoState State { get; init; }
    public string TrackId { get; init; } = "";
    public string? Url { get; init; }
    public string? VideoId { get; init; }
    public string? VideoTitle { get; init; }
}

/// <summary>Подготовить видео ленты: клипы и живые обложки этих треков ставятся в очередь, готовые — со ссылками.</summary>
public sealed record ClipsRequest {
    /// <summary>До 20 треков.</summary>
    public Arr<string> TrackIds { get; init; } = [];
}

/// <summary>Подтверждение команды: клиент шлёт его с `to` (кому), сервер доставляет с `from` (от кого).</summary>
public sealed record ConnectAck {
    /// <summary>Машинная причина: `offline` (устройства нет в сети), `failed`, `unsupported`.</summary>
    public string? Error { get; init; }
    public string? From { get; init; }
    public required string Id { get; init; }
    public bool Ok { get; init; }
    public string? To { get; init; }
}

/// <summary>Активным стало другое устройство (или то же после переподключения). Прежнее активное останавливает звук и становится пультом; при переносе `to` берёт `state` и продолжает.</summary>
public sealed record ConnectActive {
    public string? DeviceId { get; init; }
    /// <summary>Кто был активным до этого.</summary>
    public string? From { get; init; }
    public PlaybackState? State { get; init; }
    /// <summary>Перенос воспроизведения: новое активное устройство продолжает `state`.</summary>
    public bool Transfer { get; init; }
}

/// <summary>Что устройство умеет — пульт прячет то, чего нет.</summary>
public sealed record ConnectCapabilities {
    /// <summary>Режим переходов «Диджей» (движок приложения).</summary>
    public bool? Dj { get; init; }
    /// <summary>Только пульт: звук здесь не играет (часы), перенести сюда воспроизведение нельзя.</summary>
    public bool? Remote { get; init; }
    /// <summary>Громкость меняется из приложения (у Safari на iPhone — только кнопками телефона).</summary>
    public bool? Volume { get; init; }
}

/// <summary>Команда от устройства `from`: выполнить и ответить `connect.ack`.</summary>
public sealed record ConnectCommand {
    public required RemoteCommand Command { get; init; }
    public string From { get; init; } = "";
    public required string Id { get; init; }
}

/// <summary>Устройство в списке «Где играть».</summary>
public sealed record ConnectDevice {
    /// <summary>Звук играет здесь (даже если устройство пропало из сети).</summary>
    public bool Active { get; init; }
    public string? AppVersion { get; init; }
    public required ConnectCapabilities Capabilities { get; init; }
    /// <summary>Где играть музыку, выбранную на этом устройстве, пока она играет на другом.</summary>
    public PlayChoice? Choice { get; init; }
    public required string Id { get; init; }
    public ConnectKind Kind { get; init; }
    public string LastSeenAt { get; init; } = "";
    /// <summary>Медиаплеер (компьютер у колонок): пока звук на нём, выбор на других устройствах идёт сюда.</summary>
    public bool? MediaPlayer { get; init; }
    public string Name { get; init; } = "";
    /// <summary>Соединение открыто и устройство напоминало о себе за последние 15 с.</summary>
    public bool Online { get; init; }
    public Platform Platform { get; init; }
}

/// <summary>`PATCH /api/devices/{id}`: настройки устройства; не заданное не меняется.</summary>
public sealed record ConnectDevicePatch {
    public PlayChoice? Choice { get; init; }
    public bool? MediaPlayer { get; init; }
}

/// <summary>Список устройств: активное — первым, затем в сети, затем недавние.</summary>
public sealed record ConnectDevices {
    public string? ActiveDeviceId { get; init; }
    public Arr<ConnectDevice> Devices { get; init; } = [];
}

/// <summary>`connect.handoff`: музыку подхватили (`transferred`) или предлагают подхватить на устройстве `to`.</summary>
public sealed record ConnectHandoff {
    public string From { get; init; } = "";
    /// <summary>Имя наушников («AirPods Захара»), если причина — они.</summary>
    public string? Output { get; init; }
    /// <summary>Продолжить со звуком (на прежнем устройстве музыка играла).</summary>
    public bool Play { get; init; }
    public HandoffReason Reason { get; init; }
    public string To { get; init; } = "";
    /// <summary>Перенос уже сделан (режим «Сразу»); иначе — предложение «Продолжить здесь?».</summary>
    public bool Transferred { get; init; }
}

/// <summary>Первое сообщение устройства после `hello` сервера: кто оно. Повторяется после каждого переподключения.</summary>
public sealed record ConnectHello {
    public string? AppVersion { get; init; }
    public ConnectCapabilities? Capabilities { get; init; }
    /// <summary>Постоянный id приложения или id вкладки; до 64 символов.</summary>
    public string DeviceId { get; init; } = "";
    public ConnectKind Kind { get; init; }
    /// <summary>Имя для списка. У приложений сервер берёт имя устройства из входа («MacBook Pro Захара»).</summary>
    public string Name { get; init; } = "";
    public Platform Platform { get; init; }
}

/// <summary>Вид устройства — для значка в списке.</summary>
[JsonConverter(typeof(Wire<ConnectKind>))]
public enum ConnectKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("web")] Web,
    [Word("laptop")] Laptop,
    [Word("desktop")] Desktop,
    [Word("phone")] Phone,
    [Word("tablet")] Tablet,
    [Word("watch")] Watch,
    [Word("tv")] Tv,
}

/// <summary>`connect.learned`: две одинаковые поправки подряд — сервер запомнил, где играть выбранное на `from`, пока звук на `to` (на 12 часов или до обратной поправки).</summary>
public sealed record ConnectLearned {
    public string From { get; init; } = "";
    /// <summary>Играть на `from` (иначе — на `to`).</summary>
    public bool Here { get; init; }
    public string To { get; init; } = "";
    public string Until { get; init; } = "";
}

/// <summary>`GET /api/devices`: устройства и последнее состояние.</summary>
public sealed record ConnectOverview {
    public string? ActiveDeviceId { get; init; }
    public Arr<ConnectDevice> Devices { get; init; } = [];
    public PlaybackState? State { get; init; }
}

/// <summary>Музыку выбрали на этом устройстве — где ей играть, решает сервер ([`ConnectSend::pick`]).</summary>
public sealed record ConnectPick {
    /// <summary>Здесь подключены наушники.</summary>
    public bool? Headphones { get; init; }
}

/// <summary>`connect.placed`: где заиграет музыка, выбранная командой с `pick`. `here` — на этом устройстве: пульт включает её сам (активное уже стало им, прежнее остановится).</summary>
public sealed record ConnectPlaced {
    /// <summary>Где заиграет.</summary>
    public string DeviceId { get; init; } = "";
    public bool Here { get; init; }
    /// <summary>Id команды.</summary>
    public required string Id { get; init; }
    /// <summary>Второе устройство пары — для «Включить на …».</summary>
    public string Other { get; init; } = "";
    public PlaceReason Reason { get; init; }
}

/// <summary>Зачем приложение открывает окно провайдера: дать доступ к общему списку друзей или привязать вход.</summary>
[JsonConverter(typeof(Wire<ConnectPurpose>))]
public enum ConnectPurpose {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("friends")] Friends,
    [Word("link")] Link,
}

/// <summary>Окно провайдера из приложения, без нового входа и новой сессии.</summary>
public sealed record ConnectRequest {
    public ConnectPurpose Purpose { get; init; }
    /// <summary>Куда вернуть: `dalywave://auth` или `http://127.0.0.1:&lt;порт&gt;/callback`, как у входа.</summary>
    public string RedirectUri { get; init; } = "";
    /// <summary>Возвращается приложению без изменений.</summary>
    public string? State { get; init; }
}

/// <summary>Команда устройству `to`. Ответ — `connect.ack` с тем же `id`.</summary>
public sealed record ConnectSend {
    public required RemoteCommand Command { get; init; }
    public required string Id { get; init; }
    public ConnectPick? Pick { get; init; }
    public string To { get; init; } = "";
}

/// <summary>Снимок активного устройства — всем устройствам человека.</summary>
public sealed record ConnectState {
    public string DeviceId { get; init; } = "";
    public required PlaybackState State { get; init; }
}

/// <summary>«Перенести воспроизведение»: устройство `to` продолжит с того же места с той же очередью.</summary>
public sealed record ConnectTransfer {
    /// <summary>Если задан — ответ `connect.ack` с этим `id` (например, `offline`, если устройства нет в сети).</summary>
    public string? Id { get; init; }
    /// <summary>Играть ли после переноса; не задано — как было.</summary>
    public bool? Play { get; init; }
    public string To { get; init; } = "";
}

/// <summary>Откуда запущено.</summary>
[JsonConverter(typeof(Wire<ContextType>))]
public enum ContextType {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("album")] Album,
    [Word("playlist")] Playlist,
    [Word("artist")] Artist,
    [Word("wave")] Wave,
    [Word("radio")] Radio,
    [Word("mix")] Mix,
    [Word("search")] Search,
    [Word("library")] Library,
    [Word("queue")] Queue,
    [Word("remote")] Remote,
}

/// <summary>Человек и что он делал. Один человек — одна строка, роли по порядку важности.</summary>
public sealed record CreditPerson {
    /// <summary>Артист каталога, если MusicBrainz знает его страницу в Deezer: нажатие ведёт к его трекам. `null` — просто имя.</summary>
    public string? ArtistId { get; init; }
    /// <summary>id в MusicBrainz.</summary>
    public required string Id { get; init; }
    public string Name { get; init; } = "";
    public Arr<CreditRole> Roles { get; init; } = [];
}

/// <summary>Роль в работе над треком (отношения MusicBrainz).</summary>
[JsonConverter(typeof(Wire<CreditRole>))]
public enum CreditRole {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("writer")] Writer,
    [Word("composer")] Composer,
    [Word("lyricist")] Lyricist,
    [Word("arranger")] Arranger,
    [Word("producer")] Producer,
    [Word("engineer")] Engineer,
    [Word("recording")] Recording,
    [Word("mix")] Mix,
    [Word("mastering")] Mastering,
    [Word("programming")] Programming,
}

public sealed record DayPartShare {
    /// <summary>`morning` (5–12), `day` (12–17), `evening` (17–23), `night`.</summary>
    public string Part { get; init; } = "";
    /// <summary>Доля времени прослушивания, 0..1.</summary>
    public double Share { get; init; }
}

/// <summary>Что искать в Deezer по его id.</summary>
[JsonConverter(typeof(Wire<DeezerKind>))]
public enum DeezerKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("artist")] Artist,
    [Word("album")] Album,
    [Word("track")] Track,
}

/// <summary>Вход в общий аккаунт публичного демо — без логина и пароля.</summary>
public sealed record DemoLogin {
    /// <summary>Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения.</summary>
    public bool? App { get; init; }
}

/// <summary>Телевизор входит в демо без подтверждения на телефоне: свой код из `/api/auth/tv/code`.</summary>
public sealed record DemoTvLogin {
    /// <summary>`deviceCode` из `/api/auth/tv/code`; сессию телевизор забирает обычным `/api/auth/tv/token`.</summary>
    public string DeviceCode { get; init; } = "";
}

/// <summary>Что понято из описания: по этому собирается плейлист. Отдаётся в предпросмотре и приходит обратно в «Ещё в том же духе» и при сохранении — повторно запрос не разбирается.</summary>
public sealed record DescribeBrief {
    public WaveActivity? Activity { get; init; }
    /// <summary>Жанры, которых не надо («без попсы»).</summary>
    public Arr<string>? AvoidGenres { get; init; }
    public WaveCharacter? Character { get; init; }
    /// <summary>Число треков («20 треков»).</summary>
    public long? Count { get; init; }
    /// <summary>В описании есть конкретика — жанр, ориентир или своё слово о звуке: подбор держится описания, а вкус только подмешивается. Без неё («40 минут для зала») — подбор из своего вкуса под настройки.</summary>
    public bool? Focused { get; init; }
    /// <summary>Жанры: `phonk`, `indie`, `rap` …</summary>
    public Arr<string>? Genres { get; init; }
    public WaveLanguage? Language { get; init; }
    /// <summary>Ориентиры: «как Скриптонит».</summary>
    public Arr<BriefArtist>? Like { get; init; }
    /// <summary>Длительность, минут («40 минут», «на час»).</summary>
    public long? Minutes { get; init; }
    public WaveMood? Mood { get; init; }
    /// <summary>«Без мата».</summary>
    public bool? NoExplicit { get; init; }
    /// <summary>«Без медляков».</summary>
    public bool? NoSlow { get; init; }
    /// <summary>Обстановка словами для названия: «для зала», «под дождь».</summary>
    public string? Scene { get; init; }
    /// <summary>Текст для поиска по звучанию (CLAP): то, что описывает звук.</summary>
    public string? Sound { get; init; }
    /// <summary>Описание как есть.</summary>
    public string? Text { get; init; }
    /// <summary>Исключённые артисты: «без Моргенштерна».</summary>
    public Arr<BriefArtist>? Without { get; init; }
}

/// <summary>«Ещё в том же духе» для предпросмотра: следующие треки после `afterTrackId` без уже показанных.</summary>
public sealed record DescribeMore {
    /// <summary>Последний трек списка — к нему подстраивается начало новых.</summary>
    public string? AfterTrackId { get; init; }
    public required DescribeBrief Brief { get; init; }
    /// <summary>1–30, по умолчанию 10.</summary>
    public long? Count { get; init; }
    /// <summary>Уже показанные треки.</summary>
    public Arr<string>? Exclude { get; init; }
}

/// <summary>Предпросмотр: название, описание и треки по порядку (плавно, как сет).</summary>
public sealed record DescribePreview {
    public required DescribeBrief Brief { get; init; }
    /// <summary>«Без медляков · только русское»; пустая строка — описывать нечего.</summary>
    public string Description { get; init; } = "";
    /// <summary>Длительность всех треков.</summary>
    public long DurationMs { get; init; }
    public Arr<WaveItem> Items { get; init; } = [];
    /// <summary>«Фонк для зала · 40 мин».</summary>
    public string Title { get; init; } = "";
}

/// <summary>Собрать плейлист по описанию. `exclude` — треки прошлой сборки («Пересобрать»): их сервер постарается не повторять.</summary>
public sealed record DescribeRequest {
    public Arr<string>? Exclude { get; init; }
    /// <summary>2–300 символов.</summary>
    public string Text { get; init; } = "";
}

/// <summary>Добавленное «Ещё в том же духе»: id треков по порядку.</summary>
public sealed record DescribedAdded {
    public Arr<string> TrackIds { get; init; } = [];
}

/// <summary>«Ещё в том же духе» для сохранённого плейлиста: сколько добавить в конец.</summary>
public sealed record DescribedMore {
    /// <summary>1–30, по умолчанию 10.</summary>
    public long? Count { get; init; }
}

/// <summary>Настройки сохранённого плейлиста по описанию.</summary>
public sealed record DescribedPatch {
    public bool Weekly { get; init; }
}

/// <summary>Плейлист, собранный по описанию.</summary>
public sealed record DescribedPlaylist {
    public required DescribeBrief Brief { get; init; }
    public string PlaylistId { get; init; } = "";
    /// <summary>Когда неделя обновила его в последний раз.</summary>
    public string? RefreshedAt { get; init; }
    public bool Weekly { get; init; }
}

/// <summary>Устройство с приложением: у каждого свой токен.</summary>
public sealed record Device {
    public string? AppVersion { get; init; }
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    public string? LastSeenAt { get; init; }
    public string Name { get; init; } = "";
    public Platform Platform { get; init; }
}

/// <summary>Закреплённое на устройстве.</summary>
public sealed record DeviceDownload {
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    public DownloadKind Kind { get; init; }
    public string? RefId { get; init; }
    /// <summary>Треков в нём на сервере сейчас и всего.</summary>
    public long TracksReady { get; init; }
    public long TracksTotal { get; init; }
}

public sealed record DeviceDownloadList {
    public Arr<DeviceDownload> Items { get; init; } = [];
}

/// <summary>Набор волны устройства после пересборки. Сами строки приходят синхронизацией (`deviceSets`).</summary>
public sealed record DeviceSet {
    public string BuiltAt { get; init; } = "";
    public long Favorites { get; init; }
    public long Fresh { get; init; }
    /// <summary>Ушло из набора: новое, которое уже сыграно, и то, что больше не подходит.</summary>
    public long Removed { get; init; }
}

/// <summary>Собрать набор волны для устройства: сколько треков любимого и нового поместится в запас.</summary>
public sealed record DeviceSetRequest {
    /// <summary>0–2000.</summary>
    public long Favorites { get; init; }
    /// <summary>0–2000.</summary>
    public long Fresh { get; init; }
}

/// <summary>Что закрепить на устройстве.</summary>
[JsonConverter(typeof(Wire<DownloadKind>))]
public enum DownloadKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("track")] Track,
    [Word("album")] Album,
    [Word("playlist")] Playlist,
    [Word("artist")] Artist,
    [Word("liked")] Liked,
}

/// <summary>Что докачивать на сервер по подписке на артиста.</summary>
public sealed record DownloadPolicy {
    public bool Albums { get; init; }
    /// <summary>Релизы, где главный артист альбома — другой (совместные, «участие»).</summary>
    public bool AppearsOn { get; init; }
    public bool Compilations { get; init; }
    public bool Eps { get; init; }
    /// <summary>Концертные записи (по названию релиза).</summary>
    public bool Live { get; init; }
    public bool Singles { get; init; }
}

/// <summary>Качество загрузок на устройство.</summary>
[JsonConverter(typeof(Wire<DownloadQuality>))]
public enum DownloadQuality {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("high")] High,
    [Word("normal")] Normal,
}

public sealed record Downloads {
    /// <summary>Платформы, для которых есть установщик; порядок — Mac, Mac Intel, Windows, Stream Deck</summary>
    public Arr<AppDownload> Apps { get; init; } = [];
}

/// <summary>Копия плейлиста или микса — обычный плейлист человека.</summary>
public sealed record DuplicatePlaylist {
    /// <summary>Название копии; без него — как у исходного.</summary>
    public string? Title { get; init; }
}

/// <summary>Можно ли встраивать плейлист на чужие сайты (`/embed/playlist/{id}`). По умолчанию — нет.</summary>
public sealed record EmbedSettings {
    public bool Embeddable { get; init; }
}

/// <summary>Почему прослушивание закончилось.</summary>
[JsonConverter(typeof(Wire<EndReason>))]
public enum EndReason {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("completed")] Completed,
    [Word("skipped")] Skipped,
    [Word("previous")] Previous,
    [Word("stopped")] Stopped,
    [Word("error")] Error,
    [Word("interrupted")] Interrupted,
    [Word("transferred")] Transferred,
}

/// <summary>Тело любой ошибки API: `{ "error": { "code": "...", "message": "..." } }`.</summary>
public sealed record ErrorBody {
    public required ErrorInfo Error { get; init; }
}

public sealed record ErrorInfo {
    /// <summary>Машинный код в snake_case: по нему интерфейс выбирает текст и действие.</summary>
    public string Code { get; init; } = "";
    /// <summary>Понятный текст по-русски.</summary>
    public string Message { get; init; } = "";
}

/// <summary>Пачка событий из приложения: до 500 каждого вида.</summary>
public sealed record EventBatch {
    public Arr<FeedbackEvent>? Feedback { get; init; }
    public Arr<PlayEvent>? Plays { get; init; }
}

/// <summary>Итог приёма. Принятые и повторы приложение может удалить у себя; отклонённые повторять бессмысленно.</summary>
public sealed record EventResult {
    public long Accepted { get; init; }
    /// <summary>Уже были приняты раньше.</summary>
    public long Duplicates { get; init; }
    public Arr<RejectedEvent> Rejected { get; init; } = [];
}

/// <summary>Вариант этого подбора.</summary>
public sealed record ExplainCandidate {
    /// <summary>Номер грани в `facets`, из которой пришёл вариант.</summary>
    public long? Facet { get; init; }
    /// <summary>Оценка подбора (у отсеянных — нет): чем выше, тем ярче точка.</summary>
    public double? Score { get; init; }
    public ExplainStage Stage { get; init; }
    public string TrackId { get; init; } = "";
    public double X { get; init; }
    public double Y { get; init; }
}

/// <summary>Грань вкуса на карте: облако с подписью.</summary>
public sealed record ExplainFacet {
    public required string Id { get; init; }
    public string Label { get; init; } = "";
    /// <summary>Радиус облака.</summary>
    public double R { get; init; }
    /// <summary>Доля вкуса, 0..1.</summary>
    public double Weight { get; init; }
    public double X { get; init; }
    public double Y { get; init; }
}

/// <summary>Ближайший соперник выбранного.</summary>
public sealed record ExplainRival {
    public string Artists { get; init; } = "";
    public string Title { get; init; } = "";
    public string TrackId { get; init; } = "";
    public double X { get; init; }
    public double Y { get; init; }
}

/// <summary>Что стало с вариантом подбора.</summary>
[JsonConverter(typeof(Wire<ExplainStage>))]
public enum ExplainStage {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("ranked")] Ranked,
    [Word("picked")] Picked,
    [Word("dropped")] Dropped,
}

/// <summary>Трек сессии до выбранного: линия того, что играло.</summary>
public sealed record ExplainStep {
    public string Artists { get; init; } = "";
    public WaveFeedbackKind? Outcome { get; init; }
    public string Title { get; init; } = "";
    public string TrackId { get; init; } = "";
    public double X { get; init; }
    public double Y { get; init; }
}

/// <summary>Формат выгрузки.  `csv` — таблица «Артист, Трек, Альбом, ISRC, Длительность, Добавлено» (UTF-8 с BOM: её понимают Excel, TuneMyMusic и Soundiiz); `m3u8` — список для плееров со ссылками на страницы треков; `json` — всё с порядком, папками и датами; `zip` — вся медиатека отдельными файлами.</summary>
[JsonConverter(typeof(Wire<ExportFormat>))]
public enum ExportFormat {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("csv")] Csv,
    [Word("m3u8")] M3u8,
    [Word("json")] Json,
    [Word("zip")] Zip,
}

/// <summary>Строка стека.</summary>
public sealed record FailureFrame {
    /// <summary>Адрес в памяти: у Apple вместо имён, их Sentry находит по dSYM.</summary>
    public long? Address { get; init; }
    public long? Column { get; init; }
    /// <summary>Файл сборки (`_nuxt/x.js`) или исходника (`Player.kt`).</summary>
    public string? File { get; init; }
    public string? Function { get; init; }
    public FailureImage? Image { get; init; }
    public long? Line { get; init; }
    /// <summary>Класс: у Kotlin и C#.</summary>
    public string? Module { get; init; }
}

/// <summary>Загруженный в память файл программы.</summary>
public sealed record FailureImage {
    /// <summary>Куда загружен.</summary>
    public long Base { get; init; }
    public string Name { get; init; } = "";
    public string Uuid { get; init; } = "";
}

public sealed record FeedbackEvent {
    public string? ArtistId { get; init; }
    public string At { get; init; } = "";
    public string ClientEventId { get; init; } = "";
    public string? ContextId { get; init; }
    public ContextType? ContextType { get; init; }
    public FeedbackKind Kind { get; init; }
    public string? TrackId { get; init; }
    public string? WaveSessionId { get; init; }
}

[JsonConverter(typeof(Wire<FeedbackKind>))]
public enum FeedbackKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("like")] Like,
    [Word("unlike")] Unlike,
    [Word("dislike")] Dislike,
    [Word("undislike")] Undislike,
    [Word("not_now")] NotNow,
    [Word("more_like_this")] MoreLikeThis,
    [Word("playlist_add")] PlaylistAdd,
    [Word("queue_add")] QueueAdd,
    [Word("replay")] Replay,
}

/// <summary>Файл трека для загрузки на устройство.</summary>
public sealed record FileLink {
    public AudioCodec Codec { get; init; }
    public AudioContainer Container { get; init; }
    public long DurationMs { get; init; }
    public string ExpiresAt { get; init; } = "";
    public string FileId { get; init; } = "";
    public double? LoudnessLufs { get; init; }
    public string MimeType { get; init; } = "";
    public string RecordingId { get; init; } = "";
    /// <summary>SHA-256 в hex, если известен.</summary>
    public string? Sha256 { get; init; }
    /// <summary>Размер файла: по нему приложение проверяет скачанное.</summary>
    public long SizeBytes { get; init; }
    public string TrackId { get; init; } = "";
    public double? TruePeakDb { get; init; }
    /// <summary>Подписанная ссылка на файл; поддерживает `Range` — недокачанное продолжается.</summary>
    public string Url { get; init; } = "";
    /// <summary>Огибающая для полосы прокрутки: 512 точек, 0..1000.</summary>
    public Arr<long>? Waveform { get; init; }
}

public sealed record FileLinks {
    public Arr<FileLink> Items { get; init; } = [];
    /// <summary>Файла на сервере ещё нет: скачивание поставлено в очередь, спросить позже.</summary>
    public Arr<string> Pending { get; init; } = [];
}

/// <summary>Ссылки на файлы треков: до 200 за раз.</summary>
public sealed record FileLinksRequest {
    public Arr<string> TrackIds { get; init; } = [];
}

/// <summary>Новый импорт файлов: дальше файлы грузятся по одному, затем `finish`.</summary>
public sealed record FilesImportRequest {
    public string? Title { get; init; }
}

/// <summary>Подписаться или изменить подписку: только переданные поля.</summary>
public sealed record FollowRequest {
    public DownloadPolicy? DownloadPolicy { get; init; }
    /// <summary>Сообщать о новых релизах.</summary>
    public bool? Notify { get; init; }
}

/// <summary>Подписка на артиста.</summary>
public sealed record FollowState {
    public string FollowedAt { get; init; } = "";
    public bool Notify { get; init; }
    public required DownloadPolicy Policy { get; init; }
}

public sealed record FollowedArtist {
    public required ArtistSummary Artist { get; init; }
    public string FollowedAt { get; init; } = "";
    public bool Notify { get; init; }
    public required DownloadPolicy Policy { get; init; }
    /// <summary>Сколько треков дискографии на сервере и сколько всего.</summary>
    public long TracksOnServer { get; init; }
    public long TracksTotal { get; init; }
}

public sealed record FollowedArtistPage {
    public Arr<FollowedArtist> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

public sealed record Friend {
    public FriendActivity? Activity { get; init; }
    public required PersonRef Person { get; init; }
    public string Since { get; init; } = "";
}

/// <summary>Что слушает (или слушал последним) друг.</summary>
public sealed record FriendActivity {
    /// <summary>Сейчас — когда начался трек; последнее — когда слушал.</summary>
    public string At { get; init; } = "";
    public ActivityContext? Context { get; init; }
    /// <summary>У друга открыто «Слушать вместе»: код для `/jam/{code}`.</summary>
    public string? JamCode { get; init; }
    /// <summary>Играет прямо сейчас; иначе — последнее, что слушал, в `at`.</summary>
    public bool Now { get; init; }
    public required Track Track { get; init; }
}

/// <summary>Друг начал слушать другое (или перестал).</summary>
public sealed record FriendActivityEvent {
    public FriendActivity? Activity { get; init; }
    public string UserId { get; init; } = "";
}

/// <summary>Друзья (слушающие сейчас — первыми) и запросы.</summary>
public sealed record FriendList {
    public Arr<Friend> Friends { get; init; } = [];
    /// <summary>Ждут моего ответа.</summary>
    public Arr<FriendRequest> Incoming { get; init; } = [];
    /// <summary>Я отправил, ответа нет.</summary>
    public Arr<FriendRequest> Outgoing { get; init; } = [];
    /// <summary>Люди из общего списка, которых в этом DalyWave нет. Действия с ними — по тем же адресам.</summary>
    public Arr<OutsideFriend> Outside { get; init; } = [];
    public required SharedFriends Shared { get; init; }
}

/// <summary>Страница друга.</summary>
public sealed record FriendProfile {
    public FriendActivity? Activity { get; init; }
    /// <summary>Ваши общие артисты: кого слушаете оба, самые общие первыми.</summary>
    public Arr<ArtistSummary> CommonArtists { get; init; } = [];
    public required PersonRef Person { get; init; }
    /// <summary>Его плейлисты, открытые друзьям.</summary>
    public Arr<PlaylistSummary> Playlists { get; init; } = [];
    public Relation Relation { get; init; }
    /// <summary>Друзья с этого момента (только у друзей).</summary>
    public string? Since { get; init; }
    public TasteMatch? TasteMatch { get; init; }
    /// <summary>Топ артистов за 30 дней.</summary>
    public Arr<FriendTopArtist> TopArtists { get; init; } = [];
}

public sealed record FriendRequest {
    public string CreatedAt { get; init; } = "";
    public required PersonRef Person { get; init; }
}

/// <summary>Чем закончился запрос: отправлен или (встречный уже был) — сразу друзья.</summary>
public sealed record FriendRequestResult {
    public Relation Relation { get; init; }
}

/// <summary>Артист в топе друга за месяц.</summary>
public sealed record FriendTopArtist {
    public required ArtistSummary Artist { get; init; }
    public long Plays { get; init; }
}

/// <summary>Друзья или запросы изменились: перечитать список.</summary>
public sealed record FriendsChange {
    /// <summary>Что поменялось: `requests`, `friends`, `privacy`.</summary>
    public string What { get; init; } = "";
}

/// <summary>«Подхват на другом устройстве»: наушники перешли с компьютера на телефон (или телефон открыли, пока компьютер заблокирован) — музыка за ними. По умолчанию — предложение: ложный перенос (наушники просто сели) останавливает музыку там, где её слушали, а предложение стоит одного нажатия.</summary>
[JsonConverter(typeof(Wire<HandoffMode>))]
public enum HandoffMode {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("off")] Off,
    [Word("suggest")] Suggest,
    [Word("auto")] Auto,
}

/// <summary>Почему музыка переходит.</summary>
[JsonConverter(typeof(Wire<HandoffReason>))]
public enum HandoffReason {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("headphones")] Headphones,
    [Word("away")] Away,
}

public sealed record Health {
    public HealthStatus Db { get; init; }
    public HealthStatus Status { get; init; }
    /// <summary>Сколько секунд работает процесс API.</summary>
    public long UptimeS { get; init; }
    public string Version { get; init; } = "";
}

[JsonConverter(typeof(Wire<HealthStatus>))]
public enum HealthStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("ok")] Ok,
    [Word("error")] Error,
}

public sealed record Hello {
    /// <summary>Как часто сервер шлёт ping-кадры WebSocket. Без ответа за два интервала соединение закрывается.</summary>
    public long HeartbeatMs { get; init; }
    public string ServerTime { get; init; } = "";
    public string SessionId { get; init; } = "";
    public string UserId { get; init; } = "";
}

public sealed record HistoryDay {
    public string Day { get; init; } = "";
    public long Plays { get; init; }
}

/// <summary>Дни с прослушиваниями, новые первыми.</summary>
public sealed record HistoryDays {
    public Arr<HistoryDay> Days { get; init; } = [];
}

public sealed record HistoryItem {
    public string? ContextId { get; init; }
    /// <summary>Название источника: альбом, плейлист, артист; у волны, радио и поиска — нет.</summary>
    public string? ContextTitle { get; init; }
    public ContextType? ContextType { get; init; }
    public EndReason EndReason { get; init; }
    public required string Id { get; init; }
    /// <summary>Из истории Spotify (импорт архива).</summary>
    public bool? Imported { get; init; }
    public long PlayedMs { get; init; }
    public string StartedAt { get; init; } = "";
    public required Track Track { get; init; }
}

public sealed record HistoryPage {
    public Arr<HistoryItem> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

/// <summary>Пустые полки не приходят.</summary>
public sealed record Home {
    public string GeneratedAt { get; init; } = "";
    public Arr<Shelf> Shelves { get; init; } = [];
}

/// <summary>Откуда место отрывка.</summary>
[JsonConverter(typeof(Wire<HookFrom>))]
public enum HookFrom {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("analysis")] Analysis,
    [Word("estimate")] Estimate,
    [Word("preview")] Preview,
}

public sealed record HubCodeRequest {
    /// <summary>Код авторизации, который телевизор получил от Хаба</summary>
    public string Code { get; init; } = "";
    public string CodeVerifier { get; init; } = "";
    /// <summary>Имя устройства в «Доступе»</summary>
    public string Name { get; init; } = "";
    public Platform Platform { get; init; }
}

public sealed record HubComputer {
    public string HubUrl { get; init; } = "";
    public string MachineId { get; init; } = "";
    public string Sub { get; init; } = "";
    /// <summary>Токен агента; показывается один раз</summary>
    public string Token { get; init; } = "";
    public string TunnelUrl { get; init; } = "";
}

public sealed record HubComputerRequest {
    /// <summary>Постоянный номер установки: повторная привязка обновит компьютер, а не добавит второй</summary>
    public string Fingerprint { get; init; } = "";
    public string Name { get; init; } = "";
    public string Os { get; init; } = "";
}

public sealed record HubToken {
    /// <summary>`dwd_…`; показывается один раз</summary>
    public string Token { get; init; } = "";
}

/// <summary>Картинка в трёх размерах.</summary>
public sealed record ImageSet {
    /// <summary>1000×1000.</summary>
    public string Large { get; init; } = "";
    /// <summary>500×500.</summary>
    public string Medium { get; init; } = "";
    /// <summary>250×250.</summary>
    public string Small { get; init; } = "";
}

/// <summary>Кандидат Deezer для позиции, которая нашлась неуверенно.</summary>
public sealed record ImportCandidate {
    public string? Album { get; init; }
    public string Artist { get; init; } = "";
    public long DeezerId { get; init; }
    public long? DurationMs { get; init; }
    /// <summary>Оценка совпадения 0..1.</summary>
    public double Score { get; init; }
    public string Title { get; init; } = "";
}

/// <summary>Загруженный файл: формат и что с ним стало.</summary>
public sealed record ImportFileInfo {
    public long? BitDepth { get; init; }
    public long? BitrateKbps { get; init; }
    public string? Codec { get; init; }
    /// <summary>Файл не прочитался: почему.</summary>
    public string? Error { get; init; }
    public bool? Lossless { get; init; }
    public string? Name { get; init; }
    public long? SampleRate { get; init; }
    public long? SizeBytes { get; init; }
    /// <summary>Стал основным файлом записи (лучше прежнего).</summary>
    public bool? Upgraded { get; init; }
    /// <summary>Отпечаток совпал с превью Deezer; `null` — сравнить было не с чем.</summary>
    public bool? Verified { get; init; }
}

public sealed record ImportItem {
    public string? Album { get; init; }
    /// <summary>Как позиция называлась в источнике.</summary>
    public string Artist { get; init; } = "";
    /// <summary>Лучшие кандидаты, если найти уверенно не вышло.</summary>
    public Arr<ImportCandidate> Candidates { get; init; } = [];
    public double? Confidence { get; init; }
    public ImportFileInfo? File { get; init; }
    public required string Id { get; init; }
    public ImportItemKind Kind { get; init; }
    public bool Liked { get; init; }
    /// <summary>Сколько раз позиция встречается в истории прослушиваний.</summary>
    public long Plays { get; init; }
    public long Position { get; init; }
    public ImportItemStatus Status { get; init; }
    public string Title { get; init; } = "";
    public Track? Track { get; init; }
}

/// <summary>Исправить позицию: выбрать трек (наш id из поиска или кандидат Deezer) или пропустить.</summary>
public sealed record ImportItemFix {
    public string? AlbumId { get; init; }
    public string? ArtistId { get; init; }
    public long? DeezerId { get; init; }
    /// <summary>Не искать больше: позиция пропускается.</summary>
    public bool? Skip { get; init; }
    public string? TrackId { get; init; }
}

[JsonConverter(typeof(Wire<ImportItemKind>))]
public enum ImportItemKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("track")] Track,
    [Word("album")] Album,
    [Word("artist")] Artist,
    [Word("file")] File,
}

public sealed record ImportItemPage {
    public Arr<ImportItem> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

[JsonConverter(typeof(Wire<ImportItemStatus>))]
public enum ImportItemStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("pending")] Pending,
    [Word("matched")] Matched,
    [Word("unmatched")] Unmatched,
    [Word("skipped")] Skipped,
}

/// <summary>Что импортируется. Хранится в `imports.kind`.</summary>
[JsonConverter(typeof(Wire<ImportKind>))]
public enum ImportKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("text")] Text,
    [Word("csv")] Csv,
    [Word("m3u")] M3u,
    [Word("files")] Files,
    [Word("spotify_archive")] SpotifyArchive,
    [Word("yandex")] Yandex,
    [Word("youtube_playlist")] YoutubePlaylist,
    [Word("youtube_takeout")] YoutubeTakeout,
}

public sealed record ImportList {
    public Arr<ImportSummary> Items { get; init; } = [];
}

/// <summary>Шаг импорта: файлы ещё грузятся → сопоставление с каталогом → раскладка в медиатеку → готово.</summary>
[JsonConverter(typeof(Wire<ImportPhase>))]
public enum ImportPhase {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("uploading")] Uploading,
    [Word("matching")] Matching,
    [Word("applying")] Applying,
    [Word("done")] Done,
}

/// <summary>Что добавилось в медиатеку.</summary>
public sealed record ImportStats {
    public long? Albums { get; init; }
    public long? Artists { get; init; }
    /// <summary>Принятых файлов.</summary>
    public long? Files { get; init; }
    public long? Likes { get; init; }
    public long? PlaylistTracks { get; init; }
    public long? Playlists { get; init; }
    /// <summary>Прослушиваний из истории.</summary>
    public long? Plays { get; init; }
    /// <summary>Файлов, заменивших копию хуже качеством.</summary>
    public long? Upgraded { get; init; }
}

[JsonConverter(typeof(Wire<ImportStatus>))]
public enum ImportStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("running")] Running,
    [Word("done")] Done,
    [Word("failed")] Failed,
    [Word("cancelled")] Cancelled,
}

public sealed record ImportSummary {
    public string CreatedAt { get; init; } = "";
    public string? Error { get; init; }
    public string? FinishedAt { get; init; }
    public required string Id { get; init; }
    public ImportKind Kind { get; init; }
    public long Matched { get; init; }
    public ImportPhase Phase { get; init; }
    /// <summary>Плейлист, куда легли треки списка.</summary>
    public string? PlaylistId { get; init; }
    /// <summary>Разобрано (найдено, не найдено или пропущено).</summary>
    public long Processed { get; init; }
    public required ImportStats Stats { get; init; }
    public ImportStatus Status { get; init; }
    public string Title { get; init; } = "";
    /// <summary>Позиций для сопоставления.</summary>
    public long Total { get; init; }
    /// <summary>Ждут проверки.</summary>
    public long Unmatched { get; init; }
}

/// <summary>Куда кладётся найденное из списка.</summary>
[JsonConverter(typeof(Wire<ImportTarget>))]
public enum ImportTarget {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("likes")] Likes,
    [Word("playlist")] Playlist,
    [Word("library")] Library,
}

/// <summary>Приглашение по ссылке: что оно даст.</summary>
public sealed record InviteInfo {
    public string ExpiresAt { get; init; } = "";
    public Arr<Role> Roles { get; init; } = [];
}

/// <summary>Ссылка «Добавить в друзья»: кто откроет её, станет другом сразу. Если список общий, ссылка ведёт к провайдеру и годится для всех его приложений.</summary>
public sealed record InviteLink {
    public string Code { get; init; } = "";
    /// <summary>Полный адрес для QR-кода и «Поделиться».</summary>
    public string Url { get; init; } = "";
}

/// <summary>Сессия глазами хозяина.</summary>
public sealed record Jam {
    public string Code { get; init; } = "";
    public string CreatedAt { get; init; } = "";
    /// <summary>Закроется сама, если до этого времени ничего не произойдёт.</summary>
    public string ExpiresAt { get; init; } = "";
    public Arr<JamGuest> Guests { get; init; } = [];
    public required string Id { get; init; }
    /// <summary>Ждущие одобрения и добавленные (для подписи «добавил Миша» в очереди), новые первыми.</summary>
    public Arr<JamRequest> Requests { get; init; } = [];
    public required JamSettings Settings { get; init; }
    /// <summary>Ссылка для гостей (и QR-кода).</summary>
    public string Url { get; init; } = "";
}

/// <summary>`POST /api/jam/guest/queue`.</summary>
public sealed record JamAdd {
    public string TrackId { get; init; } = "";
}

/// <summary>`jam.changed`: участники, настройки или треки гостей изменились — перечитать. `ended` — сессия закрыта; `removed` — этого гостя убрал хозяин.</summary>
public sealed record JamChanged {
    public bool? Ended { get; init; }
    public string JamId { get; init; } = "";
    public string? Removed { get; init; }
}

/// <summary>Участник сессии.</summary>
public sealed record JamGuest {
    public required string Id { get; init; }
    public string JoinedAt { get; init; } = "";
    /// <summary>Вошёл со своим аккаунтом DalyWave.</summary>
    public bool Member { get; init; }
    public string Name { get; init; } = "";
    /// <summary>Страница гостя открыта (был на связи последние 2 минуты).</summary>
    public bool Online { get; init; }
}

/// <summary>`GET /api/jam/guest`: всё для страницы гостя.</summary>
public sealed record JamGuestView {
    public string ExpiresAt { get; init; } = "";
    public Arr<JamGuest> Guests { get; init; } = [];
    public string HostName { get; init; } = "";
    public string JamId { get; init; } = "";
    public required JamGuest Me { get; init; }
    /// <summary>Свои треки (ждут одобрения, добавлены, отклонены), новые первыми.</summary>
    public Arr<JamRequest> Mine { get; init; } = [];
    public JamNow? Now { get; init; }
    public required JamSettings Settings { get; init; }
    /// <summary>Сколько голосов «пропустить» уже за текущий трек и сколько нужно.</summary>
    public required JamSkip Skip { get; init; }
}

/// <summary>`GET /api/jam/join/{code}`: что показать на странице входа гостя.</summary>
public sealed record JamInvite {
    public JamTrack? Current { get; init; }
    public long Guests { get; init; }
    public string? HostAvatar { get; init; }
    public string HostName { get; init; } = "";
    /// <summary>Ссылку открыл человек со своим аккаунтом: имя возьмётся оттуда.</summary>
    public string? MemberName { get; init; }
}

/// <summary>`POST /api/jam/join/{code}`.</summary>
public sealed record JamJoin {
    /// <summary>Имя гостя, 1–32 символа. Со своим аккаунтом можно не указывать.</summary>
    public string? Name { get; init; }
}

/// <summary>Гость вошёл. Токен показывается один раз: на сервере только его хеш.</summary>
public sealed record JamJoined {
    public required JamGuest Guest { get; init; }
    /// <summary>`dwj_…` для `Authorization: Bearer` на `/api/jam/guest/*`.</summary>
    public string Token { get; init; } = "";
}

/// <summary>Что играет у хозяина: трек, позиция и ближайшая очередь — без остального его состояния.</summary>
public sealed record JamNow {
    /// <summary>Время сервера, к которому относится позиция.</summary>
    public string At { get; init; } = "";
    public JamQueueItem? Current { get; init; }
    public long DurationMs { get; init; }
    /// <summary>Активное устройство хозяина на связи.</summary>
    public bool Live { get; init; }
    public bool Playing { get; init; }
    /// <summary>Позиция на момент `at`.</summary>
    public long PositionMs { get; init; }
    /// <summary>Ближайшие треки: добавленные вручную, затем остальное (до 30).</summary>
    public Arr<JamQueueItem> Queue { get; init; } = [];
}

/// <summary>`jam.now` — гостям: что играет у хозяина (при каждом снимке его активного устройства).</summary>
public sealed record JamNowEvent {
    public string JamId { get; init; } = "";
    public required JamNow Now { get; init; }
}

/// <summary>`GET /api/jam`: открытая сессия хозяина или `null`.</summary>
public sealed record JamOverview {
    public Jam? Jam { get; init; }
}

/// <summary>`PATCH /api/jam`.</summary>
public sealed record JamPatch {
    public bool? Approval { get; init; }
    public bool? GuestsCanAdd { get; init; }
    public bool? GuestsCanListen { get; init; }
}

/// <summary>Элемент очереди для гостя.</summary>
public sealed record JamQueueItem {
    /// <summary>Имя гостя, который добавил трек.</summary>
    public string? AddedBy { get; init; }
    public required JamTrack Track { get; init; }
}

/// <summary>`POST /api/jam/guest/react`.</summary>
public sealed record JamReact {
    public JamReactionKind Kind { get; init; }
}

/// <summary>`jam.reaction` — всем в сессии: кто-то поставил ❤ текущему треку.</summary>
public sealed record JamReaction {
    public string GuestName { get; init; } = "";
    public string JamId { get; init; } = "";
    public JamReactionKind Kind { get; init; }
    public string? TrackId { get; init; }
}

[JsonConverter(typeof(Wire<JamReactionKind>))]
public enum JamReactionKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("heart")] Heart,
}

/// <summary>Трек от гостя.</summary>
public sealed record JamRequest {
    public string CreatedAt { get; init; } = "";
    public string GuestId { get; init; } = "";
    public string GuestName { get; init; } = "";
    public required string Id { get; init; }
    public JamRequestStatus Status { get; init; }
    public required JamTrack Track { get; init; }
}

[JsonConverter(typeof(Wire<JamRequestStatus>))]
public enum JamRequestStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("pending")] Pending,
    [Word("added")] Added,
    [Word("declined")] Declined,
}

public sealed record JamSearchResults {
    public Arr<JamTrack> Items { get; init; } = [];
}

/// <summary>Настройки сессии.</summary>
public sealed record JamSettings {
    /// <summary>Добавленное гостями ждёт одобрения хозяина.</summary>
    public bool Approval { get; init; }
    /// <summary>«Гости могут добавлять».</summary>
    public bool GuestsCanAdd { get; init; }
    /// <summary>Гости могут слушать у себя.</summary>
    public bool GuestsCanListen { get; init; }
}

public sealed record JamSkip {
    public long Needed { get; init; }
    /// <summary>Этот гость уже голосовал за текущий трек.</summary>
    public bool Voted { get; init; }
    public long Votes { get; init; }
}

/// <summary>Ссылка на аудио для «Слушать у себя»: только текущий и следующий трек хозяина.</summary>
public sealed record JamStream {
    public long DurationMs { get; init; }
    public string ExpiresAt { get; init; } = "";
    public double? LoudnessLufs { get; init; }
    public string MimeType { get; init; } = "";
    public string TrackId { get; init; } = "";
    public double? TruePeakDb { get; init; }
    public string Url { get; init; } = "";
}

/// <summary>Трек для гостя: только то, что видно на экране (без медиатеки хозяина).</summary>
public sealed record JamTrack {
    public string? Album { get; init; }
    public Arr<string> Artists { get; init; } = [];
    public long DurationMs { get; init; }
    public bool Explicit { get; init; }
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public string Title { get; init; } = "";
    /// <summary>«Slowed», «Remastered 2011»; пустая строка, если версии нет.</summary>
    public string Version { get; init; } = "";
}

[JsonConverter(typeof(Wire<JobStatus>))]
public enum JobStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("queued")] Queued,
    [Word("running")] Running,
    [Word("done")] Done,
    [Word("failed")] Failed,
    [Word("cancelled")] Cancelled,
}

public sealed record JobUpdate {
    public long Attempts { get; init; }
    public required string Id { get; init; }
    public string Kind { get; init; } = "";
    public string Lane { get; init; } = "";
    public string? LastError { get; init; }
    public long MaxAttempts { get; init; }
    public string RunAfter { get; init; } = "";
    public JobStatus Status { get; init; }
}

public sealed record LibraryChange {
    /// <summary>Какие таблицы локальной базы затронуты.</summary>
    public Arr<SyncEntity> Entities { get; init; } = [];
}

public sealed record LibraryCounts {
    public long FollowedArtists { get; init; }
    public long LikedTracks { get; init; }
    public long Playlists { get; init; }
    /// <summary>Треки медиатеки, которые уже на сервере.</summary>
    public long ReadyTracks { get; init; }
    public long SavedAlbums { get; init; }
}

/// <summary>Начальный экран медиатеки.</summary>
public sealed record LibraryOverview {
    public required LibraryCounts Counts { get; init; }
    /// <summary>Подписки, недавние первыми (до 50).</summary>
    public Arr<FollowedArtist> FollowedArtists { get; init; } = [];
    public Arr<PlaylistSummary> PinnedPlaylists { get; init; } = [];
}

public sealed record LikedTrack {
    public string LikedAt { get; init; } = "";
    public required Track Track { get; init; }
}

public sealed record LikedTrackPage {
    public Arr<LikedTrack> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

/// <summary>Откуда ссылка.</summary>
[JsonConverter(typeof(Wire<LinkSource>))]
public enum LinkSource {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("dalywave")] Dalywave,
    [Word("deezer")] Deezer,
    [Word("spotify")] Spotify,
    [Word("apple")] Apple,
    [Word("youtube")] Youtube,
    [Word("soundcloud")] Soundcloud,
    [Word("bandcamp")] Bandcamp,
}

/// <summary>Вход через провайдера, привязанный к аккаунту.</summary>
public sealed record LinkedIdentity {
    public string CreatedAt { get; init; } = "";
    public string? Email { get; init; }
    public string? Icon { get; init; }
    public required string Id { get; init; }
    public string? LastLoginAt { get; init; }
    /// <summary>id провайдера из настроек; `null` — провайдер больше не подключён.</summary>
    public string? Provider { get; init; }
    /// <summary>Название провайдера или его адрес, если он больше не подключён.</summary>
    public string Title { get; init; } = "";
}

[JsonConverter(typeof(Wire<ListFormat>))]
public enum ListFormat {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("text")] Text,
    [Word("csv")] Csv,
    [Word("m3u")] M3u,
}

/// <summary>Импорт списка. Формат без указания определяется по тексту.</summary>
public sealed record ListImportRequest {
    public ListFormat? Format { get; init; }
    /// <summary>Название нового плейлиста; по умолчанию — имя файла или «Импорт от …».</summary>
    public string? PlaylistTitle { get; init; }
    public ImportTarget? Target { get; init; }
    public string Text { get; init; } = "";
}

/// <summary>Прослушивания за текущий месяц по времени слушателя.</summary>
public sealed record ListeningStats {
    public long Artists { get; init; }
    public Arr<DayPartShare> DayParts { get; init; } = [];
    public long Minutes { get; init; }
    public long Plays { get; init; }
    /// <summary>Столько же за прошлый месяц — для сравнения.</summary>
    public long PreviousMinutes { get; init; }
    /// <summary>Начало месяца.</summary>
    public string Since { get; init; } = "";
    public Arr<TopArtist> TopArtists { get; init; } = [];
    public Arr<TopGenre> TopGenres { get; init; } = [];
    public long Tracks { get; init; }
}

/// <summary>Вход своим аккаунтом.</summary>
public sealed record LocalLogin {
    /// <summary>Вход приложения, начатый в этом браузере: вместо сессии сайта — код для приложения.</summary>
    public bool? App { get; init; }
    public string Password { get; init; } = "";
    public string Username { get; init; } = "";
}

/// <summary>Трек, в тексте которого нашлась строчка.</summary>
public sealed record LyricsHit {
    /// <summary>Строка текста, где нашлось.</summary>
    public string Line { get; init; } = "";
    public required Track Track { get; init; }
}

/// <summary>Что известно о тексте трека.</summary>
[JsonConverter(typeof(Wire<LyricsKind>))]
public enum LyricsKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("synced")] Synced,
    [Word("plain")] Plain,
    [Word("instrumental")] Instrumental,
    [Word("none")] None,
}

/// <summary>Строка синхронного текста. Пустой `text` — проигрыш без слов.</summary>
public sealed record LyricsLine {
    /// <summary>Начало строки от начала трека, мс.</summary>
    public long TMs { get; init; }
    public string Text { get; init; } = "";
}

public sealed record LyricsSearchResults {
    public Arr<LyricsHit> Items { get; init; } = [];
}

/// <summary>Кто вошёл. Отвечает и людям без ролей: интерфейс показывает им «ждём доступа».</summary>
public sealed record Me {
    /// <summary>Общий аккаунт публичного демо: пароль, логин, входы, удаление аккаунта и админка закрыты.</summary>
    public bool? Demo { get; init; }
    public Device? Device { get; init; }
    /// <summary>Ошибки приложения отправлять через `POST /api/errors`: включил администратор. Действует, пока человек не выключил `shareProblems`.</summary>
    public bool? Errors { get; init; }
    public Arr<Permission> Permissions { get; init; } = [];
    public ProblemReaders? Problems { get; init; }
    public Arr<Role> Roles { get; init; } = [];
    public string SessionId { get; init; } = "";
    public required User User { get; init; }
    public AuthVia Via { get; init; }
}

/// <summary>Переложить плейлист: в папку (`folderId`) или из неё (`null`) и на место среди соседей. Сосед `afterId` — плейлист или (вне папок) папка; без него — в конец, при `atStart` — в начало.</summary>
public sealed record MovePlaylist {
    public string? AfterId { get; init; }
    public bool? AtStart { get; init; }
    public string? FolderId { get; init; }
}

/// <summary>Переставить папку среди папок и плейлистов вне папок.</summary>
public sealed record MovePlaylistFolder {
    public string? AfterId { get; init; }
    public bool? AtStart { get; init; }
}

/// <summary>Переставить позицию: после другой или в начало (`afterItemId: null`).</summary>
public sealed record MovePlaylistItem {
    public string? AfterItemId { get; init; }
}

public sealed record MovedPlaylistItem {
    public required string Id { get; init; }
    public double Position { get; init; }
    /// <summary>Позиции остальных треков пересчитаны: интерфейсу стоит перечитать плейлист.</summary>
    public bool Rebalanced { get; init; }
}

public sealed record MyHub {
    /// <summary>Этот человек входит через Хаб</summary>
    public bool Account { get; init; }
    public AgentReady? Agent { get; init; }
    public bool Connected { get; init; }
    /// <summary>Как хозяин назвал дом</summary>
    public string? Name { get; init; }
    /// <summary>`sub` человека в Хабе: по нему приложение узнаёт, чей агент уже привязан на этом компьютере</summary>
    public string? Sub { get; init; }
    public string? Url { get; init; }
}

/// <summary>Сеть, по которой играет устройство: качество тогда берётся из настроек слушателя.</summary>
[JsonConverter(typeof(Wire<NetworkKind>))]
public enum NetworkKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("wifi")] Wifi,
    [Word("cellular")] Cellular,
}

/// <summary>Новый аккаунт: мастер первого запуска, приглашение.</summary>
public sealed record NewAccount {
    public bool? App { get; init; }
    /// <summary>Как показывать человека; пусто — логин.</summary>
    public string? Name { get; init; }
    /// <summary>Не короче 10 символов.</summary>
    public string Password { get; init; } = "";
    /// <summary>3–32 символа: буквы, цифры, `.`, `_`, `-`. Регистр не важен.</summary>
    public string Username { get; init; } = "";
}

/// <summary>Закрепить на этом устройстве. `refId` — у всех, кроме `liked`.</summary>
public sealed record NewDeviceDownload {
    public DownloadKind Kind { get; init; }
    public string? RefId { get; init; }
}

/// <summary>`POST /api/errors`: ошибка приложения.</summary>
public sealed record NewFailure {
    public string? App { get; init; }
    /// <summary>Приложение закрылось само.</summary>
    public bool? Crash { get; init; }
    /// <summary>Стек: первой — строка, где упало.</summary>
    public Arr<FailureFrame>? Frames { get; init; }
    /// <summary>Вид ошибки: `TypeError`.</summary>
    public string Kind { get; init; } = "";
    public string? Message { get; init; }
    public string? Screen { get; init; }
    public string? System { get; init; }
    public Arr<ProblemStep>? Trail { get; init; }
}

public sealed record NewFriendRequest {
    public string UserId { get; init; } = "";
}

public sealed record NewPlaylist {
    public string? Description { get; init; }
    public string Title { get; init; } = "";
    /// <summary>Треки в этом порядке.</summary>
    public Arr<string>? TrackIds { get; init; }
}

/// <summary>Новая папка; названные плейлисты сразу переезжают в неё.</summary>
public sealed record NewPlaylistFolder {
    public Arr<string>? PlaylistIds { get; init; }
    public string Title { get; init; } = "";
}

/// <summary>`POST /api/problems`.</summary>
public sealed record NewProblem {
    /// <summary>Версия приложения или сайта.</summary>
    public string? App { get; init; }
    /// <summary>Вид экрана, а не адрес: `player`, `album`, `settings`.</summary>
    public string? Screen { get; init; }
    /// <summary>Снимок экрана в base64 (JPEG, PNG или WebP), если человек его приложил.</summary>
    public string? Shot { get; init; }
    /// <summary>Система приложения: `iOS 27.2`. У сайта сервер определяет браузер сам.</summary>
    public string? System { get; init; }
    /// <summary>До 2000 знаков.</summary>
    public string Text { get; init; } = "";
    /// <summary>Последние шаги, старые первыми; сервер берёт не больше 30.</summary>
    public Arr<ProblemStep>? Trail { get; init; }
}

/// <summary>Новое сочетание — в конец ряда.</summary>
public sealed record NewWavePreset {
    public string Icon { get; init; } = "";
    /// <summary>1–40 символов.</summary>
    public string Name { get; init; } = "";
    public required WaveSettings Settings { get; init; }
}

public sealed record NewWaveSession {
    public WaveSettings? Settings { get; init; }
}

public sealed record AppNotification {
    public string Body { get; init; } = "";
    /// <summary>Сколько событий собрано в уведомлении.</summary>
    public long Count { get; init; }
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    /// <summary>Картинка: адрес `/api/images/…`.</summary>
    public string? Image { get; init; }
    /// <summary>События по отдельности (пусто, если событие одно и всё сказано в заголовке).</summary>
    public Arr<NotificationItem> Items { get; init; } = [];
    public NotificationKind Kind { get; init; }
    /// <summary>Куда ведёт нажатие: путь сайта (`/album/{id}`, `/import`, `/rewind?year=2026`). Приложения открывают его как `dalywave://album/{id}`.</summary>
    public string? Link { get; init; }
    public string? ReadAt { get; init; }
    public string Title { get; init; } = "";
}

/// <summary>Одно событие внутри уведомления: у «3 новых релиза» — три альбома.</summary>
public sealed record NotificationItem {
    /// <summary>Обложка: адрес `/api/images/…`.</summary>
    public string? Image { get; init; }
    /// <summary>Путь сайта, например `/album/{id}`.</summary>
    public string? Link { get; init; }
    public string? Subtitle { get; init; }
    public string Title { get; init; } = "";
}

/// <summary>Вид уведомления.</summary>
[JsonConverter(typeof(Wire<NotificationKind>))]
public enum NotificationKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("release")] Release,
    [Word("import")] Import,
    [Word("rewind")] Rewind,
    [Word("review")] Review,
    [Word("sources")] Sources,
    [Word("test")] Test,
    [Word("friends")] Friends,
    [Word("shared_playlist")] SharedPlaylist,
}

/// <summary>Вид уведомлений включён или нет.</summary>
public sealed record NotificationKindSetting {
    public bool Enabled { get; init; }
    public NotificationKind Kind { get; init; }
}

/// <summary>Страница центра уведомлений: новые первыми.</summary>
public sealed record NotificationPage {
    public Arr<AppNotification> Items { get; init; } = [];
    /// <summary>Курсор следующей страницы (`?before=`); `null` — дальше ничего.</summary>
    public string? Next { get; init; }
    /// <summary>Непрочитанных всего.</summary>
    public long Unread { get; init; }
}

/// <summary>Отметить прочитанными: перечисленные или (пустой список) все.</summary>
public sealed record NotificationReadRequest {
    public Arr<string>? Ids { get; init; }
}

public sealed record NotificationSettings {
    /// <summary>Виды, доступные этому человеку (админские — только администраторам).</summary>
    public Arr<NotificationKindSetting> Kinds { get; init; } = [];
    public required QuietHours Quiet { get; init; }
    /// <summary>Часовой пояс для тихих часов: минуты к UTC (Москва — 180).</summary>
    public long UtcOffsetMin { get; init; }
}

/// <summary>Изменить часть настроек.</summary>
public sealed record NotificationSettingsPatch {
    /// <summary>Только перечисленные виды; остальные как были.</summary>
    public Arr<NotificationKindSetting>? Kinds { get; init; }
    public QuietHours? Quiet { get; init; }
    public long? UtcOffsetMin { get; init; }
}

/// <summary>Событие WebSocket `notification.read` и ответ на отметку прочтения.</summary>
public sealed record NotificationsRead {
    public bool All { get; init; }
    /// <summary>Прочитанные; пусто вместе с `all` — все.</summary>
    public Arr<string> Ids { get; init; } = [];
    /// <summary>Непрочитанных осталось.</summary>
    public long Unread { get; init; }
}

public sealed record OidcProvider {
    /// <summary>Картинка на кнопке: адрес `https://…` или путь на сайте; `null` — без картинки.</summary>
    public string? Icon { get; init; }
    /// <summary>Имя в адресах: `/api/auth/oidc/{id}/start`.</summary>
    public required string Id { get; init; }
    /// <summary>Подпись кнопки входа, например `daly.rest`.</summary>
    public string Title { get; init; } = "";
}

/// <summary>Страница сайта из приложения, уже со входом (админка).</summary>
public sealed record OpenSiteRequest {
    /// <summary>Путь на этом же сайте, например `/admin`.</summary>
    public string Next { get; init; } = "";
}

/// <summary>Друг или запрос из общего списка без доступа к этому DalyWave: слушать вместе с ним нельзя.</summary>
public sealed record OutsideFriend {
    public required PersonRef Person { get; init; }
    public Relation Relation { get; init; }
    public string Since { get; init; } = "";
}

/// <summary>Сессия для сопряжённого устройства (Apple Watch) от уже вошедшего приложения. Это не новый способ входа: человек уже вошёл через daly.rest на iPhone, часы получают дочернюю сессию.</summary>
public sealed record PairRequest {
    public string? AppVersion { get; init; }
    /// <summary>Имя для списка устройств; по умолчанию «Apple Watch».</summary>
    public string? DeviceName { get; init; }
    /// <summary>Только `watchos`.</summary>
    public Platform Platform { get; init; }
}

/// <summary>`GET /api/party`; событие `party.changed`.</summary>
public sealed record Party {
    /// <summary>Вечеринка идёт.</summary>
    public bool Active { get; init; }
    public required PartySettings Settings { get; init; }
    /// <summary>Закончится сама в это время.</summary>
    public string? Until { get; init; }
}

/// <summary>Настройки вечеринки.</summary>
public sealed record PartySettings {
    /// <summary>Переходы «Диджей» на устройстве, где играет звук.</summary>
    public bool Dj { get; init; }
    /// <summary>Волна — только энергичное.</summary>
    public bool Energetic { get; init; }
    /// <summary>Волна не повторяет артистов, которые уже звучали на этой вечеринке.</summary>
    public bool NoArtistRepeat { get; init; }
}

/// <summary>Смена пароля своего аккаунта.</summary>
public sealed record PasswordChange {
    /// <summary>Нынешний пароль; не нужен, если пароля ещё нет.</summary>
    public string? Current { get; init; }
    public string Password { get; init; } = "";
    /// <summary>Логин, если его ещё нет.</summary>
    public string? Username { get; init; }
}

public sealed record PasswordLogin {
    public string Password { get; init; } = "";
}

/// <summary>Трек выбран, но файла на сервере ещё нет.</summary>
[JsonConverter(typeof(Wire<PendingStatus>))]
public enum PendingStatus {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("acquiring")] Acquiring,
    [Word("waiting_for_downloader")] WaitingForDownloader,
}

public sealed record PeopleList {
    public Arr<PersonCard> Items { get; init; } = [];
}

[JsonConverter(typeof(Wire<Permission>))]
public enum Permission {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("play")] Play,
    [Word("library")] Library,
    [Word("admin")] Admin,
    [Word("downloader")] Downloader,
}

/// <summary>Человек в поиске и в приглашении: кем приходится.</summary>
public sealed record PersonCard {
    public required PersonRef Person { get; init; }
    public Relation Relation { get; init; }
}

/// <summary>Человек на сервере: имя и аватар из daly.rest.</summary>
public sealed record PersonRef {
    public string? AvatarUrl { get; init; }
    public required string Id { get; init; }
    public string Name { get; init; } = "";
}

/// <summary>Почему выбранная музыка заиграла там, где заиграла.</summary>
[JsonConverter(typeof(Wire<PlaceReason>))]
public enum PlaceReason {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    [Word("unknown")] Unknown,
    [Word("setting")] Setting,
    [Word("headphones")] Headphones,
    [Word("learned")] Learned,
    [Word("media_player")] MediaPlayer,
    [Word("away")] Away,
    [Word("in_use")] InUse,
}

[JsonConverter(typeof(Wire<Platform>))]
public enum Platform {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("web")] Web,
    [Word("macos")] Macos,
    [Word("windows")] Windows,
    [Word("linux")] Linux,
    [Word("ios")] Ios,
    [Word("ipados")] Ipados,
    [Word("android")] Android,
    [Word("watchos")] Watchos,
    [Word("tvos")] Tvos,
    [Word("streamdeck")] Streamdeck,
}

/// <summary>«Когда выбираю музыку здесь» — настройка устройства, где выбирают.</summary>
[JsonConverter(typeof(Wire<PlayChoice>))]
public enum PlayChoice {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("auto")] Auto,
    [Word("here")] Here,
    [Word("there")] There,
}

/// <summary>Что играет: альбом, плейлист, волна…</summary>
public sealed record PlayContext {
    public string? Id { get; init; }
    public string Title { get; init; } = "";
    public ContextType Type { get; init; }
}

/// <summary>Одно прослушивание.</summary>
public sealed record PlayEvent {
    public string ClientEventId { get; init; } = "";
    public string? ContextId { get; init; }
    public ContextType? ContextType { get; init; }
    /// <summary>Длительность трека у плеера.</summary>
    public long DurationMs { get; init; }
    public EndReason EndReason { get; init; }
    /// <summary>Выход звука: `headphones`, `speaker`, `bluetooth`, `airplay`.</summary>
    public string? Output { get; init; }
    /// <summary>Сколько реально сыграно, без перемоток.</summary>
    public long PlayedMs { get; init; }
    /// <summary>С какой позиции началось.</summary>
    public long? PositionStartMs { get; init; }
    public PlaySource? Source { get; init; }
    public string StartedAt { get; init; } = "";
    public string TrackId { get; init; } = "";
    /// <summary>Режим перехода к следующему треку: `gapless`, `crossfade`, `smart`, `dj`.</summary>
    public string? Transition { get; init; }
    public string? WaveSessionId { get; init; }
}

[JsonConverter(typeof(Wire<PlaySource>))]
public enum PlaySource {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("stream")] Stream,
    [Word("offline")] Offline,
}

/// <summary>Снимок состояния активного устройства. Очередь — окно: ближайшие треки и немного истории.</summary>
public sealed record PlaybackState {
    /// <summary>Когда снят снимок — время сервера (его ставит сервер при приёме).</summary>
    public string? At { get; init; }
    public PlayContext? Context { get; init; }
    public QueueItem? Current { get; init; }
    public long? DurationMs { get; init; }
    public Arr<QueueItem>? History { get; init; }
    public Arr<QueueItem>? Manual { get; init; }
    public bool? Muted { get; init; }
    /// <summary>Форма волны текущего трека, 0…1 — для полосы прокрутки на пульте.</summary>
    public Arr<double>? Peaks { get; init; }
    public PendingStatus? Pending { get; init; }
    public bool? Playing { get; init; }
    /// <summary>Позиция на момент `at`.</summary>
    public long? PositionMs { get; init; }
    public RepeatMode? Repeat { get; init; }
    /// <summary>Перемешивание очереди альбома или плейлиста.</summary>
    public bool? Shuffle { get; init; }
    public TransitionMode? Transition { get; init; }
    public Arr<QueueItem>? Upcoming { get; init; }
    /// <summary>0…1</summary>
    public double? Volume { get; init; }
    public WaveSettings? Wave { get; init; }
    public string? WaveSessionId { get; init; }
}

/// <summary>Кем человек приходится плейлисту.</summary>
[JsonConverter(typeof(Wire<PlaylistAccess>))]
public enum PlaylistAccess {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("owner")] Owner,
    [Word("member")] Member,
    [Word("viewer")] Viewer,
}

public sealed record PlaylistDetail {
    public Arr<PlaylistItem> Items { get; init; } = [];
    public required PlaylistSummary Playlist { get; init; }
}

/// <summary>Папка плейлистов в медиатеке и боковой панели. Вложенных папок нет.</summary>
public sealed record PlaylistFolder {
    /// <summary>Свёрнута ли — общее для всех устройств.</summary>
    public bool Collapsed { get; init; }
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    /// <summary>Место в «Своём порядке» среди папок и плейлистов вне папок.</summary>
    public double Position { get; init; }
    public string Title { get; init; } = "";
    public string UpdatedAt { get; init; } = "";
}

public sealed record PlaylistFolderPatch {
    public bool? Collapsed { get; init; }
    public string? Title { get; init; }
}

/// <summary>Приглашение в совместный плейлист по ссылке: что за плейлист, чей и вошёл ли уже.</summary>
public sealed record PlaylistInvite {
    /// <summary>Уже участник (или владелец): ссылка просто открывает плейлист.</summary>
    public bool Joined { get; init; }
    public required PersonRef Owner { get; init; }
    public required PlaylistSummary Playlist { get; init; }
}

public sealed record PlaylistItem {
    public string AddedAt { get; init; } = "";
    /// <summary>Кто добавил трек (видно в совместном плейлисте).</summary>
    public string? AddedBy { get; init; }
    public required string Id { get; init; }
    /// <summary>Дробная позиция: порядок — по возрастанию.</summary>
    public double Position { get; init; }
    public required Track Track { get; init; }
}

[JsonConverter(typeof(Wire<PlaylistKind>))]
public enum PlaylistKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("user")] User,
    [Word("smart")] Smart,
    [Word("mix")] Mix,
    [Word("system")] System,
}

public sealed record PlaylistList {
    /// <summary>Папки по «Своему порядку»; плейлисты ссылаются на них `folderId`.</summary>
    public Arr<PlaylistFolder>? Folders { get; init; }
    public Arr<PlaylistSummary> Items { get; init; } = [];
}

/// <summary>Порядок плейлиста целиком: названные позиции — в этом порядке, остальные (добавленные тем временем) — за ними в прежнем порядке. Так «Отменить» возвращает порядок до сборки сета.</summary>
public sealed record PlaylistOrder {
    public Arr<string> ItemIds { get; init; } = [];
}

public sealed record PlaylistPatch {
    public string? Description { get; init; }
    public string? Title { get; init; }
}

/// <summary>Порядок плейлистов в медиатеке и боковой панели. Закреплённые — всегда первыми.</summary>
[JsonConverter(typeof(Wire<PlaylistSort>))]
public enum PlaylistSort {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("recent")] Recent,
    [Word("title")] Title,
    [Word("custom")] Custom,
}

public sealed record PlaylistSummary {
    /// <summary>Кем плейлист приходится смотрящему: свой, участник совместного, плейлист друга.</summary>
    public PlaylistAccess? Access { get; init; }
    /// <summary>Совместный: участники добавляют и переставляют треки.</summary>
    public bool? Collaborative { get; init; }
    /// <summary>Обложки первых альбомов плейлиста (до четырёх) — для мозаики.</summary>
    public Arr<ImageSet> Covers { get; init; } = [];
    public string CreatedAt { get; init; } = "";
    public string Description { get; init; } = "";
    public long DurationMs { get; init; }
    /// <summary>Папка, в которой лежит плейлист; `null` — вне папок.</summary>
    public string? FolderId { get; init; }
    /// <summary>Друзья видят плейлист на странице владельца.</summary>
    public bool? FriendsCanSee { get; init; }
    /// <summary>Кто собрал плейлист вида `mix`: `daily_mix`, `discover_weekly`, `on_repeat`, `repeat_rewind`, `rewind`…</summary>
    public string? Generator { get; init; }
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public PlaylistKind Kind { get; init; }
    /// <summary>Участники совместного (без владельца).</summary>
    public Arr<PersonRef>? Members { get; init; }
    public PersonRef? Owner { get; init; }
    public bool Pinned { get; init; }
    /// <summary>Когда плейлист в последний раз играл — для порядка «Недавние».</summary>
    public string? PlayedAt { get; init; }
    /// <summary>Место в «Своём порядке» (дробное, по возрастанию): вне папок — общая шкала с папками.</summary>
    public double? Position { get; init; }
    public string Title { get; init; } = "";
    public long TracksCount { get; init; }
    public string UpdatedAt { get; init; } = "";
}

/// <summary>Открыть или скрыть плейлист от друзей.</summary>
public sealed record PlaylistVisibility {
    public bool FriendsCanSee { get; init; }
}

public sealed record Pong {
    public string? Id { get; init; }
}

/// <summary>Ответ «Сохранить заранее».</summary>
public sealed record PresaveResult {
    /// <summary>Релиз уже вышел — альбом сразу сохранён в медиатеку (предсохранения нет).</summary>
    public bool SavedNow { get; init; }
}

/// <summary>Приватность прослушиваний.</summary>
public sealed record Privacy {
    /// <summary>Приватная сессия идёт: друзья не видят, что играет, а сыгранное в ней не попадает в «последнее» и в топ на странице друга.</summary>
    public bool PrivateSession { get; init; }
    /// <summary>Когда сессия закончится сама; `null` — до выключения (или сессии нет).</summary>
    public string? PrivateUntil { get; init; }
    /// <summary>«Показывать друзьям, что я слушаю».</summary>
    public bool ShareListening { get; init; }
}

public sealed record PrivacyPatch {
    public PrivateSessionMode? PrivateSession { get; init; }
    public bool? ShareListening { get; init; }
}

/// <summary>Приватная сессия: на 6 часов или до выключения.</summary>
[JsonConverter(typeof(Wire<PrivateSessionMode>))]
public enum PrivateSessionMode {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("off")] Off,
    [Word("hours6")] Hours6,
    [Word("until_off")] UntilOff,
}

/// <summary>Кто прочтёт сообщение.</summary>
[JsonConverter(typeof(Wire<ProblemReaders>))]
public enum ProblemReaders {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("server")] Server,
    [Word("developers")] Developers,
}

/// <summary>Шаг перед проблемой.</summary>
public sealed record ProblemStep {
    /// <summary>Сколько секунд назад.</summary>
    public long Ago { get; init; }
    public ProblemStepKind Kind { get; init; }
    /// <summary>Вид экрана (`player`) или отказ сервера (`GET /api/albums/42 502`; `0` — нет связи). Номера и названия из адреса сервер убирает.</summary>
    public string What { get; init; } = "";
}

[JsonConverter(typeof(Wire<ProblemStepKind>))]
public enum ProblemStepKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("screen")] Screen,
    [Word("api")] Api,
}

/// <summary>Канал доставки push.</summary>
[JsonConverter(typeof(Wire<PushChannel>))]
public enum PushChannel {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("apns")] Apns,
    [Word("webpush")] Webpush,
    [Word("fcm")] Fcm,
}

/// <summary>Устройство, подписанное на push.</summary>
public sealed record PushDevice {
    public PushChannel Channel { get; init; }
    public string CreatedAt { get; init; } = "";
    /// <summary>Подписка этой сессии (этого браузера или приложения).</summary>
    public bool Current { get; init; }
    public required string Id { get; init; }
    public string? LastSentAt { get; init; }
    public string Name { get; init; } = "";
}

/// <summary>Какие каналы push есть на сервере и какие устройства человека подписаны.</summary>
public sealed record PushInfo {
    /// <summary>APNs настроен: приложению на iPhone и iPad есть смысл просить разрешение.</summary>
    public bool Apns { get; init; }
    public Arr<PushDevice> Devices { get; init; } = [];
    public bool Fcm { get; init; }
    /// <summary>Открытый ключ VAPID (base64url) для `pushManager.subscribe`; `null` — Web Push на сервере выключен.</summary>
    public string? WebPushKey { get; init; }
}

public sealed record PushRegistered {
    public required string Id { get; init; }
}

/// <summary>Подписать это устройство на push. Повтор с тем же токеном обновляет подписку (токен APNs стоит присылать при каждом запуске приложения).</summary>
public sealed record PushRegistration {
    public PushChannel Channel { get; init; }
    public ApnsEnvironment? Environment { get; init; }
    /// <summary>Как назвать устройство в списке («iPhone», «Chrome»). По умолчанию — по сессии.</summary>
    public string? Name { get; init; }
    public WebPushSubscription? Subscription { get; init; }
    /// <summary>APNs и FCM: токен устройства (у APNs — hex).</summary>
    public string? Token { get; init; }
    /// <summary>Часовой пояс устройства (минуты к UTC) — для тихих часов.</summary>
    public long? UtcOffsetMin { get; init; }
}

/// <summary>Ответ на пробное уведомление.</summary>
public sealed record PushTest {
    /// <summary>На сколько устройств ушёл push.</summary>
    public long Devices { get; init; }
}

/// <summary>Отписать устройство: токен APNs/FCM или адрес подписки браузера.</summary>
public sealed record PushUnregister {
    public string? Endpoint { get; init; }
    public string? Token { get; init; }
}

/// <summary>Элемент очереди: `uid` — id элемента у активного устройства (команды ссылаются на него).</summary>
public sealed record QueueItem {
    /// <summary>«Почему этот трек» у волны.</summary>
    public string? Reason { get; init; }
    public QueueSource Source { get; init; }
    public required Track Track { get; init; }
    public string Uid { get; init; } = "";
}

/// <summary>Откуда элемент очереди.</summary>
[JsonConverter(typeof(Wire<QueueSource>))]
public enum QueueSource {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("manual")] Manual,
    [Word("context")] Context,
    [Word("wave")] Wave,
}

/// <summary>Тихие часы: в это время push не приходят — они ждут утра (центр уведомлений и окно приложения получают их сразу). Время — минуты от полуночи по часовому поясу человека; `from &gt; to` — через полночь.</summary>
public sealed record QuietHours {
    public bool Enabled { get; init; }
    /// <summary>0…1439, например 1380 — 23:00.</summary>
    public long From { get; init; }
    /// <summary>0…1439, например 480 — 08:00.</summary>
    public long To { get; init; }
}

/// <summary>Подпись под названием трека: вид для иконки и готовый текст по-русски.</summary>
public sealed record Reason {
    public ReasonKind Kind { get; init; }
    public string Text { get; init; } = "";
}

/// <summary>Почему трек здесь.</summary>
[JsonConverter(typeof(Wire<ReasonKind>))]
public enum ReasonKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("similar")] Similar,
    [Word("session")] Session,
    [Word("seed")] Seed,
    [Word("query")] Query,
    [Word("new_to_you")] NewToYou,
    [Word("forgotten")] Forgotten,
    [Word("favorite")] Favorite,
    [Word("often")] Often,
    [Word("new_release")] NewRelease,
    [Word("popular")] Popular,
    [Word("rare")] Rare,
}

/// <summary>Распознанная песня из истории.</summary>
public sealed record Recognition {
    public string Artist { get; init; } = "";
    public string? ArtworkUrl { get; init; }
    public required string Id { get; init; }
    public string? Isrc { get; init; }
    public string RecognizedAt { get; init; } = "";
    /// <summary>Как прислал Shazam.</summary>
    public string Title { get; init; } = "";
    public Track? Track { get; init; }
}

public sealed record RecognitionPage {
    public Arr<Recognition> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

/// <summary>Что узнал Shazam.</summary>
public sealed record RecognizeRequest {
    public string? AppleMusicId { get; init; }
    /// <summary>Артист (до 300 символов).</summary>
    public string Artist { get; init; } = "";
    /// <summary>Обложка от Shazam, только `https://`.</summary>
    public string? ArtworkUrl { get; init; }
    /// <summary>ISRC записи: по нему трек находится точнее всего.</summary>
    public string? Isrc { get; init; }
    public string? ShazamId { get; init; }
    /// <summary>Название (до 300 символов).</summary>
    public string Title { get; init; } = "";
}

/// <summary>Тип релиза у Deezer.</summary>
[JsonConverter(typeof(Wire<RecordType>))]
public enum RecordType {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("album")] Album,
    [Word("ep")] Ep,
    [Word("single")] Single,
    [Word("compile")] Compile,
}

public sealed record RejectedEvent {
    public string ClientEventId { get; init; } = "";
    /// <summary>Машинная причина: `unknown_track`, `unknown_artist`, `invalid`.</summary>
    public string Reason { get; init; } = "";
}

/// <summary>Кем человек приходится тому, кто спрашивает.</summary>
[JsonConverter(typeof(Wire<Relation>))]
public enum Relation {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("me")] Me,
    [Word("none")] None,
    [Word("friend")] Friend,
    [Word("outgoing")] Outgoing,
    [Word("incoming")] Incoming,
}

/// <summary>Загрузчик бросает задание (приложение закрывают посреди скачивания): задание сразу возвращается в очередь, попытка не тратится.</summary>
public sealed record ReleaseRequest {
    /// <summary>Почему: `quit`, `pause`, `control` — для журнала задачи.</summary>
    public string? Reason { get; init; }
    public string? WorkerId { get; init; }
}

public sealed record ReleaseUpload {
    public string ExpiresAt { get; init; } = "";
    /// <summary>Ключ файла в хранилище</summary>
    public string Key { get; init; } = "";
    /// <summary>Подписанная ссылка: `PUT` с телом файла</summary>
    public string Url { get; init; } = "";
}

public sealed record ReleaseUploadRequest {
    /// <summary>`aarch64`, `x86_64`, `i686`, `armv7`; у `streamdeck` — только `universal`</summary>
    public string Arch { get; init; } = "";
    /// <summary>Имя файла обновления, например `DalyWave.app.tar.gz` или `DalyWave_0.2.0_x64-setup.exe`</summary>
    public string FileName { get; init; } = "";
    /// <summary>`darwin`, `windows`, `linux`; `streamdeck` — плагин Stream Deck</summary>
    public string Target { get; init; } = "";
    /// <summary>SemVer, например `0.2.0`</summary>
    public string Version { get; init; } = "";
}

/// <summary>Дискография по типам релизов, новые первыми.</summary>
public sealed record Releases {
    public Arr<AlbumSummary> Albums { get; init; } = [];
    public Arr<AlbumSummary> Compilations { get; init; } = [];
    public Arr<AlbumSummary> Eps { get; init; } = [];
    public Arr<AlbumSummary> Singles { get; init; } = [];
}

/// <summary>Команда пульта. Поле `action`, параметры — рядом с ним.</summary>
[JsonConverter(typeof(Tagged<RemoteCommand>)), Tag("action")]
public abstract record RemoteCommand {
    [Case("play")]
    public sealed record PlayCase : RemoteCommand {
    }
    [Case("pause")]
    public sealed record PauseCase : RemoteCommand {
    }
    [Case("toggle")]
    public sealed record ToggleCase : RemoteCommand {
    }
    [Case("next")]
    public sealed record NextCase : RemoteCommand {
    }
    [Case("previous")]
    public sealed record PreviousCase : RemoteCommand {
    }
    [Case("seek")] public sealed record SeekCase(RemoteSeek Value) : RemoteCommand;
    [Case("setVolume")] public sealed record SetVolumeCase(RemoteVolume Value) : RemoteCommand;
    [Case("setMuted")] public sealed record SetMutedCase(RemoteMuted Value) : RemoteCommand;
    [Case("setTransition")] public sealed record SetTransitionCase(RemoteTransition Value) : RemoteCommand;
    [Case("setShuffle")] public sealed record SetShuffleCase(RemoteShuffle Value) : RemoteCommand;
    [Case("setRepeat")] public sealed record SetRepeatCase(RemoteRepeat Value) : RemoteCommand;
    /// <summary>«Не нравится» текущему треку — и следующий.</summary>
    [Case("dislike")]
    public sealed record DislikeCase : RemoteCommand {
    }
    [Case("notNow")]
    public sealed record NotNowCase : RemoteCommand {
    }
    [Case("moreLikeThis")]
    public sealed record MoreLikeThisCase : RemoteCommand {
    }
    [Case("playTracks")] public sealed record PlayTracksCase(RemotePlayTracks Value) : RemoteCommand;
    [Case("startWave")] public sealed record StartWaveCase(RemoteWave Value) : RemoteCommand;
    /// <summary>Новые настройки идущей волны.</summary>
    [Case("setWave")] public sealed record SetWaveCase(RemoteWave Value) : RemoteCommand;
    [Case("jumpTo")] public sealed record JumpToCase(RemoteQueueItem Value) : RemoteCommand;
    [Case("remove")] public sealed record RemoveCase(RemoteQueueItem Value) : RemoteCommand;
    [Case("playNext")] public sealed record PlayNextCase(RemoteTrack Value) : RemoteCommand;
    [Case("enqueue")] public sealed record EnqueueCase(RemoteTrack Value) : RemoteCommand;
    [Case("clearManual")]
    public sealed record ClearManualCase : RemoteCommand {
    }
    /// <summary>Перестановка в «добавлено вручную».</summary>
    [Case("moveManual")] public sealed record MoveManualCase(RemoteMove Value) : RemoteCommand;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : RemoteCommand;
}

public sealed record RemoteMove {
    public long From { get; init; }
    public long To { get; init; }
}

public sealed record RemoteMuted {
    public bool Muted { get; init; }
}

/// <summary>Играть список на устройстве: треки — по id (устройство загрузит их само).</summary>
public sealed record RemotePlayTracks {
    public required PlayContext Context { get; init; }
    public long? Index { get; init; }
    public bool? Shuffle { get; init; }
    public Arr<string> TrackIds { get; init; } = [];
}

public sealed record RemoteQueueItem {
    public string Uid { get; init; } = "";
}

public sealed record RemoteRepeat {
    public RepeatMode Mode { get; init; }
}

public sealed record RemoteSeek {
    public long PositionMs { get; init; }
}

public sealed record RemoteShuffle {
    public bool Shuffle { get; init; }
}

public sealed record RemoteTrack {
    public required Track Track { get; init; }
}

public sealed record RemoteTransition {
    public TransitionMode Mode { get; init; }
}

public sealed record RemoteVolume {
    /// <summary>0…1</summary>
    public double Volume { get; init; }
}

public sealed record RemoteWave {
    public WaveSettings? Settings { get; init; }
}

/// <summary>Убрать несколько позиций разом (выбранные в списке).</summary>
public sealed record RemovePlaylistItems {
    public Arr<string> ItemIds { get; init; } = [];
}

/// <summary>Повтор: выключен, вся очередь по кругу (альбом, плейлист) или один трек.</summary>
[JsonConverter(typeof(Wire<RepeatMode>))]
public enum RepeatMode {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("off")] Off,
    [Word("all")] All,
    [Word("one")] One,
}

/// <summary>Одноразовая ссылка сброса пароля: для кого она.</summary>
public sealed record ResetInfo {
    public string ExpiresAt { get; init; } = "";
    public string Name { get; init; } = "";
    /// <summary>`null` — логина ещё нет, его надо придумать.</summary>
    public string? Username { get; init; }
}

public sealed record ResetPassword {
    public string Password { get; init; } = "";
    /// <summary>Только если логина ещё нет.</summary>
    public string? Username { get; init; }
}

/// <summary>Ссылка или текст, в котором она есть (так приходит «Поделиться» из других приложений).</summary>
public sealed record ResolveLinkRequest {
    public string Url { get; init; } = "";
}

/// <summary>Найденное по ссылке: заполнено поле своего вида (`track`, `album`, `artist` или `playlistId`).</summary>
public sealed record ResolvedLink {
    public AlbumSummary? Album { get; init; }
    public ArtistSummary? Artist { get; init; }
    public ShareKind Kind { get; init; }
    public string? PlaylistId { get; init; }
    /// <summary>Текст, по которому искали в каталоге (для ссылок не на Deezer и не на DalyWave).</summary>
    public string? Query { get; init; }
    public LinkSource Source { get; init; }
    public Track? Track { get; init; }
}

public sealed record Resync {
    /// <summary>Почему: `lagged` — клиент не успевал читать события.</summary>
    public string Reason { get; init; } = "";
}

/// <summary>`GET /api/rewind/{year}`.</summary>
public sealed record Rewind {
    public long Artists { get; init; }
    /// <summary>Год закончился: итоги окончательные. Иначе — «по сей день».</summary>
    public bool Complete { get; init; }
    public string ComputedAt { get; init; } = "";
    /// <summary>Дней, когда что-то играло.</summary>
    public long Days { get; init; }
    /// <summary>Дней в году на сегодня (для «N из M дней»).</summary>
    public long DaysInRange { get; init; }
    public Arr<RewindDiscovery> Discoveries { get; init; } = [];
    public RewindFirst? FirstTrack { get; init; }
    public Arr<RewindGenre> Genres { get; init; } = [];
    /// <summary>Лайков за год.</summary>
    public long Likes { get; init; }
    public long Minutes { get; init; }
    /// <summary>Двенадцать месяцев по порядку.</summary>
    public Arr<RewindMonth> Months { get; init; } = [];
    public Arr<RewindMood> Moods { get; init; } = [];
    /// <summary>Артистов, которых до этого года не слушали.</summary>
    public long NewArtists { get; init; }
    public required RewindPersonality Personality { get; init; }
    /// <summary>Плейлист «Твои лучшие треки {год}», если уже сохранён.</summary>
    public string? PlaylistId { get; init; }
    /// <summary>Прослушиваний (от 30 секунд или до конца).</summary>
    public long Plays { get; init; }
    /// <summary>Сезон итогов: с 1 декабря и после конца года — карточка на главной.</summary>
    public bool Season { get; init; }
    public RewindStreak? Streak { get; init; }
    public Arr<RewindAlbum> TopAlbums { get; init; } = [];
    public Arr<RewindArtist> TopArtists { get; init; } = [];
    public RewindDay? TopDay { get; init; }
    public Arr<RewindTrack> TopTracks { get; init; } = [];
    public RewindTrackOfYear? TrackOfYear { get; init; }
    public long Tracks { get; init; }
    /// <summary>Сессий «Моей волны» и радио за год.</summary>
    public long WaveSessions { get; init; }
    public long Year { get; init; }
}

public sealed record RewindAlbum {
    public required AlbumSummary Album { get; init; }
    public long Minutes { get; init; }
    public long Plays { get; init; }
}

public sealed record RewindArtist {
    public required ArtistSummary Artist { get; init; }
    public long Minutes { get; init; }
    public long Plays { get; init; }
}

/// <summary>Звук слайда историй: что играет и с какого места.</summary>
public sealed record RewindCue {
    /// <summary>Слайд: `intro`, `minutes`, `days`, `first`, `tracks`, `toy`, `artists`, `albums`, `sound`, `discoveries`, `personality`, `summary`. Слайда нет в списке — играет прежний трек.</summary>
    public string Slide { get; init; } = "";
    /// <summary>Откуда место: `analysis` — по кривой энергии полного анализа, `estimate` — 30 % трека.</summary>
    public string StartFrom { get; init; } = "";
    /// <summary>С какого места играть: припев или самая энергичная часть.</summary>
    public long StartMs { get; init; }
    public required Track Track { get; init; }
}

/// <summary>День, когда слушали больше всего.</summary>
public sealed record RewindDay {
    /// <summary>Дата по времени слушателя.</summary>
    public string Date { get; init; } = "";
    public long Minutes { get; init; }
    public long Plays { get; init; }
    public Track? Track { get; init; }
    /// <summary>Сколько раз он играл в тот день.</summary>
    public long TrackPlays { get; init; }
}

/// <summary>Открытие года: артист, которого впервые услышали в этом году, и он стал любимым.</summary>
public sealed record RewindDiscovery {
    public required ArtistSummary Artist { get; init; }
    /// <summary>Первое прослушивание (дата по времени слушателя).</summary>
    public string FirstHeard { get; init; } = "";
    /// <summary>Лайкнутых треков артиста.</summary>
    public long Likes { get; init; }
    public long Plays { get; init; }
}

public sealed record RewindFirst {
    public string At { get; init; } = "";
    public required Track Track { get; init; }
}

/// <summary>Жанр года: стиль Discogs из анализа звука (по-русски), а без анализа — жанр Deezer.</summary>
public sealed record RewindGenre {
    /// <summary>Как есть: «Hip Hop---Trap» или «Rap/Hip Hop».</summary>
    public required string Id { get; init; }
    /// <summary>«Трэп».</summary>
    public string Name { get; init; } = "";
    /// <summary>Доля времени прослушивания, 0..1.</summary>
    public double Share { get; init; }
}

public sealed record RewindMonth {
    public long Minutes { get; init; }
    /// <summary>1..12</summary>
    public long Month { get; init; }
}

/// <summary>Настроение года по анализу звука: `happy`, `sad`, `aggressive`, `relaxed`, `party`.</summary>
public sealed record RewindMood {
    public required string Id { get; init; }
    /// <summary>Средняя вероятность по времени прослушивания, 0..1.</summary>
    public double Score { get; init; }
}

/// <summary>`GET /api/rewind/{year}/more`: «Ещё послушать» — новое для слушателя, похожее на любимое за год.</summary>
public sealed record RewindMore {
    public Arr<Track> Items { get; init; } = [];
    /// <summary>Плейлист «Ещё послушать {год}», если уже сохранён.</summary>
    public string? PlaylistId { get; init; }
}

/// <summary>Характер слушателя: `night_owl` (ночной слушатель), `early_bird` (утро), `explorer` (много нового), `loyal` (переслушивает любимое), `wave_rider` (слушает волну), `balanced` (всего понемногу).</summary>
public sealed record RewindPersonality {
    /// <summary>Доля времени по часам суток (24 значения, 0 — с полуночи до часа), по времени слушателя.</summary>
    public Arr<double> Hours { get; init; } = [];
    public required string Id { get; init; }
    /// <summary>Доля времени утром (5–12).</summary>
    public double MorningShare { get; init; }
    /// <summary>Доля времени ночью (23–5).</summary>
    public double NightShare { get; init; }
    /// <summary>Доля треков года, которые до этого года не играли.</summary>
    public double NoveltyShare { get; init; }
    /// <summary>Час, когда слушали больше всего, 0..23.</summary>
    public long PeakHour { get; init; }
    /// <summary>Время суток с наибольшей долей: `morning`, `day`, `evening`, `night`.</summary>
    public string PeakPart { get; init; } = "";
    /// <summary>Доля прослушиваний-повторов: 1 − треков / прослушиваний.</summary>
    public double RepeatShare { get; init; }
    /// <summary>Доля времени в «Моей волне» и радио.</summary>
    public double WaveShare { get; init; }
}

/// <summary>`GET /api/rewind/{year}/soundtrack`: музыка историй. Треки, которых ещё нет на сервере, ставятся на скачивание вне очереди — к своему слайду они успевают.</summary>
public sealed record RewindSoundtrack {
    /// <summary>По порядку слайдов.</summary>
    public Arr<RewindCue> Cues { get; init; } = [];
    public long Year { get; init; }
}

public sealed record RewindStreak {
    /// <summary>Дней подряд.</summary>
    public long Days { get; init; }
    public string From { get; init; } = "";
    public string To { get; init; } = "";
}

/// <summary>Стиль историй: `wave` — «Волна года», `spread` — «Разворот», `record` — «Пластинка».</summary>
[JsonConverter(typeof(Wire<RewindStyle>))]
public enum RewindStyle {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("wave")] Wave,
    [Word("spread")] Spread,
    [Word("record")] Record,
}

public sealed record RewindTrack {
    public long Minutes { get; init; }
    /// <summary>Прослушиваний (от 30 секунд или до конца).</summary>
    public long Plays { get; init; }
    public required Track Track { get; init; }
}

/// <summary>Трек года: самый слушаемый, с историей — когда впервые и в каком месяце его было больше всего.</summary>
public sealed record RewindTrackOfYear {
    /// <summary>Первое прослушивание в году.</summary>
    public string FirstPlayed { get; init; } = "";
    public long Minutes { get; init; }
    /// <summary>1..12</summary>
    public long PeakMonth { get; init; }
    public long Plays { get; init; }
    public required Track Track { get; init; }
}

public sealed record RewindYear {
    public long Minutes { get; init; }
    public long Year { get; init; }
}

/// <summary>`GET /api/rewind`: годы, за которые есть прослушивания (новые первыми), и текущий год слушателя.</summary>
public sealed record RewindYears {
    /// <summary>Год итогов: открытый событием, а у администратора при закрытом — текущий.</summary>
    public long Current { get; init; }
    /// <summary>Итоги открыты: карточки и истории видны. Закрытые видит только администратор (предпросмотр).</summary>
    public bool Open { get; init; }
    /// <summary>Когда итоги откроются сами (режим «Автоматически», пока закрыто) — для напоминания в приложении.</summary>
    public string? OpensAt { get; init; }
    /// <summary>Сезон итогов текущего года (с 1 декабря).</summary>
    public bool Season { get; init; }
    /// <summary>Итоги года `current` уже посмотрены: карточка «Твои итоги готовы» больше не нужна.</summary>
    public bool Seen { get; init; }
    /// <summary>Стиль историй этого слушателя.</summary>
    public RewindStyle Style { get; init; }
    public Arr<RewindYear> Years { get; init; } = [];
}

/// <summary>Роль в DalyWave. Роли совмещаются; человек без ролей видит экран «ждём доступа».</summary>
[JsonConverter(typeof(Wire<Role>))]
public enum Role {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("admin")] Admin,
    [Word("listener")] Listener,
}

/// <summary>Сохранить предпросмотр обычным плейлистом.</summary>
public sealed record SaveDescribed {
    public required DescribeBrief Brief { get; init; }
    public string? Description { get; init; }
    public string Title { get; init; } = "";
    public Arr<string> TrackIds { get; init; } = [];
    /// <summary>Раз в неделю менять прослушанное на новое в том же духе.</summary>
    public bool? Weekly { get; init; }
}

/// <summary>`POST /api/rewind/{year}/more`: сохранить показанное плейлистом.</summary>
public sealed record SaveRewindMore {
    /// <summary>Треки по порядку, до 100.</summary>
    public Arr<string> TrackIds { get; init; } = [];
}

public sealed record SavedAlbum {
    public required AlbumSummary Album { get; init; }
    public string SavedAt { get; init; } = "";
}

public sealed record SavedAlbumPage {
    public Arr<SavedAlbum> Items { get; init; } = [];
    public string? NextCursor { get; init; }
}

public sealed record SearchResults {
    public Arr<AlbumSummary> Albums { get; init; } = [];
    public Arr<ArtistSummary> Artists { get; init; } = [];
    public SearchScope Scope { get; init; }
    /// <summary>«Возможно, вы искали …»: нашлось только похожее (опечатка), уверенного совпадения нет.</summary>
    public string? Suggestion { get; init; }
    public SearchTop? Top { get; init; }
    public Arr<Track> Tracks { get; init; } = [];
}

[JsonConverter(typeof(Wire<SearchScope>))]
public enum SearchScope {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("catalog")] Catalog,
    [Word("library")] Library,
}

public sealed record SearchTop {
    public required string Id { get; init; }
    /// <summary>`artist` или `album` — из тех, что в ответе.</summary>
    public DeezerKind Kind { get; init; }
}

/// <summary>От чего радио.</summary>
[JsonConverter(typeof(Wire<SeedKind>))]
public enum SeedKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("track")] Track,
    [Word("artist")] Artist,
    [Word("album")] Album,
    [Word("playlist")] Playlist,
    [Word("text")] Text,
    [Word("year")] Year,
}

/// <summary>Что умеет этот сервер: интерфейс прячет выключенное. Отвечает без входа — экрану входа тоже нужно.</summary>
public sealed record ServerConfig {
    /// <summary>Всегда `dalywave`: по нему приложения узнают, что по адресу именно сервер DalyWave.</summary>
    public string App { get; init; } = "";
    /// <summary>Каталог Deezer: поиск по каталогу, чарты, новинки, похожие, страницы артистов целиком.</summary>
    public bool Deezer { get; init; }
    /// <summary>Загрузчик: скачивание записей, «Спорные», загрузчик на Mac, подписки с докачкой.</summary>
    public bool Downloader { get; init; }
    /// <summary>Своя музыка из папок на сервере подключена.</summary>
    public bool Library { get; init; }
    /// <summary>Название сервера (`DALYWAVE_SERVER_NAME`, по умолчанию «DalyWave»).</summary>
    public string Name { get; init; } = "";
    public StorageKind Storage { get; init; }
    public string Version { get; init; } = "";
}

/// <summary>Сообщение сервера.</summary>
[JsonConverter(typeof(Tagged<ServerEvent>)), Tag("type")]
public abstract record ServerEvent {
    /// <summary>Первое сообщение после подключения.</summary>
    [Case("hello")] public sealed record HelloCase(Hello Value) : ServerEvent;
    /// <summary>Ответ на `ping` клиента.</summary>
    [Case("pong")] public sealed record PongCase(Pong Value) : ServerEvent;
    /// <summary>Сменился шаг скачивания записи (и, возможно, состояние её аудио).</summary>
    [Case("acquisition.updated")] public sealed record AcquisitionUpdatedCase(AcquisitionUpdate Value) : ServerEvent;
    /// <summary>Задача очереди сменила состояние. Только администраторам.</summary>
    [Case("job.updated")] public sealed record JobUpdatedCase(JobUpdate Value) : ServerEvent;
    /// <summary>Медиатека изменилась (возможно, с другого устройства): пора запросить `/api/sync`.</summary>
    [Case("library.changed")] public sealed record LibraryChangedCase(LibraryChange Value) : ServerEvent;
    /// <summary>Часть событий потеряна: перечитать то, что на экране, и запросить `/api/sync`.</summary>
    [Case("resync")] public sealed record ResyncCase(Resync Value) : ServerEvent;
    /// <summary>Управление между устройствами: список устройств изменился.</summary>
    [Case("connect.devices")] public sealed record ConnectDevicesCase(ConnectDevices Value) : ServerEvent;
    /// <summary>Снимок состояния активного устройства.</summary>
    [Case("connect.state")] public sealed record ConnectStateCase(ConnectState Value) : ServerEvent;
    /// <summary>Активным стало другое устройство; при переносе — с состоянием, которое надо продолжить.</summary>
    [Case("connect.active")] public sealed record ConnectActiveCase(ConnectActive Value) : ServerEvent;
    /// <summary>Команда этому устройству от пульта.</summary>
    [Case("connect.command")] public sealed record ConnectCommandCase(ConnectCommand Value) : ServerEvent;
    /// <summary>Ответ устройства на команду этого пульта.</summary>
    [Case("connect.ack")] public sealed record ConnectAckCase(ConnectAck Value) : ServerEvent;
    /// <summary>Подхват на другом устройстве: музыка перешла сюда (или отсюда) или предложение «Продолжить здесь?».</summary>
    [Case("connect.handoff")] public sealed record ConnectHandoffCase(ConnectHandoff Value) : ServerEvent;
    /// <summary>Где заиграет музыка, выбранная на этом пульте (ответ на `connect.command` с `pick`).</summary>
    [Case("connect.placed")] public sealed record ConnectPlacedCase(ConnectPlaced Value) : ServerEvent;
    /// <summary>После двух одинаковых поправок сервер запомнил, где играть выбранное на устройстве.</summary>
    [Case("connect.learned")] public sealed record ConnectLearnedCase(ConnectLearned Value) : ServerEvent;
    /// <summary>«Слушать вместе»: участники, настройки или треки гостей изменились (хозяину и гостям).</summary>
    [Case("jam.changed")] public sealed record JamChangedCase(JamChanged Value) : ServerEvent;
    /// <summary>«Слушать вместе»: что играет у хозяина — только гостям.</summary>
    [Case("jam.now")] public sealed record JamNowCase(JamNowEvent Value) : ServerEvent;
    /// <summary>«Слушать вместе»: ❤ от участника (хозяину и гостям).</summary>
    [Case("jam.reaction")] public sealed record JamReactionCase(JamReaction Value) : ServerEvent;
    /// <summary>Новое уведомление (или собранное из нескольких событий): тост и центр уведомлений.</summary>
    [Case("notification.new")] public sealed record NotificationNewCase(AppNotification Value) : ServerEvent;
    /// <summary>Уведомления прочитаны (на этом или другом устройстве).</summary>
    [Case("notification.read")] public sealed record NotificationReadCase(NotificationsRead Value) : ServerEvent;
    /// <summary>Друзья или запросы в друзья изменились (и приватность — на других устройствах).</summary>
    [Case("friends.changed")] public sealed record FriendsChangedCase(FriendsChange Value) : ServerEvent;
    /// <summary>Друг начал слушать другое или перестал.</summary>
    [Case("friends.activity")] public sealed record FriendsActivityCase(FriendActivityEvent Value) : ServerEvent;
    /// <summary>Режим вечеринки включён, выключен или сменились его настройки.</summary>
    [Case("party.changed")] public sealed record PartyChangedCase(Party Value) : ServerEvent;
    /// <summary>У человека сменилось, что играет, или устройства на связи. Только администраторам.</summary>
    [Case("admin.presence")] public sealed record AdminPresenceCase(AdminPresence Value) : ServerEvent;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : ServerEvent;
}

/// <summary>Сет применён: новый порядок и прежний — для «Отменить».</summary>
public sealed record SetApplied {
    /// <summary>Порядок позиций до сборки: вернуть — `PUT /api/playlists/{id}/order`.</summary>
    public Arr<string> PreviousItemIds { get; init; } = [];
    public required SetPreview Set { get; init; }
}

/// <summary>«Собрать как сет»: как идёт энергия.</summary>
[JsonConverter(typeof(Wire<SetCurve>))]
public enum SetCurve {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("rise")] Rise,
    [Word("wave")] Wave,
    [Word("flat")] Flat,
}

public sealed record SetEntry {
    /// <summary>Энергия трека 0…1 — для линии энергии сета.</summary>
    public double? Energy { get; init; }
    public SetFit? Fit { get; init; }
    public string ItemId { get; init; } = "";
    /// <summary>Поставлен по анализу; `false` — анализа нет, трек в конце в прежнем порядке.</summary>
    public bool Placed { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Как трек переходит из предыдущего — мягкая подсказка в списке.</summary>
[JsonConverter(typeof(Wire<SetFit>))]
public enum SetFit {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("in_key")] InKey,
    [Word("smooth")] Smooth,
    [Word("lift")] Lift,
    [Word("calm")] Calm,
    [Word("switch")] Switch,
}

/// <summary>Настройки сборки сета.</summary>
public sealed record SetOptions {
    public SetCurve? Curve { get; init; }
    /// <summary>Позиция, с которой начать сет; без неё первый выбирается сам.</summary>
    public string? FirstItemId { get; init; }
    /// <summary>Не ставить подряд треки одного исполнителя.</summary>
    public bool? SpreadArtists { get; init; }
}

/// <summary>Порядок сета: новый порядок позиций и что изменится.</summary>
public sealed record SetPreview {
    /// <summary>Новый порядок отличается от нынешнего.</summary>
    public bool Changed { get; init; }
    public SetCurve Curve { get; init; }
    /// <summary>Все позиции плейлиста в новом порядке.</summary>
    public Arr<SetEntry> Entries { get; init; } = [];
    /// <summary>Плейлист собирается сам (микс): применить можно к своей копии.</summary>
    public bool ReadOnly { get; init; }
    public long SmoothAfter { get; init; }
    /// <summary>Переходов, которые сводятся плавно: сейчас и в новом порядке.</summary>
    public long SmoothBefore { get; init; }
    /// <summary>Треков без анализа (они в конце).</summary>
    public long Unplaced { get; init; }
}

/// <summary>Карточка для ссылки: то же видят превью в мессенджерах и статус в Discord.</summary>
public sealed record ShareCard {
    public required string Id { get; init; }
    /// <summary>Публичный адрес обложки (у Deezer), который открывается без входа; `null` — обложки нет.</summary>
    public string? Image { get; init; }
    public ShareKind Kind { get; init; }
    /// <summary>Трек — исполнители через запятую, альбом — главный исполнитель, плейлист — описание, артист — пусто.</summary>
    public string Subtitle { get; init; } = "";
    public string Title { get; init; } = "";
    /// <summary>Ссылка на страницу в DalyWave.</summary>
    public string Url { get; init; } = "";
}

/// <summary>Что открывает ссылка `https://wave.daly.rest/{kind}/{id}`.</summary>
[JsonConverter(typeof(Wire<ShareKind>))]
public enum ShareKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("track")] Track,
    [Word("album")] Album,
    [Word("artist")] Artist,
    [Word("playlist")] Playlist,
}

/// <summary>Общий список друзей у провайдера входа: один на все его приложения.</summary>
public sealed record SharedFriends {
    public OidcProvider? Provider { get; init; }
    public SharedState State { get; init; }
}

[JsonConverter(typeof(Wire<SharedState>))]
public enum SharedState {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("on")] On,
    [Word("login")] Login,
    [Word("down")] Down,
    [Word("off")] Off,
}

public sealed record Shelf {
    /// <summary>Постоянный id полки: `continue`, `daily-mixes`, `new-releases`, `discover-weekly`, `recent-likes`, `forgotten-favorites`, `top-artists`, `release-radar`, `recently-added`.</summary>
    public required string Id { get; init; }
    public Arr<ShelfItem> Items { get; init; } = [];
    public ShelfKind Kind { get; init; }
    /// <summary>Заголовок по-русски; английский интерфейс берёт свой по `id`.</summary>
    public string Title { get; init; } = "";
}

/// <summary>Элемент полки: поле `type` говорит, что внутри.</summary>
[JsonConverter(typeof(Tagged<ShelfItem>)), Tag("type")]
public abstract record ShelfItem {
    [Case("track")] public sealed record TrackCase(Track Value) : ShelfItem;
    [Case("album")] public sealed record AlbumCase(AlbumSummary Value) : ShelfItem;
    [Case("artist")] public sealed record ArtistCase(ArtistSummary Value) : ShelfItem;
    [Case("playlist")] public sealed record PlaylistCase(PlaylistSummary Value) : ShelfItem;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : ShelfItem;
}

[JsonConverter(typeof(Wire<ShelfKind>))]
public enum ShelfKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("continue")] Continue,
    [Word("new_releases")] NewReleases,
    [Word("recent_likes")] RecentLikes,
    [Word("top_artists")] TopArtists,
    [Word("daily_mixes")] DailyMixes,
    [Word("discover_weekly")] DiscoverWeekly,
    [Word("forgotten_favorites")] ForgottenFavorites,
    [Word("release_radar")] ReleaseRadar,
    [Word("recently_added")] RecentlyAdded,
}

/// <summary>Итог входа без провайдера: сессия сайта (`me`) или адрес возврата в приложение с кодом.</summary>
public sealed record SignInResult {
    public Me? Me { get; init; }
    /// <summary>Вход приложения: браузер переходит сюда, приложение меняет код на токен.</summary>
    public string? Redirect { get; init; }
}

/// <summary>Поиск словами по звучанию: «грустный инди под дождь».</summary>
public sealed record SoundSearch {
    /// <summary>Сколько треков в каждом списке: 1–50, по умолчанию 20.</summary>
    public long? Limit { get; init; }
    public string Text { get; init; } = "";
}

public sealed record SoundSearchResults {
    /// <summary>Ближайшее из индекса каталога: то, что ещё не слушал.</summary>
    public Arr<Track> Catalog { get; init; } = [];
    /// <summary>Ближайшее по звучанию из медиатеки: лайки, плейлисты, прослушанное, скачанное.</summary>
    public Arr<Track> Library { get; init; } = [];
    /// <summary>Запрос, как его понял сервис анализа (английский для CLAP).</summary>
    public string Query { get; init; } = "";
    /// <summary>Запрос переведён словарём.</summary>
    public bool Translated { get; init; }
    /// <summary>Незнакомые словарю слова: в поиск они не попали.</summary>
    public Arr<string> UnknownWords { get; init; } = [];
}

/// <summary>Где сервер хранит файлы.</summary>
[JsonConverter(typeof(Wire<StorageKind>))]
public enum StorageKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("s3")] S3,
    [Word("fs")] Fs,
    [Word("memory")] Memory,
}

/// <summary>Аудио ещё нет: скачивание стоит в очереди или идёт.</summary>
public sealed record StreamPending {
    /// <summary>Следить за ним — `GET /api/acquisitions/{id}` или событие `acquisition.updated`.</summary>
    public string AcquisitionId { get; init; } = "";
    /// <summary>Загрузчики на связи.</summary>
    public long DownloadersOnline { get; init; }
    /// <summary>Сколько скачиваний впереди; 0 — следующее или уже идёт.</summary>
    public long QueuePosition { get; init; }
}

/// <summary>Копию в нужном формате делают.</summary>
public sealed record StreamPreparing {
    /// <summary>Спросить снова не раньше, мс.</summary>
    public long RetryAfterMs { get; init; }
}

/// <summary>Какой файл записи отдать.</summary>
[JsonConverter(typeof(Wire<StreamQuality>))]
public enum StreamQuality {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("high")] High,
    [Word("normal")] Normal,
    [Word("saver")] Saver,
}

/// <summary>Аудио готово: ссылка на файл и всё, что нужно плееру без лишних запросов.</summary>
public sealed record StreamReady {
    public long? BitrateKbps { get; init; }
    public AudioCodec Codec { get; init; }
    public AudioContainer Container { get; init; }
    public long DurationMs { get; init; }
    /// <summary>Ссылка перестаёт работать в это время (через 6 часов): потом — запросить поток снова.</summary>
    public string ExpiresAt { get; init; } = "";
    public string FileId { get; init; } = "";
    public bool? Lossless { get; init; }
    /// <summary>Интегральная громкость (EBU R128) — для выравнивания.</summary>
    public double? LoudnessLufs { get; init; }
    /// <summary>Для `&lt;audio&gt;` и `MediaSource`: `audio/mp4; codecs="opus"`.</summary>
    public string MimeType { get; init; } = "";
    /// <summary>Какое качество отдано: при `saver` до готовности копии — `normal`.</summary>
    public StreamQuality? Quality { get; init; }
    public double? TruePeakDb { get; init; }
    /// <summary>Подписанная ссылка на файл в хранилище.</summary>
    public string Url { get; init; } = "";
    /// <summary>Огибающая для полосы прокрутки: 512 точек, 0..1000.</summary>
    public Arr<long>? Waveform { get; init; }
}

/// <summary>«Умное перемешивание»: похожее на весь список (альбом, плейлист), чтобы подмешать в очередь.</summary>
public sealed record SuggestRequest {
    /// <summary>Что ещё не предлагать: уже подмешанное и убранное из очереди, до 500.</summary>
    public Arr<string>? Exclude { get; init; }
    /// <summary>1–50, по умолчанию 20.</summary>
    public long? Limit { get; init; }
    /// <summary>Треки списка, до 500: по их звучанию ищется похожее, сами они не предлагаются.</summary>
    public Arr<string> TrackIds { get; init; } = [];
}

public sealed record SyncAlbum {
    public string ArtistId { get; init; } = "";
    public long? DeezerId { get; init; }
    public long? DurationMs { get; init; }
    public bool Explicit { get; init; }
    public Arr<string> Genres { get; init; } = [];
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public string? Label { get; init; }
    public Arr<string>? Palette { get; init; }
    public RecordType RecordType { get; init; }
    public string? ReleaseDate { get; init; }
    public long Rev { get; init; }
    public string Title { get; init; } = "";
    public long? TracksCount { get; init; }
}

public sealed record SyncArtist {
    public long? DeezerId { get; init; }
    public required string Id { get; init; }
    public ImageSet? Image { get; init; }
    public string Name { get; init; } = "";
    public long Rev { get; init; }
}

public sealed record SyncBlockedItem {
    public string CreatedAt { get; init; } = "";
    public BlockedKind Kind { get; init; }
    public string RefId { get; init; } = "";
    public long Rev { get; init; }
}

public sealed record SyncDeviceDownload {
    public string DeviceId { get; init; } = "";
    public required string Id { get; init; }
    /// <summary>`track`, `album`, `playlist`, `artist` или `liked`.</summary>
    public string Kind { get; init; } = "";
    public string? RefId { get; init; }
    public long Rev { get; init; }
}

/// <summary>Трек набора волны этого устройства: любимое (`favorite`) или новое (`fresh`).</summary>
public sealed record SyncDeviceSetItem {
    public string DeviceId { get; init; } = "";
    public string Kind { get; init; } = "";
    public long Rev { get; init; }
    public double Score { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Таблица локальной базы.</summary>
[JsonConverter(typeof(Wire<SyncEntity>))]
public enum SyncEntity {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("artists")] Artists,
    [Word("albums")] Albums,
    [Word("tracks")] Tracks,
    [Word("recordings")] Recordings,
    [Word("likedTracks")] LikedTracks,
    [Word("savedAlbums")] SavedAlbums,
    [Word("followedArtists")] FollowedArtists,
    [Word("blockedItems")] BlockedItems,
    [Word("playlists")] Playlists,
    [Word("playlistItems")] PlaylistItems,
    [Word("deviceDownloads")] DeviceDownloads,
    [Word("deviceSets")] DeviceSets,
    [Word("trackFeatures")] TrackFeatures,
    [Word("wavePresets")] WavePresets,
    [Word("playlistFolders")] PlaylistFolders,
    [Word("settings")] Settings,
}

public sealed record SyncFollowedArtist {
    public string ArtistId { get; init; } = "";
    public string FollowedAt { get; init; } = "";
    public bool Notify { get; init; }
    public required DownloadPolicy Policy { get; init; }
    public long Rev { get; init; }
}

public sealed record SyncLikedTrack {
    public string LikedAt { get; init; } = "";
    public long Rev { get; init; }
    public string TrackId { get; init; } = "";
}

public sealed record SyncPage {
    public Arr<SyncAlbum> Albums { get; init; } = [];
    public Arr<SyncArtist> Artists { get; init; } = [];
    public Arr<SyncBlockedItem> BlockedItems { get; init; } = [];
    /// <summary>Передать в `since` в следующий раз.</summary>
    public string Cursor { get; init; } = "";
    public Arr<SyncDeviceDownload> DeviceDownloads { get; init; } = [];
    /// <summary>Только этого устройства (вход токеном приложения).</summary>
    public Arr<SyncDeviceSetItem>? DeviceSets { get; init; }
    public Arr<SyncFollowedArtist> FollowedArtists { get; init; } = [];
    /// <summary>Есть ещё изменения: запросить следующую страницу сразу.</summary>
    public bool HasMore { get; init; }
    public Arr<SyncLikedTrack> LikedTracks { get; init; } = [];
    public Arr<SyncPlaylistFolder>? PlaylistFolders { get; init; }
    public Arr<SyncPlaylistItem> PlaylistItems { get; init; } = [];
    public Arr<SyncPlaylist> Playlists { get; init; } = [];
    public Arr<SyncRecording> Recordings { get; init; } = [];
    public Arr<SyncSavedAlbum> SavedAlbums { get; init; } = [];
    public SyncSettings? Settings { get; init; }
    public Arr<SyncTombstone> Tombstones { get; init; } = [];
    public Arr<SyncTrackFeatures>? TrackFeatures { get; init; }
    public Arr<SyncTrack> Tracks { get; init; } = [];
    public Arr<SyncWavePreset>? WavePresets { get; init; }
}

public sealed record SyncPlaylist {
    /// <summary>Совместный плейлист.</summary>
    public bool? Collaborative { get; init; }
    public string CreatedAt { get; init; } = "";
    public string Description { get; init; } = "";
    public string? FolderId { get; init; }
    public bool? FriendsCanSee { get; init; }
    public required string Id { get; init; }
    public PlaylistKind Kind { get; init; }
    /// <summary>Участники совместного (без владельца): имена и аватары для «кто добавил».</summary>
    public Arr<PersonRef>? Members { get; init; }
    public PersonRef? Owner { get; init; }
    public bool Pinned { get; init; }
    public double? Position { get; init; }
    public long Rev { get; init; }
    public string Title { get; init; } = "";
    public string UpdatedAt { get; init; } = "";
}

/// <summary>Папка плейлистов.</summary>
public sealed record SyncPlaylistFolder {
    public bool Collapsed { get; init; }
    public string CreatedAt { get; init; } = "";
    public required string Id { get; init; }
    public double Position { get; init; }
    public long Rev { get; init; }
    public string Title { get; init; } = "";
    public string UpdatedAt { get; init; } = "";
}

public sealed record SyncPlaylistItem {
    public string AddedAt { get; init; } = "";
    /// <summary>Кто добавил (в совместном плейлисте).</summary>
    public string? AddedBy { get; init; }
    public required string Id { get; init; }
    public string PlaylistId { get; init; } = "";
    public double Position { get; init; }
    public long Rev { get; init; }
    public string TrackId { get; init; } = "";
}

public sealed record SyncRecording {
    public AudioStatus AudioStatus { get; init; }
    public long DurationMs { get; init; }
    public required string Id { get; init; }
    public string? Isrc { get; init; }
    public string? PrimaryFileId { get; init; }
    public long Rev { get; init; }
}

public sealed record SyncSavedAlbum {
    public string AlbumId { get; init; } = "";
    public long Rev { get; init; }
    public string SavedAt { get; init; } = "";
}

/// <summary>Настройки в синхронизации приложений: одна строка, `rev` — как у строк медиатеки.</summary>
public sealed record SyncSettings {
    /// <summary>Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`).</summary>
    public HandoffMode? Handoff { get; init; }
    /// <summary>«Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым; если в каталоге есть чистая версия, играет она.</summary>
    public bool HideExplicit { get; init; }
    public PlaylistSort PlaylistSort { get; init; }
    public CellularQuality QualityCellular { get; init; }
    public DownloadQuality QualityDownload { get; init; }
    public WifiQuality QualityWifi { get; init; }
    /// <summary>«Сообщить о проблеме» уходит и разработчикам, а не только администратору.</summary>
    public bool? ShareProblems { get; init; }
    /// <summary>`null` — ни разу не меняли (всё по умолчанию).</summary>
    public string? UpdatedAt { get; init; }
    public long Rev { get; init; }
}

/// <summary>Удаление строки. `key` — ключ строки в camelCase, например `{ "trackId": … }` у `likedTracks`.</summary>
public sealed record SyncTombstone {
    public string DeletedAt { get; init; } = "";
    public SyncEntity Entity { get; init; }
    public JsonNode? Key { get; init; }
    public long Rev { get; init; }
}

public sealed record SyncTrack {
    public string? AlbumId { get; init; }
    /// <summary>По порядку: основные, затем приглашённые.</summary>
    public Arr<SyncTrackArtist> Artists { get; init; } = [];
    public long? DeezerId { get; init; }
    public long DiscNumber { get; init; }
    public long DurationMs { get; init; }
    public bool Explicit { get; init; }
    public required string Id { get; init; }
    public string? Isrc { get; init; }
    public string? RecordingId { get; init; }
    public long Rev { get; init; }
    public string Title { get; init; } = "";
    public long? TrackPosition { get; init; }
    public string Version { get; init; } = "";
}

public sealed record SyncTrackArtist {
    public string ArtistId { get; init; } = "";
    public ArtistRole Role { get; init; }
}

/// <summary>Признаки звучания записи из анализа: по ним волна подбирает треки без сети.</summary>
public sealed record SyncTrackFeatures {
    public double? Approachability { get; init; }
    public double? Bpm { get; init; }
    public double? Danceability { get; init; }
    public double? Energy { get; init; }
    public string? KeyCamelot { get; init; }
    public string? Language { get; init; }
    public double? Party { get; init; }
    public string RecordingId { get; init; } = "";
    public double? Relaxed { get; init; }
    public long Rev { get; init; }
    public double? Valence { get; init; }
    public double? Voice { get; init; }
}

/// <summary>Сохранённое сочетание настроек волны.</summary>
public sealed record SyncWavePreset {
    public string CreatedAt { get; init; } = "";
    public string Icon { get; init; } = "";
    public required string Id { get; init; }
    public string Name { get; init; } = "";
    public double Position { get; init; }
    public long Rev { get; init; }
    public required WaveSettings Settings { get; init; }
}

/// <summary>«Меньше такого»: приглушённое направление звучания. Переживает ночной пересчёт граней.</summary>
public sealed record TasteDamper {
    public string CreatedAt { get; init; } = "";
    /// <summary>До трёх треков, по которым понятно, о чём речь.</summary>
    public Arr<Track> Examples { get; init; } = [];
    public required string Id { get; init; }
    public string Label { get; init; } = "";
    /// <summary>Сила, 0..1: первое нажатие — 0,5, каждое следующее — сильнее, до 1.</summary>
    public double Strength { get; init; }
    public string UpdatedAt { get; init; } = "";
}

/// <summary>Грань вкуса глазами слушателя.</summary>
public sealed record TasteFacet {
    /// <summary>Главные артисты грани (до трёх).</summary>
    public Arr<ArtistSummary> Artists { get; init; } = [];
    /// <summary>Насколько грань приглушена «меньше такого», 0..1.</summary>
    public double Damped { get; init; }
    /// <summary>«Меньше такого», которое её приглушает: отмена — `DELETE /api/taste/dampers/{id}`.</summary>
    public string? DamperId { get; init; }
    /// <summary>Треки-примеры (до шести), самые характерные первыми.</summary>
    public Arr<Track> Examples { get; init; } = [];
    public required string Id { get; init; }
    /// <summary>«Трэп · Lowborn, Mzlff»</summary>
    public string Label { get; init; } = "";
    /// <summary>Когда эту грань слушают заметно чаще остальных: `morning`, `day`, `evening`, `night`.</summary>
    public string? Peak { get; init; }
    /// <summary>Доля во вкусе, 0..1, с учётом «меньше такого»; сумма по граням — 1.</summary>
    public double Share { get; init; }
    public long Tracks { get; init; }
    public string UpdatedAt { get; init; } = "";
}

/// <summary>Из чего волна знает вкус.</summary>
public sealed record TasteKnowledge {
    /// <summary>Из лайкнутого и дослушанного разобрано по звучанию.</summary>
    public long Analyzed { get; init; }
    public long Blocked { get; init; }
    public long Dislikes { get; init; }
    public long Likes { get; init; }
    /// <summary>Треков, которые слушатель дослушивал.</summary>
    public long Listened { get; init; }
    /// <summary>Реакций в волне (лайк, пропуск, «не сейчас»…) за 30 дней.</summary>
    public long Reactions { get; init; }
    /// <summary>Последний сброс вкуса: прослушивания до него грани не строят.</summary>
    public string? ResetAt { get; init; }
    /// <summary>Когда грани собирались в последний раз.</summary>
    public string? UpdatedAt { get; init; }
}

/// <summary>Совпадение вкусов. Честная метрика из двух частей (каждая 0…1): - `artists` — пересечение долей прослушиваний по артистам за полгода: сумма по общим артистам меньшей из двух долей (1 — слушаете одних и тех же в тех же пропорциях); - `sound` — насколько близки грани вкуса по звучанию (взвешенная лучшая пара граней, косинус приведён к шкале, где «случайные треки» — около нуля).  `percent` — среднее двух частей (или одна, если второй нет).</summary>
public sealed record TasteMatch {
    public double? Artists { get; init; }
    public long Percent { get; init; }
    public double? Sound { get; init; }
}

/// <summary>`GET /api/taste`.</summary>
public sealed record TasteOverview {
    public Arr<TasteDamper> Dampers { get; init; } = [];
    public Arr<TasteFacet> Facets { get; init; } = [];
    public required TasteKnowledge Knows { get; init; }
    public required ListeningStats Stats { get; init; }
}

/// <summary>`POST /api/taste/reset`: подтверждение обязательно — сброс не отменить.</summary>
public sealed record TasteReset {
    public bool Confirm { get; init; }
}

public sealed record TopArtist {
    public required ArtistSummary Artist { get; init; }
    public long Minutes { get; init; }
    public long Plays { get; init; }
}

public sealed record TopGenre {
    /// <summary>Жанр Deezer как есть («Rap/Hip Hop») — английский интерфейс показывает его.</summary>
    public required string Id { get; init; }
    /// <summary>По-русски («Рэп и хип-хоп»).</summary>
    public string Name { get; init; } = "";
    /// <summary>Доля времени прослушивания, 0..1.</summary>
    public double Share { get; init; }
}

/// <summary>Трек каталога — позиция в альбоме. Одна запись (ISRC) может быть у нескольких треков.</summary>
public sealed record Track {
    public AlbumRef? Album { get; init; }
    /// <summary>Сначала основные артисты, затем приглашённые.</summary>
    public Arr<TrackArtist> Artists { get; init; } = [];
    public AudioStatus AudioStatus { get; init; }
    /// <summary>У explicit-трека — чистая версия той же песни в каталоге: её играет фильтр «Без нецензурного».</summary>
    public string? CleanId { get; init; }
    public long? DeezerId { get; init; }
    public long DiscNumber { get; init; }
    public long DurationMs { get; init; }
    public bool Explicit { get; init; }
    public required string Id { get; init; }
    public string? Isrc { get; init; }
    public bool Liked { get; init; }
    /// <summary>`null`, пока ISRC трека неизвестен.</summary>
    public string? RecordingId { get; init; }
    public string Title { get; init; } = "";
    public long? TrackPosition { get; init; }
    /// <summary>Версия из названия у Deezer: «Slowed», «Remastered 2011». Пустая строка, если её нет.</summary>
    public string Version { get; init; } = "";
}

/// <summary>Ответ `GET /api/tracks/{id}/analysis`. Списки — пустые, а не `null`, если данных нет.</summary>
public sealed record TrackAnalysis {
    public Arr<long> BeatsMs { get; init; } = [];
    public double? Bpm { get; init; }
    /// <summary>Уверенность модели в сетке долей, 0…1.</summary>
    public double? BpmConfidence { get; init; }
    public AnalysisCues? Cues { get; init; }
    public Arr<long> DownbeatsMs { get; init; } = [];
    public long? DurationMs { get; init; }
    public double? Energy { get; init; }
    /// <summary>Энергия по секундам, 0…1000.</summary>
    public Arr<long> EnergyCurve { get; init; } = [];
    /// <summary>Файл, к которому привязана сетка: не совпал с `fileId` потока — сетка от другого файла.</summary>
    public string? FileId { get; init; }
    public long? IntroEndMs { get; init; }
    /// <summary>8A, 11B …</summary>
    public string? KeyCamelot { get; init; }
    public double? KeyConfidence { get; init; }
    /// <summary>Начала фраз по 16 тактов (подмножество `phrasesMs`).</summary>
    public Arr<long> MajorPhrasesMs { get; init; } = [];
    public long? OutroStartMs { get; init; }
    /// <summary>Начала фраз по 8 тактов.</summary>
    public Arr<long> PhrasesMs { get; init; } = [];
    public string TrackId { get; init; } = "";
    /// <summary>Участки с вокалом: `[начало, конец]` в мс.</summary>
    public Arr<Arr<long>> VocalSegments { get; init; } = [];
}

public sealed record TrackArtist {
    public required string Id { get; init; }
    public string Name { get; init; } = "";
    public ArtistRole Role { get; init; }
}

/// <summary>Клип трека для ленты открытий.</summary>
public sealed record TrackClip {
    /// <summary>Длина отрывка, мс.</summary>
    public long? DurationMs { get; init; }
    public AlbumMotion? Motion { get; init; }
    public VideoState State { get; init; }
    public ClipSync? Sync { get; init; }
    public string TrackId { get; init; } = "";
    /// <summary>MP4 (H.264, 480p, без звука), подписанная ссылка на несколько часов.</summary>
    public string? Url { get; init; }
}

/// <summary>Ответ `GET /api/tracks/{id}/credits`.</summary>
public sealed record TrackCredits {
    public string? Label { get; init; }
    /// <summary>Продюсеры и звукорежиссёры.</summary>
    public Arr<CreditPerson> Production { get; init; } = [];
    /// <summary>Страницы людей ещё ищутся: через несколько секунд у части имён появятся ссылки.</summary>
    public bool Resolving { get; init; }
    public string TrackId { get; init; } = "";
    /// <summary>Авторы музыки и слов.</summary>
    public Arr<CreditPerson> Writing { get; init; } = [];
    public long? Year { get; init; }
}

/// <summary>Ответ `GET /api/tracks/{id}/hook`: что играть ~15 секунд перед включением, не трогая очередь.</summary>
public sealed record TrackHook {
    public HookFrom From { get; init; }
    /// <summary>Сколько звучит отрывок, мс.</summary>
    public long LengthMs { get; init; }
    /// <summary>Звука на сервере нет — подписанная ссылка на MP3-превью Deezer (живёт недолго, не хранить). `null` вместе с `ready: false` — послушать нечего.</summary>
    public string? PreviewUrl { get; init; }
    /// <summary>Звук трека на сервере: отрывок — из него, с `startMs` (ссылку плеер берёт как обычно).</summary>
    public bool Ready { get; init; }
    /// <summary>Начало отрывка от начала звука, мс. У превью — 0: Deezer сам режет его с припева.</summary>
    public long StartMs { get; init; }
    public string TrackId { get; init; } = "";
}

public sealed record TrackList {
    public Arr<Track> Items { get; init; } = [];
}

public sealed record TrackLookup {
    /// <summary>До 500 id; неизвестные пропускаются.</summary>
    public Arr<string> Ids { get; init; } = [];
}

/// <summary>Ответ `GET /api/tracks/{id}/lyrics`.</summary>
public sealed record TrackLyrics {
    public LyricsKind Kind { get; init; }
    /// <summary>Строки по возрастанию времени — только у `synced`, иначе пусто.</summary>
    public Arr<LyricsLine> Lines { get; init; } = [];
    /// <summary>Текст целиком — у `plain` (и у `synced`, если источник его дал).</summary>
    public string? Plain { get; init; }
    /// <summary>Откуда текст: `lrclib`.</summary>
    public string? Source { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Ответ `GET /api/tracks/{id}/stream`; поле `status` говорит, какой.</summary>
[JsonConverter(typeof(Tagged<TrackStream>)), Tag("status")]
public abstract record TrackStream {
    /// <summary>200: можно играть.</summary>
    [Case("ready")] public sealed record ReadyCase(StreamReady Value) : TrackStream;
    /// <summary>202: скачивается или скоро начнётся.</summary>
    [Case("acquiring")] public sealed record AcquiringCase(StreamPending Value) : TrackStream;
    /// <summary>202: в очереди, но качать некому — загрузчик на Mac не на связи, серверный fetcher выключен.</summary>
    [Case("waiting_for_downloader")] public sealed record WaitingForDownloaderCase(StreamPending Value) : TrackStream;
    /// <summary>202: файл есть, но в нужном формате его ещё делают (`aac=true`) — спросить снова через пару секунд.</summary>
    [Case("preparing")] public sealed record PreparingCase(StreamPreparing Value) : TrackStream;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : TrackStream;
}

/// <summary>Одна версия песни: по одной на вид.</summary>
public sealed record TrackVersion {
    public VersionKind Kind { get; init; }
    public required Track Track { get; init; }
}

/// <summary>Версии песни трека. В `items` — и сам трек; версий нет — в `items` только он.</summary>
public sealed record TrackVersions {
    /// <summary>По порядку: оригинал, slowed, super slowed, sped up.</summary>
    public Arr<TrackVersion> Items { get; init; } = [];
    /// <summary>Вид этого трека.</summary>
    public VersionKind Kind { get; init; }
    public VersionKind? Preferred { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Задание компьютеру: набор и описание обучения (`dalywave-taste`, `wire::Package`). Отложенной части в наборе нет — её проверяет сервер.</summary>
public sealed record TrainClaim {
    public JsonNode? Package { get; init; }
    public long Rows { get; init; }
    /// <summary>`global` или `personal`.</summary>
    public TrainScope Scope { get; init; }
    public string TaskId { get; init; } = "";
}

public sealed record TrainClaimBody {
    public TrainScope? Scope { get; init; }
}

/// <summary>Обучение на компьютере не удалось.</summary>
public sealed record TrainFailure {
    public string Message { get; init; } = "";
}

/// <summary>Что сервер решил о присланных весах.</summary>
public sealed record TrainOutcome {
    /// <summary>Собирает ли поток теперь эта версия.</summary>
    public bool Active { get; init; }
    public string Note { get; init; } = "";
    public string Version { get; init; } = "";
}

/// <summary>Чью сеть учить на этом компьютере.</summary>
[JsonConverter(typeof(Wire<TrainScope>))]
public enum TrainScope {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("auto")] Auto,
    [Word("global")] Global,
    [Word("personal")] Personal,
}

/// <summary>Веса и как шло обучение (`dalywave-taste`: `wire::WireParams`, `TrainReport`).</summary>
public sealed record TrainSubmit {
    public JsonNode? Params { get; init; }
    public JsonNode? Report { get; init; }
}

/// <summary>Режим переходов между треками.</summary>
[JsonConverter(typeof(Wire<TransitionMode>))]
public enum TransitionMode {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("gapless")] Gapless,
    [Word("smooth")] Smooth,
    [Word("smart")] Smart,
    [Word("dj")] Dj,
}

/// <summary>`POST /api/auth/tv/approve`.</summary>
public sealed record TvApprove {
    /// <summary>Код с экрана; регистр, пробелы и дефис не важны.</summary>
    public string UserCode { get; init; } = "";
}

/// <summary>Код для экрана телевизора.</summary>
public sealed record TvCode {
    /// <summary>Секрет телевизора для `POST /api/auth/tv/token`; на экран не выводится.</summary>
    public string DeviceCode { get; init; } = "";
    public string ExpiresAt { get; init; } = "";
    /// <summary>Не спрашивать чаще, секунд.</summary>
    public long IntervalSecs { get; init; }
    /// <summary>Короткий код для экрана, например `KQ7M-4TXP`.</summary>
    public string UserCode { get; init; } = "";
    /// <summary>Куда идти подтверждать: `https://wave.daly.rest/tv`.</summary>
    public string VerificationUrl { get; init; } = "";
    /// <summary>То же с кодом — для QR.</summary>
    public string VerificationUrlComplete { get; init; } = "";
}

/// <summary>`POST /api/auth/tv/code`: телевизор просит код.</summary>
public sealed record TvCodeRequest {
    /// <summary>Имя для «Доступа»; по умолчанию «Apple TV» или «Телевизор».</summary>
    public string? DeviceName { get; init; }
    /// <summary>`tvos` — приложение Apple TV (получит токен `dwd_…`), `web` — браузер телевизора (получит cookie).</summary>
    public Platform Platform { get; init; }
}

/// <summary>`GET /api/auth/tv/{code}`: что подтверждает человек.</summary>
public sealed record TvLogin {
    public string DeviceName { get; init; } = "";
    public string ExpiresAt { get; init; } = "";
    public Platform Platform { get; init; }
    public string UserCode { get; init; } = "";
}

/// <summary>Браузер телевизора вошёл: cookie `dw_session` уже стоит.</summary>
public sealed record TvSignedIn {
    public required User User { get; init; }
}

/// <summary>Ответ `POST /api/auth/tv/token`; поле `status` говорит, какой.</summary>
[JsonConverter(typeof(Tagged<TvToken>)), Tag("status")]
public abstract record TvToken {
    /// <summary>Ещё не подтвердили: спросить через `intervalSecs`.</summary>
    [Case("pending")]
    public sealed record PendingCase : TvToken {
    }
    /// <summary>Приложение Apple TV: токен устройства (показывается один раз).</summary>
    [Case("ready")] public sealed record ReadyCase(AppToken Value) : TvToken;
    /// <summary>Браузер телевизора: сессия сайта в cookie.</summary>
    [Case("signed_in")] public sealed record SignedInCase(TvSignedIn Value) : TvToken;
    /// <summary>Вариант, которого это приложение ещё не знает</summary>
    public sealed record UnknownCase : TvToken;
}

/// <summary>`POST /api/auth/tv/token`.</summary>
public sealed record TvTokenRequest {
    public string? AppVersion { get; init; }
    public string DeviceCode { get; init; } = "";
}

/// <summary>«Скоро выйдет»: сохранённое заранее и анонсы артистов из подписок, ближайшие первыми.</summary>
public sealed record UpcomingList {
    public Arr<UpcomingRelease> Items { get; init; } = [];
}

/// <summary>Анонсированный релиз: дата выхода ещё не наступила (по часовому поясу слушателя).</summary>
public sealed record UpcomingRelease {
    /// <summary>Дата выхода — `album.releaseDate`.</summary>
    public required AlbumSummary Album { get; init; }
    /// <summary>Артист релиза — в подписках.</summary>
    public bool Followed { get; init; }
    /// <summary>Сохранён заранее: в день выхода сервер положит его в медиатеку и пришлёт уведомление.</summary>
    public bool Presaved { get; init; }
}

/// <summary>Человек в DalyWave.</summary>
public sealed record User {
    public string? AvatarUrl { get; init; }
    public string? Email { get; init; }
    public required string Id { get; init; }
    public string Name { get; init; } = "";
}

public sealed record UserSettings {
    /// <summary>Подхват музыки на другом устройстве (`connect.signal` → `connect.handoff`).</summary>
    public HandoffMode? Handoff { get; init; }
    /// <summary>«Без нецензурного»: explicit-треки не играют в волне, миксах и автопродолжении, в списках — серым; если в каталоге есть чистая версия, играет она.</summary>
    public bool HideExplicit { get; init; }
    public PlaylistSort PlaylistSort { get; init; }
    public CellularQuality QualityCellular { get; init; }
    public DownloadQuality QualityDownload { get; init; }
    public WifiQuality QualityWifi { get; init; }
    /// <summary>«Сообщить о проблеме» уходит и разработчикам, а не только администратору.</summary>
    public bool? ShareProblems { get; init; }
    /// <summary>`null` — ни разу не меняли (всё по умолчанию).</summary>
    public string? UpdatedAt { get; init; }
}

/// <summary>Изменить часть настроек; не названные поля остаются как были.</summary>
public sealed record UserSettingsPatch {
    public HandoffMode? Handoff { get; init; }
    public bool? HideExplicit { get; init; }
    public PlaylistSort? PlaylistSort { get; init; }
    public CellularQuality? QualityCellular { get; init; }
    public DownloadQuality? QualityDownload { get; init; }
    public WifiQuality? QualityWifi { get; init; }
    public bool? ShareProblems { get; init; }
}

/// <summary>Исполнитель, у которого человек выбрал не оригинал.</summary>
public sealed record VersionChoice {
    public string ArtistId { get; init; } = "";
    public VersionKind Kind { get; init; }
}

/// <summary>Выбор версии: в следующий раз у этого исполнителя играет та же.</summary>
public sealed record VersionChoiceBody {
    public VersionKind Kind { get; init; }
}

public sealed record VersionChoices {
    public Arr<VersionChoice> Items { get; init; } = [];
}

/// <summary>Вид версии по названию релиза: «(Slowed + Reverb)» — slowed, «(Ultra Slowed)» — super slowed, «(Nightcore)» — sped up. Ремиксы, 8D и концертные записи версиями не считаются.</summary>
[JsonConverter(typeof(Wire<VersionKind>))]
public enum VersionKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("original")] Original,
    [Word("slowed")] Slowed,
    [Word("super_slowed")] SuperSlowed,
    [Word("sped_up")] SpedUp,
}

/// <summary>Есть ли видео.</summary>
[JsonConverter(typeof(Wire<VideoState>))]
public enum VideoState {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("ready")] Ready,
    [Word("pending")] Pending,
    [Word("none")] None,
}

/// <summary>Занятие: задаёт границы энергии и темпа и ход сессии («Засыпаю» снижает энергию, «Просыпаюсь» — поднимает).</summary>
[JsonConverter(typeof(Wire<WaveActivity>))]
public enum WaveActivity {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("any")] Any,
    [Word("wake")] Wake,
    [Word("road")] Road,
    [Word("work")] Work,
    [Word("sport")] Sport,
    [Word("rest")] Rest,
    [Word("sleep")] Sleep,
    [Word("party")] Party,
}

/// <summary>Характер: сколько знакомого и нового, популярное или редкое.</summary>
[JsonConverter(typeof(Wire<WaveCharacter>))]
public enum WaveCharacter {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("fav")] Fav,
    [Word("mix")] Mix,
    [Word("new")] New,
    [Word("pop")] Pop,
    [Word("rare")] Rare,
}

/// <summary>«Как подобран»: всё для карты вкуса у трека, который подобрала волна.</summary>
public sealed record WaveExplain {
    /// <summary>Варианты подбора с координатами; следа нет (старый показ) — пусто.</summary>
    public Arr<ExplainCandidate> Candidates { get; init; } = [];
    /// <summary>Сколько вариантов рассматривал подбор (с отсеянными); следа нет — `null`.</summary>
    public long? Considered { get; init; }
    /// <summary>Остальной каталог вокруг — «пыль» карты: x0, y0, x1, y1, …</summary>
    public Arr<double> Dust { get; init; } = [];
    /// <summary>Грань, из которой пришёл трек (номер в `facets`).</summary>
    public long? Facet { get; init; }
    public Arr<ExplainFacet> Facets { get; init; } = [];
    /// <summary>Причины коротко — для чипов: главное первым.</summary>
    public Arr<WhyLine> Reasons { get; init; } = [];
    public Arr<ExplainRival> Rivals { get; init; } = [];
    /// <summary>Последние треки сессии до этого, по порядку.</summary>
    public Arr<ExplainStep> Session { get; init; } = [];
    public required Track Track { get; init; }
    public double X { get; init; }
    public double Y { get; init; }
}

public sealed record WaveFeedback {
    public WaveFeedbackKind Kind { get; init; }
    /// <summary>Где был трек в момент реакции: ранний пропуск весит больше позднего.</summary>
    public long? PositionMs { get; init; }
    public string TrackId { get; init; } = "";
}

/// <summary>Реакция на трек волны.</summary>
[JsonConverter(typeof(Wire<WaveFeedbackKind>))]
public enum WaveFeedbackKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("like")] Like,
    [Word("dislike")] Dislike,
    [Word("skip")] Skip,
    [Word("not_now")] NotNow,
    [Word("more_like_this")] MoreLikeThis,
    [Word("completed")] Completed,
}

/// <summary>Трек выдачи: почему он здесь и данные для стыков (темп, тональность по Камелоту, энергия).</summary>
public sealed record WaveItem {
    public double? Bpm { get; init; }
    /// <summary>0..1.</summary>
    public double? Energy { get; init; }
    /// <summary>8A, 11B …</summary>
    public string? KeyCamelot { get; init; }
    public required Reason Reason { get; init; }
    public required Track Track { get; init; }
}

public sealed record WaveItems {
    public Arr<WaveItem> Items { get; init; } = [];
}

[JsonConverter(typeof(Wire<WaveLanguage>))]
public enum WaveLanguage {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("any")] Any,
    [Word("ru")] Ru,
    [Word("foreign")] Foreign,
    [Word("none")] None,
}

[JsonConverter(typeof(Wire<WaveMood>))]
public enum WaveMood {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("any")] Any,
    [Word("energetic")] Energetic,
    [Word("happy")] Happy,
    [Word("calm")] Calm,
    [Word("sad")] Sad,
}

/// <summary>Готова ли волна к запуску.</summary>
[JsonConverter(typeof(Wire<WavePrepState>))]
public enum WavePrepState {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("preparing")] Preparing,
    [Word("ready")] Ready,
}

/// <summary>Сохранённое сочетание настроек волны: запускает волну в одно нажатие.</summary>
public sealed record WavePreset {
    public string CreatedAt { get; init; } = "";
    /// <summary>Имя иконки Phosphor без префикса: `laptop`, `moon-stars`.</summary>
    public string Icon { get; init; } = "";
    public required string Id { get; init; }
    public string Name { get; init; } = "";
    /// <summary>Порядок карточек — по возрастанию.</summary>
    public double Position { get; init; }
    /// <summary>Без затравки: радио не сохраняется.</summary>
    public required WaveSettings Settings { get; init; }
}

/// <summary>Сочетания по порядку карточек.</summary>
public sealed record WavePresetList {
    public Arr<WavePreset> Items { get; init; } = [];
}

/// <summary>Новый порядок: названные сочетания — первыми в этом порядке, остальные — после, как были.</summary>
public sealed record WavePresetOrder {
    public Arr<string> Ids { get; init; } = [];
}

/// <summary>Правка сочетания: переданные поля меняются.</summary>
public sealed record WavePresetPatch {
    public string? Icon { get; init; }
    public string? Name { get; init; }
    public WaveSettings? Settings { get; init; }
}

/// <summary>Затравка: `id` — для трека, артиста, альбома и плейлиста, `text` — для описания словами и года.</summary>
public sealed record WaveSeed {
    public string? Id { get; init; }
    public string? Text { get; init; }
    public SeedKind Type { get; init; }
}

/// <summary>Сессия волны (или радио — с затравкой).</summary>
public sealed record WaveSession {
    public required string Id { get; init; }
    /// <summary>… и сколько нужно, чтобы начать.</summary>
    public long Need { get; init; }
    /// <summary>Начало волны в порядке игры: подобрано под настройки, готовое — первым. Дальше — `next`.</summary>
    public Arr<WaveItem> Queue { get; init; } = [];
    /// <summary>Сколько треков начала уже на сервере …</summary>
    public long Ready { get; init; }
    /// <summary>Сколько треков уже выдано.</summary>
    public long Served { get; init; }
    public required WaveSettings Settings { get; init; }
    public string StartedAt { get; init; } = "";
    /// <summary>`preparing` — первые треки под настройки ещё скачиваются; `ready` — очередь можно играть.</summary>
    public WavePrepState State { get; init; }
    /// <summary>Подпись: «Моя волна», «Радио: Lowborn», «По запросу «…»».</summary>
    public string Title { get; init; } = "";
}

/// <summary>Настройки волны; не переданные — по умолчанию: любое занятие, знакомое и новое, любое настроение и язык.</summary>
public sealed record WaveSettings {
    public WaveActivity? Activity { get; init; }
    public WaveCharacter? Character { get; init; }
    public WaveLanguage? Language { get; init; }
    public WaveMood? Mood { get; init; }
    public WaveSeed? Seed { get; init; }
    /// <summary>Темп бега, шагов в минуту (140–200), для «Тренируюсь»: темп треков подстраивается под него.</summary>
    public long? Tempo { get; init; }
}

public sealed record WebPushKeys {
    /// <summary>Секрет аутентификации, base64url.</summary>
    public string Auth { get; init; } = "";
    /// <summary>Открытый ключ браузера P-256, base64url.</summary>
    public string P256dh { get; init; } = "";
}

/// <summary>Подписка браузера — `PushSubscription.toJSON()`.</summary>
public sealed record WebPushSubscription {
    public string Endpoint { get; init; } = "";
    public required WebPushKeys Keys { get; init; }
}

/// <summary>О чём строка объяснения — для значка.</summary>
[JsonConverter(typeof(Wire<WhyKind>))]
public enum WhyKind {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("artist")] Artist,
    [Word("recent")] Recent,
    [Word("facet")] Facet,
    [Word("familiar")] Familiar,
    [Word("new")] New,
    [Word("moment")] Moment,
    [Word("seed")] Seed,
    [Word("release")] Release,
    [Word("explore")] Explore,
    [Word("learned")] Learned,
}

public sealed record WhyLine {
    public WhyKind Kind { get; init; }
    /// <summary>Готовый текст по-русски: «Похоже на Rushex, которого ты часто слушаешь».</summary>
    public string Text { get; init; } = "";
}

/// <summary>«Почему этот трек» — понятными словами, по тому, что на самом деле повлияло на выбор.</summary>
public sealed record WhyTrack {
    /// <summary>Только администратору: оценки и сходства, версия сети, грань — как в разделе «Рекомендации».</summary>
    public JsonNode? Details { get; init; }
    /// <summary>Главное — первым.</summary>
    public Arr<WhyLine> Lines { get; init; } = [];
    public required Track Track { get; init; }
}

/// <summary>Качество по Wi-Fi: «Высокое» — lossless, если он есть у записи, иначе лучший файл; «Обычное» — Opus 130–160 кбит/с.</summary>
[JsonConverter(typeof(Wire<WifiQuality>))]
public enum WifiQuality {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("high")] High,
    [Word("normal")] Normal,
}

/// <summary>«Неверная запись»: что не так с тем, что играет.</summary>
[JsonConverter(typeof(Wire<WrongRecordingReason>))]
public enum WrongRecordingReason {
    /// <summary>Значение, которого это приложение ещё не знает</summary>
    Unknown,
    [Word("wrong_song")] WrongSong,
    [Word("wrong_version")] WrongVersion,
    [Word("bad_quality")] BadQuality,
    [Word("cut")] Cut,
}

public sealed record WrongRecordingReport {
    /// <summary>Необязательный комментарий, до 500 символов.</summary>
    public string? Comment { get; init; }
    public WrongRecordingReason Reason { get; init; }
}

/// <summary>Жалоба принята: спорная запись в админке и новое скачивание без этой записи.</summary>
public sealed record WrongRecordingResult {
    /// <summary>Новое скачивание; нет — у записи уже идёт скачивание или её не скачать заново.</summary>
    public string? AcquisitionId { get; init; }
    /// <summary>Скачивание со статусом `disputed` — в разделе «Спорные».</summary>
    public string DisputeId { get; init; } = "";
}

/// <summary>Перенос из «Яндекс Музыки». Ссылка — на плейлист (`music.yandex.ru/users/&lt;логин&gt;/playlists/&lt;номер&gt;`, `music.yandex.ru/playlists/&lt;id&gt;`) или на «Мне нравится» открытого профиля (`…/users/&lt;логин&gt;/tracks`). Ключ входа (OAuth-токен «Яндекс Музыки») нужен, если Яндекс не отдаёт данные без входа; с ним и без ссылки переносятся «Мне нравится» и все плейлисты аккаунта. Ключ используется только в этом запросе: не сохраняется и не пишется в журналы.</summary>
public sealed record YandexImportRequest {
    public string? Token { get; init; }
    public string? Url { get; init; }
}

/// <summary>Плейлист YouTube или YouTube Music по ссылке (`…?list=PL…`).</summary>
public sealed record YoutubeImportRequest {
    public string Url { get; init; } = "";
}

