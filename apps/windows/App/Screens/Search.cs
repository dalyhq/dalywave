using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Поиск: слова — в поле заголовка окна, здесь — что нашлось. Ещё по словам песни, по звучанию и плейлист по описанию</summary>
static class SearchScreens {
    private enum Kind { All, Tracks, Albums, Artists, Lyrics, Sound }

    public static UIElement Root() {
        var app = App.Now.Model;
        var r = app.Router;
        var kind = new State<Kind>();
        var (found, lyrics, sound, error) = (new State<(string q, SearchResults it)?>(null), new State<(string q, Arr<LyricsHit> it)?>(null), new State<(string q, SoundSearchResults it)?>(null), new State<CoreError?>(null));
        var again = new State<int>();
        var q = Memo(() => r.Query.Trim());
        // Вставили ссылку из другого сервиса — найти эту песню, а не слова из адреса
        Effect(() => q.Value, v => { if ((v.StartsWith("http://") || v.StartsWith("https://")) && !v.Contains(' ') && v.Length > 10) { r.Query = ""; r.Sheet = new Sheet.Link(v); } });
        Launch(() => (q: q.Value, all: kind.Value == Kind.All, kind: kind.Value is Kind.Lyrics or Kind.Sound ? kind.Value : Kind.All, again.Value), async (k, stop) => {
            if (k.q.Length == 0) { (found.Value, lyrics.Value, sound.Value, error.Value) = (null, null, null, null); return; }
            await Task.Delay(220, stop);
            try {
                switch (k.kind) {
                    case Kind.Lyrics: { var x = await app.Core.Get<LyricsSearchResults>($"/api/lyrics/search?q={Client.Q(k.q)}&limit=30"); if (stop.IsCancellationRequested) return; lyrics.Value = (k.q, x.Items); break; }
                    case Kind.Sound: { var x = await app.Core.Api<SoundSearchResults>("POST", "/api/search/sound", new JsonObject { ["text"] = k.q, ["limit"] = 24 }); if (stop.IsCancellationRequested) return; sound.Value = (k.q, x); break; }
                    default: { var x = await app.Core.Get<SearchResults>($"/api/search?q={Client.Q(k.q)}&limit={(k.all ? 24 : 50)}"); if (stop.IsCancellationRequested) return; found.Value = (k.q, x); break; }
                }
                error.Value = null;
            } catch (CoreError e) { if (!stop.IsCancellationRequested) error.Value = e; }
        });
        // Вкладки строятся каждый раз заново: поле опустело и снова заполнилось — прежние остались бы внутри прежней колонки, а WinUI не даёт вставить один элемент дважды
        FrameworkElement Tabs() => TextTabs([(Kind.All, L("components.search.Filters.type.all")), (Kind.Tracks, L("pages.search.tracks")), (Kind.Albums, L("components.search.Filters.type.albums")), (Kind.Artists, L("pages.search.artists")), (Kind.Lyrics, L("components.search.Filters.type.lyrics")), (Kind.Sound, L("components.search.SoundResults.kicker"))],
            () => kind.Value, v => kind.Value = v);
        PlayFrom From(string q) => PlayFrom.Of(ContextType.Search, null, L("pages.search.resultsFor", ("q", q)));
        FrameworkElement None(string part) => EmptyView(Ic.search, L($"pages.search.noneOf.{part}"));
        // Пока ищется новое, прежнее остаётся: экран не мигает
        UIElement Results(Kind k) => Live(() => {
            if (error.Value is { } e) return FailView(e, () => again.Value++);
            switch (k) {
                case Kind.Lyrics: {
                    if (lyrics.Value is not { } x) return LoadingView();
                    var tracks = x.it.Select(h => h.Track).ToList();
                    return x.it.Count == 0 ? None("tracks") : Lazy.Rows(() => x.it.Select((h, i) => (h, i)), h => h.i, h => TrackRow(h.h.Track, () => PlayAt(tracks, From(x.q), h.i), subtitle: $"«{h.h.Line}»")).Side();
                }
                case Kind.Sound: {
                    if (sound.Value is not { } x) return LoadingView();
                    var from = PlayFrom.Of(ContextType.Search, null, L("components.search.SoundResults.ctx", ("q", x.q)));
                    Flex? Group(string key, Arr<Track> all) => all.Count == 0 ? null : Column(6, SectionTitle(L(key)).Side(), TrackLines(() => all, from));
                    return x.it.Catalog.Count + x.it.Library.Count == 0 ? EmptyView(Ic.wave, L("components.search.SoundResults.none"), L("components.search.SoundResults.noneText"))
                        : Column(24, Group("components.search.SoundResults.catalog", x.it.Catalog), Group("components.search.SoundResults.library", x.it.Library));
                }
                default: {
                    if (found.Value is not { } x) return LoadingView();
                    return k switch {
                        Kind.Tracks => x.it.Tracks.Count == 0 ? None("tracks") : TrackLines(() => x.it.Tracks, From(x.q)),
                        Kind.Albums => x.it.Albums.Count == 0 ? None("albums") : CardGrid(() => x.it.Albums, a => a.Id, a => AlbumCard(a, 0, $"{L($"record.{a.RecordType.Word()}")} · {a.Artist.Name}")),
                        Kind.Artists => x.it.Artists.Count == 0 ? None("artists") : CardGrid(() => x.it.Artists, a => a.Id, a => ArtistCard(a, 0)),
                        _ => Everything(app, x.q, x.it, From(x.q)),
                    };
                }
            }
        });
        return Screen((Func<string>?)null, () => Live(() => q.Value.Length == 0, none => none ? Start(app) : Column(20, Tabs().Side(), Live(() => kind.Value, Results))));
    }

