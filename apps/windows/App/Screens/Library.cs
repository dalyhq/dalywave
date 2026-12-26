using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Медиатека: плейлисты с папками, альбомы, артисты и то, что лежит на этом компьютере</summary>
static class LibraryScreens {
    private enum Part { Playlists, Albums, Artists, Downloaded }

    public static UIElement Root() {
        var (app, part) = (App.Now.Model, new State<Part>(Part.Albums));
        var lib = app.Library;
        var known = new Dictionary<Part, UIElement>();
        var tabs = TextTabs(Enum.GetValues<Part>().Select(p => (p, L($"pages.library.filter.{p.ToString().ToLowerInvariant()}"))).ToList(), () => part.Value, v => part.Value = v);
        return Screen(L("pages.library.title"), () => Column(0, tabs.Side(top: -10, bottom: 16), Live(() => part.Value, p => p switch { Part.Playlists => Playlists(app), Part.Albums => Albums(app), Part.Artists => Artists(app), _ => Downloaded(app) })),
            () => Row(2, MoreButton(() => [new(L("plSort.heading")) { Head = true }, .. Menus.Sorting, Item.Line, new(L("pages.library.asGrid"), () => app.Prefs.LibraryGrid = !app.Prefs.LibraryGrid) { On = app.Prefs.LibraryGrid }], 40, Ink.Text1, Ic.sort, L("plSort.options")),
                MoreButton(() => Menus.Create, 40, Ink.Text1, Ic.plus, L("pages.library.create"))));
    }
    private static FrameworkElement Empty(string icon, string part) => EmptyView(icon, L($"pages.library.empty.{part}"), L($"pages.library.empty.{part}Text"), part == "downloaded" ? null : Soft(L("pages.library.find"), () => App.Now.Model.Router.FocusSearch++, compact: true));

    // Плейлисты

    private abstract record Tile(string Id) { public sealed record Liked() : Tile("liked"); public sealed record Recent() : Tile("recent"); public sealed record Folder(PlaylistFolder It) : Tile("f" + It.Id); public sealed record List(PlaylistSummary It) : Tile("p" + It.Id); }
    private static Grid Playlists(AppModel app) {
        var (lib, r) = (app.Library, app.Router);
        IEnumerable<Tile> All() => ((Tile[])[new Tile.Liked()]).Concat(lib.Tree.Select(n => n is Library.Node.Folder f ? (Tile)new Tile.Folder(f.It) : new Tile.List(((Library.Node.List)n).It))).Append(new Tile.Recent());
        string Count(PlaylistFolder f) => $"{L("folder.kind")} · {Format.Count(lib.Inside(f.Id).Count(), "playlist")}";
        string LikedText() => lib.LikedCount is { } n ? Format.Count(n, "track") : "";
        return Live(() => app.Prefs.LibraryGrid, grid => grid
            ? CardGrid(All, t => t.Id, t => t switch {
                Tile.Liked => Card(L("nav.liked"), Quiet(LikedText), Square(LikedCover(0), 0), () => r.Go(new Route.Liked()), 0),
                Tile.Recent => Card(L("pages.library.recent"), L("pages.library.filter.albums"), Square(TileCover(Ic.clock, 0), 0), () => r.Go(new Route.Recent()), 0),
                Tile.Folder { It: var f } => Folder(app, f, Card(f.Title, Quiet(() => Count(f)), Square(TileCover(Ic.folder, 0), 0), () => r.Go(new Route.Folder(f.Id)), 0, () => Menus.Folder(f))),
                Tile.List { It: var p } => PlaylistCard(p, 0), _ => new Grid(),
            })
            : Lazy.Rows(All, t => t.Id, t => t switch {
                Tile.Liked => CoverRow(L("nav.liked"), Quiet(LikedText), LikedCover(48), () => r.Go(new Route.Liked())),
                Tile.Recent => CoverRow(L("pages.library.recent"), L("pages.library.filter.albums"), TileCover(Ic.clock), () => r.Go(new Route.Recent())),
                Tile.Folder { It: var f } => Folder(app, f, CoverRow(f.Title, Quiet(() => Count(f)), TileCover(Ic.folder), () => r.Go(new Route.Folder(f.Id)), menu: () => Menus.Folder(f))),
                Tile.List { It: var p } => PlaylistLine(p), _ => new Grid(),
            }).Side());
    }
    public static FrameworkElement PlaylistLine(PlaylistSummary p) => CoverRow(p.Name, p.Line, PlaylistCover(p, 48), () => App.Now.Model.Router.Go(new Route.Playlist(p.Id)), p.Pinned ? PinMark() : null, () => Menus.Playlist(p)).Dragged(() => Drag.Of(p));
    /// <summary>В папку плейлист можно бросить</summary>
    private static Grid Folder(AppModel app, PlaylistFolder f, FrameworkElement look) {
        var back = Plate(null, Ink.Fill2, Metrics.Radius).Also(b => { b.Visibility = Visibility.Collapsed; b.IsHitTestVisible = false; });
        return Box(back, look).Drops(d => d.List is { Kind: PlaylistKind.User } l && l.FolderId != f.Id ? L("folder.moveTo") : null, async (d, _) => { try { await app.Library.Move(d.List!.Id, f.Id); } catch (CoreError) { app.Show("folder.failed", error: true); } },
            over => back.Visibility = over != null ? Visibility.Visible : Visibility.Collapsed);
    }

