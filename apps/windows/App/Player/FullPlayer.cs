using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace DalyWave;

/// <summary>Плеер во всё окно: слева обложка и управление, справа текст, очередь или сведения о треке</summary>
static class FullPlayer {
    public static FrameworkElement Make(AppModel app) {
        var (p, r) = (app.Player, app.Router);
        var size = new Space();
        // Клип для этой песни и следующей: он начинается вместе с ней
        Launch(() => (p.Track?.Id, (p.Queue.Manual.FirstOrDefault() ?? p.Queue.Upcoming.FirstOrDefault())?.Track.Id), async (_, stop) => await app.Motion.Load(((Track?[])[p.Track, (p.Queue.Manual.FirstOrDefault() ?? p.Queue.Upcoming.FirstOrDefault())?.Track]).OfType<Track>(), stop));

        var art = Art(app);
        var title = Title(app);
        var left = Column(0, art, title.Margin(top: 26), Live(() => app.Prefs.Scrubber, _ => WaveScrubber()).Margin(top: 20), Controls(app).Margin(top: 10)).Center().Mid();
        left.Context(() => Dock.PlayerMenu(app));
        // Низкое окно: сначала уступает обложка, управление остаётся на месте
        Effect(() => (size.Width, size.Height), k => { var side = Math.Max(140, Math.Min(400, Math.Min(k.Width * 0.33, k.Height - 370))); (art.Width, art.Height) = (side, side); left.Width = Math.Max(side, 300); });

        var tabs = TextTabs([(PlayerPane.Lyrics, L("player.lyrics")), (PlayerPane.Queue, L("player.queue")), (PlayerPane.About, L("player.about"))], () => r.Pane, v => r.Pane = v);
        var pane = Live(() => r.Pane, k => k switch { PlayerPane.Queue => QueueView.Make(app), PlayerPane.About => Scroll(Dialogs.About(app, () => p.Track).Margin(0, 14, 14, 20)), _ => LyricsView.Make(app) }, fade: true);
        var right = new Grid { RowDefinitions = { new() { Height = GridLength.Auto }, new() { Height = new(1, GridUnitType.Star) } }, MaxWidth = 520, VerticalAlignment = VerticalAlignment.Center };
        Grid.SetRow(pane, 1); right.Children.Add(tabs); right.Children.Add(pane);
        right.Bind(x => x.Height = Math.Max(200, Math.Min(680, size.Height * 0.78)));

        var g = new Grid { ColumnDefinitions = { new() { Width = new(1, GridUnitType.Star) }, new() { Width = new(1, GridUnitType.Star) } } };
        g.Bind(x => { x.ColumnSpacing = size.Width * 0.06; x.Padding = new(size.Width * 0.05, 24, size.Width * 0.05, 40); });
        Grid.SetColumn(right, 1);
        g.Children.Add(left); g.Children.Add(right);

        var close = SignButton(Ic.down, L("player.collapse"), () => r.Player = false, 20, 44, Ink.Text2).Left().Bottom().Margin(left: 14, bottom: 12);
        var end = Row(6, Output(app), VolumeLine(), Dock.PlayerMore(app, 40, Ink.Text2)).Right().Bottom().Margin(right: 16, bottom: 14);
        var all = Box(Background(app, WaveLayout.Stage), g, close, end);
        all.SizeChanged += (_, e) => (size.Width, size.Height) = (e.NewSize.Width, e.NewSize.Height);
        // Нажатия не проваливаются на то, что под плеером
        all.Background = Ink.Page;
        return all.Named(L("player.region"));
    }

    /// <summary>Размытая обложка и свет волны поверх</summary>
    public static Grid Background(AppModel app, WaveLayout layout) {
        var p = app.Player;
        var clip = Live(() => app.Prefs.Clip is ClipStyle.Backdrop or ClipStyle.Cinema && app.Motion.Clip(p.Track) is { } c ? (c, app.Prefs.Clip) : ((ClipNow, ClipStyle)?)null, k => k is not { } x ? null
            : Box(Loop(x.Item1.Url, () => p.IsPlaying, () => x.Item1.Seconds(p.PositionMs)), Plate(null, Ink.Of(Ink.Black(x.Item2 == ClipStyle.Cinema ? 0.1 : 0.45)))));
        return Box(Plate(null, Ink.Page), Backdrop(() => p.Track?.Album?.Image?.Small), clip, new WaveView(layout, () => App.Now.Window.Front, additive: true).Fade(0.55), Shade(Ink.Page, true, (0, 0.25), (0.3, 0), (0.66, 0.55), (1, 0.92)));
    }

    private static Grid Art(AppModel app) {
        var p = app.Player;
        Func<double?> Follow(ClipNow c) => () => c.Seconds(p.PositionMs);
        var cover = Cover(() => p.Track?.Album?.Image, 0, 8);
        var live = Live(() => (clip: app.Motion.Clip(p.Track), moving: app.Motion.Cover(p.Track), app.Prefs.Clip), k => k switch {
            { clip: { } c, Clip: ClipStyle.Square } => Loop(c.Url, () => p.IsPlaying, Follow(c), 8),
            { clip: { } c, Clip: ClipStyle.Wide } => Box(Plate(null, Ink.Page, 8), Loop(c.Url, () => p.IsPlaying, Follow(c), 8, Stretch.Uniform)),
            { clip: not null, Clip: ClipStyle.Cinema } => null,
            { moving: { } m } => Loop(m, () => p.IsPlaying, null, 8), _ => null,
        });
        cover.ShowIf(() => app.Prefs.Clip != ClipStyle.Cinema || app.Motion.Clip(p.Track) == null);
        var g = Box(cover, live);
        g.ScaleTransition = Calm ? null : new Vector3Transition { Duration = TimeSpan.FromMilliseconds(420) };
        g.SizeChanged += (_, e) => g.CenterPoint = new((float)e.NewSize.Width / 2, (float)e.NewSize.Height / 2, 0);
        return g.Bind(x => x.Scale = p.IsPlaying ? new(1, 1, 1) : new(0.94f, 0.94f, 1)).Center();
    }

