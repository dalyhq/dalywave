namespace DalyWave.Core;

/// <summary>Настройки этого компьютера в одном файле. Пишутся сразу: приложение могут закрыть в любой момент</summary>
public sealed class Store(string file) {
    private readonly JsonObject all = Read(file);
    private static JsonObject Read(string file) { try { return JsonNode.Parse(File.ReadAllBytes(file)) as JsonObject ?? []; } catch (Exception e) when (e is IOException or System.Text.Json.JsonException or UnauthorizedAccessException) { return []; } }
    public JsonNode? this[string key] {
        get => all[key];
        set {
            if (JsonNode.DeepEquals(all[key], value)) return;
            all[key] = value;
            try {
                Directory.CreateDirectory(Path.GetDirectoryName(file)!);
                File.WriteAllText(file + ".new", all.ToJsonString(Json.Options));
                File.Move(file + ".new", file, true);
            } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { Client.Log($"error настройки: {e.Message}"); }
        }
    }
}

public enum Theme { Dark, Light, System }
public enum ScrubberKind { Wave, Line }
public enum ClipStyle { Square, Wide, Backdrop, Cinema, Off }

/// <summary>Настройки этого устройства. То, что следует за человеком, хранит сервер (`AppModel.Account`)</summary>
public sealed class Prefs : Model {
    private readonly Store store;
    public Store Store => store;
    public Prefs(Store store) {
        this.store = store;
        theme = Word(nameof(Theme), Theme.Dark); scrubber = Word(nameof(Scrubber), ScrubberKind.Wave); clip = Word(nameof(Clip), ClipStyle.Square);
        motion = store["motion"].Flag() ?? true; sidebar = store["sidebar"].Flag() ?? true; grid = store["libraryGrid"].Flag() ?? true;
        locale = store["locale"].Str();
        Recent.Set((store["searches"] as JsonArray)?.Select(x => x.Str()).OfType<string>() ?? []);
    }
    private static string Key(string s) => s[..1].ToLowerInvariant() + s[1..];
    private T Word<T>(string name, T or) where T : struct, Enum => Enum.TryParse<T>(store[Key(name)].Str(), true, out var v) ? v : or;
    private void Keep<T>(ref T field, T value, [System.Runtime.CompilerServices.CallerMemberName] string name = "") { Write(ref field, value, name); store[Key(name)] = value is Enum e ? Key(e.ToString()) : JsonValue.Create(value); }

    private Theme theme; private ScrubberKind scrubber; private ClipStyle clip; private bool motion, sidebar, grid; private string? locale;
    public Theme Theme { get => Read(theme); set => Keep(ref theme, value); }
    public ScrubberKind Scrubber { get => Read(scrubber); set => Keep(ref scrubber, value); }
    public ClipStyle Clip { get => Read(clip); set => Keep(ref clip, value); }
    /// <summary>Живые обложки и клипы вместо картинки</summary>
    public bool Motion { get => Read(motion); set => Keep(ref motion, value); }
    /// <summary>Боковая панель с именами</summary>
    public bool Sidebar { get => Read(sidebar); set => Keep(ref sidebar, value); }
    public bool LibraryGrid { get => Read(grid); set { Write(ref grid, value); store["libraryGrid"] = value; } }
    /// <summary>Язык, который выбрал человек; null — как в системе</summary>
    public string? Locale { get => Read(locale); set { Keep(ref locale, value); Speak(value); } }

    /// <summary>Что искали недавно — только на этом устройстве</summary>
    public LiveList<string> Recent { get; } = new();
    public void Searched(string q) {
        q = q.Trim();
        if (q.Length > 1) Save(Recent.Where(x => Format.Fold(x) != Format.Fold(q)).Prepend(q).Take(12));
    }
    public void Forget(string? q) => Save(q == null ? [] : Recent.Where(x => x != q));
    private void Save(IEnumerable<string> all) { Recent.Set(all); store["searches"] = Json.List(Recent); }
}