    public static UIElement FolderScreen(string id) {
        var app = App.Now.Model;
        var (lib, r) = (app.Library, app.Router);
        PlaylistFolder? It() => lib.Playlists.Folders?.FirstOrDefault(f => f.Id == id);
        // Папку удалили — смотреть больше не на что
        Effect(() => lib.Loaded && It() == null, gone => { if (gone) r.Pop(); });
        return Screen(() => It()?.Title ?? "", () => Live(() => !lib.Inside(id).Any(), none => none ? EmptyView(Ic.folder, L("folder.empty"), L("pages.library.empty.folderText"))
            : Live(() => app.Prefs.LibraryGrid, grid => grid ? CardGrid(() => lib.Inside(id), p => p.Id, p => PlaylistCard(p, 0)) : Lazy.Rows(() => lib.Inside(id), p => p.Id, PlaylistLine).Side())), () => MoreButton(() => It() is { } f ? Menus.Folder(f) : [], 40, Ink.Text2));
    }

    // Альбомы и артисты: список приходит целиком, страницами

    private static (State<List<T>> items, State<bool> loaded, State<CoreError?> error, Func<Task> again) Pages<P, T>(AppModel app, string path, Func<P, (Arr<T> items, string? next)> open) {
        var (items, loaded, error) = (new State<List<T>>(Kept.Get<List<T>>(path) ?? []), new State<bool>(Kept.Get<List<T>>(path) != null), new State<CoreError?>(null));
        async Task Load(CancellationToken stop) {
            try {
                var (all, cursor) = (new List<T>(), (string?)null);
                do {
                    var (page, next) = open(await app.Core.Get<P>(path + (cursor == null ? "" : $"&cursor={Client.Q(cursor)}")));
                    if (stop.IsCancellationRequested) return;
                    all.AddRange(page); cursor = next;
                    if (items.Value.Count < all.Count) items.Value = [.. all];
                } while (cursor != null);
                (items.Value, loaded.Value, error.Value) = (all, true, null);
                Kept.Put(path, all);
            } catch (CoreError e) { error.Value = e; }
        }
        Launch(() => app.Library.Version, (_, stop) => Load(stop));
        return (items, loaded, error, () => Load(default));
    }
    private static Grid Paged<T>((State<List<T>> items, State<bool> loaded, State<CoreError?> error, Func<Task> again) p, Func<UIElement> full, Func<UIElement> empty) =>
        Live(() => p.items.Value.Count > 0 ? 3 : p.error.Value != null ? 2 : p.loaded.Value ? 1 : 0, k => k switch { 3 => full(), 2 => FailView(Quiet(() => p.error.Value!), () => _ = p.again()), 1 => empty(), _ => LoadingView() });

