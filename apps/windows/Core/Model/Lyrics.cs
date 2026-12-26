using System.Text.RegularExpressions;

namespace DalyWave.Core;

/// <summary>Текст песни для показа: строки, проигрыши и оценка слов (apps/ui/app/utils/lyrics.ts). Сервер знает только начало строки; конец и время слов — оценка по слогам</summary>
public sealed partial record LyricItem {
    public enum Kinds { Line, Pause, End }
    public sealed record Word(string Text, double Start, double End) { public double Progress(double ms) => Math.Clamp((ms - Start) / Math.Max(120, End - Start), 0, 1); }
    public int Id { get; init; }
    public Kinds Kind { get; init; }
    public double Start { get; init; }
    public double End { get; init; }
    public string Main { get; init; } = "";
    /// <summary>Подпевка «(…)» — отдельной строкой помельче</summary>
    public string Backing { get; init; } = "";
    /// <summary>Пусто — строка загорается целиком</summary>
    public Arr<Word> Words { get; init; } = [];

    /// <summary>Строка загорается чуть раньше: глаз успевает к началу пения</summary>
    public const double Lead = 250;
    /// <summary>Прокрутил сам — столько секунд лента ждёт, потом возвращается</summary>
    public const double Resume = 6;

    [GeneratedRegex(@"\(([^)]*)\)")] private static partial Regex Bracket { get; }
    [GeneratedRegex(@"\s+")] private static partial Regex Gap { get; }
    private static string[] Parts(string s) => s.Split(' ', StringSplitOptions.RemoveEmptyEntries);
    internal static int Syllables(string word) => Math.Max(1, word.ToLowerInvariant().Count(c => "аеёиоуыэюяєіїaeiouyäöüéèáíóúàùâêîôûæøå".Contains(c)));
    internal static double Sing(string text) => Math.Clamp(Parts(text).Sum(Syllables) * 240 + 500, 1300, 7000);

    public static List<LyricItem> Build(IEnumerable<LyricsLine> source, double durationMs) {
        var lines = source.Select(l => (at: Math.Max(0d, l.TMs), text: l.Text.Trim())).OrderBy(l => l.at).ToList();
        var begin = lines.FindIndex(l => l.text != "");
        if (begin < 0) return [];
        var first = lines[begin].at;
        var total = Math.Max(durationMs, lines[^1].at + 1);
        var all = new List<LyricItem>();
        if (first >= 4000) all.Add(new() { Kind = Kinds.Pause, End = first });
        for (var k = 0; k < lines.Count; k++) {
            var (at, text) = lines[k];
            (double at, string text)? next = k + 1 < lines.Count ? lines[k + 1] : null;
            if (text == "") {
                // Пустая строка — проигрыш; короткий вдох не показываем
                if (at < first || all.Count == 0 || all[^1].Kind != Kinds.Line) continue;
                var after = lines.FindIndex(k + 1, l => l.text != "");
                var till = after < 0 ? total : lines[after].at;
                if (till - at >= 3000) all.Add(new() { Kind = after < 0 ? Kinds.End : Kinds.Pause, Start = at, End = till });
                continue;
            }
            var backing = string.Join(' ', Bracket.Matches(text).Select(m => m.Groups[1].Value.Trim()).Where(x => x != ""));
            var main = Gap.Replace(Bracket.Replace(text, ""), " ").Trim();
            if (main == "") (main, backing) = (backing, "");
            if (main == "") continue;
            var (estimate, end) = (Sing(main), next?.at ?? total);
            var (slot, item) = (end - at, new LyricItem { Start = at, End = end, Main = main, Backing = backing });
            LyricItem? tail = null;
            if (next is { text: not "" } n && slot > estimate + 5000) { item = item with { End = at + estimate }; tail = new() { Kind = Kinds.Pause, Start = item.End, End = n.at }; }
            else if (next == null && slot > estimate + 3000) { item = item with { End = at + estimate }; tail = new() { Kind = Kinds.End, Start = item.End, End = total }; }
            // Слова по очереди — только когда конец строки известен и темп похож на пение
            var parts = Parts(main);
            var syl = parts.Select(Syllables).ToList();
            var sum = syl.Sum();
            if (tail == null && next is { text: not "" } && sum > 1 && (item.End - at) / sum is >= 120 and <= 600) {
                var span = (item.End - at) * (backing == "" ? 0.9 : 0.7);
                var (done, words) = (0, new List<Word>());
                for (var i = 0; i < parts.Length; i++) { var a = at + span * done / sum; done += syl[i]; words.Add(new(parts[i], a, at + span * done / sum)); }
                item = item with { Words = words.ToArr() };
            }
            all.Add(item);
            if (tail != null) all.Add(tail);
        }
        return [.. all.Select((x, i) => x with { Id = i })];
    }
    /// <summary>Текущий пункт: последний, что уже начался</summary>
    public static int? Current(IReadOnlyList<LyricItem> items, double ms) { for (var i = items.Count - 1; i >= 0; i--) if (items[i].Start <= ms + Lead) return i; return null; }
}

/// <summary>Текст без времени: строфы, повторы припева свёрнуты</summary>
public sealed partial record LyricStanza(Arr<string> Lines, bool Repeated) {
    [GeneratedRegex(@"\n\s*\n")] private static partial Regex Blank { get; }
    public static List<LyricStanza> Build(string text) {
        var seen = new HashSet<string>();
        return [.. Blank.Split(text.Replace("\r", "")).Select(p => p.Split('\n').Select(l => l.Trim()).Where(l => l != "").ToArr()).Where(p => p.Count > 0)
            .Select(p => new LyricStanza(p, !seen.Add(string.Concat(string.Join('\n', p).ToLowerInvariant().Where(char.IsLetterOrDigit))) && p.Count > 1))];
    }
}
