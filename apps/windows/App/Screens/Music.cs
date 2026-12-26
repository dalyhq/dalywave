using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Альбом, артист, любимые, чарт</summary>
static class MusicScreens {
    public static UIElement Album(string id) {
        var (app, data) = (App.Now.Model, Fetch<AlbumDetail>(() => $"/api/albums/{id}"));
        return Screen((Func<string>?)null, () => Loadable(data, d => {
            var (a, from) = (d.Album, PlayFrom.Of(ContextType.Album, d.Album.Id, d.Album.Title));
            var discs = d.Tracks.Select((x, i) => (x, i)).GroupBy(k => k.x.DiscNumber).OrderBy(g => g.Key).ToList();
            var foot = new List<string>();
            if (Format.Date(a.ReleaseDate) is { } day) foot.Add(L(day > DateTime.Now ? "pages.album._id.upcoming" : "pages.album._id.released", ("date", Format.Day(day))));
            if (d.Label is { Length: > 0 } label) foot.Add($"℗ {label}");
            if (d.Genres.Count > 0) foot.Add(string.Join(", ", d.Genres.Select(Format.Genre)));
            return Column(0, CollectionHead(a.Title, string.Join(" · ", ((string?[])[L($"record.{a.RecordType.Word()}"), a.ReleaseDate is { Length: >= 4 } y ? y[..4] : null, Format.Count(d.Tracks.Count, "track"), d.TotalDurationMs > 0 ? Format.Length(d.TotalDurationMs) : null]).OfType<string>()),
                    Cover(a.Image, 232, symbol: Ic.album), from, () => d.Tracks, TextButton(a.Artist.Name, () => app.Router.Go(new Route.Artist(a.Artist.Id))), pin: (MarkKind.Album, a.Id), menu: () => Menus.Album(a)),
                d.Tracks.Count == 0 ? Txt(L("pages.album._id.noTracks"), 15, color: Ink.Text3).Side(top: 24) : null,
                Column(0, discs.Select(g => Column(0, discs.Count > 1 ? Txt(L("pages.album._id.disc", ("n", $"{g.Key}")), 14, Weight.Semi, Ink.Text3).Margin(top: 18, bottom: 4) : null,
                    Column(0, g.Select(k => TrackRow(k.x, () => PlayAt(d.Tracks, from, k.i), (int)(k.x.TrackPosition ?? k.i + 1))))))).Side(top: 12),
                foot.Count == 0 ? null : Column(4, foot.Select(f => Txt(f, 13, color: Ink.Text3))).Side(top: 24));
        }));
    }

    public static UIElement Artist(string id) {
        var (app, all) = (App.Now.Model, new State<bool>());
        var data = Fetch<ArtistDetail>(() => $"/api/artists/{id}", () => app.Library.Version);
        return Screen((Func<string>?)null, () => Steady(data, now => {
            var (a, from) = (Quiet(now).Artist, PlayFrom.Of(ContextType.Artist, id, Quiet(now).Artist.Name));
            bool Followed() => app.Library.IsOn(MarkKind.Artist, id, now().Artist.Followed);
            void Play(bool shuffle) => app.Player.Play(now().TopTracks, from, shuffle: shuffle);
            var head = new Aside(Cover(() => now().Artist.Image, 210, round: true, symbol: Ic.person), Column(8, Kicker(L("record.artist")), Head(a.Name, 44, Weight.Bold, 2), Wrapped(10, 10,
                Live(() => { var on = app.Player.IsSource(ContextType.Artist, id) && app.Player.IsPlaying; return Solid(L(on ? "common.pause" : "common.play"), () => { if (app.Player.IsSource(ContextType.Artist, id)) app.Player.Toggle(); else Play(false); }, on ? Ic.pause : Ic.play).When(() => now().TopTracks.Count > 0); }),
                Live(() => Soft(L(Followed() ? "pages.artist._id.following" : "pages.artist._id.follow"), () => app.Library.Mark(MarkKind.Artist, id, a.Name, !Quiet(Followed)), Followed() ? Ic.check : Ic.plus)),
                DownloadButton(MarkKind.Artist, id).ShowIf(Followed),
                MoreButton(() => [new(L("common.shuffle"), () => Play(true), Ic.shuffle), .. Menus.Artist(a).Skip(2)], 40, Ink.Text1, fill: Ink.Fill2)).Margin(top: 12)), 32).Side(top: 4);
            return Live(now, d => Column(30, head.Parent is Panel was ? Gone(was, head) : head,
                d.TopTracks.Count == 0 ? null : Column(6, SectionTitle(L("pages.artist._id.popular")).Side(), TrackLines(() => d.TopTracks.Take(all.Value ? 10 : 5).ToList(), from),
                    d.TopTracks.Count <= 5 ? null : Live(() => all.Value, on => TextButton(L(on ? "pages.artist._id.less" : "pages.artist._id.more"), () => all.Value = !on, quiet: true)).Side()),
                d.Upcoming is { Count: > 0 } soon ? Soon(soon, L("pages.artist._id.soon")) : null,
                Records("albumsTitle", d.Releases.Albums), Records("epsTitle", d.Releases.Eps.Concat(d.Releases.Singles).OrderByDescending(x => x.ReleaseDate ?? "", StringComparer.Ordinal)), Records("compilationsTitle", d.Releases.Compilations),
                About(app, id), d.Related.Count == 0 ? null : Shelf(L("pages.artist._id.related"), d.Related, x => x.Id, x => ArtistCard(x, 148), height: 148)));
        }));
    }
    private static FrameworkElement Gone(Panel was, FrameworkElement e) { was.Children.Remove(e); return e; }
    private static UIElement? Records(string key, IEnumerable<AlbumSummary> all) => all.Any() ? Shelf(L($"pages.artist._id.kinds.{key}"), all.ToList(), x => x.Id, x => AlbumCard(x, subtitle: x.ReleaseDate is { Length: >= 4 } y ? y[..4] : null)) : null;
    private static Grid About(AppModel app, string id) {
        var (about, open) = (new State<ArtistAbout?>(), new State<bool>());
        Launch(async _ => about.Value = await app.Core.Maybe<ArtistAbout>($"/api/artists/{id}/about"));
        return Live(() => about.Value is not { Summary.Length: > 0 } a ? null : Column(10, SectionTitle(L("components.music.ArtistAbout.title")),
            new Press(() => open.Value = !open.Value, Txt(a.Summary, 15, color: Ink.Text2, line: 1.5).Bind(t => t.MaxLines = open.Value ? 0 : 4).Also(t => t.TextTrimming = TextTrimming.CharacterEllipsis)) { Lit = Lit.None, Label = a.Summary },
            Txt(string.Join(" · ", new[] { a.Origin }.OfType<string>().Concat(a.Genres.Select(Format.Genre))), 13, color: Ink.Text3)).Max(720).Left().Side());
    }

