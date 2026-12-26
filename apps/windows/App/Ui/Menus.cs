using Microsoft.UI.Xaml;
using Windows.ApplicationModel.DataTransfer;

namespace DalyWave.Ui;

/// <summary>Меню треков, альбомов, артистов и плейлистов: одни и те же в строке, на карточке, сбоку и в плеере</summary>
static class Menus {
    private static AppModel Model => App.Now.Model;
    private static Router Router => Model.Router;
    private static Player Player => Model.Player;

    /// <summary>Ссылка сайта — в буфер обмена</summary>
    private static Item Share(string path) => new(L("share.action"), () => Copy(Model.Url(path)), Ic.share);
    public static void Copy(string url) { var d = new DataPackage(); d.SetText(url); Clipboard.SetContent(d); Model.Show("share.copied", icon: "check"); }

    public static List<Item> Track(Track x, bool inPlayer = false, Action? takeOut = null, IEnumerable<Item>? extras = null) {
        var (lib, all) = (Model.Library, new List<Item>());
        var (liked, pinned) = (lib.IsLiked(x), lib.PinOf(MarkKind.Track, x.Id) != null);
        if (!inPlayer) all.AddRange([new(L("track.playNext"), () => Player.PlayNext(x), Ic.next10), new(L("track.enqueue"), () => Player.Enqueue([x], x.Title), Ic.queue), Item.Line]);
        all.AddRange([new(L(liked ? "player.unlike" : "player.like"), () => Player.Like(x), liked ? Ic.heartFill : Ic.heart), new(L("track.toPlaylist"), () => Router.Sheet = new Sheet.AddToPlaylist([x]), Ic.addTo),
            new(L("track.radio"), () => Player.StartWave(seed: Player.Seed("track", x.Id), title: x.Title), Ic.radio)]);
        if (Player.Track?.Id != x.Id) all.Add(new(L("hook.listen"), () => Model.Hook.Start(x), Ic.ear));
        if (inPlayer) all.AddRange([new(L("jam.title"), () => Router.Sheet = new Sheet.Jam(), Ic.people), new(L("sound.sleep"), () => Router.Sheet = new Sheet.Sleep(), Ic.moon), .. extras ?? []]);
        if (takeOut != null) all.Add(new(L("pl.remove"), takeOut, Ic.minus) { Danger = true });
        all.Add(new(L(pinned ? "offline.remove" : "track.download"), () => lib.Pin(MarkKind.Track, x.Id, !pinned), pinned ? Ic.trash : Ic.download));
        all.Add(Item.Line);
        if (x.Artists.Count > 1) all.Add(new(L("track.goArtist"), icon: Ic.person) { Inside = [.. x.Artists.Select(a => new Item(a.Name, () => Router.Go(new Route.Artist(a.Id))))] });
        else if (x.Artists.FirstOrDefault() is { } a) all.Add(new(L("track.goArtist"), () => Router.Go(new Route.Artist(a.Id)), Ic.person));
        if (x.Album is { } al) all.Add(new(L("track.goAlbum"), () => Router.Go(new Route.Album(al.Id)), Ic.album));
        all.AddRange([new(L("track.about"), () => Router.Sheet = new Sheet.Credits(x), Ic.info), new(L("track.why"), () => Router.Sheet = new Sheet.Why(x), Ic.why), new(L("components.music.StoryShare.title"), () => Router.Sheet = new Sheet.Story(x), Ic.story)]);
        if (Model.Motion.HasClip(x)) all.Add(new(L("track.hideClip"), () => Model.Motion.Hide(x, Model), Ic.hidden));
        all.AddRange([Share($"/track/{x.Id}"), Item.Line,
            new(L("track.block"), icon: Ic.dislike) { Inside = [new(x.Title, () => Block("track", x.Id, "track.blocked", ("title", x.Title))), .. x.Artists.Select(a => new Item(a.Name, () => Block("artist", a.Id, "track.blockedArtist", ("name", a.Name))))] },
            new(L("track.wrongRecording"), () => Router.Sheet = new Sheet.Report(x), Ic.flag)]);
        return all;
    }
    private static async void Block(string kind, string id, string key, (string, object?) arg) {
        var path = $"/api/library/blocked/{kind}/{id}";
        try { await Model.Core.Run("PUT", path); Model.Show(key, [arg], "check", undo: () => Model.Core.Send("api", new JsonObject { ["method"] = "DELETE", ["path"] = path })); } catch (CoreError) { Model.Show("track.blockFailed", error: true); }
    }

