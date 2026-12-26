using System.Diagnostics;

namespace DalyWave.Core;

/// <summary>Последние уровни звука: пишет поток ядра, читает рисовальщик волны. Экраны от них не обновляются</summary>
public sealed class LevelMeter {
    private readonly Lock door = new();
    private SoundLevel? level; private int count;
    public void Put(SoundLevel l) { lock (door) { level = l; count++; } }
    public (SoundLevel? level, int count) Read() { lock (door) return (level, count); }
}

/// <summary>Плеер для экранов: зеркало состояния ядра и команды ему. Решает всё ядро</summary>
public sealed class Player(Client core, LevelMeter levels) : Model {
    public NowPlaying Now { get => Read(field); private set => Write(ref field, value); } = new();
    public PlayQueue Queue { get => Read(field); private set => Write(ref field, value); } = new();
    public Arr<double> Peaks { get => Read(field); private set => Write(ref field, value); } = [];
    public Arr<PlayDevice> Devices { get => Read(field); private set => Write(ref field, value); } = [];
    public SleepState Sleep { get => Read(field); private set => Write(ref field, value); } = new();
    /// <summary>Куда может идти звук</summary>
    public Arr<AudioOutput> Outputs { get => Read(field); private set => Write(ref field, value); } = [];
    public AudioOutput? Output => Outputs.FirstOrDefault(o => o.Current);
    /// <summary>Позиция пришла от ядра; между событиями её досчитывает экран</summary>
    public PlayPosition Position { get => Read(field); private set => Write(ref field, value); } = new();
    private long positionAt = Stopwatch.GetTimestamp();
    public LevelMeter Levels => levels;
    /// <summary>Системная панель громкости узнаёт об изменениях и без экрана</summary>
    public event Action? Changed;

    // Части состояния: строка плеера не строится заново из-за чужой мелочи
    public Entry? Current => (current ??= Part(() => Now.Current)).Value;
    public Track? Track => Current?.Track;
    public bool IsPlaying => (playing ??= Part(() => Now.Playing)).Value;
    public NowPlaying.WaveNow Wave => (wave ??= Part(() => Now.Wave)).Value;
    public PlayFrom? Context => (context ??= Part(() => Now.Context)).Value;
    private State<Entry?>? current; private State<bool>? playing; private State<NowPlaying.WaveNow>? wave; private State<PlayFrom?>? context;
    private readonly Owner own = new();
    private State<T> Part<T>(Func<T> read) => own.Do(() => Memo(read));

    public double Duration => Position.DurationMs > 0 ? Position.DurationMs : Now.DurationMs > 0 ? Now.DurationMs : Track?.DurationMs ?? 0;
    public double PositionMs => !Position.Moving ? Position.PositionMs : Math.Min(Duration, Position.PositionMs + Stopwatch.GetElapsedTime(positionAt).TotalMilliseconds);
    /// <summary>Играет ли сейчас этот альбом, плейлист, артист</summary>
    public bool IsSource(ContextType type, string? id) => Context is { } c && c.Type == type && c.Id == id;

    /// <summary>Одна строка состояния по важности: ждём файл, пропал звук, играет не здесь</summary>
    public string? Status(bool brief = false) {
        var n = Now;
        if (n.Pending is { } p) return L(brief ? "player.acquiring" : p.Status == "acquiring" ? "player.acquiringLong" : "player.waitingDownloaderLong");
        if (n.SoundLost) return L(brief ? "player.soundRetrying" : "player.soundRetryingLong");
        if (!brief) return n.Device.Orphaned ? L("connect.lostHint", ("name", n.Device.Name)) : null;
        return n.Device.Mirrored ? L("connect.playingOn", ("name", n.Device.Name)) : null;
    }

    // События ядра

    private sealed record View { public NowPlaying Now { get; init; } = new(); public PlayQueue Queue { get; init; } = new(); public Arr<double>? Peaks { get; init; } public Arr<PlayDevice> Devices { get; init; } = []; public double PositionMs { get; init; } }
    internal void Apply(JsonNode? state) {
        if (state.To<View>() is not { } v) return;
        (Now, Queue, Peaks, Devices) = (v.Now, v.Queue, v.Peaks ?? [], v.Devices);
        Position = new() { PositionMs = v.PositionMs, DurationMs = v.Now.DurationMs };
        Changed?.Invoke();
    }
    internal bool Event(string name, byte[] data) {
        switch (name) {
            case "player.now": if (Json.Try<NowPlaying>(data) is { } n) Now = n; break;
            case "player.queue": if (Json.Try<PlayQueue>(data) is { } q) Queue = q; break;
            case "player.peaks": Peaks = Json.Try<Arr<double>>(data) ?? []; break;
            case "player.position": if (Json.Try<PlayPosition>(data) is { } p) { positionAt = Stopwatch.GetTimestamp(); Position = p; } break;
            case "connect.devices": if (Json.Try<Arr<PlayDevice>>(data) is { } d) Devices = d; break;
            case "audio.sleep": if (Json.Try<SleepState>(data) is { } s) Sleep = s; break;
            case "audio.outputs": if (data.Length > 4 && Json.Try<Arr<AudioOutput>>(data) is { } o) Outputs = o; else RefreshOutputs(); break;
            default: return false;
        }
        Changed?.Invoke();
        return true;
    }