    // «Скоро выйдет»: предзаказ одним нажатием

    public static Flex Soon(IReadOnlyList<UpcomingRelease> all, string title) => Shelf(title, all, x => x.Album.Id, SoonCard, new Route.Soon());
    private static UIElement SoonCard(UpcomingRelease x) => SoonCard(x, Metrics.Card);
    private static FrameworkElement SoonCard(UpcomingRelease x, double size) {
        var (app, on) = (App.Now.Model, new State<bool>(x.Presaved));
        async void Turn() { var want = !on.Value; on.Value = want; try { await app.Core.Run(want ? "PUT" : "DELETE", $"/api/library/presaves/{x.Album.Id}"); } catch (CoreError) { on.Value = !want; } }
        return Column(8, AlbumCard(x.Album, size, Format.Date(x.Album.ReleaseDate) is { } d ? Format.Day(d) : null), Live(() => on.Value, v => Soft(L(v ? "components.music.UpcomingRelease.saved" : "components.music.UpcomingRelease.save"), Turn, v ? Ic.check : Ic.bell, compact: true)));
    }
    public static UIElement SoonAll() {
        var (app, data) = (App.Now.Model, Fetch<UpcomingList>(() => "/api/library/upcoming"));
        return Screen(L("pages.library.soon"), () => Steady(data, now => Lazy.Grid(() => now().Items, x => x.Album.Id, x => SoonCard(x, 0), 158, 1, 95, 20, 24).Side()));
    }

    // Любимые

