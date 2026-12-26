using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Media.Core;
using Windows.Media.Playback;
using Windows.Storage.Streams;

namespace DalyWave.Ui;

static partial class Kit {
    /// <summary>Короткое видео по кругу и без звука: живая обложка, клип. `at` — где оно должно быть сейчас: клип идёт вместе с песней</summary>
    public static Grid Loop(string url, Func<bool> playing, Func<double?>? at = null, double radius = 0, Stretch stretch = Stretch.UniformToFill) {
        var p = new MediaPlayer { IsMuted = true, IsLoopingEnabled = true, Source = MediaSource.CreateFromUri(new(App.Now.Model.Url(url))) };
        // Системная панель громкости показывает песню, а не немую картинку
        p.CommandManager.IsEnabled = false;
        var view = new MediaPlayerElement { Stretch = stretch, AreTransportControlsEnabled = false, IsTabStop = false };
        view.SetMediaPlayer(p);
        var g = new Grid { Children = { view }, CornerRadius = new(radius), Opacity = 0, OpacityTransition = Calm ? null : new ScalarTransition { Duration = TimeSpan.FromMilliseconds(300) } }.Mute();
        var ui = g.DispatcherQueue;
        // Пока первый кадр не готов, видна обложка под ним
        p.MediaOpened += (_, _) => ui.TryEnqueue(() => g.Opacity = 1);
        p.MediaFailed += (_, _) => ui.TryEnqueue(() => g.Visibility = Visibility.Collapsed);
        Effect(() => playing() && App.Now.Window.Front, on => { if (on) p.Play(); else p.Pause(); });
        if (at != null) Launch(async stop => {
            while (true) {
                if (p.PlaybackSession is { CanSeek: true, NaturalDuration.TotalSeconds: > 0 } s) {
                    var want = Quiet(at);
                    if (want is { } v && v >= 0 && v < s.NaturalDuration.TotalSeconds && Math.Abs(s.Position.TotalSeconds - v) > 0.35) s.Position = TimeSpan.FromSeconds(v);
                    g.Opacity = want == null ? 0 : 1;
                }
                await Task.Delay(1000, stop);
            }
        });
        OnGone(() => { view.SetMediaPlayer(null); p.Dispose(); });
        return g;
    }

    /// <summary>Размытая обложка фоном. Размывается маленькая копия: видеокарте остаётся растянуть её на всё окно</summary>
    public static Grid Backdrop(Func<string?> url, double light = 0.42) {
        var g = new Grid { IsHitTestVisible = false }.Mute();
        Launch(url, async (path, stop) => {
            WriteableBitmap? b = null;
            if (path != null && await Pictures.Data(App.Now.Model.Url(path)).WaitAsync(stop) is { } data) try { b = await Soft(data, light); } catch (Exception e) when (e is not OperationCanceledException) { }
            if (stop.IsCancellationRequested) return;
            var next = b == null ? null : new Image { Source = b, Stretch = Stretch.UniformToFill, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            var was = g.Children.ToList();
            if (next != null) {
                g.Children.Add(next);
                if (was.Count > 0 && !Calm) { next.Opacity = 0; next.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(800) }; next.Loaded += (_, _) => next.Opacity = 1; try { await Task.Delay(850, stop); } catch (OperationCanceledException) { } }
            }
            foreach (var w in was) g.Children.Remove(w);
        });
        return g;
    }
    private const int Tiny = 96;
    private static async Task<WriteableBitmap> Soft(byte[] data, double light) {
        using var s = new InMemoryRandomAccessStream();
        using (var w = new DataWriter(s.GetOutputStreamAt(0))) { w.WriteBytes(data); await w.StoreAsync(); }
        var d = await BitmapDecoder.CreateAsync(s);
        var px = (await d.GetPixelDataAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, new() { ScaledWidth = Tiny, ScaledHeight = Tiny, InterpolationMode = BitmapInterpolationMode.Fant }, ExifOrientationMode.IgnoreExifOrientation, ColorManagementMode.DoNotColorManage)).DetachPixelData();
        var done = await Task.Run(() => Blur(px, light));
        var b = new WriteableBitmap(Tiny, Tiny);
        using (var o = b.PixelBuffer.AsStream()) o.Write(done);
        b.Invalidate();
        return b;
    }
    private static byte[] Blur(byte[] px, double light) {
        var a = new double[Tiny * Tiny * 3];
        for (var i = 0; i < Tiny * Tiny; i++) {
            var (b, g, r) = (px[i * 4], px[i * 4 + 1], px[i * 4 + 2]);
            var grey = 0.114 * b + 0.587 * g + 0.299 * r;
            for (var c = 0; c < 3; c++) a[i * 3 + c] = Math.Clamp(grey + (px[i * 4 + c] - grey) * 1.3, 0, 255) * light;
        }
        // Три прохода усреднением неотличимы от гауссова размытия
        for (var pass = 0; pass < 3; pass++) foreach (var (step, line) in ((int, int)[])[(3, Tiny * 3), (Tiny * 3, 3)]) {
            var o = new double[a.Length];
            for (var l = 0; l < Tiny; l++) for (var c = 0; c < 3; c++) for (var i = 0; i < Tiny; i++) {
                var sum = 0.0;
                for (var k = -6; k <= 6; k++) sum += a[l * line + Math.Clamp(i + k, 0, Tiny - 1) * step + c];
                o[l * line + i * step + c] = sum / 13;
            }
            a = o;
        }
        var res = new byte[Tiny * Tiny * 4];
        // Лёгкий шум прячет ступени на тёмном
        var rnd = new Random(7);
        for (var i = 0; i < Tiny * Tiny; i++) { for (var c = 0; c < 3; c++) res[i * 4 + c] = (byte)Math.Clamp(a[i * 3 + c] + rnd.NextDouble() - 0.5, 0, 255); res[i * 4 + 3] = 255; }
        return res;
    }

    /// <summary>Край прокрутки тает: строки у верха и низа гаснут</summary>
    public static ScrollViewer SoftEdges(this ScrollViewer s, Func<IEnumerable<UIElement>> rows, double top = 60, double bottom = 110) {
        void Put() {
            foreach (var e in rows()) {
                if (e is not FrameworkElement f || f.ActualHeight == 0) continue;
                double y;
                try { y = f.TransformToVisual(s).TransformPoint(new(0, f.ActualHeight / 2)).Y; } catch (Exception) { continue; }
                f.Opacity = Math.Clamp(Math.Min(y / top, (s.ViewportHeight - y) / bottom), 0, 1);
            }
        }
        s.ViewChanged += (_, _) => Put(); s.SizeChanged += (_, _) => Put(); s.LayoutUpdated += (_, _) => Put();
        return s;
    }
}
