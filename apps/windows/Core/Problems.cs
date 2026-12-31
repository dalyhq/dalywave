using System.Diagnostics;
using System.Net.Sockets;
using System.Net.WebSockets;
using System.Security.Authentication;
using System.Text;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;

namespace DalyWave.Core;

/// <summary>Шаг перед проблемой: вид экрана или отказ сервера. Ago — сколько секунд назад</summary>
public sealed record Step(int Ago, string Kind, string What);

/// <summary>Последние шаги для разбора проблемы. Живут в памяти и уходят только вместе с сообщением или сбоем</summary>
public static class Steps {
    private const int Keep = 30;
    private static readonly List<(long At, string Kind, string What)> marks = [];

    public static void Screen(string name) => Add("screen", name);
    /// <summary>Поиск в адресе — это слова человека; номера уберёт сервер. 0 — нет связи</summary>
    public static void Api(string method, string path, int status) => Add("api", $"{method} {path.Split('?')[0]} {status}");
    private static void Add(string kind, string what) {
        lock (marks) {
            if (marks is [.., var last] && last.Kind == kind && last.What == what) marks.RemoveAt(marks.Count - 1);
            marks.Add((Environment.TickCount64, kind, what));
            if (marks.Count > Keep) marks.RemoveAt(0);
        }
    }
    public static IReadOnlyList<Step> All { get { lock (marks) { var now = Environment.TickCount64; return [.. marks.Select(m => new Step((int)((now - m.At) / 1000), m.Kind, m.What))]; } } }
    /// <summary>Экран, с которого пришли жаловаться</summary>
    public static string? Place { get { lock (marks) return marks.LastOrDefault(m => m.Kind == "screen").What; } }

    /// <summary>«JoinPlaylist» → «join-playlist»: так же называют экраны остальные приложения</summary>
    public static string Word(string s) {
        var o = new StringBuilder();
        foreach (var c in s) { if (char.IsUpper(c) && o.Length > 0) o.Append('-'); o.Append(char.ToLowerInvariant(c)); }
        return o.ToString();
    }
}

/// <summary>Тело POST /api/problems. Shot — снимок экрана в base64</summary>
public sealed record Letter(string Text, string App, string System, string? Screen, IReadOnlyList<Step> Trail, string? Shot = null);

/// <summary>Тело POST /api/errors. Fatal — приложение закрылось само, а не пережило ошибку</summary>
public sealed partial record Crash(string Kind, string Message, IReadOnlyList<Crash.Frame> Frames, string App, string System, string? Screen, IReadOnlyList<Step> Trail, [property: JsonPropertyName("crash")] bool Fatal) {
    public sealed record Frame(string? Module, string Function, string? File, int? Line);

    /// <summary>По нему узнаём ту же самую ошибку: в тексте бывает разное</summary>
    [JsonIgnore] public string Key => $"{Kind} {Frames.FirstOrDefault()}";

    /// <summary>Причина важнее обёртки: в ней место, где сломалось. null — отмена, отказ сервера, сеть или диск: чинить в приложении нечего</summary>
    public static Crash? Of(Exception e, string app, string system, bool fatal) {
        // Забытых задач в одной обёртке бывает несколько: берём первую настоящую ошибку
        if ((e is AggregateException all ? all.Flatten().InnerExceptions : [e]).FirstOrDefault(x => !Chain(x).Any(Expected)) is not { } own) return null;
        var root = Chain(own).Last();
        var frames = Stack(root);
        return new(root.GetType().FullName ?? root.GetType().Name, root.Message.Length > 500 ? root.Message[..500] : root.Message, frames.Count > 0 ? frames : Stack(own), app, system, Steps.Place, Steps.All, fatal);
    }
    private static IEnumerable<Exception> Chain(Exception e) { for (Exception? x = e; x != null; x = x.InnerException) yield return x; }
    private static bool Expected(Exception e) => e is CoreError or OperationCanceledException or TimeoutException or HttpRequestException or HttpIOException or SocketException or WebSocketException or AuthenticationException;

    private static List<Frame> Stack(Exception e) {
        var all = new List<Frame>();
        foreach (var f in new StackTrace(e, true).GetFrames().Take(100)) {
            if (DiagnosticMethodInfo.Create(f) is not { } m) continue;
            var (module, function) = Plain(m.DeclaringTypeName, m.Name);
            // В пути — имя того, кто собирал
            all.Add(new(module, function, f.GetFileName()?.Split('/', '\\')[^1], f.GetFileLineNumber() is > 0 and var n ? n : null));
        }
        return all;
    }
    /// <summary>`Api+&lt;Raw&gt;d__45.MoveNext` → `Api.Raw`: так функция названа в коде</summary>
    internal static (string? Module, string Function) Plain(string? type, string method) {
        var at = type?.IndexOf("+<", StringComparison.Ordinal) ?? -1;
        var made = at >= 0 && method == "MoveNext" ? type![at..] : method;
        var name = Local.Match(made) is { Success: true } l ? l : Outer.Match(made);
        return (at < 0 ? type : type![..at], name.Success ? name.Groups[1].Value : method);
    }
    [GeneratedRegex(@">g__(\w+)")] private static partial Regex Local { get; }
    [GeneratedRegex(@"<(\w+)>")] private static partial Regex Outer { get; }
}
