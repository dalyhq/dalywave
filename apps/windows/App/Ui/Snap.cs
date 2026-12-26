using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace DalyWave.Ui;

/// <summary>Картинка из элементов приложения: итоги года, кадры «Истории». Чертёж — 360×640, на выходе втрое больше</summary>
static class Snap {
    public const int Width = 360, Height = 640, Scale = 3;
    /// <summary>Рисуется там же, где экран, но под ним: вне окна Windows картинку не соберёт</summary>
    public static async Task<byte[]> Png(FrameworkElement view, CancellationToken stop = default) {
        view.Width = Width; view.Height = Height;
        // Растягивается чертёж, а не готовая картинка: буквы остаются чёткими
        var full = new Border { Width = Width * Scale, Height = Height * Scale, Child = new Viewbox { Child = view }, RequestedTheme = ElementTheme.Dark };
        var under = new Canvas { Width = 0, Height = 0, IsHitTestVisible = false, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Children = { full } }.Mute();
        var root = App.Now.Window.Behind;
        root.Children.Insert(0, under);
        try {
            full.UpdateLayout();
            await Task.Delay(120, stop);
            var b = new RenderTargetBitmap();
            await b.RenderAsync(full, Width * Scale, Height * Scale);
            var px = (await b.GetPixelsAsync()).ToArray();
            using var s = new InMemoryRandomAccessStream();
            var e = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, s);
            e.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)b.PixelWidth, (uint)b.PixelHeight, 96, 96, px);
            await e.FlushAsync();
            var data = new byte[s.Size];
            using var r = new DataReader(s.GetInputStreamAt(0));
            await r.LoadAsync((uint)s.Size); r.ReadBytes(data);
            return data;
        } finally { root.Children.Remove(under); }
    }
    public static string Temp(string name) { var dir = Path.Combine(Places.Cache, "share"); Directory.CreateDirectory(dir); return Path.Combine(dir, name); }
}
