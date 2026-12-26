namespace DalyWave.Core;

public enum MarkKind { Track, Album, Artist, Playlist, Liked }

/// <summary>Медиатека: списки, сердца и загрузки. Свежие правки важнее того, что прислал сервер</summary>
public sealed class Library(Client core) : Model {
    public PlaylistList Playlists { get => Read(field); private set => Write(ref field, value); } = new();
    public bool Loaded { get => Read(field); private set => Write(ref field, value); }
    public long? LikedCount { get => Read(field); private set => Write(ref field, value); }
    public OfflineStatus Offline { get => Read(field); internal set => Write(ref field, value); } = new();
    /// <summary>Меняется, когда медиатеку поменяли: экраны перечитывают себя</summary>
    public int Version { get => Read(field); private set => Write(ref field, value); }
    public PlaylistSort Sort { get => Read(field); private set => Write(ref field, value); } = PlaylistSort.Recent;
    private readonly LiveMap<string, object> marks = new(), status = new();
    private readonly LiveMap<string, TrackDownload> downloads = new();

    public async Task Load() {
        var (lists, settings, summary) = (core.Maybe<PlaylistList>("/api/playlists"), core.Maybe<UserSettings>("/api/settings"), core.Maybe<JsonNode>("/api/library"));
        await Task.WhenAll(lists, settings, summary);
        if (lists.Result is { } p) { Playlists = p; Loaded = true; }
        if (settings.Result is { } s) Sort = s.PlaylistSort;
        // Ход загрузок ядро присылает само, а что уже скачано — только по вопросу
        try { foreach (var d in await core.Call<Arr<TrackDownload>>("offline.downloads")) downloads[d.TrackId] ??= d; } catch (CoreError) { }
        LikedCount = summary.Result.At("counts").Long("likedTracks") ?? LikedCount;
    }
    public void Reset() { reload++; (Playlists, Loaded, LikedCount) = (new(), false, null); marks.Clear(); status.Clear(); downloads.Clear(); Version++; }

    private int reload;
    /// <summary>Несколько событий подряд — одно перечитывание</summary>
    public async void ReloadSoon() {
        var mine = ++reload;
        await Task.Delay(400);
        if (mine != reload) return;
        await Load();
        if (mine != reload) return;
        marks.Clear();
        Version++;
    }

    /// <summary>Скачан трек — рядом и его обложка: без сети список и плеер не пустые. Здесь — путь картинки сервера</summary>
    public Action<string> CoverWanted { get; set; } = _ => { };
    private async Task KeepCover(string id) { if (await core.Maybe<Track>($"/api/tracks/{id}") is { Album.Image.Medium: { Length: > 0 } path }) CoverWanted(path); }

    internal bool Event(string name, byte[] data) {
        switch (name) {
            case "library.mark": { var j = Json.Node(data); if (j.Str("kind") is { } k && j.Str("id") is { } id && j.Flag("on") is { } on) marks[$"{k}:{id}"] = on; break; }
            case "track.status": { var j = Json.Node(data); if (j.Str("trackId") is { } id && j.Str("audioStatus") is { } s) status[id] = Wire.Parse<AudioStatus>(s) ?? AudioStatus.Unknown; break; }
            case "offline.state": if (Json.Try<OfflineStatus>(data) is { } o) Offline = o; break;
            case "offline.progress": if (Json.Try<TrackDownload>(data) is { } d) { downloads[d.TrackId] = d; if (d.State == "ready") _ = KeepCover(d.TrackId); } break;
            case "offline.synced": ReloadSoon(); break;
            default: return false;
        }
        return true;
    }

    public bool IsOn(MarkKind kind, string id, bool was) => marks[$"{kind.Word()}:{id}"] as bool? ?? was;
    public bool IsLiked(Track x) => IsOn(MarkKind.Track, x.Id, x.Liked);
    public AudioStatus Status(Track x) => status[x.Id] as AudioStatus? ?? x.AudioStatus;
    public TrackDownload? Download(string id) => downloads[id];
    public void Mark(MarkKind kind, string id, string title, bool on) {
        marks[$"{kind.Word()}:{id}"] = on;
        core.Send("library.mark", new JsonObject { ["kind"] = kind.Word(), ["id"] = id, ["title"] = title, ["on"] = on });
    }

    // Загрузки

    public OfflineStatus.Pin? PinOf(MarkKind kind, string id) => Offline.Pins.FirstOrDefault(p => p.Kind == kind.Word() && (kind == MarkKind.Liked || p.RefId == id));
    public void Pin(MarkKind kind, string id, bool on) => core.Send("offline.pin", new JsonObject { ["kind"] = kind.Word(), ["id"] = kind == MarkKind.Liked ? null : id, ["on"] = on });
    public void SetOffline(JsonObject patch) => core.Send("offline.settings", patch);

    // Плейлисты

