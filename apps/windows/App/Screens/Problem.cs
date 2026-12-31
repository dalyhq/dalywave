using System.Runtime.InteropServices.WindowsRuntime;
using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace DalyWave;

static partial class Dialogs {
    /// <summary>«Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет</summary>
    private static Layer Problem(AppModel app) => Panel(L("components.settings.Problem.title"), s => {
        const string key = "components.settings.Problem.";
        var (text, busy, shot) = (new State<string>(""), new State<bool>(), new State<Shot?>(null));
        async void Send() {
            busy.Value = true;
            try {
                await app.Core.Run("POST", "/api/problems", Json.Node(new Letter(text.Value.Trim(), DalyWave.About.Version, DalyWave.About.System, Steps.Place, Steps.All, shot.Value?.Data)));
                s.Close(); app.Show(key + "sent", icon: "check");
            } catch (CoreError) { app.Show(key + "failed", error: true); }
            busy.Value = false;
        }
        async void Attach() {
            if (await Files.One([.. Files.Images, ".bmp"]) is not { } f) return;
            if (await Shot.Of(f) is { } x) shot.Value = x; else app.Show(key + "shotFailed", error: true);
        }
        return Column(18,
            Field(text, L(key + "what"), L(key + "hint"), limit: 2000, lines: 5, focus: true),
            Live(() => shot.Value is { } x
                ? Row(14, new Border { Width = x.Width, Height = x.Height, CornerRadius = new(8), Background = new ImageBrush { ImageSource = x.Small, Stretch = Stretch.UniformToFill } }.Named(L(key + "shotAlt")), TextButton(L(key + "shotRemove"), () => shot.Value = null, quiet: true))
                : TextButton(L(key + "shot"), Attach, Ic.image)),
            Txt(L(key + (app.Me?.Problems == ProblemReaders.Developers && app.Account?.ShareProblems != false ? "toDevelopers" : "toAdmin")), 13, color: Ink.Text3),
            Live(() => shot.Value != null, on => on ? Txt(L(key + "shotNote"), 13, color: Ink.Text3) : null),
            Solid(L(key + "send"), Send).Wait(() => busy.Value).When(() => text.Value.Trim().Length > 0));
    }, 480);

    /// <summary>Снимок: base64 и он же маленькой картинкой</summary>
    private sealed record Shot(string Data, BitmapImage Small, double Width, double Height) {
        /// <summary>Небольшой JPEG без сведений о съёмке; null — не картинка</summary>
        public static async Task<Shot?> Of(string file) {
            try {
                using var from = await Stream(await File.ReadAllBytesAsync(file));
                var d = await BitmapDecoder.CreateAsync(from);
                var k = Math.Min(1, 1600.0 / Math.Max(d.PixelWidth, d.PixelHeight));
                var (w, h) = (Math.Max(1, (uint)(d.PixelWidth * k)), Math.Max(1, (uint)(d.PixelHeight * k)));
                var fit = new BitmapTransform { ScaledWidth = w, ScaledHeight = h, InterpolationMode = BitmapInterpolationMode.Fant };
                var px = await d.GetPixelDataAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, fit, ExifOrientationMode.RespectExifOrientation, ColorManagementMode.ColorManageToSRgb);
                // Размер задают до поворота, а картинка приходит уже повёрнутой
                if (d.OrientedPixelWidth != d.PixelWidth) (w, h) = (h, w);
                using var to = new InMemoryRandomAccessStream();
                var e = await BitmapEncoder.CreateAsync(BitmapEncoder.JpegEncoderId, to, new BitmapPropertySet { { "ImageQuality", new BitmapTypedValue(0.85f, PropertyType.Single) } });
                e.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, w, h, 96, 96, px.DetachPixelData());
                await e.FlushAsync();
                var data = new byte[to.Size];
                to.Seek(0);
                await to.ReadAsync(data.AsBuffer(), (uint)data.Length, InputStreamOptions.None);
                var part = Math.Min(1, Math.Min(160.0 / w, 120.0 / h));
                var small = new BitmapImage { DecodePixelType = DecodePixelType.Logical, DecodePixelWidth = Math.Max(1, (int)Math.Ceiling(w * part)) };
                using var ready = await Stream(data);
                await small.SetSourceAsync(ready);
                return new(Convert.ToBase64String(data), small, w * part, h * part);
            } catch (Exception) { return null; }
        }
        private static async Task<InMemoryRandomAccessStream> Stream(byte[] data) {
            var s = new InMemoryRandomAccessStream();
            await s.WriteAsync(data.AsBuffer());
            s.Seek(0);
            return s;
        }
    }
}