    // Команды

    private static JsonObject Obj(params ReadOnlySpan<(string key, JsonNode? value)> all) { var o = new JsonObject(); foreach (var (k, v) in all) o[k] = v; return o; }
    public void Toggle() => core.Send("player.toggle");
    public void Play() => core.Send("player.play");
    public void Pause() => core.Send("player.pause");
    public void Next() => core.Send("player.next");
    public void Previous() => core.Send("player.prev");
    /// <summary>«Играть», когда ничего не выбрано, — волна</summary>
    public void PlayPause() { if (Now.Current == null) StartWave(); else Toggle(); }
    public void Seek(double ms) {
        positionAt = Stopwatch.GetTimestamp();
        Position = Position with { PositionMs = ms };
        core.Send("player.seek", Obj(("positionMs", Math.Round(ms))));
        Changed?.Invoke();
    }
    public void Play(IEnumerable<Track> tracks, PlayFrom from, int? at = null, bool? shuffle = null) {
        var all = Json.List(tracks);
        if (all.Count > 0) core.Send("player.playTracks", Obj(("tracks", all), ("context", Json.Node(from)), ("index", at), ("shuffle", shuffle)));
    }
    public void Like(Track? x = null) => core.Send("library.like", Obj(("track", Json.Node(x))));
    public void Dislike(Track? x = null) => core.Send("wave.dislike", Obj(("track", Json.Node(x))));
    public void NotNow() => core.Send("wave.notNow");
    public void More() => core.Send("wave.more");
    public void Shuffle(bool? on = null) => core.Send("player.shuffle", Obj(("on", on)));
    public void Loop(LoopMode? mode = null) => core.Send("player.repeat", Obj(("mode", mode?.Word())));
    public void StartWave(WaveSettings? settings = null, JsonObject? seed = null, string? title = null) => core.Send("wave.start", Obj(("settings", Json.Node(settings)), ("seed", seed), ("title", title)));
    public static JsonObject Seed(string type, string id) => Obj(("type", type), ("id", id));
    public void SetWave(WaveSettings s) { Now = Now with { Wave = Now.Wave with { Settings = s } }; core.Send("wave.set", Obj(("settings", Json.Node(s)))); }
    public void CancelWave() => core.Send("wave.cancel");

    public void PlayNext(Track x) => core.Send("queue.playNext", Obj(("track", Json.Node(x))));
    public void Enqueue(IEnumerable<Track> all, string title) => core.Send("queue.add", Obj(("tracks", Json.List(all)), ("title", title)));
    public void Jump(Entry e) => core.Send("queue.jump", Obj(("uid", e.Uid)));
    public void Remove(Entry e) => core.Send("queue.remove", Obj(("uid", e.Uid)));
    /// <summary>Подобранное умным перемешиванием: убрать и больше не предлагать</summary>
    public void Drop(Entry e) => core.Send("queue.drop", Obj(("uid", e.Uid)));
    public void Keep(Entry e) => core.Send("queue.keep", Obj(("uid", e.Uid)));
    public void ClearManual() => core.Send("queue.clear");
    public void Move(int from, int to) => core.Send("queue.move", Obj(("from", from), ("to", to)));

    public void Select(PlayDevice d) => core.Send("connect.select", Obj(("id", d.Id)));
    public void PlayHere() => core.Send("connect.here", Obj(("play", true)));
    public void Update(PlayDevice d, JsonObject patch) => core.Send("connect.update", Obj(("id", d.Id), ("patch", patch)));
    public void Version(VersionKind kind) => core.Send("player.version", Obj(("kind", kind.Word())));

    public void Transition(string mode) => core.Send("player.transition", Obj(("mode", mode)));
    public void Expressiveness(double v) => core.Send("player.expressiveness", Obj(("value", v)));
    public void Normalize(bool on) => core.Send("player.normalize", Obj(("on", on)));
    public void Volume(double v) => core.Send("player.volume", Obj(("volume", Math.Clamp(v, 0, 1))));
    public void Mute(bool on) => core.Send("player.muted", Obj(("muted", on)));
    /// <summary>null — туда же, куда вся система</summary>
    public void SetOutput(AudioOutput? o) { core.Send("audio.output", Obj(("id", o?.Id))); RefreshOutputs(); }
    public async void RefreshOutputs() { await Task.Delay(250); try { Outputs = await core.Call<Arr<AudioOutput>>("audio.outputs"); Changed?.Invoke(); } catch (CoreError) { } }
    public void SetSleep(JsonNode? timer) => core.Send("audio.sleep", Obj(("timer", timer)));

    public async Task<bool> Preview(Track x, long? startMs = null) { try { return await core.Call<bool>("player.preview", Obj(("track", Json.Node(x)), ("startMs", startMs))); } catch (CoreError) { return false; } }
    public void StopPreview(bool? resume = null) => core.Send("player.previewStop", Obj(("resume", resume)));
}
