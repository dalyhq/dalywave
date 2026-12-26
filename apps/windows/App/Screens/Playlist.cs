using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Плейлист: свой, совместный, подборка или микс — и правка своего</summary>
static class PlaylistScreens {
    public static UIElement Playlist(string id) {
        var app = App.Now.Model;
        var data = Fetch<PlaylistDetail>(() => $"/api/playlists/{id}", () => app.Library.Version);
        return Screen((Func<string>?)null, () => Steady(data, now => {
            var from = PlayFrom.Of(ContextType.Playlist, id, Quiet(now).Playlist.Name);
            var tracks = Memo(() => (IReadOnlyList<Track>)[.. now().Items.Select(i => i.Track)]);
            bool Mine() { var p = now().Playlist; return p.Kind == PlaylistKind.User && p.Access != PlaylistAccess.Viewer; }
            // Шапка перестраивается только вместе с самим плейлистом, строки — сами по себе
            var head = Live(() => (now().Playlist, Mine()), k => {
                var (p, mine) = k;
                return CollectionHead(p.Name, Quiet(() => now().Items.Count == 0 ? "" : $"{Format.Count(now().Items.Count, "track")} · {Format.Length(now().Items.Sum(i => i.Track.DurationMs))}"), PlaylistCover(p, 232), from, () => tracks.Value, People(app, p), p.Description, (MarkKind.Playlist, id),
                    () => [.. mine ? (Item[])[new(L("pl.edit"), () => Edit(app, id), Ic.edit), new(L("pl.addTracks"), () => AddTracks(app, id), Ic.plus), Item.Line] : [], .. Menus.Playlist(p, true)]);
            });
            return Column(12, head, Live(() => now().Items.Count == 0, none => none
                    ? EmptyView(Ic.playlist, L("pages.playlist._id.empty"), Quiet(Mine) ? L("pages.playlist._id.emptyMine") : null, Quiet(Mine) ? Soft(L("pl.addTracks"), () => AddTracks(app, id), Ic.plus, compact: true) : null)
                    : TrackLines(() => tracks.Value, from, menu: (x, i) => Menus.Track(x, takeOut: Quiet(Mine) ? () => Remove(app, data, Quiet(now).Items[i]) : null))),
                Live(() => now().Playlist is { } p && (p.Kind == PlaylistKind.Smart || p.Generator == "describe") && p.Access != PlaylistAccess.Viewer, on => on ? Smart(app, id) : null));
        }));
    }

    private static FrameworkElement? People(AppModel app, PlaylistSummary p) {
        if (p.Members is { Count: > 0 } all) {
            var everyone = p.Owner is { } o ? all.Where(m => m.Id != o.Id).Prepend(o).ToList() : [.. all];
            var names = string.Join(", ", everyone.Take(2).Select(m => m.Name));
            var faces = new Grid { HorizontalAlignment = HorizontalAlignment.Left };
            foreach (var (m, i) in everyone.Take(3).Select((m, i) => (m, i))) faces.Children.Add(Avatar(m.Name, m.AvatarUrl, 24).Left().Margin(left: i * 16));
            return new Press(() => app.Router.Sheet = new Sheet.People(p), Row(8, faces.Mid(), Txt(everyone.Count > 2 ? L("pages.playlist._id.andMore", ("names", names), ("n", $"{everyone.Count - 2}")) : names, 14, Weight.Medium, lines: 1).Mid())) { Lit = Lit.None, Label = names, HorizontalAlignment = HorizontalAlignment.Left };
        }
        return p.Owner is { } owner && owner.Id != app.User?.Id ? TextButton(owner.Name, () => app.Router.Go(new Route.Friend(owner.Id))) : null;
    }
    /// <summary>Убрать и вернуть: на экране сразу, сервер — следом</summary>
    private static async void Remove(AppModel app, Remote<PlaylistDetail> data, PlaylistItem item) {
        if (Quiet(() => data.Value) is not { } d) return;
        var at = d.Items.ToList().FindIndex(i => i.Id == item.Id);
        var after = at > 0 ? d.Items[at - 1].Id : null;
        data.Edit(v => v with { Items = v.Items.Where(i => i.Id != item.Id).ToArr() });
        try {
            await app.Core.Run("POST", $"/api/playlists/{d.Playlist.Id}/items/remove", new JsonObject { ["itemIds"] = Json.List((string[])[item.Id]) });
            app.Library.ReloadSoon();
            app.Show("pl.removed", [("title", item.Track.Title)], "check", undo: async () => {
                var back = new JsonObject { ["trackIds"] = Json.List((string[])[item.Track.Id]) };
                if (after != null) back["afterItemId"] = after; else back["atStart"] = true;
                try { await app.Core.Run("POST", $"/api/playlists/{d.Playlist.Id}/items", back); await data.Again(); app.Library.ReloadSoon(); } catch (CoreError) { app.Show("pl.failed", error: true); }
            });
        } catch (CoreError) { app.Show("pl.failed", error: true); await data.Again(); }
    }

