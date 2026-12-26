using DalyWave.Ui;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;

namespace DalyWave;

/// <summary>Мини-плеер: маленькое окно поверх всех. Тянется за любое пустое место; закрыли — вернулось главное</summary>
sealed class MiniWindow(AppModel app) {
    private Window? window;
    private Owner? owner;
    public Window? Window => window;
    private readonly State<bool> shown = new();
    public bool Shown => shown.Value;
    private const int Wide = 360, Tall = 134;

    public void Toggle() { if (Quiet(() => Shown)) Close(); else Open(); }
    public void Open() {
        if (app.Phase != Phase.Ready) return;
        Make();
        window!.AppWindow.Show(); window.Activate();
        shown.Value = true;
        App.Now.Window.Keep(); App.Now.Window.Vanish();
        app.Core.Signal("visible", true);
    }
    /// <summary>Вернуться в главное окно</summary>
    public void Close() { Hide(); App.Now.Window.Summon(); }
    public void Hide() { if (window == null || !Quiet(() => Shown)) return; var p = window.AppWindow.Position; app.Prefs.Store["mini"] = $"{p.X},{p.Y}"; window.AppWindow.Hide(); shown.Value = false; }

    private void Make() {
        if (window != null) return;
        var w = window = new Window { Title = Places.Name, ExtendsContentIntoTitleBar = true };
        if (File.Exists(Places.Asset("DalyWave.ico"))) w.AppWindow.SetIcon(Places.Asset("DalyWave.ico"));
        var face = OverlappedPresenter.Create();
        (face.IsAlwaysOnTop, face.IsResizable, face.IsMaximizable, face.IsMinimizable) = (true, false, false, false);
        face.SetBorderAndTitleBar(true, false);
        w.AppWindow.SetPresenter(face);
        w.AppWindow.IsShownInSwitchers = true;
        w.AppWindow.Closing += (_, e) => { e.Cancel = true; Close(); };
        var d = App.Now.Window.Dots;
        // Не ResizeClient: он прибавил бы высоту заголовка, которого у этого окна нет
        w.AppWindow.Resize(new((int)(Wide * d), (int)(Tall * d)));
        var area = DisplayArea.GetFromWindowId(App.Now.Window.AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        var at = app.Prefs.Store["mini"].Str()?.Split(',').Select(s => int.TryParse(s, out var n) ? n : 0).ToArray() is [var x, var y] && DisplayArea.GetFromPoint(new(x + 40, y + 40), DisplayAreaFallback.None) != null
            ? new PointInt32(x, y) : new PointInt32(area.X + area.Width - w.AppWindow.Size.Width - (int)(24 * d), area.Y + (int)(24 * d));
        w.AppWindow.Move(at);
        owner = new Owner(null, () => Effect(() => Words.Version, _ => w.Content = View()));
    }
    private Grid View() {
        var p = app.Player;
        var over = new State<bool>();
        bool Has() => p.Track != null;
        var back = SignButton(Ic.expand, L("pages.mini.back"), Close, 14, 28, Ink.Text2).Right().Top();
        var words = Column(1, Txt(() => p.Track?.FullTitle ?? L("pages.mini.nothing"), 15, Weight.Semi, lines: 1), Txt(() => p.Track?.ArtistLine ?? "", 13, color: Ink.Text2, lines: 1)).Margin(right: 30);
        var keys = Row(6, Dock.Move(app, Ic.previous, "pages.mini.prev", p.Previous, 18, 34), SignButton(() => p.IsPlaying ? Ic.pause : Ic.play, () => L(p.IsPlaying ? "pages.mini.pause" : "pages.mini.play"), p.PlayPause, size: 22, side: 36), Dock.Move(app, Ic.next, "pages.mini.next", p.Next, 18, 34)).Margin(left: -8).Bind(k => k.Opacity = Has() ? 1 : 0.4);
        // Пустое место двигает окно; кнопки и полоса лежат выше него
        var grip = new Border { Background = Ink.Clear };
        var body = Column(4, Row(14, Cover(() => p.Track?.Album?.Image, 76, 8), Column(6, words, keys).Grow()), LineScrubber()).Margin(14, 14, 14, 8);
        body.Background = null;
        var g = Box(grip, body, back.Margin(right: 8, top: 8).Bind(b => b.Opacity = over.Value ? 1 : 0));
        g.Background = Ink.Bar;
        g.PointerEntered += (_, _) => over.Value = true; g.PointerExited += (_, _) => over.Value = false;
        g.PointerPressed += (_, e) => { if (!e.GetCurrentPoint(g).Properties.IsLeftButtonPressed) return; ReleaseCapture(); SendMessage(WinRT.Interop.WindowNative.GetWindowHandle(window!), 0xA1, 2, 0); };
        g.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Space) { e.Handled = true; p.PlayPause(); } else if (e.Key == Windows.System.VirtualKey.Escape) { e.Handled = true; Close(); } };
        return g.Bind(x => { _ = Ink.Main.Accent.Color; x.RequestedTheme = Ink.Main.Dark ? ElementTheme.Dark : ElementTheme.Light; });
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool ReleaseCapture();
    [System.Runtime.InteropServices.DllImport("user32.dll", EntryPoint = "SendMessageW")] private static extern nint SendMessage(nint window, uint message, nint a, nint b);
}