    private static UIElement Everything(AppModel app, string q, SearchResults f, PlayFrom from) {
        var (r, space, want) = (app.Router, Here<Space>(), Format.Fold(q));
        var playlists = Quiet(() => app.Library.Playlists.Items.Where(p => Format.Fold(p.Name).Contains(want)).ToList());
        var hint = f.Suggestion is not { } s ? null : new Press(() => r.Query = s, Row(6, Txt(L("pages.search.didYouMean"), 15, color: Ink.Text3), Txt(s, 15))) { Lit = Lit.None, Label = $"{L("pages.search.didYouMean")} {s}", HorizontalAlignment = HorizontalAlignment.Left }.Side();
        // Что искали: слово сервера, потом точное совпадение имени или альбома
        object? best = f.Top is { } top ? (object?)f.Artists.FirstOrDefault(a => a.Id == top.Id) ?? f.Albums.FirstOrDefault(a => a.Id == top.Id) : null;
        best ??= (object?)f.Artists.FirstOrDefault(a => Format.Fold(a.Name) == want) ?? f.Albums.FirstOrDefault(a => Format.Fold(a.Title) == want);
        FrameworkElement Tracks(int n) => TrackLines(() => [.. f.Tracks.Take(n)], from);
        UIElement? head = Live(() => space.Width < 760, small => {
            if (best == null || f.Tracks.Count == 0) return Column(18, best == null ? null : Box(Best(app, best)).Max(320).Left().Side(), f.Tracks.Count == 0 ? null : Tracks(6));
            if (small) return Column(18, Box(Best(app, best)).Max(320).Left().Side(), Tracks(6));
            var g = new Grid { ColumnDefinitions = { new() { Width = GridLength.Auto }, new() { Width = new(1, GridUnitType.Star) } } };
            var right = Column(6, SectionTitle(L("pages.search.tracks")).Side(), Tracks(5));
            Grid.SetColumn(right, 1);
            g.Children.Add(Column(14, SectionTitle(L("pages.search.best")), Best(app, best).Size(width: 288)).Bind(c => c.Margin = new(space.Pad, 0, 0, 0))); g.Children.Add(right);
            return g;
        });
        return f.Tracks.Count + f.Albums.Count + f.Artists.Count + playlists.Count == 0
            ? Column(12, hint, EmptyView(Ic.search, L("pages.search.nothing"), L("pages.search.nothingFor", ("q", q))), Build(app, q))
            : Column(28, hint, head, f.Albums.Count == 0 ? null : Shelf(L("components.search.Filters.type.albums"), f.Albums, a => a.Id, a => AlbumCard(a)), f.Artists.Count < 2 ? null : Shelf(L("pages.search.artists"), f.Artists, a => a.Id, a => ArtistCard(a, 148), height: 148),
                playlists.Count == 0 ? null : Column(6, SectionTitle(L("pages.search.playlists")).Side(), Column(0, playlists.Select(LibraryScreens.PlaylistLine)).Side()), Build(app, q));
    }
    private static Press? Build(AppModel app, string q) => q.Contains(' ') ? TextButton(L("components.search.DescribeRow.build"), () => app.Router.Go(new Route.Describe(q)), Ic.sparkle).Side() : null;
    /// <summary>Карточка «Лучшее»: крупная обложка, имя и «Слушать» в углу</summary>
    private static FrameworkElement Best(AppModel app, object best) {
        var (title, line, image, round, route, from, menu) = best switch {
            ArtistSummary a => (a.Name, L("record.artist"), a.Image, true, (Route)new Route.Artist(a.Id), PlayFrom.Of(ContextType.Artist, a.Id, a.Name), (Func<IReadOnlyList<Item>>)(() => Menus.Artist(a))),
            AlbumSummary a => (a.Title, $"{L($"record.{a.RecordType.Word()}")} · {a.Artist.Name}", a.Image, false, new Route.Album(a.Id), PlayFrom.Of(ContextType.Album, a.Id, a.Title), () => Menus.Album(a)),
            _ => throw new ArgumentException(null, nameof(best)),
        };
        var card = new Press(() => { app.Prefs.Searched(app.Router.Query); app.Router.Go(route); }, Column(26, Cover(image, 130, round: round, symbol: round ? Ic.person : Ic.album), Column(6, Head(title, 26, Weight.Bold, 1), Txt(line, 14, color: Ink.Text3, lines: 1)))) { Lit = Lit.Ring, Fill = Ink.Fill1, Radius = 12, Height = 288, Padding = new(22, 22, 22, 22), VerticalContentAlignment = VerticalAlignment.Top, Label = $"{title}, {line}" };
        card.More = (e, at) => Menu(e, menu(), at);
        return Box(card, PlayCircle(() => app.Player.IsSource(from.Type, from.Id) && app.Player.IsPlaying, () => { if (app.Player.IsSource(from.Type, from.Id)) app.Player.Toggle(); else Menus.Play(from, false); }, 44).Right().Bottom().Margin(right: 20, bottom: 20));
    }

