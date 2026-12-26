using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace DalyWave;

/// <summary>«Итоги года»: истории во весь экран — волна цвета обложек, музыка года, картинка для друзей</summary>
static class RewindScreen {
    private enum Slides { Intro, Minutes, Days, First, Tracks, Toy, Artists, Albums, Sound, Discoveries, Personality, Summary, Wave, More, Empty }
    private sealed record Story(Slides Kind, int Ms, ImageSet? Image);
    private static string W(string key, params (string, string)[] args) => L("lib.rewind." + key, args);

    private static List<Story> Stories(Rewind r) {
        if (r.Plays == 0) return [new(Slides.Empty, 8000, null)];
        var (al, top) = (r.TopAlbums.Select(x => x.Album.Image).ToList(), r.TopTracks.FirstOrDefault()?.Track.Album?.Image);
        ImageSet? A(int i) => (i < al.Count ? al[i] : al.FirstOrDefault()) ?? top;
        List<Story> s = [new(Slides.Intro, 6000, A(0)), new(Slides.Minutes, 8000, A(1)), new(Slides.Days, 8000, r.TopDay?.Track?.Album?.Image ?? A(2))];
        if (r.FirstTrack is { } f) s.Add(new(Slides.First, 7000, f.Track.Album?.Image));
        if (r.TopTracks.Count > 0) s.Add(new(Slides.Tracks, 9000, top));
        if (r.TrackOfYear is { } y) s.Add(new(Slides.Toy, 8000, y.Track.Album?.Image));
        if (r.TopArtists.Count > 0) s.Add(new(Slides.Artists, 9000, r.TopArtists[0].Artist.Image));
        if (al.Count > 0) s.Add(new(Slides.Albums, 8000, A(0)));
        s.AddRange([new(Slides.Sound, 8000, A(3)), new(Slides.Discoveries, 8000, r.Discoveries.FirstOrDefault()?.Artist.Image ?? A(4)), new(Slides.Personality, 8000, r.TopArtists.Skip(1).FirstOrDefault()?.Artist.Image ?? A(1)),
            new(Slides.Summary, 12_000, r.TopArtists.FirstOrDefault()?.Artist.Image ?? A(0)), new(Slides.Wave, 8000, A(2)), new(Slides.More, 12_000, A(4))]);
        return s;
    }

