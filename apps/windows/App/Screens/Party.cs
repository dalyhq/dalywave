using System.Runtime.InteropServices;
using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;

namespace DalyWave;

/// <summary>Режим вечеринки — сцена для телевизора и проектора: волна, обложка, крупно песня, текст, что дальше и QR для гостей.
/// Читается с дивана, поэтому все размеры — от высоты экрана. Кнопки прячутся сами</summary>
static class PartyScreen {
    [DllImport("kernel32.dll")] private static extern uint SetThreadExecutionState(uint flags);

    public static FrameworkElement Make(AppModel app) {
        var (p, window) = (app.Player, App.Now.Window);
        var (size, awake) = (new Space(), new State<bool>(true));
        var lyrics = Fetch<TrackLyrics>(() => p.Track is { } x ? $"/api/tracks/{x.Id}/lyrics" : null);
        bool Has() => lyrics.Value is { } l && l.TrackId == p.Track?.Id && (l.Kind == LyricsKind.Synced && l.Lines.Count > 0 || l.Kind == LyricsKind.Plain && l.Plain is { Length: > 0 });
        double U() => Math.Round(size.Height / 100, 1);
        _ = app.Party.Open();
        // Пока идёт сцена, экран не гаснет, а окно — во весь экран; потом всё как было
        SetThreadExecutionState(0x80000003);
        var opened = !window.Full;
        if (opened) window.Full = true;
        OnGone(() => { SetThreadExecutionState(0x80000000); if (opened) window.Full = false; });

        var stirred = 0L;
        void Stir() { awake.Value = true; stirred = Environment.TickCount64; }
        Stir();
        Launch(async stop => { while (true) { await Task.Delay(300, stop); if (Environment.TickCount64 - stirred > 3500 && !App.Now.Sheets.Any) awake.Value = false; } });

        // Сцена. Стоит тексту появиться — обложка уступает ему место
        var stage = Live(() => (p.Track, Lyrics: Has(), U: U()), k => {
            var u = k.U;
            if (k.Track is not { } x) return Column(u * 2, Txt(L("pages.party.silenceTitle"), u * 7.4, Weight.Bold, Ink.Snow, middle: true), Txt(L("pages.party.silenceHint"), u * 3.6, color: Ink.Text2, middle: true)).Center().Mid();
            var beside = k.Lyrics;
            var words = Column(u * 1.4, Txt(x.FullTitle, u * (beside ? 5 : 7.4), Weight.Bold, Ink.Snow, 3), Txt(x.ArtistLine, u * (beside ? 3 : 3.6), Weight.Medium, Ink.Text2, 2), Live(() => app.Jam.AddedBy(x.Id), by => by == null ? null : Txt(L("pages.party.addedBy", ("name", by)), u * 2.4, color: Ink.Text2)));
            var cover = Cover(x.Album?.Image, u * (beside ? 40 : 46), u * 1.2);
            if (!beside) { var one = new Grid { ColumnSpacing = u * 5, ColumnDefinitions = { new() { Width = GridLength.Auto }, new() { Width = new(1, GridUnitType.Star) } }, Children = { cover, words.Mid() } }; Grid.SetColumn(words, 1); return one.Mid(); }
            var text = LyricsView.Make(app, u * 4.6); Grid.SetColumn(text, 1);
            return new Grid { ColumnSpacing = u * 7, ColumnDefinitions = { new() { Width = new(u * 52) }, new() { Width = new(1, GridUnitType.Star) } }, Children = { Column(u * 3, cover, words).Mid(), text } };
        }, fade: true);

        // Внизу: что дальше, кто в гостях и QR «Добавить трек»
        var next = Live(() => ((p.Queue.Manual.FirstOrDefault() ?? p.Queue.Upcoming.FirstOrDefault())?.Track, U()), k => {
            var (x, u) = k;
            if (x == null) return null;
            return Column(u * 1.2, Txt(L("pages.party.next"), u * 2, Weight.Medium, Ink.Text3), Row(u * 1.8, Cover(x.Album?.Image, u * 7.5, u * 0.8), Column(u * 0.4, Txt(x.FullTitle, u * 2.7, Weight.Semi, Ink.Snow, 1), Txt(() => app.Jam.AddedBy(x.Id) is { } by ? $"{x.ArtistLine} · {L("pages.party.addedBy", ("name", by))}" : x.ArtistLine, u * 2.1, color: Ink.Text2, lines: 1)).Grow()));
        }).Bottom();
        var guests = Live(() => (app.Jam.Jam, U()), k => {
            var (jam, u) = k;
            if (jam == null) return null;
            var names = Txt("", u * 2.1, Weight.Semi, lines: 2);
            names.TextAlignment = TextAlignment.Right;
            // Сначала те, кто сейчас со своим телефоном, — ярче
            var all = jam.Guests.OrderByDescending(g => g.Online).ToList();
            foreach (var (g, i) in all.Take(8).Select((g, i) => (g, i))) { if (i > 0) names.Inlines.Add(new Run { Text = " · ", Foreground = Ink.Text3 }); names.Inlines.Add(new Run { Text = g.Name, Foreground = g.Online ? Ink.Snow : Ink.Text3 }); }
            if (all.Count > 8) names.Inlines.Add(new Run { Text = $" +{all.Count - 8}", Foreground = Ink.Text3 });
            var url = jam.Url[(jam.Url.IndexOf("://") is >= 0 and var at ? at + 3 : 0)..];
            var about = Column(u * 0.4, Txt(L("pages.party.addTrack"), u * 2.7, Weight.Bold, Ink.Snow, 1), Txt(url, u * 1.8, color: Ink.Text3, lines: 1), all.Count == 0 ? null : names.Named(L("pages.party.guests")).Margin(top: u * 0.8)).Max(u * 60).Mid();
            foreach (var t in about.Children.OfType<TextBlock>()) t.HorizontalAlignment = HorizontalAlignment.Right;
            return Row(u * 2, about, Dialogs.QrView(jam.Url, u * 17));
        }).Bottom().Right();
        var deck = new Grid { ColumnDefinitions = { new() { Width = new(1, GridUnitType.Star) }, new() { Width = GridLength.Auto } }, ColumnSpacing = 40, Children = { next, guests } }; Grid.SetColumn(guests, 1);
        var g = new Grid { RowDefinitions = { new() { Height = new(1, GridUnitType.Star) }, new() { Height = GridLength.Auto } }, Children = { stage, deck } }; Grid.SetRow(deck, 1);
        g.Bind(x => { var u = U(); x.Padding = new(u * 7, u * 9, u * 7, u * 5); x.RowSpacing = u * 4; });

        Press Round(Func<string> icon, Func<string> label, Action run) => SignButton(icon, label, () => { run(); Stir(); }, size: 18, side: 46, fill: Ink.Fill2);
        Press? more = null;
        more = Round(() => Ic.sliders, () => L("pages.party.settings"), () => {
            var s = app.Party.Party?.Settings;
            Item Turn(string word, string field, bool on, bool can = true) => new(L($"pages.party.{word}"), () => _ = app.Party.Update(new() { [field] = !on })) { On = on, Enabled = can };
            Menu(more!, [Turn("energetic", "energetic", s?.Energetic ?? false), Turn("noRepeat", "noArtistRepeat", s?.NoArtistRepeat ?? true), Turn("dj", "dj", s?.Dj ?? true, p.Now.Device.Dj), Item.Line, new(L("pages.party.finish"), async () => { await app.Party.Update(new() { ["active"] = false }); app.Router.Party = false; }, Ic.stop) { Danger = true }], end: true);
        });
        // В окне кнопки Windows справа сверху: свои — под ними, во весь экран — у края
        var tools = Row(10, Soft(L("pages.party.playHere"), p.PlayHere, Ic.speaker, compact: true).ShowIf(() => p.Now.Device.Mirrored), Round(() => p.Now.Playing ? Ic.pause : Ic.play, () => L(p.Now.Playing ? "common.pause" : "common.play"), p.PlayPause), Round(() => Ic.next, () => L("player.next"), p.Next), more,
            Round(() => window.Full ? Ic.collapse : Ic.expand, () => L(window.Full ? "pages.party.exitFull" : "pages.party.full"), () => window.Full = !window.Full), Round(() => Ic.close, () => L("pages.party.back"), () => app.Router.Party = false)).Right().Top();
        tools.OpacityTransition = Calm ? null : new ScalarTransition { Duration = TimeSpan.FromMilliseconds(300) };
        tools.Bind(t => { t.Margin = new(24, window.Full ? 16 : Metrics.Cap + 6, 24, 0); t.Opacity = awake.Value ? 1 : 0; t.IsHitTestVisible = awake.Value; });

        var scene = new Stage { Background = Ink.Hex(0), Children = { new WaveView(WaveLayout.Stage, () => App.Now.Window.Front).Fade(0.75), g, tools } };
        scene.Bind(s => s.Hide(!awake.Value));
        scene.SizeChanged += (_, e) => (size.Width, size.Height) = (e.NewSize.Width, e.NewSize.Height);
        Windows.Foundation.Point last = default;
        scene.AddHandler(UIElement.PointerMovedEvent, new Microsoft.UI.Xaml.Input.PointerEventHandler((_, e) => { var at = e.GetCurrentPoint(scene).Position; if (Math.Abs(at.X - last.X) + Math.Abs(at.Y - last.Y) > 2) { last = at; Stir(); } }), true);
        scene.AddHandler(UIElement.PointerPressedEvent, new Microsoft.UI.Xaml.Input.PointerEventHandler((_, _) => Stir()), true);
        return scene.Named(L("pages.party.title"));
    }
    /// <summary>Вместе с кнопками прячется и курсор</summary>
    private sealed partial class Stage : Grid {
        private static readonly Lazy<Microsoft.UI.Input.InputCursor> arrow = new(() => Microsoft.UI.Input.InputSystemCursor.Create(Microsoft.UI.Input.InputSystemCursorShape.Arrow));
        public void Hide(bool on) { if (on) { var gone = Microsoft.UI.Input.InputSystemCursor.Create(Microsoft.UI.Input.InputSystemCursorShape.Arrow); gone.Dispose(); ProtectedCursor = gone; } else ProtectedCursor = arrow.Value; }
    }
}
