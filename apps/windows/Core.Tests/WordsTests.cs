using System.Text.RegularExpressions;

namespace DalyWave.Core.Tests;


public class WordsTests {
    private static string Root([System.Runtime.CompilerServices.CallerFilePath] string here = "") => Path.GetDirectoryName(Path.GetDirectoryName(here))!;

    /// <summary>Каждый ключ, написанный в коде, есть в каждом словаре: на экране не бывает ключа или чужого языка</summary>
    [Theory, InlineData("ru"), InlineData("en"), InlineData("uk")]
    public void EveryKeyIsThere(string code) {
        Speak(code);
        var keys = Directory.EnumerateFiles(Root(), "*.cs", SearchOption.AllDirectories).Where(f => !f.Contains("Core.Tests") && !f.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}"))
            .SelectMany(f => Regex.Matches(File.ReadAllText(f), "\\bL\\(\"([a-zA-Z][\\w.]*\\w)\"").Select(m => m.Groups[1].Value)).Distinct().ToList();
        Assert.True(keys.Count > 300);
        Assert.Empty(keys.Where(k => L(k) == k && !Has(k)));
        // Ключ нашёлся, но в этом ли словаре: запасной английский здесь тоже ошибка
        using var s = typeof(Words).Assembly.GetManifestResourceStream("locales/" + code)!;
        var own = JsonNode.Parse(s);
        Assert.Empty(keys.Where(k => k.Split('.').Aggregate(own, (n, p) => n is JsonArray a ? a[int.Parse(p)] : n.At(p)) == null));
    }
    [Fact] public void Plurals() {
        Speak("ru");
        Assert.Equal(["1 трек", "2 трека", "5 треков", "11 треков", "21 трек", "112 треков"], new long[] { 1, 2, 5, 11, 21, 112 }.Select(n => Format.Count(n, "track")));
        Speak("en");
        Assert.Equal(["1 track", "2 tracks"], new long[] { 1, 2 }.Select(n => Format.Count(n, "track")));
    }
    [Fact] public void SystemLanguage() {
        Assert.Equal("ru", Resolve(null, ["ru-RU"]));
        Assert.Equal("ru", Resolve(null, ["be-BY", "en-US"]));
        Assert.Equal("en", Resolve(null, ["ja-JP"]));
        Assert.Equal("uk", Resolve("uk", ["ru-RU"]));
    }
    [Fact] public void TimeAndSize() {
        Speak("ru");
        Assert.Equal(("3:07", "1:02:07", "0:00"), (Format.Clock(187_900), Format.Clock(3_727_000), Format.Clock(-5)));
        var now = new DateTime(2026, 3, 5, 12, 0, 0, DateTimeKind.Local);
        Assert.Equal("вчера", Format.Ago(now.AddHours(-20).ToUniversalTime().ToString("O"), now).ToLowerInvariant());
        Assert.Equal("", Format.Ago("не дата", now));
        Assert.Equal(Format.Fold("Ёлка"), Format.Fold("елка"));
    }
}
