namespace DalyWave;

/// <summary>Приложение и система — для сообщения о проблеме</summary>
static class About {
    public static string Version => Places.Version;
    public static string System => $"Windows {Environment.OSVersion.Version.ToString(3)}";
}

/// <summary>Ошибки приложения уходят своему серверу — если это включил администратор и не выключил человек. Сбой ждёт на диске следующего запуска</summary>
sealed class Crashes {
    /// <summary>Столько разных ошибок за запуск: дальше они уже следствие первых</summary>
    private const int Most = 5;
    private static string Kept => Path.Combine(Places.Data, "crash.json");
    private readonly HashSet<string> seen = [];

    /// <summary>Приложение закрывается: второй сбой здесь только спрятал бы первый</summary>
    public void Fall(Exception e) { try { if (Crash.Of(e, About.Version, About.System, true) is { } c) Keep(c); } catch (Exception) { } }
    /// <summary>Ошибку пережили. Звать можно из любого потока</summary>
    public void Hear(Exception e) {
        try {
            if (Crash.Of(e, About.Version, About.System, false) is not { } c) return;
            lock (seen) if (seen.Count >= Most || !seen.Add(c.Key)) return;
            App.Later(() => Tell(c));
        } catch (Exception) { }
    }
    private static void Keep(Crash c) { Directory.CreateDirectory(Places.Data); File.WriteAllText(Kept, Json.Node(c)!.ToJsonString(Json.Options)); }

    private static async void Tell(Crash c) {
        try {
            var app = App.Now.Model;
            if (app?.Me != null) await Post(app, Json.Node(c));
            // Кто вошёл и можно ли отправлять, ещё не знаем. Сбой прошлого запуска важнее
            else if (!File.Exists(Kept)) Keep(c);
        } catch (Exception) { }
    }
    /// <summary>То, что ждало на диске: можно — отправить, нельзя — забыть</summary>
    public async void Send(AppModel app) {
        try {
            if (app.Me == null || !File.Exists(Kept)) return;
            var text = File.ReadAllText(Kept);
            File.Delete(Kept);
            if (Json.Node(System.Text.Encoding.UTF8.GetBytes(text)) is JsonObject body) await Post(app, body);
        } catch (Exception) { }
    }
    private static async Task Post(AppModel app, JsonNode? body) {
        if (app.Me?.Errors == true && app.Account?.ShareProblems != false) await app.Core.Run("POST", "/api/errors", body);
    }
}