    public static UIElement Liked() {
        var app = App.Now.Model;
        var (query, tracks, loaded, error) = (new State<string>(""), new State<List<Track>>([]), new State<bool>(), new State<CoreError?>());
        async Task Load(CancellationToken stop) {
            try {
                var (all, cursor) = (new List<Track>(), (string?)null);
                do {
                    var page = await app.Core.Get<LikedTrackPage>("/api/library/tracks?limit=200" + (cursor == null ? "" : $"&cursor={Client.Q(cursor)}"));
                    if (stop.IsCancellationRequested) return;
                    all.AddRange(page.Items.Select(i => i.Track)); cursor = page.NextCursor;
                    // Первая страница — сразу на экран, остальные догоняют
                    if (tracks.Value.Count < all.Count) tracks.Value = [.. all];
                } while (cursor != null);
                (tracks.Value, loaded.Value, error.Value) = (all, true, null);
            } catch (CoreError e) { error.Value = e; }
        }
        Launch(() => app.Library.Version, (_, stop) => Load(stop));
        var from = PlayFrom.Of(ContextType.Library, "liked", L("pages.liked.title"));
        var shown = Memo(() => { var q = Format.Fold(query.Value.Trim()); return q == "" ? tracks.Value : [.. tracks.Value.Where(x => Format.Fold($"{x.FullTitle} {x.ArtistLine} {x.Album?.Title}").Contains(q))]; });
        return Screen((Func<string>?)null, () => Live(() => tracks.Value.Count > 0 ? 3 : error.Value != null ? 2 : loaded.Value ? 1 : 0, k => k switch {
            3 => Column(12, CollectionHead(L("pages.liked.title"), "", LikedCover(232), from, () => shown.Value, Txt(() => $"{Format.Count(app.Library.LikedCount ?? tracks.Value.Count, "track")} · {Format.Length(tracks.Value.Sum(x => x.DurationMs))}", 13, color: Ink.Text3), pin: (MarkKind.Liked, "liked"), menu: () => [Menus.Export("/api/export/liked", L("pages.liked.title"))]),
                Box(SearchLine(query, L("pages.liked.filter")).Size(width: 360).Left()).Side(), Live(() => shown.Value.Count == 0, none => none ? EmptyView(Ic.search, L("pages.liked.nothing"), L("pages.liked.nothingText", ("q", Quiet(() => query.Value)))) : null), TrackLines(() => shown.Value, from)),
            2 => FailView(Quiet(() => error.Value!), () => Launch(Load)), 1 => EmptyView(Ic.heart, L("pages.liked.empty"), L("pages.liked.emptyText")), _ => LoadingView(),
        }));
    }

    public static UIElement Recent() {
        var data = Fetch<SavedAlbumPage>(() => "/api/library/albums?limit=40");
        return Screen(L("pages.library.recent"), () => Steady(data, now => CardGrid(() => now().Items.Select(i => i.Album), a => a.Id, a => AlbumCard(a, 0))));
    }
    /// <summary>Запас: что компьютер сам держит на случай, если сети не будет</summary>
    public static UIElement Reserve() {
        var (app, tracks, title) = (App.Now.Model, new State<IReadOnlyList<Track>?>(null), L("pages.downloads.reserve.title"));
        Launch(() => app.Library.Offline.Reserve.Ready, async (_, stop) => {
            try { var all = await Lookup(app, (await app.Core.Call<JsonArray?>("offline.reserve") ?? []).Select(x => x.Str("trackId")).OfType<string>()); if (!stop.IsCancellationRequested) tracks.Value = all; } catch (CoreError) { tracks.Value ??= []; }
        });
        return Screen(title, () => Live(() => tracks.Value is not { } all ? LoadingView() : all.Count == 0 ? EmptyView(Ic.offline, L("pages.downloads.reserve.empty"), L("pages.downloads.reserve.emptyText")) : TrackLines(() => all, PlayFrom.Of(ContextType.Library, null, title))));
    }
    /// <summary>Треки по номерам, частями по 500</summary>
    public static async Task<List<Track>> Lookup(AppModel app, IEnumerable<string> ids) {
        var all = new List<Track>();
        foreach (var part in ids.Chunk(500)) all.AddRange((await app.Core.Api<TrackList>("POST", "/api/tracks/lookup", new JsonObject { ["ids"] = Json.List(part) })).Items);
        return all;
    }

    public static string ChartName(ChartSummary c) => Has($"charts.name.{c.Id}") ? L($"charts.name.{c.Id}") : c.Title;
    public static UIElement Chart(string id) {
        var (all, data) = (new State<bool>(), Fetch<ChartDetail>(() => $"/api/charts/{id}"));
        return Screen(() => data.Value is { } d ? ChartName(d.Chart) : L("charts.kicker"), () => Loadable(data, d => {
            var from = PlayFrom.Of(ContextType.Search, $"chart:{id}", ChartName(d.Chart));
            return Column(0, d.Tracks.Count == 0 ? EmptyView(Ic.chart, L("charts.empty")) : null,
                Lazy.Rows(() => d.Tracks.Take(all.Value ? 200 : 20).Select((x, i) => (x, i)), k => $"{k.x.Id}/{k.i}", k => TrackRow(k.x, () => PlayAt(d.Tracks, from, k.i), k.i + 1)).Side(),
                d.Tracks.Count <= 20 ? null : Live(() => all.Value ? null : Soft(L("charts.more", ("n", $"{d.Tracks.Count}")), () => all.Value = true, compact: true).Side(top: 14)),
                d.Albums.Count == 0 ? null : Shelf(L("charts.albums"), d.Albums, a => a.Id, a => AlbumCard(a)).Margin(top: 28),
                d.Artists.Count == 0 ? null : Shelf(L("charts.artists"), d.Artists, a => a.Id, a => ArtistCard(a, 148), height: 148).Margin(top: 28));
        }));
    }
}
