using System.Security.Cryptography;
using System.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Storage.Streams;

namespace DalyWave.Ui;

/// <summary>Картинки: память, диск, сеть. Одна и та же одновременно качается один раз</summary>
static class Pictures {
    private const long Limit = 400L << 20;
    private static readonly string dir = Path.Combine(Places.Cache, "pictures");
    private static readonly Dictionary<string, WeakReference<BitmapImage>> ready = [];
    private static readonly Dictionary<string, Task<byte[]?>> going = [];
    private static readonly SemaphoreSlim gate = new(8);
    private static readonly HttpClient http = new(new SocketsHttpHandler { AutomaticDecompression = System.Net.DecompressionMethods.All, ConnectTimeout = TimeSpan.FromSeconds(15) }) { Timeout = TimeSpan.FromSeconds(60) };

    public static BitmapImage? Ready(string url) => ready.TryGetValue(url, out var r) && r.TryGetTarget(out var b) ? b : null;
    /// <summary>null — получить не вышло</summary>
    public static async Task<BitmapImage?> Get(string url, CancellationToken ct) {
        if (Ready(url) is { } known) return known;
        var data = await Data(url).WaitAsync(ct);
        if (data == null) return null;
        if (Ready(url) is { } meanwhile) return meanwhile;
        var b = new BitmapImage();
        try {
            using var s = new InMemoryRandomAccessStream();
            using (var w = new DataWriter(s.GetOutputStreamAt(0))) { w.WriteBytes(data); await w.StoreAsync(); }
            await b.SetSourceAsync(s);
        } catch (Exception e) when (e is not OperationCanceledException) { return null; }
        ready[url] = new(b);
        return b;
    }
    public static Task<byte[]?> Data(string url) {
        if (going.TryGetValue(url, out var t)) return t;
        t = Fetch(url);
        going[url] = t;
        _ = Forget();
        return t;
        async Task Forget() { try { await t; } finally { going.Remove(url); } }
    }
    private static async Task<byte[]?> Fetch(string url) {
        if (Uri.TryCreate(url, UriKind.Absolute, out var u) && u.IsFile) try { return await File.ReadAllBytesAsync(u.LocalPath); } catch (IOException) { return null; }
        var file = Name(url);
        if (await Kept(file) is { } kept) return kept;
        await gate.WaitAsync();
        try {
            var data = await Task.Run(() => http.GetByteArrayAsync(url));
            // Имя файл получает, только когда записан целиком
            await Task.Run(() => { try { Directory.CreateDirectory(dir); var part = file + "." + Guid.NewGuid().ToString("N")[..6]; File.WriteAllBytes(part, data); File.Move(part, file, true); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } });
            return data;
        } catch (Exception e) when (e is HttpRequestException or TaskCanceledException or IOException) { return e is HttpRequestException { StatusCode: not null } ? null : await Near(url); } finally { gate.Release(); }
    }
    private static string Name(string url) => Path.Combine(dir, Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(url)))[..32]);
    private static async Task<byte[]?> Kept(string file) {
        try { if (File.Exists(file)) { var data = await File.ReadAllBytesAsync(file); File.SetLastAccessTimeUtc(file, DateTime.UtcNow); return data; } } catch (IOException) { }
        return null;
    }
    private static readonly string[] sizes = ["/250.jpg", "/500.jpg", "/1000.jpg"];
    /// <summary>Нет сети — та же обложка другого размера, если она уже на диске</summary>
    private static async Task<byte[]?> Near(string url) {
        if (sizes.FirstOrDefault(url.Contains) is not { } size) return null;
        foreach (var other in sizes) if (other != size && await Kept(Name(url.Replace(size, other))) is { } data) return data;
        return null;
    }
    /// <summary>При запуске: давно не нужное уходит с диска</summary>
    public static Task Tidy() => Task.Run(() => {
        try {
            long kept = 0;
            foreach (var f in new DirectoryInfo(dir).EnumerateFiles().OrderByDescending(f => f.LastAccessTimeUtc)) if ((kept += f.Length) > Limit) f.Delete();
        } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    });
    public static void Wipe() { try { Directory.Delete(dir, true); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } ready.Clear(); }
}

static partial class Kit {
    /// <summary>Сколько точек экрана в одной нашей</summary>
    public static double Dots => App.Now.Window.Content?.XamlRoot?.RasterizationScale ?? 1;

