namespace DalyWave.Core.Tests;

public class LevelDbTests {
    /// <summary>Образец сделан настоящим Chrome на вымышленной странице: журнал и сжатая таблица вместе</summary>
    [Fact] public void StorageOfRealBrowser() {
        var sites = LevelDb.Storage(Path.Combine(AppContext.BaseDirectory, "samples", "leveldb"));
        var s = sites["http://127.0.0.1:8977"];
        Assert.Equal("0.42", s["dw.volume"]);
        Assert.Equal("light", Json.Node(System.Text.Encoding.UTF8.GetBytes(s["dw.prefs"])).Str("theme"));
        Assert.Contains("Ночной поезд", s["dw.search.history"]);
        Assert.Equal(string.Concat(Enumerable.Repeat("абв", 1500)), s["big"]);
        // Переписанное — последнее, удалённого нет
        Assert.Equal("4", s["dw.n"]);
        Assert.EndsWith("114", s["k11"]);
        Assert.False(s.ContainsKey("gone"));
    }
    [Fact] public void BrokenFilesAreSkipped() {
        var dir = Directory.CreateTempSubdirectory("dalywave-leveldb");
        try {
            var noise = new byte[5000]; new Random(5).NextBytes(noise);
            File.WriteAllBytes(Path.Combine(dir.FullName, "1.ldb"), noise); File.WriteAllBytes(Path.Combine(dir.FullName, "2.log"), noise); File.WriteAllBytes(Path.Combine(dir.FullName, "3.ldb"), [1, 2]);
            Assert.Empty(LevelDb.Storage(dir.FullName));
        } finally { dir.Delete(true); }
    }
}