    private static Flex Albums(AppModel app) {
        var soon = Fetch<UpcomingList>(() => "/api/library/upcoming", () => app.Library.Version);
        var all = Pages<SavedAlbumPage, SavedAlbum>(app, "/api/library/albums?limit=200", p => (p.Items, p.NextCursor));
        string Kind(AlbumSummary a) => $"{L($"record.{a.RecordType.Word()}")} · {a.Artist.Name}";
        return Column(28, Live(() => soon.Value is { Items.Count: > 0 } s ? MusicScreens.Soon(s.Items, L("pages.library.soon")) : null),
            Paged(all, () => Live(() => app.Prefs.LibraryGrid, grid => grid ? CardGrid(() => all.items.Value.Select(x => x.Album), a => a.Id, a => AlbumCard(a, 0))
                : Lazy.Rows(() => all.items.Value.Select(x => x.Album), a => a.Id, a => CoverRow(a.Title, Kind(a), Cover(a.Image, 48, symbol: Ic.album), () => app.Router.Go(new Route.Album(a.Id)), menu: () => Menus.Album(a)).Dragged(() => Drag.Of(a))).Side()), () => Empty(Ic.album, "albums")));
    }
    private static Grid Artists(AppModel app) {
        var all = Pages<FollowedArtistPage, FollowedArtist>(app, "/api/library/artists?limit=200", p => (p.Items, p.NextCursor));
        List<Item> Menu(ArtistSummary a) => [.. Menus.Artist(a), new(L("pages.library.unfollow"), () => app.Library.Mark(MarkKind.Artist, a.Id, a.Name, false), Ic.minus)];
        return Paged(all, () => Live(() => app.Prefs.LibraryGrid, grid => grid ? CardGrid(() => all.items.Value.Select(x => x.Artist), a => a.Id, a => ArtistCard(a, 0))
            : Lazy.Rows(() => all.items.Value.Select(x => x.Artist), a => a.Id, a => CoverRow(a.Name, L("record.artist"), Cover(a.Image, 48, round: true, symbol: Ic.person), () => app.Router.Go(new Route.Artist(a.Id)), menu: () => Menu(a))).Side()), () => Empty(Ic.person, "artists"));
    }

    // Скачанное

    private static Flex Downloaded(AppModel app) {
        var (lib, r) = (app.Library, app.Router);
        var (albums, tracks) = (new State<Dictionary<string, AlbumSummary>>([]), new State<IReadOnlyList<Track>>([]));
        IEnumerable<string> Ids(string kind) => lib.Offline.Pins.Where(p => p.Kind == kind).Select(p => p.RefId).OfType<string>();
        Launch(() => Ids("track").ToArr(), async (ids, stop) => { try { var all = await MusicScreens.Lookup(app, ids); if (!stop.IsCancellationRequested) tracks.Value = all; } catch (CoreError) { } });
        Launch(() => Ids("album").ToArr(), async (ids, stop) => {
            foreach (var id in ids.Where(i => !Quiet(() => albums.Value).ContainsKey(i))) if (await app.Core.Maybe<AlbumDetail>($"/api/albums/{id}") is { } d) { if (stop.IsCancellationRequested) return; albums.Value = new(albums.Value) { [id] = d.Album }; }
        });
        static string Ready(OfflineStatus.Pin p) => p.TracksReady < p.TracksTotal ? L("offline.downloading", ("done", $"{p.TracksReady}"), ("total", $"{p.TracksTotal}")) : $"{Format.Count(p.TracksTotal, "track")} · {Format.Bytes(p.Bytes)}";
        FrameworkElement? Line(OfflineStatus.Pin p) {
            if (p.Kind == "liked") return CoverRow(L("nav.liked"), Ready(p), LikedCover(48), () => r.Go(new Route.Liked()), menu: () => [new(L("offline.remove"), () => lib.Pin(MarkKind.Liked, "liked", false), Ic.trash)]);
            if (p.Kind == "playlist" && lib.Playlists.Items.FirstOrDefault(x => x.Id == p.RefId) is { } l) return CoverRow(l.Name, Ready(p), PlaylistCover(l, 48), () => r.Go(new Route.Playlist(l.Id)), menu: () => Menus.Playlist(l));
            if (p.Kind == "album" && p.RefId is { } id && albums.Value.GetValueOrDefault(id) is { } a) return CoverRow(a.Title, $"{a.Artist.Name} · {Ready(p)}", Cover(a.Image, 48, symbol: Ic.album), () => r.Go(new Route.Album(a.Id)), menu: () => Menus.Album(a));
            return null;
        }
        return Column(0, FormRow(Quiet(() => L("pages.library.deviceSize", ("size", Format.Bytes(lib.Offline.Usage.TotalBytes)))), () => r.Go(new Route.Page(SettingsPage.Downloads)), Ic.downloaded).Side(bottom: 12),
            Live(() => lib.Offline.Pins.Count == 0 ? lib.Offline.Reserve.Ready == 0 : (bool?)null, none => none == false ? null : none == true ? Empty(Ic.download, "downloaded")
                : Column(0, Live(() => Column(0, lib.Offline.Pins.Where(p => p.Kind != "track").Select(Line))).Side(),
                    Live(() => tracks.Value.Count > 0, any => !any ? null : Column(8, SectionTitle(L("pages.library.tracks")).Side(top: 24), TrackLines(() => tracks.Value, PlayFrom.Of(ContextType.Library, "downloaded", L("pages.library.filter.downloaded"))))))));
    }
}