    /// <summary>Пока ничего не ввели: недавнее, «Открытия», чарты и свои артисты</summary>
    private static Flex Start(AppModel app) {
        var (r, prefs) = (app.Router, app.Prefs);
        var (charts, mine) = (Fetch<ChartList>(() => "/api/charts"), Fetch<FollowedArtistPage>(() => "/api/library/artists?limit=20"));
        var recent = Live(() => prefs.Recent.Count == 0, none => none ? null : Column(4, Row(12, SectionTitle(L("components.search.Recent.title")).Grow(), TextButton(L("components.search.Recent.clear"), () => prefs.Forget(null), quiet: true)),
            Each(() => prefs.Recent.Take(6), q => q, q => Row(4, new Press(() => r.Query = q, Row(14, Sign(Ic.history, 18, Ink.Text3), Txt(q, 15, lines: 1).Grow()).Mid()) { Label = q, Height = 44, Padding = Pads(10, 0), Margin = new(-10, 0, 0, 0) }.Grow(), SignButton(Ic.close, $"{L("components.search.Recent.remove")} {q}", () => prefs.Forget(q), 13, 36, Ink.Text3)))).Side());
        var discover = CoverRow(L("components.music.DiscoverTile.title"), L("components.music.DiscoverTile.sub"), TileCover(Ic.sparkle), () => r.Go(new Route.Discover())).Also(p => p.Margin = new(0)).Bind(p => { var s = Here<Space>().Pad; p.Margin = new(s - 10, 0, s - 10, 0); });
        return Column(26, recent, discover,
            Live(() => charts.Value is not { Items.Count: > 0 } c ? null : Shelf(L("charts.title"), c.Items, x => x.Id, x => Card(MusicScreens.ChartName(x), L("charts.kicker"), Cover(x.Image, Metrics.Card, symbol: Ic.chart), () => r.Go(new Route.Chart(x.Id)), Metrics.Card))),
            Browse.Make(app),
            Live(() => mine.Value is not { Items.Count: > 0 } m ? null : Shelf(L("pages.search.yourArtists"), m.Items, x => x.Artist.Id, x => ArtistCard(x.Artist, 148), height: 148)));
    }

    // Плейлист по описанию: сказать словами, послушать, поправить, сохранить

