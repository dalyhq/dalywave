namespace DalyWave;

/// <summary>Настройки прежнего приложения (сайт в оболочке). Читаются один раз, при первом запуске: громкость, волну и
/// очередь прослушиваний разбирает ядро, вид, язык и недавние запросы живут здесь. Сами файлы не меняются</summary>
static class Legacy {
    public static JsonObject Read(Prefs prefs) {
        var none = new JsonObject();
        if (prefs.Store["legacyRead"].Flag() == true) return none;
        prefs.Store["legacyRead"] = true;
        // Проверка читает только вымышленную копию
        var root = Places.Shipped ? null : Places.Env("DW_LEGACY_DIR");
        if (root == null && Places.Apart) return none;
        try {
            Language(prefs, Path.Combine(root ?? Places.Data, "settings.json"));
            var dir = Path.Combine(root ?? Places.Cache, "EBWebView", "Default", "Local Storage", "leveldb");
            if (!Directory.Exists(dir)) return none;
            var items = LevelDb.Storage(dir).Values.Where(i => i.ContainsKey("dw.connect.device") || i.ContainsKey("dw.volume")).MaxBy(i => i.Count);
            if (items == null) return none;
            Adopt(prefs, items);
            return new(items.Where(i => i.Key.StartsWith("dw.")).Select(i => KeyValuePair.Create(i.Key, (JsonNode?)i.Value)));
        } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { App.Log(e); return none; }
    }
    /// <summary>Совпал с системным — дальше решает система</summary>
    private static void Language(Prefs prefs, string file) {
        if (prefs.Locale != null || !File.Exists(file)) return;
        if (Json.Node(File.ReadAllBytes(file)).Str("locale") is { } code && Available.Any(a => a.Code == code) && code != Code) prefs.Locale = code;
    }
    private static void Adopt(Prefs prefs, Dictionary<string, string> items) {
        JsonNode? Of(string key) => items.TryGetValue(key, out var s) ? Json.Node(System.Text.Encoding.UTF8.GetBytes(s)) : null;
        var old = Of("dw.prefs");
        if (Enum.TryParse<Theme>(old.Str("theme"), true, out var theme)) prefs.Theme = theme;
        if (Enum.TryParse<ScrubberKind>(old.Str("scrubber"), true, out var line)) prefs.Scrubber = line;
        if (Enum.TryParse<ClipStyle>(old.Str("clipStyle"), true, out var clip)) prefs.Clip = clip;
        if (old.Flag("motion") is { } motion) prefs.Motion = motion;
        foreach (var q in (Of("dw.search.history") as JsonArray ?? []).Reverse()) if (q.Str("kind") == "query" && q.Str("title") is { } s) prefs.Searched(s);
    }
}