    /// <summary>Папки и плейлисты одной лентой — в порядке, который выбрал человек; закреплённые первыми</summary>
    public abstract record Node(string Id) { public sealed record Folder(PlaylistFolder It) : Node(It.Id); public sealed record List(PlaylistSummary It) : Node(It.Id); }
    public IEnumerable<Node> Tree {
        get {
            var folders = Playlists.Folders ?? [];
            var known = folders.Select(f => f.Id).ToHashSet();
            return Ordered(folders.Select(f => (Node)new Node.Folder(f)).Concat(Playlists.Items.Where(p => p.FolderId is not { } f || !known.Contains(f)).Select(p => new Node.List(p))));
        }
    }
    public IEnumerable<PlaylistSummary> Inside(string folder) => Ordered(Playlists.Items.Where(p => p.FolderId == folder).Select(p => new Node.List(p))).Select(n => ((Node.List)n).It);
    private static string Recent(PlaylistSummary p) => string.CompareOrdinal(p.PlayedAt ?? "", p.UpdatedAt) > 0 ? p.PlayedAt! : p.UpdatedAt;
    private (bool pinned, string title, double position, string recent) Key(Node n) => n switch {
        Node.List { It: var p } => (p.Pinned, p.Name, p.Position ?? 0, Recent(p)),
        Node.Folder { It: var f } => (false, f.Title, f.Position, Playlists.Items.Where(p => p.FolderId == f.Id).Select(Recent).Append(f.UpdatedAt).Max(StringComparer.Ordinal)!),
        _ => default,
    };
    private IEnumerable<Node> Ordered(IEnumerable<Node> all) {
        var keyed = all.Select(n => (n, k: Key(n))).OrderByDescending(x => x.k.pinned);
        return (Sort switch { PlaylistSort.Title => keyed.ThenBy(x => x.k.title, StringComparer.Create(Culture, true)), PlaylistSort.Custom => keyed.ThenBy(x => x.k.position), _ => keyed.ThenByDescending(x => x.k.recent, StringComparer.Ordinal) }).Select(x => x.n);
    }
    private readonly LiveMap<string, object> folded = new();
    /// <summary>Свёрнута ли папка сбоку; свежее нажатие важнее ответа сервера</summary>
    public bool Folded(PlaylistFolder f) => folded[f.Id] as bool? ?? f.Collapsed;
    public void Fold(PlaylistFolder f, bool on) { folded[f.Id] = on; core.Send("api", new JsonObject { ["method"] = "PATCH", ["path"] = $"/api/playlist-folders/{f.Id}", ["body"] = new JsonObject { ["collapsed"] = on } }); }
    /// <summary>Перенести в папку, из папки или на место перед соседом (`before`) в «Своём порядке»</summary>
    public async Task Move(string id, string? folder = null, string? before = null) {
        var isFolder = Playlists.Folders?.Any(f => f.Id == id) == true;
        var body = isFolder ? new JsonObject() : new JsonObject { ["folderId"] = folder };
        if (before != null && Sort == PlaylistSort.Custom) {
            var level = (folder == null ? Tree : Inside(folder).Select(p => new Node.List(p))).Where(n => n.Id != id).OrderBy(n => Key(n).position).Select(n => n.Id).ToList();
            if (level.IndexOf(before) is var i and > 0) body["afterId"] = level[i - 1]; else body["atStart"] = true;
        }
        await core.Run("POST", $"/api/{(isFolder ? "playlist-folders" : "playlists")}/{id}/move", body);
        await Load();
    }

    public async void SetSort(PlaylistSort v) { Sort = v; try { await core.Run("PATCH", "/api/settings", new JsonObject { ["playlistSort"] = v.Word() }); } catch (CoreError) { } await Load(); }
    /// <summary>Плейлисты, куда можно добавлять</summary>
    public IEnumerable<PlaylistSummary> Editable => Playlists.Items.Where(p => p.Kind == PlaylistKind.User && p.Access != PlaylistAccess.Viewer);
    public async Task<PlaylistSummary> Create(string title) {
        var d = await core.Api<PlaylistDetail>("POST", "/api/playlists", new JsonObject { ["title"] = title });
        await Load();
        return d.Playlist;
    }
    public async Task Add(IEnumerable<Track> all, PlaylistSummary to) {
        await core.Run("POST", $"/api/playlists/{to.Id}/items", new JsonObject { ["trackIds"] = Json.List(all.Select(x => x.Id)) });
        ReloadSoon();
    }
}

/// <summary>Друзья: список и кто что слушает. Живое — событиями, список — перечитыванием</summary>
public sealed class Friends(Client core) : Model {
    private static FriendList Empty => new() { Shared = new() { State = default } };
    public FriendList List { get => Read(field); private set => Write(ref field, value); } = Empty;
    public bool Loaded { get => Read(field); private set => Write(ref field, value); }
    public CoreError? Error { get => Read(field); private set => Write(ref field, value); }
    /// <summary>Поменялся список — страница друга перечитывает себя</summary>
    public int Version { get => Read(field); private set => Write(ref field, value); }
    public async Task Load() {
        try {
            var fresh = await core.Get<FriendList>("/api/friends");
            var changed = !fresh.Friends.Select(f => f.Person.Id).SequenceEqual(List.Friends.Select(f => f.Person.Id)) || !fresh.Incoming.Equals(List.Incoming) || !fresh.Outgoing.Equals(List.Outgoing);
            (List, Loaded, Error) = (fresh, true, null);
            if (changed) Version++;
        } catch (CoreError e) { Error = e; }
    }
    public void Reset() => (List, Loaded, Error) = (Empty, false, null);
    internal void Apply(FriendActivityEvent e) { if (List.Friends.Any(f => f.Person.Id == e.UserId)) List = List with { Friends = List.Friends.Select(f => f.Person.Id == e.UserId ? f with { Activity = e.Activity } : f).ToArr() }; }
}
