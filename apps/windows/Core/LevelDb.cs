using System.Text;

namespace DalyWave.Core;

/// <summary>localStorage прежнего приложения: WebView2 хранит его в LevelDB — свежие записи в `.log`, улёгшиеся в `.ldb`. Только чтение, базу никто не открывает</summary>
public static class LevelDb {
    /// <summary>Что лежит в папке `Local Storage\leveldb`: сайт → ключ → значение</summary>
    public static Dictionary<string, Dictionary<string, string>> Storage(string dir) {
        // Одна запись живёт в нескольких файлах сразу: верна та, у которой номер больше
        var all = new Dictionary<string, (ulong seq, byte[]? value)>();
        void Put(ReadOnlySpan<byte> key, ulong seq, byte[]? value) {
            var k = Encoding.Latin1.GetString(key);
            if (!all.TryGetValue(k, out var was) || seq >= was.seq) all[k] = (seq, value);
        }
        foreach (var f in Directory.EnumerateFiles(dir)) try {
            var kind = Path.GetExtension(f).ToLowerInvariant();
            if (kind is not (".log" or ".ldb" or ".sst")) continue;
            using var s = new FileStream(f, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var data = new byte[s.Length];
            s.ReadExactly(data);
            if (kind == ".log") Log(data, Put); else Table(data, Put);
        } catch (Exception e) when (e is IOException or UnauthorizedAccessException or IndexOutOfRangeException or ArgumentException or OverflowException) { }
        var sites = new Dictionary<string, Dictionary<string, string>>();
        foreach (var (k, (_, value)) in all) {
            // `_сайт\0`, затем вид строки и сама строка
            if (value == null || k.Length < 2 || k[0] != '_' || k.IndexOf('\0') is not (> 0 and var at) || at + 1 >= k.Length) continue;
            if (Words(Encoding.Latin1.GetBytes(k[(at + 1)..])) is not { } name || Words(value) is not { } text) continue;
            var site = k[1..at];
            if (!sites.TryGetValue(site, out var items)) sites[site] = items = [];
            items[name] = text;
        }
        return sites;
    }
    /// <summary>Первый байт: 0 — UTF-16, 1 — Latin-1</summary>
    private static string? Words(byte[] b) => b.Length == 0 ? null : b[0] switch { 0 => Encoding.Unicode.GetString(b, 1, (b.Length - 1) & ~1), 1 => Encoding.Latin1.GetString(b, 1, b.Length - 1), _ => null };

    private delegate void Sink(ReadOnlySpan<byte> key, ulong seq, byte[]? value);

    private static ulong Var(ReadOnlySpan<byte> b, ref int at) { ulong v = 0; for (var shift = 0; ; shift += 7) { var x = b[at++]; v |= (ulong)(x & 127) << shift; if (x < 128) return v; } }
    private static ReadOnlySpan<byte> Part(ReadOnlySpan<byte> b, ref int at) { var n = checked((int)Var(b, ref at)); at += n; return b.Slice(at - n, n); }

    /// <summary>Журнал: блоки по 32 КБ, в них куски записей; запись — пачка изменений с общим номером</summary>
    private static void Log(byte[] data, Sink put) {
        const int block = 32768;
        var record = new List<byte>();
        for (var at = 0; at + 7 <= data.Length;) {
            if (block - at % block < 7) { at += block - at % block; continue; }
            var (n, kind) = (data[at + 4] | data[at + 5] << 8, data[at + 6]);
            // Недописанный хвост: приложение закрыли посреди записи
            if (kind is 0 or > 4 || at + 7 + n > data.Length) { at += block - at % block; record.Clear(); continue; }
            if (kind is 1 or 2) record.Clear();
            record.AddRange(data.AsSpan(at + 7, n));
            at += 7 + n;
            if (kind is 1 or 4) { try { Batch(record.ToArray(), put); } catch (Exception e) when (e is IndexOutOfRangeException or ArgumentException or OverflowException) { } record.Clear(); }
        }
    }
    private static void Batch(ReadOnlySpan<byte> b, Sink put) {
        if (b.Length < 12) return;
        var (seq, at) = (BitConverter.ToUInt64(b), 12);
        while (at < b.Length) {
            var set = b[at++] == 1;
            var key = Part(b, ref at);
            put(key, seq++, set ? Part(b, ref at).ToArray() : null);
        }
    }

    /// <summary>Таблица: в конце — где оглавление, в нём — где блоки</summary>
    private static void Table(byte[] data, Sink put) {
        if (data.Length < 48) return;
        var at = data.Length - 48;
        _ = Var(data, ref at); _ = Var(data, ref at);
        var index = Block(data, Var(data, ref at), Var(data, ref at));
        Each(index, (_, where) => {
            var p = 0;
            Each(Block(data, Var(where, ref p), Var(where, ref p)), (key, value) => {
                if (key.Length < 8) return;
                // К ключу приписаны номер и вид: 1 — запись, 0 — удаление
                var tail = BitConverter.ToUInt64(key[^8..]);
                put(key[..^8], tail >> 8, (tail & 255) == 1 ? value.ToArray() : null);
            });
        });
    }
    private static ReadOnlySpan<byte> Block(byte[] data, ulong from, ulong size) {
        var (a, n) = (checked((int)from), checked((int)size));
        var b = data.AsSpan(a, n);
        return data[a + n] switch { 0 => b, 1 => Unsnap(b), var k => throw new ArgumentException($"сжатие {k}") };
    }
    private delegate void Entry(ReadOnlySpan<byte> key, ReadOnlySpan<byte> value);
    private static void Each(ReadOnlySpan<byte> b, Entry found) {
        var end = b.Length - 4 - 4 * BitConverter.ToInt32(b[^4..]);
        var key = Array.Empty<byte>();
        for (var at = 0; at < end;) {
            // Начало ключа — общее с предыдущим
            var (same, rest, n) = ((int)Var(b, ref at), (int)Var(b, ref at), (int)Var(b, ref at));
            key = [.. key.AsSpan(0, same), .. b.Slice(at, rest)];
            at += rest;
            found(key, b.Slice(at, n));
            at += n;
        }
    }
    internal static byte[] Unsnap(ReadOnlySpan<byte> b) {
        var at = 0;
        var o = new byte[checked((int)Var(b, ref at))];
        for (var to = 0; at < b.Length;) {
            var tag = b[at++];
            if ((tag & 3) == 0) {
                var n = tag >> 2;
                if (n >= 60) { var bytes = n - 59; n = 0; for (var i = 0; i < bytes; i++) n |= b[at++] << 8 * i; }
                n++;
                b.Slice(at, n).CopyTo(o.AsSpan(to)); at += n; to += n;
                continue;
            }
            var (len, back) = (tag & 3) switch {
                1 => ((tag >> 2 & 7) + 4, (tag >> 5) << 8 | b[at++]),
                2 => ((tag >> 2) + 1, b[at++] | b[at++] << 8),
                _ => ((tag >> 2) + 1, b[at++] | b[at++] << 8 | b[at++] << 16 | b[at++] << 24),
            };
            // Кусок может повторять сам себя: только по байту
            for (var i = 0; i < len; i++, to++) o[to] = o[to - back];
        }
        return o;
    }
}