    public static UIElement Make(int? year) => With(Ink.Dark, () => {
        var (app, place, window) = (App.Now.Model, Here<Place>(), App.Now.Window);
        var (core, p) = (app.Core, app.Player);
        var (data, more, failed) = (new State<Rewind?>(null), new State<RewindMore?>(null), new State<bool>());
        var (index, elapsed, held, quiet) = (new State<int>(-1), new State<double>(), new State<bool>(), new State<bool>());
        var (list, cues, busy) = (new List<Story>(), new Dictionary<string, RewindCue>(), new State<bool>());
        var sounds = new State<bool>();

        void Gain(double v) => core.Send("player.previewControl", new JsonObject { ["gain"] = v });
        void Close() => app.Router.Pop();
        void Step(int d) { var i = index.Value + d; if (i >= list.Count) Close(); else if (i >= 0) index.Value = i; }
        async void Load() {
            failed.Value = false;
            try {
                var y = await core.Get<RewindYears>("/api/rewind");
                if (!y.Open) { Close(); return; }
                var n = year ?? (int)y.Current;
                var r = await core.Get<Rewind>($"/api/rewind/{n}");
                list = Stories(r);
                core.Send("api", new JsonObject { ["method"] = "POST", ["path"] = $"/api/rewind/{n}/seen" });
                if (await core.Maybe<RewindSoundtrack>($"/api/rewind/{n}/soundtrack") is { } s) { foreach (var c in s.Cues) cues.TryAdd(c.Slide, c); sounds.Value = cues.Count > 0; }
                (data.Value, index.Value) = (r, 0);
            } catch (CoreError) { failed.Value = data.Value == null; }
        }
        // Ход слайда: полоска, музыка, следующий. Окно спрятали — история ждёт
        Launch(() => (index.Value, place.Shown), async (k, stop) => {
            if (!k.Item2 || k.Item1 < 0) return;
            var s = list[k.Item1];
            elapsed.Value = 0;
            if (cues.GetValueOrDefault(s.Kind.ToString().ToLowerInvariant()) is { } c) _ = Play(c, stop);
            if (s.Kind == Slides.More && Quiet(() => more.Value) == null && Quiet(() => data.Value) is { } r) _ = Ask(r.Year);
            var last = Environment.TickCount64;
            while (elapsed.Value < s.Ms) {
                await Task.Delay(33, stop);
                var now = Environment.TickCount64;
                if (!held.Value && !busy.Value) elapsed.Value += now - last;
                last = now;
            }
            if (k.Item1 < list.Count - 1) Step(1);
        });
        async Task Play(RewindCue c, CancellationToken stop) { if (await p.Preview(c.Track, c.StartMs) && !stop.IsCancellationRequested) Gain(quiet.Value ? 0 : 1); }
        async Task Ask(long y) { more.Value = await core.Maybe<RewindMore>($"/api/rewind/{y}/more") ?? new(); }

        void Listen(string which) {
            if (data.Value is not { } r) return;
            if (which == "wave" && r.TopTracks.Count > 0) { p.StopPreview(false); p.StartWave(seed: new JsonObject { ["type"] = "track", ["id"] = r.TopTracks[0].Track.Id }, title: L("pages.rewind.waveTitle", ("year", $"{r.Year}"))); Close(); }
            else if (which == "more" && more.Value is { Items.Count: > 0 } m) { p.StopPreview(false); p.Play(m.Items, PlayFrom.Of(ContextType.Playlist, null, L("pages.rewind.moreTitle", ("year", $"{r.Year}")))); Close(); }
        }
        async void Keep(string? known, string path, JsonNode? body, string done, Action<string> set) {
            if (known != null) { Close(); app.Router.Go(new Route.Playlist(known)); return; }
            try { var made = await core.Api<PlaylistSummary>("POST", path, body); set(made.Id); app.Show(done, [("year", $"{data.Value!.Year}")], "check"); await app.Library.Load(); } catch (CoreError) { app.Show("pages.rewind.playlistFailed", error: true); }
        }
        void Save() { if (data.Value is { } r) Keep(r.PlaylistId, $"/api/rewind/{r.Year}/playlist", null, "pages.rewind.playlistSaved", id => data.Value = r with { PlaylistId = id }); }
        void SaveMore() { if (data.Value is { } r && more.Value is { } m) Keep(m.PlaylistId, $"/api/rewind/{r.Year}/more", new JsonObject { ["trackIds"] = Json.List(m.Items.Select(x => x.Id)) }, "pages.rewind.moreSaved", id => more.Value = m with { PlaylistId = id }); }
        async void Share() {
            if (data.Value is not { } r || busy.Value) return;
            busy.Value = true;
            try { var png = await Picture(app, r); var layer = Shown(app, png, $"DalyWave {r.Year}.png"); layer.Closed += () => busy.Value = false; } catch (Exception e) { App.Log(e); app.Show("pages.rewind.shareFailed", error: true); busy.Value = false; }
        }

        bool Key(VirtualKey k) { switch (k) { case VirtualKey.Right or VirtualKey.Down or VirtualKey.Space: Step(1); return true; case VirtualKey.Left or VirtualKey.Up: Step(-1); return true; default: return false; } }
        Effect(() => place.Shown, on => { if (on) window.Local = Key; else if (window.Local == Key) window.Local = null; });
        OnGone(() => { if (window.Local == Key) window.Local = null; p.StopPreview(); });
        Load();

        var back = Live(() => index.Value, i => i < 0 ? null : Back(list[i]), fade: true);
        // Правая сторона — дальше, левая треть — назад, держать — пауза
        var hands = new Grid { Background = Ink.Clear };
        var pressed = 0L;
        hands.PointerPressed += (_, e) => { hands.CapturePointer(e.Pointer); held.Value = true; pressed = Environment.TickCount64; Gain(quiet.Value ? 0 : 0.35); };
        void Up() { if (!held.Value) return; held.Value = false; Gain(quiet.Value ? 0 : 1); }
        hands.PointerReleased += (_, e) => { var quick = Environment.TickCount64 - pressed < 250; Up(); if (quick) Step(e.GetCurrentPoint(hands).Position.X < hands.ActualWidth * 0.32 ? -1 : 1); };
        hands.PointerCanceled += (_, _) => Up(); hands.PointerCaptureLost += (_, _) => Up();

        var bars = Live(() => list.Count > 0 && index.Value >= 0, on => {
            if (!on) return null;
            var g = new Grid { ColumnSpacing = 4, Height = 3 };
            for (var i = 0; i < list.Count; i++) {
                var n = i; g.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) });
                var scale = new ScaleTransform();
                var fill = new Border { Background = Ink.Snow, CornerRadius = new(1.5), RenderTransform = scale };
                fill.Bind(_ => scale.ScaleX = n < index.Value ? 1 : n == index.Value ? Math.Min(1, elapsed.Value / list[n].Ms) : 0);
                var one = Box(Plate(null, Ink.Of(Ink.White(0.28)), 1.5), fill); Grid.SetColumn(one, i); g.Children.Add(one);
            }
            return g.Bind(x => x.Named(L("pages.rewind.progress", ("n", $"{index.Value + 1}"), ("of", $"{list.Count}"))));
        });
        var tools = Row(0, Spring(), SignButton(() => quiet.Value ? Ic.muted : Ic.speaker, () => L(quiet.Value ? "pages.rewind.soundOn" : "pages.rewind.soundOff"), () => { quiet.Value = !quiet.Value; Gain(quiet.Value ? 0 : 1); }, size: 19, side: 44).ShowIf(() => sounds.Value), SignButton(Ic.close, L("pages.rewind.close"), Close, 18, 44));
        var page = Live(() => (index.Value, Data: data.Value, More: more.Value), k => k.Data is not { } r || k.Item1 < 0 ? null : Page(app, list[k.Item1].Kind, r, k.More, Share, Save, SaveMore, Listen).Max(560).FadeIn(420, 24));
        // Кнопки окна Windows — справа сверху: полоски и крестик начинаются под ними
        var body = new Grid { RowDefinitions = { new() { Height = GridLength.Auto }, new() { Height = GridLength.Auto }, new() { Height = new(1, GridUnitType.Star) } }, Padding = new(28, Metrics.Cap + 6, 28, 32), Children = { bars, tools, page } };
        Grid.SetRow(tools, 1); Grid.SetRow(page, 2);
        return Box(Plate(null, Ink.Hex(0)), back, hands, body, Live(() => failed.Value, f => f ? EmptyView(Ic.offline, L("pages.rewind.failed"), action: Soft(L("pages.rewind.retry"), Load, compact: true)) : null), Live(() => data.Value == null && !failed.Value, w => w ? LoadingView() : null));
    });

    private static Grid Back(Story s) => Box(Backdrop(() => s.Image?.Small, 0.58), new WaveView(WaveLayout.Stage, () => App.Now.Window.Front, additive: true).Fade(s.Kind == Slides.Summary ? 0.25 : 0.7), Shade(Ink.Hex(0), true, (0, 0.35), (0.4, 0), (1, 0.55)));

    // Слайды

    private static readonly SolidColorBrush soft = Ink.Of(Ink.White(0.78)), softer = Ink.Of(Ink.White(0.62));
    private static TextBlock Kicker(string s) => Txt(s, 16, Weight.Medium, softer);
    private static TextBlock Big(long n) => Txt(Num(n), 92, Weight.Bold, Ink.Snow, 1, digits: true, line: 1.05);
    private static TextBlock Title(string s) => Txt(s, 38, Weight.Bold, Ink.Snow, 3);
    private static TextBlock Sub(string s) => Txt(s, 19, color: soft);
    private static string Num(long n) => n.ToString("N0", Culture);
    private static string Percent(double v) => $"{(int)Math.Round(v * 100)}%";
    private static string Word(string k, long n) => L($"lib.rewind.word.{k}", n);
    private static string Count(string k, long n) => $"{Num(n)} {Word(k, n)}";
    private static string Day(string iso) => Format.Date(iso) is { } d ? L("format.date.dayMonth", ("d", $"{d.Day}"), ("month", L($"format.monthLong.{d.Month - 1}"))) : "";
    private static string Hour(string iso) => Format.Date(iso)?.ToString("t", Culture) ?? "";
    private static string Genre(RewindGenre g) => Format.Genre(g.Id) is var s && s == g.Id ? g.Name : s;
    private static UIElement Fact(string v, string label, string? more = null) => Column(2, Txt(v, 28, Weight.Bold, Ink.Snow), Txt(label, 15, color: softer), more == null ? null : Txt(more, 15, color: softer));
    private static UIElement Stat(string v, string label) => Column(2, Txt(v, 21, Weight.Semi, Ink.Snow, digits: true), Txt(label, 13, color: softer));
    private static UIElement Line(int? n, ImageSet? image, string a, string b, string end, bool round = false) => Row(14, n is { } i ? Txt($"{i}", 20, Weight.Bold, Ink.Snow, digits: true).Least(width: 24) : null, Cover(image, n == 1 ? 76 : 54, 6, round),
        Column(2, Txt(a, n == 1 ? 21 : 17, Weight.Semi, Ink.Snow, 1), Txt(b, 14, color: softer, lines: 1)).Grow(), Txt(end, 14, color: softer, lines: 1, digits: true));
    private static UIElement Song(Track x, string end = "") => Line(null, x.Album?.Image, x.Title, x.ArtistLine, end);
    private static IEnumerable<UIElement?> Poster(Track x, string? meta) => [Cover(x.Album?.Image, 260, 8), Title(x.Title), Sub(x.ArtistLine), meta == null ? null : Txt(meta, 16, color: softer)];
    private static UIElement Meter(string name, double v, double peak) {
        var line = new Border { Background = Ink.Snow, CornerRadius = new(2.5), Height = 5, HorizontalAlignment = HorizontalAlignment.Left };
        var room = new Grid { Children = { line } }; room.SizeChanged += (_, e) => line.Width = e.NewSize.Width * v / Math.Max(0.001, peak);
        return Column(6, Row(0, Txt(name, 17, Weight.Medium, Ink.Snow, 1).Grow(), Txt(Percent(v), 17, color: softer, digits: true)), room);
    }
    private static UIElement Columns(IReadOnlyList<double> all, double height, int bright, Func<int, string>? under, string label, bool middle) {
        var (g, peak) = (new Grid { ColumnSpacing = middle ? 4 : 7 }, Math.Max(0.0001, all.DefaultIfEmpty(0).Max()));
        for (var i = 0; i < all.Count; i++) {
            g.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) });
            var bar = Plate(null, Ink.Of(Ink.White(i == bright ? 1 : 0.45)), 3).Size(height: Math.Max(5, height * all[i] / peak)); bar.VerticalAlignment = middle ? VerticalAlignment.Center : VerticalAlignment.Bottom;
            var one = Column(8, bar, under == null ? null : Txt(under(i), 12, color: softer, middle: true)); one.VerticalAlignment = bar.VerticalAlignment;
            Grid.SetColumn(one, i); g.Children.Add(one);
        }
        return g.Named(label);
    }
    private static FrameworkElement Page(AppModel app, Slides kind, Rewind r, RewindMore? more, Action share, Action save, Action saveMore, Action<string> listen) {
        var name = app.User?.Name.Split(' ', StringSplitOptions.RemoveEmptyEntries).FirstOrDefault() ?? "";
        var persona = r.Personality;
        Press Do(string s, string icon, Action run, bool solid = false) => solid ? Solid(s, run, icon) : Soft(s, run, icon);
        string Whole() {
            var (d, h) = (r.Minutes / 1440, r.Minutes % 1440 / 60);
            return d >= 1 ? h > 0 ? W("and", ("a", Count("days", d)), ("b", Count("hours", h))) : Count("days", d) : Count("hours", Math.Max(1, (long)Math.Round(r.Minutes / 60.0)));
        }
        // Сверху — о чём слайд, снизу — само содержимое
        (IEnumerable<UIElement?> top, IEnumerable<UIElement?> rest) all = kind switch {
            Slides.Intro => ([], [Kicker(W(r.Complete ? "rewind" : "soFar")), Txt($"{r.Year}", 112, Weight.Bold, Ink.Snow, 1, line: 1.05), Sub(!r.Complete ? W("introSoFar") : name == "" ? W("introAnon") : W("intro", ("name", name)))]),
            Slides.Minutes => ([Kicker(W("minutesKicker")), Big(r.Minutes), Sub(W("nonstop", ("time", Whole())))], [Columns([.. r.Months.Select(m => (double)m.Minutes)], 170, r.Months.ToList().FindIndex(m => m.Minutes == r.Months.Max(x => x.Minutes)), i => L($"format.monthLong.{r.Months[i].Month - 1}")[..1].ToUpper(Culture), W("monthsLabel"), false)]),
            Slides.Days => ([Kicker(W("rhythm")), Big(r.Days), Sub($"{Word("daysWithMusic", r.Days)} {W("ofDays", ("n", Num(r.DaysInRange)))}")], [r.Streak is { } s ? Fact(Num(s.Days), W("wave.streak")) : null, r.TopDay is { } d ? Fact(Day(d.Date), W("wave.topDay"), W("topDayStats", ("min", Num(d.Minutes)), ("plays", Format.Count(d.Plays, "track")))) : null, r.TopDay is { Track: { } x } t ? Song(x, Count("times", t.TrackPlays)) : null]),
            Slides.First => ([Kicker(W("firstKicker", ("year", $"{r.Year}")))], r.FirstTrack is { } f ? Poster(f.Track, W("firstAt", ("day", Day(f.At)), ("time", Hour(f.At)))) : []),
            Slides.Tracks => ([Kicker(W("topTracks"))], r.TopTracks.Take(5).Select((x, i) => Line(i + 1, x.Track.Album?.Image, x.Track.Title, x.Track.ArtistLine, Count("times", x.Plays)))),
            Slides.Toy => ([Kicker(W("toyKicker"))], r.TrackOfYear is { } y ? [.. Poster(y.Track, null), Row(28, Stat(Num(y.Plays), W("timesAYear")), Stat(Day(y.FirstPlayed), W("firstTime")), Stat(W($"monthIn.{y.PeakMonth}"), W("mostOften")))] : []),
            Slides.Artists => ([Kicker(W("topArtist"))], r.TopArtists.Count == 0 ? [] : [Cover(r.TopArtists[0].Artist.Image, 190, round: true, symbol: Ic.person), Title(r.TopArtists[0].Artist.Name), Sub($"{Count("minutes", r.TopArtists[0].Minutes)} · {Count("plays", r.TopArtists[0].Plays)}"),
                .. r.TopArtists.Skip(1).Take(4).Select((a, i) => Row(0, Txt($"{i + 2}", 17, color: softer, digits: true).Least(width: 26), Txt(a.Artist.Name, 17, Weight.Medium, Ink.Snow, 1).Grow(), Txt($"{Num(a.Minutes)} {W("minShort")}", 17, color: softer, digits: true)))]),
            Slides.Albums => ([Kicker(W("topAlbums"))], r.TopAlbums.Count == 0 ? [] : [Cover(r.TopAlbums[0].Album.Image, 230, 8), Title(r.TopAlbums[0].Album.Title), Sub($"{r.TopAlbums[0].Album.Artist.Name} · {Count("times", r.TopAlbums[0].Plays)}"), Row(12, r.TopAlbums.Skip(1).Take(4).Select(a => Cover(a.Album.Image, 68, 6)))]),
            Slides.Sound => r.Genres.Count == 0 ? ([Kicker(W("soundKicker"))], [Title(W("soundEmpty")), Sub(W("soundEmptyText"))]) : ([Kicker(W("soundKicker")), Title(Genre(r.Genres[0]))],
                [.. r.Genres.Take(5).Select(g => Meter(Genre(g), g.Share, r.Genres[0].Share)), r.Moods.Count == 0 ? null : Kicker(W("moodLabel")).Margin(top: 12), r.Moods.Count == 0 ? null : Txt(string.Join(" · ", r.Moods.OrderByDescending(m => m.Score).Take(3).Select(m => W($"mood.{m.Id}"))), 19, Weight.Medium, Ink.Snow)]),
            Slides.Discoveries => r.NewArtists == 0 ? ([Kicker(W("discKicker"))], [Title(W("discEmpty")), Sub(W("discEmptyText"))]) : ([Kicker(W("discKicker")), Big(r.NewArtists), Sub(Word("newArtists", r.NewArtists))],
                r.Discoveries.Count == 0 ? [Sub(W("discNoFav"))] : r.Discoveries.Take(4).Select(d => Line(null, d.Artist.Image, d.Artist.Name, W("discSince", ("day", Day(d.FirstHeard))), Count("times", d.Plays), true))),
            Slides.Personality => ([Kicker(W("personaKicker")), Title(W($"persona.{persona.Id}.title")), Sub($"{W($"persona.{persona.Id}.text", ("share", Percent(persona.Id switch { "night_owl" => persona.NightShare, "early_bird" => persona.MorningShare, "explorer" => persona.NoveltyShare, "loyal" => persona.RepeatShare, "wave_rider" => persona.WaveShare, _ => 0 })))}. {W("peakHour", ("time", $"{persona.PeakHour:00}:00"))}")],
                [Columns(persona.Hours, 130, (int)persona.PeakHour, null, W("peakHour", ("time", $"{persona.PeakHour:00}:00")), true), Row(20, Stat(Percent(persona.NightShare), W("trait.night")), Stat(Percent(persona.NoveltyShare), W("trait.novelty")), Stat(Percent(persona.RepeatShare), W("trait.repeat")), Stat(Percent(persona.WaveShare), W("trait.wave")))]),
            Slides.Summary => ([Summary(r, i => Cover(r.TopAlbums[i].Album.Image, 96, 6))], [Row(10, Do(W("share"), Ic.share, share, true), Do(W(r.PlaylistId == null ? "savePlaylist" : "openPlaylist"), r.PlaylistId == null ? Ic.plus : Ic.playlist, save))]),
            Slides.Wave => ([Kicker(W("nextKicker"))], [Title(W("waveTitle", ("year", $"{r.Year}"))), Sub(W("waveText", ("year", $"{r.Year}"))), Do(W("waveStart"), Ic.play, () => listen("wave"), true)]),
            Slides.More => ([Kicker(W("moreKicker")), Title(W("moreTitle"))], more is { Items.Count: > 0 } m ? [.. m.Items.Take(5).Select(x => Song(x)), Row(10, Do(W("morePlay"), Ic.play, () => listen("more"), true), Do(W(m.PlaylistId == null ? "savePlaylist" : "openPlaylist"), m.PlaylistId == null ? Ic.plus : Ic.playlist, saveMore))] : [Sub(W(more == null ? "moreLoading" : "moreEmpty"))]),
            _ => ([Kicker(W("rewind"))], [Title(W("emptyTitle")), Sub(W("emptyText", ("year", $"{r.Year}")))]),
        };
        var (up, down) = (Column(14, all.top), Column(14, all.rest));
        // Нажатия мимо кнопок листают
        up.IsHitTestVisible = false; if (kind is not (Slides.Summary or Slides.Wave or Slides.More)) down.IsHitTestVisible = false;
        // Низкое окно — содержимое уменьшается целиком, а не обрезается
        var both = new Grid { RowDefinitions = { new() { Height = GridLength.Auto }, new() { Height = new(1, GridUnitType.Star) } }, RowSpacing = 20, Width = 560, Padding = new(0, 10, 0, 0), Children = { up, down.Bottom() } };
        Grid.SetRow(down, 1);
        var fit = new Viewbox { Stretch = Stretch.Uniform, Child = both };
        var frame = new Grid { Children = { fit } };
        frame.SizeChanged += (_, e) => both.Height = Math.Max(600, e.NewSize.Height * Math.Max(1, 560 / Math.Max(1, e.NewSize.Width)));
        return frame;
    }
    /// <summary>Главное за год — и слайд, и картинка для друзей</summary>
    private static Flex Summary(Rewind r, Func<int, UIElement> cover) {
        Flex Top(string s, IEnumerable<string> items) => Column(7, [Txt(s, 14, color: softer), .. items.Select((x, i) => Txt($"{i + 1}  {x}", 16, Weight.Semi, Ink.Snow, 1))]);
        Flex Pair(string v, string s) => Column(2, Txt(s, 14, color: softer), Txt(v, 24, Weight.Bold, Ink.Snow, 1));
        return Column(18, Kicker(r.Complete ? W("rewindYear", ("year", $"{r.Year}")) : W("soFar")), Row(10, Enumerable.Range(0, Math.Min(3, r.TopAlbums.Count)).Select(cover)),
            Halves(Top(W("sumArtists"), r.TopArtists.Take(5).Select(a => a.Artist.Name)), Top(W("sumTracks"), r.TopTracks.Take(5).Select(t => t.Track.Title))),
            Halves(Pair(Num(r.Minutes), W("sumMinutes")), r.Genres.Count > 0 ? Pair(Genre(r.Genres[0]), W("sumGenre")) : new Grid()), Pair(W($"persona.{r.Personality.Id}.title"), W("sumPersona")));
        static Grid Halves(FrameworkElement a, FrameworkElement b) { Grid.SetColumn(b, 1); return new() { ColumnSpacing = 24, ColumnDefinitions = { new() { Width = new(1, GridUnitType.Star) }, new() { Width = new(1, GridUnitType.Star) } }, Children = { a, b } }; }
    }

    /// <summary>Картинка 1080×1920</summary>
    private static async Task<byte[]> Picture(AppModel app, Rewind r) {
        // Обложки должны быть уже загружены: ждать их на снимке некому
        foreach (var a in r.TopAlbums.Take(3)) if (a.Album.Image is { } i) await Pictures.Get(app.Url(i.Large), default);
        var back = Backdrop(() => r.TopAlbums.FirstOrDefault()?.Album.Image?.Small, 0.5);
        if (r.TopAlbums.FirstOrDefault()?.Album.Image is { } small) await Pictures.Data(app.Url(small.Small));
        await Task.Delay(120);
        var view = new Grid { Background = Ink.Hex(0), Children = { back, new Grid { Padding = new(28), Children = { Glyph(34, Ink.Snow).Left().Top(), Summary(r, i => Ui.Kit.Picture(() => r.TopAlbums[i].Album.Image?.Large, 6).Size(94, 94)).Mid(), Txt("DalyWave", 15, Weight.Semi, soft).Bottom() } } } };
        return await Snap.Png(view);
    }
    /// <summary>Готовая картинка: сохранить или скопировать</summary>
    private static Layer Shown(AppModel app, byte[] png, string name) => Panel(W("share"), s => {
        var file = Snap.Temp(name);
        File.WriteAllBytes(file, png);
        async void Store() { if (await Files.Save(name) is { } to) { File.Copy(file, to, true); app.Show("pages.rewind.saved", icon: "check"); s.Close(); } }
        return Column(16, Ui.Kit.Picture(() => new Uri(file).AbsoluteUri, 8).Size(Snap.Width * 0.75, Snap.Height * 0.75).Center(), Row(10, Solid(L("common.save"), Store, Ic.save).Grow(), Soft(L("mac.copy"), () => Copy(file), Ic.copy).Grow()));
    }, 380);
    public static async void Copy(string file) {
        var f = await Windows.Storage.StorageFile.GetFileFromPathAsync(file);
        var d = new Windows.ApplicationModel.DataTransfer.DataPackage();
        d.SetStorageItems([f]);
        if (Path.GetExtension(file) == ".png") d.SetBitmap(Windows.Storage.Streams.RandomAccessStreamReference.CreateFromFile(f));
        Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(d);
        App.Now.Model.Show("share.textCopied", icon: "check");
    }

    /// <summary>Карточка на главной, пока итоги не посмотрели</summary>
    public static UIElement Card(AppModel app) {
        var years = Fetch<RewindYears>(() => "/api/rewind", () => app.Router.Immersive ? 1 : 0);
        return Live(() => years.Value is { Open: true, Season: true, Seen: false } y ? (int?)y.Current : null, y => y is not { } n ? null : With(Ink.Dark, () => {
            var place = Here<Place>();
            return new Press(() => app.Router.Go(new Route.Rewind(n)), Box(Plate(null, Ink.Page, 8), new WaveView(WaveLayout.Card, () => place.Shown), Row(14, Column(4, Txt(L("components.rewind.Card.kicker"), 13, color: Ink.Text2), Txt(L("components.rewind.Card.ready", ("year", $"{n}")), 19, Weight.Semi)).Grow(), Box(Plate(null, Ink.Snow, 23).Size(46, 46), Sign(Ic.play, 18, Ink.OnText).Center().Mid())).Mid().Margin(20, 0, 20, 0))) { Lit = Lit.None, Height = 96, Radius = 8, Label = L("components.rewind.Card.ready", ("year", $"{n}")) }.Side();
        }));
    }
    /// <summary>Итоги прошлых лет — и нынешнего, когда его карточку уже посмотрели</summary>
    public static UIElement Years(AppModel app) {
        var years = Fetch<RewindYears>(() => "/api/rewind");
        return Live(() => {
            var all = years.Value is { } y ? y.Years.Where(x => x.Minutes > 0 && (x.Year != y.Current || y.Open)).Select(x => x.Year).OrderDescending().ToArr() : [];
            if (all.Count == 0) return null;
            FrameworkElement? row = null;
            return row = FormRow(L("components.rewind.Card.kicker"), () => Menu(row!, [.. all.Select(n => new Item($"{n}", () => app.Router.Go(new Route.Rewind((int)n))))], end: true), Ic.sparkle);
        });
    }
}