    private static Flex Title(AppModel app) {
        var p = app.Player;
        var name = Head("", 26, Weight.Bold, 2).Bind(t => t.Text = p.Track?.FullTitle ?? "");
        var artist = new Press(() => {
            if (p.Track is not { Artists.Count: > 0 } x) return;
            app.Router.Go(new Route.Artist(x.Artists[0].Id));
        }, Txt(() => p.Track?.ArtistLine ?? "", 17, color: Ink.Text2, lines: 1)) { Lit = Lit.None, HorizontalAlignment = HorizontalAlignment.Left }.Bind(b => b.Label = p.Track?.ArtistLine ?? "");
        artist.Context(() => [.. p.Track?.Artists.Select(a => new Item(a.Name, () => app.Router.Go(new Route.Artist(a.Id)), Ic.person)) ?? []]);
        var line = Live(() => p.Status(), s => s == null ? artist : Txt(s, 15, color: Ink.Accent, lines: 2));
        // Почему волна поставила этот трек
        var why = Txt(() => p.Wave.Active && p.Status() == null ? Why(p.Current?.Reason) ?? "" : "", 13, color: Ink.Text3, lines: 1);
        why.ShowIf(() => why.Text.Length > 0 && p.Wave.Active && Why(p.Current?.Reason) != null);
        return Row(12, Column(3, name, line, why).Grow(), SignButton(Ic.dislike, L("player.dislike"), () => p.Dislike(), 22, 40, Ink.Text2).ShowIf(() => p.Wave.Active), Dock.Heart(app, 23, 40));
    }
    /// <summary>Сервер пишет причину по-русски; на другом языке незнакомая подпись хуже, чем никакой</summary>
    public static string? Why(string? s) {
        if (s == null || Code == "ru") return s;
        var key = s switch { "Давно не слушали" => "forgotten", "Новинка из подписок" => "newFollowed", "Вы часто слушаете" => "often", "Из любимого" => "favorite", "Популярное у слушателей" => "popular", "Редкая находка" => "rare", "Новое для тебя" => "newToYou", _ => null };
        return key != null && Has($"wave.why.{key}") ? L($"wave.why.{key}") : null;
    }

    public static Flex Controls(AppModel app) {
        var p = app.Player;
        var shuffle = SignButton(() => p.Now.Shuffle == ShuffleMode.Smart ? Ic.sparkle : Ic.shuffle, () => L(p.Wave.Active ? "player.shuffleInWave" : p.Now.Shuffle switch { ShuffleMode.Smart => "player.shuffleSmart", ShuffleMode.On => "player.shuffleOff", _ => "player.shuffleOn" }), () => p.Shuffle(), () => p.Now.Shuffle != ShuffleMode.Off, 20, 44, color: Ink.Text3).Bind(b => { b.IsEnabled = !p.Wave.Active; b.Opacity = p.Wave.Active ? 0.35 : 1; });
        var repeat = SignButton(() => p.Now.Repeat == LoopMode.One ? Ic.repeatOne : Ic.repeat, () => L(p.Now.Repeat switch { LoopMode.Off => "player.repeatAll", LoopMode.All => "player.repeatOne", _ => "player.repeatOff" }), () => p.Loop(), () => p.Now.Repeat != LoopMode.Off, 20, 44, color: Ink.Text3);
        return Row(0, shuffle, Spring(), Dock.Move(app, Ic.previous, "player.prev", p.Previous, 28, 56), Spring(), PlayCircle(() => p.IsPlaying, p.Toggle, 76, () => p.IsPlaying && (p.Now.Buffering || p.Now.Pending != null)), Spring(),
            Dock.Move(app, Ic.next, "player.next", () => { WaveEngine.Shared.Skip(); p.Next(); }, 28, 56), Spring(), repeat);
    }
    /// <summary>Где играет: имя устройства или вывода звука</summary>
    private static Press Output(AppModel app) {
        var p = app.Player;
        var (sign, words) = (Sign(Ic.speaker, 18, Ink.Text2).Mid(), Txt("", 14, Weight.Medium, Ink.Text2, 1).Mid());
        return new Press(() => app.Router.Sheet = new Sheet.Devices(), Row(8, sign, words.Max(200)).Mid()) { Lit = Lit.None, Height = 40, Padding = Pads(8, 0) }.Bind(b => {
            var far = p.Now.Device.Mirrored;
            var name = far ? p.Now.Device.Name : p.Output?.Name;
            (sign.Icon, words.Text) = (far ? Dock.Device(p.Now.Device.Kind) : DevicesSheet.Icon(p.Output?.Kind), name ?? L("player.devices"));
            sign.Color = words.Foreground = far ? Ink.Accent : Ink.Text2; b.Label = $"{L("player.devices")}: {name}";
        });
    }
}
