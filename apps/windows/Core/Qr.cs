namespace DalyWave.Core;

/// <summary>QR-код ссылки: байты, исправление ошибок M, до 213 знаков — этого хватает с запасом</summary>
public static class Qr {
    // Версии 1–10: байт данных всего, байт исправления на блок, блоков; остаток раскладывается по последним блокам
    private static readonly (int Data, int Fix, int Blocks)[] sizes = [(16, 10, 1), (28, 16, 1), (44, 26, 1), (64, 18, 2), (86, 24, 2), (108, 16, 4), (124, 18, 4), (154, 22, 4), (182, 22, 5), (216, 26, 5)];
    private static readonly int[][] marks = [[], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34], [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50]];
    private static readonly byte[] exp = new byte[512], log = new byte[256];
    static Qr() { var x = 1; for (var i = 0; i < 255; i++) { exp[i] = exp[i + 255] = (byte)x; log[x] = (byte)i; x <<= 1; if (x > 255) x ^= 0x11d; } }
    private static byte Times(byte a, byte b) => a == 0 || b == 0 ? (byte)0 : exp[log[a] + log[b]];

    /// <summary>Клетки по строкам: true — тёмная. null — ссылка слишком длинная</summary>
    public static bool[,]? Make(string text) {
        var bytes = System.Text.Encoding.UTF8.GetBytes(text);
        var v = Array.FindIndex(sizes, s => s.Data >= bytes.Length + 2 + (s.Data > 182 ? 1 : 0));
        if (v < 0) return null;
        var (total, fix, blocks) = sizes[v];
        // Данные: режим «байты», длина, сами байты, добивка
        var bits = new List<bool>();
        void Put(int value, int n) { for (var i = n - 1; i >= 0; i--) bits.Add((value >> i & 1) != 0); }
        Put(4, 4); Put(bytes.Length, v >= 9 ? 16 : 8);
        foreach (var b in bytes) Put(b, 8);
        for (var i = 0; i < 4 && bits.Count < total * 8; i++) bits.Add(false);
        while (bits.Count % 8 != 0) bits.Add(false);
        var data = Enumerable.Range(0, bits.Count / 8).Select(i => (byte)Enumerable.Range(0, 8).Aggregate(0, (a, k) => a << 1 | (bits[i * 8 + k] ? 1 : 0))).ToList();
        for (var i = 0; data.Count < total; i++) data.Add((byte)(i % 2 == 0 ? 0xec : 0x11));
        // Исправление ошибок и чередование блоков
        var gen = new byte[] { 1 };
        for (var i = 0; i < fix; i++) { var next = new byte[gen.Length + 1]; for (var k = 0; k < gen.Length; k++) { next[k] ^= gen[k]; next[k + 1] ^= Times(gen[k], exp[i]); } gen = next; }
        var (parts, fixes, at) = (new List<byte[]>(), new List<byte[]>(), 0);
        for (var i = 0; i < blocks; i++) {
            var n = total / blocks + (i >= blocks - total % blocks ? 1 : 0);
            var part = data.Skip(at).Take(n).ToArray(); at += n;
            var rest = new byte[n + fix]; part.CopyTo(rest, 0);
            for (var k = 0; k < n; k++) { var lead = rest[k]; if (lead != 0) for (var g = 0; g < gen.Length; g++) rest[k + g] ^= Times(gen[g], lead); }
            parts.Add(part); fixes.Add(rest[n..]);
        }
        var stream = new List<byte>();
        for (var k = 0; k < parts.Max(p => p.Length); k++) foreach (var p in parts) if (k < p.Length) stream.Add(p[k]);
        for (var k = 0; k < fix; k++) foreach (var f in fixes) stream.Add(f[k]);

        var size = 21 + v * 4;
        var (dark, taken) = (new bool[size, size], new bool[size, size]);
        void Set(int r, int c, bool on) { dark[r, c] = on; taken[r, c] = true; }
        void Finder(int r, int c) { for (var y = -1; y <= 7; y++) for (var x = -1; x <= 7; x++) { if (r + y < 0 || c + x < 0 || r + y >= size || c + x >= size) continue; Set(r + y, c + x, y is >= 0 and <= 6 && x is >= 0 and <= 6 && (y is 0 or 6 || x is 0 or 6 || y is >= 2 and <= 4 && x is >= 2 and <= 4)); } }
        Finder(0, 0); Finder(0, size - 7); Finder(size - 7, 0);
        foreach (var r in marks[v]) foreach (var c in marks[v]) { if (taken[r, c]) continue; for (var y = -2; y <= 2; y++) for (var x = -2; x <= 2; x++) Set(r + y, c + x, Math.Max(Math.Abs(x), Math.Abs(y)) != 1); }
        for (var i = 8; i < size - 8; i++) { if (!taken[6, i]) Set(6, i, i % 2 == 0); if (!taken[i, 6]) Set(i, 6, i % 2 == 0); }
        Set(size - 8, 8, true);
        for (var i = 0; i < 9; i++) { if (!taken[8, i]) Set(8, i, false); if (!taken[i, 8]) Set(i, 8, false); if (i < 8) { if (!taken[8, size - 1 - i]) Set(8, size - 1 - i, false); if (!taken[size - 1 - i, 8]) Set(size - 1 - i, 8, false); } }
        if (v >= 6) { var rem = v + 1; for (var i = 0; i < 12; i++) rem = rem << 1 ^ (rem >> 11) * 0x1f25; var code = v + 1 << 12 | rem; for (var i = 0; i < 18; i++) { var on = (code >> i & 1) != 0; Set(i / 3, size - 11 + i % 3, on); Set(size - 11 + i % 3, i / 3, on); } }
        // Данные змейкой снизу справа
        var bit = 0;
        for (var c = size - 1; c > 0; c -= 2) {
            if (c == 6) c--;
            for (var i = 0; i < size; i++) for (var x = 0; x < 2; x++) {
                var r = Up(c) ? size - 1 - i : i;
                if (taken[r, c - x]) continue;
                dark[r, c - x] = bit < stream.Count * 8 && (stream[bit / 8] >> 7 - bit % 8 & 1) != 0; bit++;
            }
        }
        bool Up(int c) => (size - 1 - (c > 6 ? c : c + 1)) / 2 % 2 == 0;
        // Маска: та, на которой код читается легче
        bool[,]? best = null; var least = int.MaxValue;
        for (var m = 0; m < 8; m++) {
            var g = (bool[,])dark.Clone();
            for (var r = 0; r < size; r++) for (var c = 0; c < size; c++) if (!taken[r, c] && m switch { 0 => (r + c) % 2 == 0, 1 => r % 2 == 0, 2 => c % 3 == 0, 3 => (r + c) % 3 == 0, 4 => (r / 2 + c / 3) % 2 == 0, 5 => r * c % 2 + r * c % 3 == 0, 6 => (r * c % 2 + r * c % 3) % 2 == 0, _ => ((r + c) % 2 + r * c % 3) % 2 == 0 }) g[r, c] ^= true;
            // Вид маски и уровень M
            var f = m; for (var i = 0; i < 10; i++) f = f << 1 ^ (f >> 9) * 0x537;
            var form = (m << 10 | f) ^ 0x5412;
            for (var i = 0; i < 15; i++) {
                var on = (form >> i & 1) != 0;
                if (i < 6) g[i, 8] = on; else if (i < 8) g[i + 1, 8] = on; else if (i == 8) g[8, 7] = on; else g[8, 14 - i] = on;
                if (i < 8) g[8, size - 1 - i] = on; else g[size - 15 + i, 8] = on;
            }
            if (Cost(g, size) is var cost && cost < least) (best, least) = (g, cost);
        }
        return best;
    }
    private static int Cost(bool[,] g, int n) {
        var (sum, black) = (0, 0);
        for (var way = 0; way < 2; way++) for (var a = 0; a < n; a++) { var run = 0; for (var b = 0; b < n; b++) { bool At(int k) => way == 0 ? g[a, k] : g[k, a]; run = b > 0 && At(b) == At(b - 1) ? run + 1 : 1; if (run == 5) sum += 3; else if (run > 5) sum++; } }
        for (var r = 0; r < n; r++) for (var c = 0; c < n; c++) { if (g[r, c]) black++; if (r > 0 && c > 0 && g[r, c] == g[r - 1, c] && g[r, c] == g[r, c - 1] && g[r, c] == g[r - 1, c - 1]) sum += 3; }
        return sum + Math.Abs(black * 20 - n * n * 10) / (n * n) * 10;
    }
}