    /// <summary>Подборка по описанию: добавить похожего и обновлять саму каждую неделю</summary>
    private static Grid Smart(AppModel app, string id) {
        const string key = "pages.playlist._id.";
        var (it, busy) = (new State<DescribedPlaylist?>(null), new State<bool>());
        Launch(async _ => it.Value = await app.Core.Maybe<DescribedPlaylist>($"/api/playlists/{id}/describe"));
        async void More() {
            busy.Value = true;
            try { var n = (await app.Core.Api<DescribedAdded>("POST", $"/api/playlists/{id}/describe/more", new JsonObject { ["count"] = 10 })).TrackIds.Count; app.Show(n == 0 ? key + "noMore" : key + "moreAdded", [("n", $"{n}")], n == 0 ? null : "check"); app.Library.ReloadSoon(); }
            catch (CoreError) { app.Show("pl.failed", error: true); }
            busy.Value = false;
        }
        async void Weekly(bool on) {
            var was = it.Value; if (was != null) it.Value = was with { Weekly = on };
            try { it.Value = await app.Core.Api<DescribedPlaylist>("PATCH", $"/api/playlists/{id}/describe", new JsonObject { ["weekly"] = on }); app.Show(key + (on ? "weeklyOn" : "weeklyOff"), icon: "check"); } catch (CoreError) { it.Value = was; app.Show("pl.failed", error: true); }
        }
        return Live(() => it.Value != null, on => !on ? null : Column(10, Soft(L(key + "moreLikeThis"), More, Ic.plus).Wait(() => busy.Value), Toggle(L(key + "weekly"), () => it.Value?.Weekly == true, Weekly).Max(420).Left()).Side(top: 18));
    }

    // Правка

    private static void Edit(AppModel app, string id) => Panel(L("pl.edit"), s => {
        var data = Fetch<PlaylistDetail>(() => $"/api/playlists/{id}");
        return Loadable(data, d => {
            var (title, about, items, busy) = (new State<string>(d.Playlist.Name), new State<string>(d.Playlist.Description), new LiveList<PlaylistItem>(), new State<bool>());
            items.Set(d.Items);
            var gone = new HashSet<string>();
            async void Image(string? file) {
                busy.Value = true;
                try {
                    if (file != null) await app.Upload<JsonNode?>("PUT", $"/api/playlists/{id}/cover", file, Files.Mime(file), "cover"); else await app.Core.Run("DELETE", $"/api/playlists/{id}/cover");
                    await data.Again(); await app.Library.Load();
                } catch (CoreError) { app.Show("pl.coverFailed", error: true); }
                busy.Value = false;
            }
            async void Save() {
                var name = title.Value.Trim();
                if (name.Length == 0) return;
                busy.Value = true;
                try {
                    if (name != d.Playlist.Name || about.Value.Trim() != d.Playlist.Description) await app.Core.Run("PATCH", $"/api/playlists/{id}", new JsonObject { ["title"] = name, ["description"] = about.Value.Trim() });
                    if (gone.Count > 0) await app.Core.Run("POST", $"/api/playlists/{id}/items/remove", new JsonObject { ["itemIds"] = Json.List(gone) });
                    var order = items.Select(i => i.Id).ToList();
                    if (!order.SequenceEqual(d.Items.Where(i => !gone.Contains(i.Id)).Select(i => i.Id))) await app.Core.Run("PUT", $"/api/playlists/{id}/order", new JsonObject { ["itemIds"] = Json.List(order) });
                    await app.Library.Load();
                    s.Close();
                } catch (CoreError) { app.Show("pl.failed", error: true); }
                busy.Value = false;
            }
            Press? cover = null;
            void Covers() => Menu(cover!, [new(L("pl.coverChoose"), async () => { if (await Files.One(Files.Images) is { } f) Image(f); }, Ic.image), .. d.Playlist.Image == null ? (Item[])[] : [new(L("pl.coverMosaic"), () => Image(null), Ic.grid)]]);
            cover = new Press(Covers, Box(PlaylistCover(d.Playlist, 132), Plate(Sign(Ic.image, 22, Ink.Snow).Center().Mid(), Ink.Of(Ink.Black(0.45)), Metrics.Radius).Mute())) { Lit = Lit.None, Radius = Metrics.Radius, Label = L("pl.coverChange"), Width = 132, Height = 132, VerticalAlignment = VerticalAlignment.Top };
            cover.Bind(c => c.Busy = busy.Value);
            var rows = Lazy.Rows(() => items, i => i.Id, i => Row(12, Sign(Ic.updown, 16, Ink.Text4).Mid(), Cover(i.Track.Album?.Image, 40, 5).Mid(), Column(1, Txt(i.Track.FullTitle, 15, Weight.Medium, lines: 1), Txt(i.Track.ArtistLine, 13, color: Ink.Text3, lines: 1)).Mid().Grow(),
                SignButton(Ic.up, $"{L("pl.reorder")}: {i.Track.Title}", () => Shift(i, -1), 14, 32, Ink.Text3), SignButton(Ic.down, $"{L("pl.reorder")}: {i.Track.Title}", () => Shift(i, 1), 14, 32, Ink.Text3),
                SignButton(Ic.close, L("pl.removeTrack", ("title", i.Track.Title)), () => { gone.Add(i.Id); items.Remove(i); }, 14, 32, Ink.Text3)).Least(height: 54).Carried(i.Track, () => At(i), items.Move));
            int At(PlaylistItem i) => items.ToList().FindIndex(k => k.Id == i.Id);
            void Shift(PlaylistItem i, int by) { var at = At(i); var to = at + by; if (at < 0 || to < 0 || to >= items.Count) return; items.Move(at, to); }
            return Column(20, Row(20, cover, Column(12, Field(title, L("pl.titleLabel"), limit: 200), Field(about, L("pl.descLabel"), L("pl.descPlaceholder"), 2000, 3)).Grow()),
                Live(() => items.Count == 0, none => none ? Txt(L("pl.editEmpty"), 14, color: Ink.Text3) : rows),
                Row(10, Solid(L("pl.done"), Save).Wait(() => busy.Value).When(() => title.Value.Trim().Length > 0), Soft(L("common.cancel"), s.Close)));
        });
    }, 640);

