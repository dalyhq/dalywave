using System.Text.Json.Serialization;

namespace DalyWave.Core;

// Состояние плеера, как его присылает ядро (crates/client/app/src/app/flush.rs)

[JsonConverter(typeof(Wire<ShuffleMode>))] public enum ShuffleMode { Off, On, Smart }
[JsonConverter(typeof(Wire<LoopMode>))] public enum LoopMode { Off, All, One }

/// <summary>Откуда играет. Вид — из списка сервера: незнакомый ядро отклоняет, и воспроизведение не начинается.
/// Любимое и история — это `Library` со своим `Id`, чарт — `Search` с `chart:…`, одиночный трек — `Library` без него</summary>
public sealed record PlayFrom {
    public ContextType Type { get; init; } = ContextType.Library;
    public string? Id { get; init; }
    public string Title { get; init; } = "";
    public static PlayFrom Of(ContextType type, string? id, string title) => new() { Type = type, Id = id, Title = title };
}

public sealed record Entry {
    public required string Uid { get; init; }
    public required Track Track { get; init; }
    public string Source { get; init; } = "";
    public string? Reason { get; init; }
    public long Round { get; init; }
    public bool Suggested { get; init; }
}

public sealed record NowPlaying {
    public sealed record PendingTrack { public string Uid { get; init; } = ""; public string Status { get; init; } = ""; public long? QueuePosition { get; init; } }
    public sealed record SoundFile { public string? Codec { get; init; } public long? BitrateKbps { get; init; } public bool? Lossless { get; init; } public bool Offline { get; init; } }
    public sealed record WavePrep { public string Session { get; init; } = ""; public long Ready { get; init; } public long Need { get; init; } }
    public sealed record WaveNow {
        public WaveSettings Settings { get; init; } = new();
        public bool Active { get; init; }
        public string? Session { get; init; }
        public bool Loading { get; init; }
        public WavePrep? Prep { get; init; }
        public string? Starting { get; init; }
    }
    public sealed record TrackVersions { public VersionKind Kind { get; init; } public Arr<VersionKind> Options { get; init; } = []; public VersionKind? Waiting { get; init; } }
    public sealed record DeviceNow {
        public bool Mirrored { get; init; }
        public bool Remote { get; init; }
        public bool Orphaned { get; init; }
        public string Name { get; init; } = "";
        public ConnectKind? Kind { get; init; }
        public bool Volume { get; init; } = true;
        public bool Dj { get; init; } = true;
    }
    public Entry? Current { get; init; }
    public PlayFrom? Context { get; init; }
    public bool Playing { get; init; }
    public bool Buffering { get; init; }
    public bool SoundLost { get; init; }
    public long DurationMs { get; init; }
    public PendingTrack? Pending { get; init; }
    public SoundFile? File { get; init; }
    public double Volume { get; init; } = 1;
    public bool Muted { get; init; }
    public string Transition { get; init; } = "smart";
    public double Expressiveness { get; init; } = 0.5;
    public bool Normalize { get; init; } = true;
    public ShuffleMode Shuffle { get; init; }
    public bool SmartAvailable { get; init; }
    public LoopMode Repeat { get; init; }
    public bool HasNext { get; init; }
    public WaveNow Wave { get; init; } = new();
    public TrackVersions? Versions { get; init; }
    public DeviceNow Device { get; init; } = new();
    public string? Preview { get; init; }
}

public sealed record PlayQueue { public Arr<Entry> Manual { get; init; } = []; public Arr<Entry> Upcoming { get; init; } = []; public long UpcomingTotal { get; init; } public Arr<Entry> History { get; init; } = []; }
public sealed record PlayPosition { public double PositionMs { get; init; } public double DurationMs { get; init; } public bool Moving { get; init; } }

public sealed record PlayDevice {
    public required string Id { get; init; }
    public string Name { get; init; } = "";
    public ConnectKind Kind { get; init; }
    public Platform Platform { get; init; }
    public bool Current { get; init; }
    public bool Online { get; init; }
    public bool Active { get; init; }
    public string? LastSeenAt { get; init; }
    public bool Volume { get; init; }
    public bool Remote { get; init; }
    public PlayChoice Choice { get; init; }
    public bool MediaPlayer { get; init; }
}
/// <summary>Колонки, наушники и другие выводы звука этого компьютера</summary>
public sealed record AudioOutput { public string Id { get; init; } = ""; public string Name { get; init; } = ""; public string Kind { get; init; } = ""; public bool Current { get; init; } }
public sealed record SleepState { public string? Timer { get; init; } public double? EndsAtMs { get; init; } public bool? Fading { get; init; } public bool? Finished { get; init; } }
public sealed record SoundLevel { public double Rms { get; init; } public double Peak { get; init; } public Arr<double> Bands { get; init; } = []; }

public sealed record CoreToast {
    public sealed record Do { public long Id { get; init; } public string Key { get; init; } = ""; public JsonObject? Args { get; init; } }
    public long Id { get; init; }
    public string Key { get; init; } = "";
    public JsonObject? Args { get; init; }
    public string? Icon { get; init; }
    public bool? Error { get; init; }
    public long? Undo { get; init; }
    public Do? Action { get; init; }
    public long? DurationMs { get; init; }
}
public sealed record ServerInfo {
    public sealed record Known { public string Url { get; init; } = ""; public string? Name { get; init; } }
    public string Url { get; init; } = "";
    public bool Chosen { get; init; }
    public Arr<Known> Recent { get; init; } = [];
    public string Demo { get; init; } = "";
    [JsonIgnore] public string Host => Uri.TryCreate(Url, UriKind.Absolute, out var u) ? u.Host : Url;
}
public sealed record AppSession { public string ServerUrl { get; init; } = ""; public User? User { get; init; } public Device? Device { get; init; } }

// Состояние офлайна (crates/client/app/src/offline.rs)

public sealed record OfflineStatus {
    public sealed record Limits { public long LimitBytes { get; init; } public bool WifiOnly { get; init; } = true; public bool ReserveEnabled { get; init; } public bool ForceOffline { get; init; } }
    public sealed record Space { public long PinnedBytes { get; init; } public long ReserveBytes { get; init; } public long CacheBytes { get; init; } public long TotalBytes { get; init; } public long Files { get; init; } }
    public sealed record Work { public long Active { get; init; } public long Queued { get; init; } public long Failed { get; init; } public long OverLimit { get; init; } public bool WaitingForWifi { get; init; } }
    public sealed record Pin { public string Kind { get; init; } = ""; public string? RefId { get; init; } public long TracksTotal { get; init; } public long TracksReady { get; init; } public long Bytes { get; init; } }
    public sealed record Kept { public long Tracks { get; init; } public long Ready { get; init; } public string? BuiltAt { get; init; } }
    public bool Online { get; init; } = true;
    public string Network { get; init; } = "unknown";
    public bool Synced { get; init; }
    public string? SyncedAt { get; init; }
    public bool Syncing { get; init; }
    public Limits Settings { get; init; } = new();
    public Space Usage { get; init; } = new();
    public Work Downloads { get; init; } = new();
    public Arr<Pin> Pins { get; init; } = [];
    public Kept Reserve { get; init; } = new();
}
public sealed record TrackDownload { public string TrackId { get; init; } = ""; public string State { get; init; } = ""; public double Received { get; init; } public double Total { get; init; } }