    /// <summary>
    /// Картинка сервера, заполняющая место. Без картинки — тихая подложка со значком. Сменился адрес — новая появляется поверх прежней.
    /// </summary>
    public static Grid Picture(Func<string?> url, double radius = Metrics.Radius, string? symbol = null, double mark = 28, Brush? fill = null) {
        var sign = symbol == null ? null : Sign(symbol, mark, Ink.Text4).Center().Mid();
        var (under, image) = (Plate(null, null, radius), Plate(null, null, radius).Fade(0));
        Launch(url, async (path, ct) => {
            if (path == null) { under.Background = image.Background = null; image.Opacity = 0; if (sign != null) sign.Visibility = Visibility.Visible; return; }
            var full = App.Now.Model.Url(path);
            var now = Pictures.Ready(full);
            var b = now ?? await Pictures.Get(full, ct);
            if (ct.IsCancellationRequested) return;
            image.OpacityTransition = null;
            under.Background = image.Background;
            if (b == null) { image.Background = null; image.Opacity = 0; if (sign != null) sign.Visibility = Visibility.Visible; return; }
            image.Opacity = now != null || Calm ? 1 : 0;
            image.Background = new ImageBrush { ImageSource = b, Stretch = Stretch.UniformToFill };
            if (now == null && !Calm) { image.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(220) }; image.Opacity = 1; }
            if (sign != null) sign.Visibility = Visibility.Collapsed;
        });
        return Box(Plate(null, fill ?? Ink.Empty, radius), sign, under, image).Mute();
    }
    /// <summary>Обложка: размер картинки выбирается по месту на экране. `size` 0 — по месту, квадрат держит тот, кто вокруг</summary>
    public static Grid Cover(Func<ImageSet?> image, double size = 0, double radius = Metrics.Radius, bool round = false, string symbol = Ic.note) {
        var px = (size > 0 ? size : 400) * Dots;
        var g = Picture(() => image() is { } i ? px <= 250 ? i.Small : px <= 520 ? i.Medium : i.Large : null, round ? size > 0 ? size / 2 : 999 : radius, symbol, size > 0 ? Math.Clamp(size * 0.36, 12, 64) : 56);
        return size > 0 ? g.Size(size, size).Left() : g;
    }
    public static Grid Cover(ImageSet? image, double size = 0, double radius = Metrics.Radius, bool round = false, string symbol = Ic.note) => Cover(() => image, size, radius, round, symbol);

    /// <summary>Обложка плейлиста: своя или мозаика из четырёх</summary>
    public static Grid PlaylistCover(PlaylistSummary p, double size = 0, double radius = Metrics.Radius) {
        if (p.Image != null || p.Covers.Count < 4) return Cover(p.Image ?? p.Covers.FirstOrDefault(), size, radius, symbol: Ic.playlist);
        var g = new Grid { ColumnDefinitions = { new(), new() }, RowDefinitions = { new(), new() } };
        for (var i = 0; i < 4; i++) { var at = i; var c = Picture(() => (size > 0 ? size : 240) * Dots / 2 <= 250 ? p.Covers[at].Small : p.Covers[at].Medium, 0); Grid.SetColumn(c, i % 2); Grid.SetRow(c, i / 2); g.Children.Add(c); }
        var all = Box(new Border { Child = g, CornerRadius = new(radius) }).Mute();
        return size > 0 ? all.Size(size, size).Left() : all;
    }
    public static Grid LikedCover(double size, double radius = Metrics.Radius) => Whole(Box(Plate(Sign(Ic.heartFill, size > 0 ? Math.Round(size * 0.46) : 64, Ink.Of(Ink.White(0.72))).Center().Mid(), Ink.Loved, radius)), size).Also(e => e.HorizontalAlignment = size > 0 ? HorizontalAlignment.Left : HorizontalAlignment.Stretch).Mute();

    /// <summary>Плитка вместо обложки: папка, «Недавно добавленные»</summary>
    public static Border TileCover(string symbol, double size = 48) => Whole(Plate(Sign(symbol, size > 0 ? Math.Round(size * 0.4) : 52, Ink.Text2).Center().Mid(), Ink.Fill2, Metrics.Radius), size);
    /// <summary>`size` 0 — размер задаст ячейка сетки</summary>
    private static T Whole<T>(T e, double size) where T : FrameworkElement { if (size > 0) e.Size(size, size); return e; }

    /// <summary>Человек: картинка или первая буква имени</summary>
    public static Grid Avatar(string name, string? url, double size = 36) => (url != null
        ? Picture(() => url, size / 2)
        : Box(Plate(null, Ink.Hex(0x4A5468), size / 2), Txt(name.Length > 0 ? name[..1].ToUpper() : "", Math.Round(size * 0.42), Weight.Semi, Ink.Snow, 1).Center().Mid())).Size(size, size).Left().Mid().Mute();
}
