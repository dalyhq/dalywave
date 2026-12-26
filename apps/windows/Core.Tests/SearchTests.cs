namespace DalyWave.Core.Tests;

public class SearchTests {
    /// <summary>Запрос уходит на сервер тем же, каким его набрали</summary>
    [Theory]
    [InlineData("Привет, ёжик")]
    [InlineData("Їжак, ґанок і є")]
    [InlineData("ночь night 🎧")]
    [InlineData("👩‍🚀 & 50% + кино?")]
    public void QueryReachesServer(string q) {
        var line = Client.Q(q);
        Assert.All(line, c => Assert.True(char.IsAscii(c) && c is not (' ' or '&' or '+' or '?' or '#')));
        Assert.Equal(q, Uri.UnescapeDataString(line));
    }
    [Theory]
    [InlineData("Ёлка", "елка")]
    [InlineData("ЇЖАК", "їжак")]
    [InlineData("Ночь NIGHT 🎧", "ночь night 🎧")]
    [InlineData("Beyoncé", "beyonce")]
    public void CaseAndAccentsDoNotMatter(string name, string typed) => Assert.Equal(Format.Fold(typed), Format.Fold(name));

    /// <summary>Эмодзи — два знака, и поле ввода отдаёт их по одному: половинка не должна ничего ронять</summary>
    [Fact] public void HalfOfEmoji() {
        var half = "ночь 🎧"[..^1];
        Assert.StartsWith("ночь ", Format.Fold(half));
        Assert.StartsWith("%D0%BD", Client.Q(half));
    }
    /// <summary>Набрали, стёрли, набрали на другом языке. Часть экрана, которая не построилась, остаётся прежней — и не мешает ни соседней, ни следующему запросу</summary>
    [Fact] public void FailedPartDoesNotStopOthers() {
        var (q, bad, good, failed, was) = (new State<string>(""), new List<string>(), new List<string>(), new List<Exception>(), Owner.Failed);
        Owner.Failed = failed.Add;
        try {
            var a = new Owner(null, () => { var v = q.Value; if (v == "привет") throw new InvalidOperationException(v); bad.Add(v); });
            var b = new Owner(null, () => good.Add(q.Value));
            foreach (var v in (string[])["night", "", "привет", "", "Їжак 🎧"]) { q.Value = v; Pulse.Flush(); }
            Assert.Equal(["", "night", "", "", "Їжак 🎧"], bad);
            Assert.Equal(["", "night", "", "привет", "", "Їжак 🎧"], good);
            Assert.Equal("привет", Assert.Single(failed).Message);
            a.Dispose(); b.Dispose();
        } finally { Owner.Failed = was; }
    }
}