    /// <summary>«Слушать» и «Перемешать» прямо с карточки, не открывая страницу</summary>
    private static Item[] Playing(PlayFrom from) => [new(L("common.play"), () => Play(from, false), Ic.play), new(L("common.shuffle"), () => Play(from, true), Ic.shuffle)];
    public static async void Play(PlayFrom from, bool shuffle) {
        if (from.Id is not { } id) return;
        try {
            var tracks = from.Type switch {
                ContextType.Album => (IEnumerable<Track>)(await Model.Core.Get<AlbumDetail>($"/api/albums/{id}")).Tracks, ContextType.Artist => (await Model.Core.Get<ArtistDetail>($"/api/artists/{id}")).TopTracks,
                _ => (await Model.Core.Get<PlaylistDetail>($"/api/playlists/{id}")).Items.Select(i => i.Track),
            };
            Player.Play(tracks, from, shuffle: shuffle);
        } catch (CoreError) { Model.Show("pl.failed", error: true); }
    }
    private static Item Keep(MarkKind kind, string id) { var pinned = Model.Library.PinOf(kind, id) != null; return new(L(pinned ? "offline.remove" : "offline.downloadAll"), () => Model.Library.Pin(kind, id, !pinned), pinned ? Ic.trash : Ic.download); }

    public static List<Item> Album(AlbumSummary a) {
        var saved = Model.Library.IsOn(MarkKind.Album, a.Id, a.Saved);
        return [.. Playing(PlayFrom.Of(ContextType.Album, a.Id, a.Title)), Item.Line, new(L(saved ? "pages.album._id.unsave" : "pages.album._id.save"), () => Model.Library.Mark(MarkKind.Album, a.Id, a.Title, !saved), saved ? Ic.minus : Ic.plus),
            Keep(MarkKind.Album, a.Id), new(L("pages.album._id.toArtist"), () => Router.Go(new Route.Artist(a.Artist.Id)), Ic.person), Share($"/album/{a.Id}")];
    }
    public static List<Item> Artist(ArtistSummary a) => [.. Playing(PlayFrom.Of(ContextType.Artist, a.Id, a.Name)), new(L("track.radio"), () => Player.StartWave(seed: Player.Seed("artist", a.Id), title: a.Name), Ic.radio), Item.Line, Share($"/artist/{a.Id}")];

