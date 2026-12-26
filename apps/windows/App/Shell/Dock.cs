using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Панель плеера во всю ширину: слева — что играет, посередине — управление и полоса, справа — текст, очередь, устройства и громкость</summary>
static class Dock {
    public static FrameworkElement Make(AppModel app) {
        var (p, r) = (app.Player, app.Router);
        var cover = Cover(() => p.Track?.Album?.Image, 52, 6);
        var name = Txt(() => p.Track?.FullTitle ?? "", 14, Weight.Medium, lines: 1);
        var line = Txt("", 13, lines: 1).Bind(t => { var s = p.Status(true); t.Text = s ?? p.Track?.ArtistLine ?? ""; t.Foreground = s == null ? Ink.Text3 : Ink.Accent; });
        var open = new Press(() => r.Player = true, Row(12, cover, Column(1, name, line).Grow()).Mid()) { Lit = Lit.None, Radius = 6 }.Bind(b => b.Label = $"{L("player.expand")}. {p.Track?.FullTitle}, {p.Track?.ArtistLine}");
        open.Context(() => PlayerMenu(app));
        var left = Row(8, open.Grow(), Heart(app, 19, 36));

        var mid = Column(2, Row(18, Move(app, Ic.previous, "player.prev", p.Previous), PlayCircle(() => p.IsPlaying, p.Toggle, 38, () => p.Now.Buffering && p.Now.Pending == null && p.IsPlaying), Move(app, Ic.next, "player.next", () => { WaveEngine.Shared.Skip(); p.Next(); })).Center(), LineScrubber());

        Press Side(string icon, string label, PlayerPane pane) => SignButton(icon, L(label), () => { r.Pane = pane; r.Player = true; }, 19, 36, Ink.Text2);
        var volume = VolumeLine();
        var right = Row(2, Side(Ic.lyrics, "player.lyrics", PlayerPane.Lyrics), Side(Ic.queue, "player.queue", PlayerPane.Queue), Devices(app), volume, PlayerMore(app, 36, Ink.Text2)).Right();

        var g = new Grid { Height = Metrics.Dock, ColumnSpacing = 24, Padding = new(20, 0, 16, 0) };
        for (var i = 0; i < 3; i++) g.ColumnDefinitions.Add(new());
        // В узком окне уступает полоска громкости: остаётся её кнопка и Ctrl+↑↓, а название видно всегда
        var all = new Border { Child = g, Background = Ink.Bar, BorderBrush = Ink.Hair, BorderThickness = new(0, 1, 0, 0) };
        all.SizeChanged += (_, e) => {
            var w = Math.Max(520, e.NewSize.Width - 84);
            var slim = e.NewSize.Width < 960;
            ((Panel)volume).Children[^1].Visibility = slim ? Visibility.Collapsed : Visibility.Visible;
            var side = Math.Max(slim ? 188 : 280, (w - 560) / 2);
            var name = Math.Clamp(w - side - (slim ? 250 : 320), 120, Math.Max(side, 260));
            if (g.ColumnDefinitions[0].Width.Value == name && g.ColumnDefinitions[2].Width.Value == side) return;
            (g.ColumnDefinitions[0].Width, g.ColumnDefinitions[1].Width, g.ColumnDefinitions[2].Width) = (new(name), new(w - side - name), new(side));
        };
        var center = new Amid { Most = 560, Children = { mid.Mid() } };
        Grid.SetColumn(center, 1); Grid.SetColumn(right.Mid(), 2);
        g.Children.Add(left.Mid()); g.Children.Add(center); g.Children.Add(right);
        return all.Named(L("player.panel"));
    }

    // Те же кнопки — в панели и в полном плеере

    public static Press Move(AppModel app, string icon, string label, Action run, double size = 20, double side = 38) => SignButton(icon, L(label), run, size, side);
    public static Press Heart(AppModel app, double size = 20, double side = 40) {
        var p = app.Player;
        bool On() => p.Track is { } x && app.Library.IsLiked(x);
        return SignButton(() => On() ? Ic.heartFill : Ic.heart, () => L(On() ? "player.unlike" : "player.like"), () => { if (!Quiet(On)) WaveEngine.Shared.Like(); p.Like(); }, On, size, side, color: Ink.Text2);
    }
    /// <summary>«Подключить»: где играет музыка и куда её перевести. Играет не здесь — значок цветной</summary>
    public static Press Devices(AppModel app, double side = 36) => SignButton(() => Output(app), () => L("player.devices"), () => app.Router.Sheet = new Sheet.Devices(), () => app.Player.Now.Device.Mirrored, 19, side, color: Ink.Text2);
    public static string Output(AppModel app) => app.Player.Now.Device is { Mirrored: true, Kind: var k } ? Device(k) : app.Player.Output?.Kind switch { "bluetooth" => Ic.bluetooth, "headphones" => Ic.headphones, _ => Ic.devices };
    public static string Device(ConnectKind? k) => k switch { ConnectKind.Phone => Ic.phone, ConnectKind.Tablet => Ic.tablet, ConnectKind.Desktop => Ic.computer, ConnectKind.Laptop => Ic.laptop, ConnectKind.Tv => Ic.tv, ConnectKind.Web => Ic.browser, _ => Ic.computer };
    /// <summary>Меню того, что играет; луна вместо точек — идёт таймер сна</summary>
    public static Press PlayerMore(AppModel app, double side = 40, Microsoft.UI.Xaml.Media.Brush? color = null) {
        Press? b = null;
        b = SignButton(() => app.Player.Sleep.Timer != null ? Ic.moonFill : Ic.more, () => L("common.more"), () => Menu(b!, PlayerMenu(app), end: true), () => app.Player.Sleep.Timer != null, 19, side, color: color);
        return b;
    }
    public static List<Item> PlayerMenu(AppModel app) {
        var p = app.Player;
        if (p.Track is not { } x) return [];
        var more = new List<Item>();
        if (p.Now.Versions is { } v && v.Options.Count > 1) more.Add(new(L("versions.label"), icon: Ic.versions) { Inside = [.. v.Options.Select(k => new Item(L($"versions.{k.Word()}"), () => p.Version(k)) { On = v.Kind == k })] });
        more.Add(new(L("sound.eq"), () => app.Router.Go(new Route.Page(SettingsPage.Equalizer)), Ic.equalizer));
        if (p.Wave.Active) more.AddRange([new(L("player.moreLike"), p.More, Ic.sparkle), new(L("player.notNowLabel"), p.NotNow, Ic.clock)]);
        more.Add(new(L("party.title"), () => { app.Router.Sheet = null; app.Router.Party = true; }, Ic.party));
        more.Add(new(L("mac.mini"), App.Now.Mini.Toggle, Ic.mini));
        return Menus.Track(x, inPlayer: true, extras: more);
    }
}