    public static UIElement Describe(string start) {
        const string key = "pages.describe.";
        var app = App.Now.Model;
        var (text, title, weekly, busy, saving, problem) = (new State<string>(start), new State<string>(""), new State<bool>(), new State<bool>(), new State<bool>(), new State<string?>(null));
        var (preview, tracks, seen) = (new State<DescribePreview?>(null), new LiveList<Track>(), new HashSet<string>());
        PlayFrom From() => PlayFrom.Of(ContextType.Playlist, null, Quiet(() => title.Value));
        static string Why(CoreError e) => e.Status == 429 ? "tooOften" : "failed";
        async void Build(bool again) {
            var v = Quiet(() => text.Value.Trim());
            if (v.Length == 0 || Quiet(() => busy.Value)) return;
            if (!again) { seen.Clear(); preview.Value = null; }
            (busy.Value, problem.Value) = (true, null);
            try {
                var p = await app.Core.Api<DescribePreview>("POST", "/api/describe", new JsonObject { ["text"] = v, ["exclude"] = Json.List(seen.Take(500)) });
                if (p.Items.Count == 0) { if (preview.Value == null) problem.Value = "empty"; else app.Show(key + "noMore"); }
                else { if (!again) title.Value = p.Title; tracks.Set(p.Items.Select(i => i.Track)); preview.Value = p; seen.UnionWith(tracks.Select(x => x.Id)); }
            } catch (CoreError e) { if (preview.Value == null) problem.Value = Why(e); else app.Show(key + Why(e), error: true); }
            busy.Value = false;
        }
        async void More() {
            busy.Value = true;
            try {
                var l = await app.Core.Api<WaveItems>("POST", "/api/describe/more", new JsonObject { ["brief"] = Json.Node(preview.Value!.Brief), ["exclude"] = Json.List(seen.Take(500)), ["afterTrackId"] = tracks.LastOrDefault()?.Id, ["count"] = 10 });
                if (l.Items.Count == 0) app.Show(key + "noMore");
                tracks.AddRange(l.Items.Select(i => i.Track)); seen.UnionWith(l.Items.Select(i => i.Track.Id));
            } catch (CoreError e) { app.Show(key + Why(e), error: true); }
            busy.Value = false;
        }
        void Remove(Track x) { var at = tracks.ToList().FindIndex(t => t.Id == x.Id); if (at < 0) return; tracks.Remove(tracks[at]); app.Show(key + "removed", [("title", x.Title)], undo: () => tracks.Insert(Math.Min(at, tracks.Count), x)); }
        async void Save() {
            saving.Value = true;
            var p = preview.Value!;
            var name = title.Value.Trim() is { Length: > 0 } n ? n : p.Title;
            try {
                var made = await app.Core.Api<PlaylistSummary>("POST", "/api/describe/save", new JsonObject { ["brief"] = Json.Node(p.Brief), ["title"] = name, ["description"] = p.Description, ["trackIds"] = Json.List(tracks.Select(x => x.Id)), ["weekly"] = weekly.Value });
                await app.Library.Load();
                app.Show(key + "saved", [("title", name)], "check");
                app.Router.Pop(); app.Router.Go(new Route.Playlist(made.Id));
            } catch (CoreError) { app.Show(key + "saveFailed", error: true); }
            saving.Value = false;
        }
        if (start.Length > 0) App.Later(() => Build(false));
        UIElement Result() => Column(18, Column(8, Field(title, L(key + "name"), limit: 200), Txt(() => $"{Format.Count(tracks.Count, "track")} · {Format.Length(tracks.Sum(x => x.DurationMs))}", 13, color: Ink.Text3)),
            Wrapped(10, 10, Solid(L(key + "listen"), () => app.Player.Play(tracks, From()), Ic.play), Soft(L(key + "save"), Save, Ic.check).Wait(() => saving.Value), Soft(L(key + "rebuild"), () => Build(true), Ic.clear).Wait(() => busy.Value)),
            Toggle(L(key + "weekly"), () => weekly.Value, v => weekly.Value = v, L(key + "weeklyHint")),
            Lazy.Rows(() => tracks, x => x.Id, x => TrackRow(x, () => PlayAt([.. tracks], From(), tracks.ToList().FindIndex(t => t.Id == x.Id)), trailing: SignButton(Ic.close, $"{L(key + "remove")} {x.Title}", () => Remove(x), 13, 32, Ink.Text3))),
            Soft(L(key + "more"), More, Ic.plus).Wait(() => busy.Value));
        return Screen(L(key + "title"), () => Column(24, Field(text, L(key + "placeholder"), limit: 500, icon: Ic.sparkle, done: () => Build(false), focus: start.Length == 0,
                trailing: SignButton(Ic.forward, L(key + "build"), () => Build(false), 16, 34, Ink.Text1).ShowIf(() => text.Value.Trim().Length > 0)),
            Live(() => preview.Value != null ? 3 : busy.Value ? 2 : problem.Value != null ? 1 : 0, k => k switch {
                3 => Result(), 2 => Column(14, Spin(24, Ink.Text3).Center(), Txt(L(key + "building"), 15, color: Ink.Text3, middle: true)).Margin(top: 60),
                1 => EmptyView(Ic.search, L(key + Quiet(() => problem.Value)), Quiet(() => problem.Value) == "empty" ? L(key + "emptyText") : null),
                _ => Column(2, [FieldLabel(L(key + "try")).Margin(bottom: 6), .. Enumerable.Range(1, 3).Select(i => new Press(() => { text.Value = L($"{key}example{i}"); Build(false); }, Txt(L($"{key}example{i}"), 16).Mid()) { Height = 44, Padding = Pads(12, 0), Margin = new(-12, 0, -12, 0), Label = L($"{key}example{i}") })]),
            })), column: Metrics.Column);
    }
}