    /// <summary>`opened` — меню на самой странице плейлиста: «Слушать» и «Скачать» там уже есть</summary>
    public static List<Item> Playlist(PlaylistSummary p, bool opened = false) {
        var all = new List<Item>();
        var mine = p.Kind == PlaylistKind.User && (p.Access ?? PlaylistAccess.Owner) == PlaylistAccess.Owner;
        if (!opened) all.AddRange([.. Playing(PlayFrom.Of(ContextType.Playlist, p.Id, p.Name)), Item.Line]);
        all.Add(new(L("track.enqueue"), async () => { if (await Model.Core.Maybe<PlaylistDetail>($"/api/playlists/{p.Id}") is { } d) Player.Enqueue(d.Items.Select(i => i.Track), p.Name); }, Ic.queue));
        if (p.Access != PlaylistAccess.Viewer) all.Add(new(L(p.Pinned ? "pl.unpin" : "pl.pin"), () => Change(p, p.Pinned ? "DELETE" : "PUT", "/pin"), p.Pinned ? Ic.unpin : Ic.pin));
        if (mine) {
            var folders = Model.Library.Playlists.Folders ?? [];
            all.Add(new(L("folder.moveTo"), icon: Ic.folder) { Inside = [.. folders.Where(f => f.Id != p.FolderId).Select(f => new Item(f.Title, () => Move(p, f))), .. p.FolderId == null ? Array.Empty<Item>() : [new Item(L("folder.moveOut"), () => Move(p, null))], new(L("folder.new"), () => Router.Sheet = new Sheet.NewFolder(), Ic.folderPlus)] });
            all.Add(new(L(p.Collaborative == true ? "pl.people" : "pl.invite"), () => Router.Sheet = new Sheet.People(p), Ic.personAdd));
            all.Add(new(L("pl.set.title"), () => Router.Sheet = new Sheet.BuildSet(p), Ic.sliders));
        }
        if (!opened) all.Add(Keep(MarkKind.Playlist, p.Id));
        all.Add(new(L(p.Kind == PlaylistKind.User ? "pl.duplicate" : "pl.saveAs"), () => Duplicate(p), Ic.copy));
        all.Add(Export($"/api/export/playlists/{p.Id}", p.Name));
        all.Add(Share($"/playlist/{p.Id}"));
        if (mine) all.AddRange([Item.Line, new(L("pl.delete"), () => Delete(p), Ic.trash) { Danger = true }]);
        else if (p.Access == PlaylistAccess.Member) all.AddRange([Item.Line, new(L("pl.leave"), () => Leave(p), Ic.signOut) { Danger = true }]);
        return all;
    }
    /// <summary>Сохранить список файлом</summary>
    public static Item Export(string path, string name) => new(L("export.action"), icon: Ic.save) { Inside = [.. ((string[])["csv", "m3u8", "json"]).Select(f => new Item(f.ToUpperInvariant(), async () => {
        if (await Files.Save($"{name}.{f}") is not { } to) return;
        try { await Model.Core.Data("download", new JsonObject { ["path"] = $"{path}?format={f}", ["to"] = to }); Model.Show("export.saved", icon: "check"); } catch (CoreError e) { Model.Show(e.Status == 429 ? "export.busy" : "export.failed", error: true); }
    }))] };
    private static async void Change(PlaylistSummary p, string method, string path) { try { await Model.Core.Run(method, $"/api/playlists/{p.Id}{path}"); await Model.Library.Load(); } catch (CoreError) { Model.Show("pl.failed", error: true); } }
    private static async void Move(PlaylistSummary p, PlaylistFolder? to) { try { await Model.Library.Move(p.Id, to?.Id); } catch (CoreError) { Model.Show("pl.failed", error: true); } }
    private static async void Duplicate(PlaylistSummary p) {
        var own = p.Kind == PlaylistKind.User;
        try {
            var d = await Model.Core.Api<PlaylistDetail>("POST", $"/api/playlists/{p.Id}/duplicate", new JsonObject { ["title"] = own ? L("pl.copyTitle", ("title", p.Name)) : p.Name });
            await Model.Library.Load();
            Model.Show(own ? "pl.duplicated" : "pl.saved", [("title", d.Playlist.Name)], "check");
        } catch (CoreError) { Model.Show("pl.failed", error: true); }
    }
    public static void Delete(PlaylistSummary p) => Ask(L("pl.deleteTitle", ("title", p.Name)), L("pl.deleteText"), new Item(L("pl.delete"), () => End(p, $"/api/playlists/{p.Id}", "pl.deleted")) { Danger = true });
    public static void Leave(PlaylistSummary p) => Ask(L("pl.leaveTitle", ("title", p.Name)), L("pl.leaveText"), new Item(L("pl.leave"), () => End(p, $"/api/playlists/{p.Id}/members/{Model.User?.Id}", "pl.left")) { Danger = true });
    private static async void End(PlaylistSummary p, string path, string said) {
        if (Router.Path(Router.Tab)[^1].Route is Route.Playlist r && r.Id == p.Id) Router.Pop();
        if (Router.Tab == Tab.Of(p.Id)) Router.Tab = Tab.Library;
        try { await Model.Core.Run("DELETE", path); await Model.Library.Load(); Model.Show(said, [("title", p.Name)], "check"); } catch (CoreError) { Model.Show("pl.failed", error: true); }
    }
    public static List<Item> Folder(PlaylistFolder f) => [new(L("folder.rename"), () => Router.Sheet = new Sheet.Rename(f), Ic.edit),
        new(L("folder.delete"), () => Ask(L("folder.deleteTitle", ("title", f.Title)), L("folder.deleteText"), new Item(L("folder.delete"), () => Model.ChangeFolder(f, "DELETE")) { Danger = true }), Ic.trash) { Danger = true }];
    /// <summary>Что создать — одно и то же в медиатеке и сбоку</summary>
    public static List<Item> Create => [new(L("pages.library.newPlaylist"), () => Router.Sheet = new Sheet.NewPlaylist(), Ic.playlist), new(L("folder.new"), () => Router.Sheet = new Sheet.NewFolder(), Ic.folderPlus), new(L("pages.library.byDescription"), () => Router.Go(new Route.Describe("")), Ic.sparkle)];
    public static List<Item> Sorting => [.. ((PlaylistSort[])[PlaylistSort.Recent, PlaylistSort.Title, PlaylistSort.Custom]).Select(s => new Item(L($"plSort.{s.Word()}"), () => Model.Library.SetSort(s)) { On = Model.Library.Sort == s })];
}

static partial class Kit {
    /// <summary>Меню правой кнопкой: список собирается в миг нажатия</summary>
    public static T Context<T>(this T e, Func<IReadOnlyList<Item>> items) where T : FrameworkElement {
        var owner = Owner.Now;
        e.ContextRequested += (_, a) => { a.Handled = true; var p = a.TryGetPosition(e, out var at) ? at : (Windows.Foundation.Point?)null; if (owner != null) owner.Do(() => Menu(e, items(), p)); else Menu(e, items(), p); };
        return e;
    }
    /// <summary>Кнопка «⋯»</summary>
    public static Press MoreButton(Func<IReadOnlyList<Item>> items, double side = 36, Microsoft.UI.Xaml.Media.Brush? color = null, string? icon = null, string? label = null, Microsoft.UI.Xaml.Media.Brush? fill = null) {
        Press? p = null;
        p = SignButton(icon ?? Ic.more, label ?? L("common.more"), () => Menu(p!, items(), end: true), 18, side, color ?? Ink.Text3, fill);
        return p;
    }
}
