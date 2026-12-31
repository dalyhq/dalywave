using System.Text.RegularExpressions;

namespace DalyWave.Core;

/// <summary>Ссылка `dalywave://…` из DalyHub, браузера, уведомления. Формат один на все платформы: docs/app-links.md</summary>
public sealed partial class AppLink(Uri uri) {
    /// <summary>Включить, а не показать: `play?type=album&amp;id=…&amp;track=…`; без `Type` — то, что играло</summary>
    public sealed record Listen(string? Type = null, string Id = "", string? Track = null);

    private static readonly HashSet<string> kinds = ["album", "artist", "playlist", "track"];
    // Прислать ссылку может кто угодно, а id уходит в адреса сервера
    [GeneratedRegex(@"^[A-Za-z0-9_-]+\z")] private static partial Regex Plain { get; }

    public static AppLink? Of(string link) => Uri.TryCreate(link, UriKind.Absolute, out var u) && u.Scheme == "dalywave" && u.Host != "" ? new(u) : null;
    public string Host => uri.Host;
    private IEnumerable<string> Query => uri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries);
    public string? this[string name] => Query.Select(x => x.Split('=', 2)).FirstOrDefault(x => x.Length == 2 && x[0] == name) is [_, var v] ? Uri.UnescapeDataString(v.Replace('+', ' ')) : null;
    public string Path {
        get {
            var rest = string.Join('&', Query.Where(x => !x.StartsWith("server=")));
            return "/" + uri.Host + uri.AbsolutePath.TrimEnd('/') + (rest == "" ? "" : "?" + rest);
        }
    }

    public Listen? Play {
        get {
            if (Host != "play") return null;
            if (this["type"] is not { } type) return new();
            if (type == "liked") return new(type, Track: this["track"]);
            return kinds.Contains(type) && this["id"] is { } id && Plain.IsMatch(id) ? new(type, id, this["track"]) : null;
        }
    }
    /// <summary>Настройки волны; null — с прежними</summary>
    public WaveSettings? Wave {
        get {
            T Pick<T>(string name, T usual) where T : struct, Enum => this[name] is { } w && Enum.GetValues<T>().Where(v => v.ToString() != "Unknown" && v.Word() == w).ToArray() is [var v] ? v : usual;
            return new[] { "mood", "activity", "character", "language" }.All(n => this[n] == null) ? null
                : new() { Mood = Pick("mood", WaveMood.Any), Activity = Pick("activity", WaveActivity.Any), Character = Pick("character", WaveCharacter.Mix), Language = Pick("language", WaveLanguage.Any) };
        }
    }
    /// <summary>По какому адресу проверить, что это музыка нашего сервера. null — по ссылке не понять</summary>
    public string? Probe => Play is { } p ? p.Type != null && kinds.Contains(p.Type) ? $"/api/{p.Type}s/{p.Id}" : null
        : kinds.Contains(Host) && uri.AbsolutePath.Split('/', StringSplitOptions.RemoveEmptyEntries) is [var id] && Plain.IsMatch(id) ? $"/api/{Host}s/{id}" : null;
    /// <summary>Ссылка названа для другого адреса. Это ещё не чужой сервер: дома к своему ходят и по домашнему адресу</summary>
    public bool Elsewhere(string @base) {
        if (this["server"] is not { } server) return false;
        // Порт по умолчанию — не порт: http и https одного сервера — один и тот же сервер
        static (string, int)? Place(string s) => Uri.TryCreate(s, UriKind.Absolute, out var u) && u.Scheme is "http" or "https" ? (u.Host, u.IsDefaultPort ? 0 : u.Port) : null;
        return Place(server) is not { } asked || asked != Place(@base);
    }
}