    /// <summary>Добавить треки: подходящие к плейлисту, из любимых или поиском</summary>
    private static void AddTracks(AppModel app, string id) => Panel(L("pl.addTracks"), s => {
        var (query, found, fits, liked, inside) = (new State<string>(""), new State<IReadOnlyList<Track>?>(null), new State<IReadOnlyList<Track>>([]), new State<IReadOnlyList<Track>>([]), new State<HashSet<string>>([]));
        Launch(async stop => {
            if (await app.Core.Maybe<PlaylistDetail>($"/api/playlists/{id}") is { } d) {
                inside.Value = [.. d.Items.Select(i => i.Track.Id)];
                try { if (d.Items.Count > 0) fits.Value = (await app.Core.Api<TrackList>("POST", "/api/tracks/suggest", new JsonObject { ["trackIds"] = Json.List(d.Items.TakeLast(50).Select(i => i.Track.Id)), ["exclude"] = Json.List(inside.Value), ["limit"] = 20 })).Items; } catch (CoreError) { }
            }
            if (await app.Core.Maybe<LikedTrackPage>("/api/library/tracks?limit=30") is { } l) liked.Value = [.. l.Items.Select(i => i.Track)];
        });
        Launch(() => query.Value.Trim(), async (q, stop) => {
            if (q.Length < 2) { found.Value = null; return; }
            await Task.Delay(250, stop);
            if (await app.Core.Maybe<SearchResults>($"/api/search?q={Client.Q(q)}&limit=30") is { } r && !stop.IsCancellationRequested) found.Value = r.Tracks;
        });
        async void Add(Track x) {
            inside.Value = [.. inside.Value, x.Id];
            try { await app.Core.Run("POST", $"/api/playlists/{id}/items", new JsonObject { ["trackIds"] = Json.List((string[])[x.Id]) }); app.Library.ReloadSoon(); } catch (CoreError) { inside.Value = [.. inside.Value.Where(i => i != x.Id)]; app.Show("pl.addFailed", error: true); }
        }
        UIElement Line(Track x) => Row(12, Cover(x.Album?.Image, 42, 5).Mid(), Column(1, Txt(x.FullTitle, 15, Weight.Medium, lines: 1), Txt(x.ArtistLine, 13, color: Ink.Text3, lines: 1)).Mid().Grow(),
            SignButton(() => inside.Value.Contains(x.Id) ? Ic.check : Ic.plus, () => L(inside.Value.Contains(x.Id) ? "pl.inPlaylist" : "pl.addTrack"), () => { if (!Quiet(() => inside.Value).Contains(x.Id)) Add(x); }, () => inside.Value.Contains(x.Id), 16, 36)).Least(height: 56);
        Flex? Part(string title, IReadOnlyList<Track> all) => all.Count == 0 ? null : Column(4, FieldLabel(title).Margin(top: 8), Column(0, all.Select(Line)));
        s.Closed += () => app.Library.ReloadSoon();
        return Column(12, SearchLine(query, L("pl.searchTracks")), Live(() => found.Value is { } f ? f.Count == 0 ? Txt(L("pl.noMatch"), 14, color: Ink.Text3).Margin(top: 8) : Column(0, f.Select(Line)) : Column(12, Part(L("pl.fits"), fits.Value), Part(L("pl.fromLiked"), liked.Value))));
    }, 560);
}
