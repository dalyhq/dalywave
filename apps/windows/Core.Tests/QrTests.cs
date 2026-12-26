namespace DalyWave.Core.Tests;

public class QrTests {
    /// <summary>`QR_OUT=папка` — выписать коды разной длины, чтобы прочитать их чужим распознавателем</summary>
    [Fact] public void EveryLengthFits() {
        for (var n = 1; n <= 213; n++) {
            var text = string.Concat("https://wave.example/jam/", string.Concat(Enumerable.Range(0, 220).Select(i => (char)('a' + i * 7 % 26))))[..n];
            var q = Qr.Make(text);
            Assert.NotNull(q);
            Assert.True(q[0, 0] && q[0, 6] && q[6, 0] && !q[1, 1] && q[3, 3]);
            if (Environment.GetEnvironmentVariable("QR_OUT") is { } dir) File.WriteAllText(Path.Combine(dir, $"{n}.txt"), text + "\n" + string.Join("\n", Enumerable.Range(0, q.GetLength(0)).Select(y => string.Concat(Enumerable.Range(0, q.GetLength(1)).Select(x => q[y, x] ? '#' : '.')))));
        }
        Assert.Null(Qr.Make(new('x', 400)));
    }
}
