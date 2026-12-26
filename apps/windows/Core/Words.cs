using System.Globalization;
using System.Text.Json;

namespace DalyWave.Core;

/// <summary>Слова приложения — те же файлы, что у сайта (apps/ui/i18n/locales): новый язык появляется сразу везде</summary>
public static class Words {
    private static readonly State<int> version = new();
    private static Dictionary<string, string> table = [], fallback = [];
    /// <summary>Языки, которые есть в приложении: код и своё название</summary>
    public static readonly IReadOnlyList<(string Code, string Name)> Available = [.. typeof(Words).Assembly.GetManifestResourceNames().Where(n => n.StartsWith("locales/")).Select(n => n[8..]).Order().Select(c => (c, Own(c)))];
    private static string Own(string code) { var n = CultureInfo.GetCultureInfo(code).NativeName; return n[..1].ToUpper(CultureInfo.GetCultureInfo(code)) + n[1..]; }

    public static string Code { get; private set; } = "";
    public static CultureInfo Culture { get; private set; } = CultureInfo.InvariantCulture;
    /// <summary>Меняется со сменой языка: экраны строятся заново</summary>
    public static int Version => version.Value;

    /// <summary>`choice` — выбор человека; null — как в системе</summary>
    public static void Speak(string? choice, IEnumerable<string>? system = null) {
        Code = Resolve(choice, system ?? [CultureInfo.InstalledUICulture.Name, CultureInfo.CurrentUICulture.Name]);
        Culture = CultureInfo.GetCultureInfo(Code);
        table = Load(Code);
        fallback = Code == "en" ? [] : Load("en");
        version.Value++;
    }
    internal static string Resolve(string? choice, IEnumerable<string> system) {
        foreach (var want in system.Prepend(choice ?? "").Where(w => w.Length > 0)) {
            var small = want.Split('-', '_')[0];
            foreach (var c in (string[])[want, small]) if (Available.Any(a => a.Code == c)) return c;
            // По-русски читают и те, у кого в системе белорусский или казахский
            if (small is "be" or "kk") return "ru";
        }
        return "en";
    }
    private static Dictionary<string, string> Load(string code) {
        var all = new Dictionary<string, string>();
        using var s = typeof(Words).Assembly.GetManifestResourceStream("locales/" + code);
        if (s == null) return all;
        using var d = JsonDocument.Parse(s);
        void Walk(JsonElement v, string path) {
            switch (v.ValueKind) {
                case JsonValueKind.Object: foreach (var p in v.EnumerateObject()) Walk(p.Value, path.Length == 0 ? p.Name : $"{path}.{p.Name}"); break;
                case JsonValueKind.Array: var i = 0; foreach (var x in v.EnumerateArray()) Walk(x, $"{path}.{i++}"); break;
                case JsonValueKind.String: all[path] = v.GetString()!; break;
            }
        }
        Walk(d.RootElement, "");
        return all;
    }

    /// <summary>Попросили слово, которого нет: приложение для разработки пишет об этом в журнал</summary>
    public static Action<string>? Missing { get; set; }
    public static bool Has(string key) => table.ContainsKey(key) || fallback.ContainsKey(key);
    /// <summary>Слово по ключу; `L("pl.deleteTitle", ("title", name))`</summary>
    public static string L(string key, params ReadOnlySpan<(string name, string value)> args) {
        var s = table.GetValueOrDefault(key) ?? fallback.GetValueOrDefault(key);
        if (s == null) { Missing?.Invoke(key); s = key; }
        foreach (var (k, v) in args) s = s.Replace($"{{{k}}}", v);
        return s;
    }
    /// <summary>Форма для числа: «трек | трека | треков»</summary>
    public static string L(string key, long n, params ReadOnlySpan<(string name, string value)> args) {
        var forms = L(key, args).Replace("{n}", Number(n)).Split(" | ");
        return forms[Math.Min(Form(Math.Abs(n), forms.Length, Code is "ru" or "uk"), forms.Length - 1)];
    }
    internal static int Form(long n, int count, bool slavic) {
        if (!slavic || count < 3) return n == 1 ? 0 : 1;
        var (ten, hundred) = (n % 10, n % 100);
        if (ten == 1 && hundred != 11) return 0;
        return ten is >= 2 and <= 4 && hundred is not (>= 12 and <= 14) ? 1 : 2;
    }
    public static string Number(long n) => n.ToString("N0", Culture);

    /// <summary>Подписи, которые нужны ядру: имена миксов и волны переводит оно</summary>
    public static JsonObject ForCore() {
        var o = new JsonObject { ["wave"] = L("wave.title"), ["suggested"] = L("player.suggested"), ["appName"] = "DalyWave" };
        const string mix = "utils.mixTitles.";
        if (Code != "ru") foreach (var (k, _) in fallback.Concat(table)) if (k.StartsWith(mix)) o["mix." + k[mix.Length..]] = L(k);
        return o;
    }
}
