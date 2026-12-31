namespace DalyWave.Core;

public enum Phase { Starting, Server, Login, Waiting, Ready, Broken }

/// <summary>Приложение целиком: ядро, вход, плеер, медиатека. Экраны строятся по нему</summary>
public sealed class AppModel : Model {
    public Phase Phase { get => Read(field); private set => Write(ref field, value); } = Phase.Starting;
    public string Broken { get => Read(field); private set => Write(ref field, value); } = "";
    public ServerInfo Server { get => Read(field); private set => Write(ref field, value); } = new();
    public AppSession? Session { get => Read(field); private set => Write(ref field, value); }
    public Me? Me { get => Read(field); private set => Write(ref field, value); }
    public ServerConfig? Config { get => Read(field); private set => Write(ref field, value); }
    /// <summary>Настройки, которые следуют за человеком на все его устройства</summary>
    public UserSettings? Account { get => Read(field); private set => Write(ref field, value); }
    public EqState Eq { get => Read(field); private set => Write(ref field, value); } = new();
    /// <summary>Непрочитанные уведомления</summary>
    public long Unread { get => Read(field); set => Write(ref field, value); }
    /// <summary>Что видят друзья; приватная сессия видна и в плеере, и в «Друзьях»</summary>
    public Privacy? Privacy { get => Read(field); private set => Write(ref field, value); }
    public LiveList<CoreToast> Toasts { get; } = new();
    /// <summary>Сколько отправлено: ключ — номер отправки, доля 0…1</summary>
    public LiveMap<string, object> Uploads { get; } = new();
    /// <summary>Ссылка dalywave://server?url=… — адрес только подставляется в поле</summary>
    public string? OfferedServer { get => Read(field); set => Write(ref field, value); }
    /// <summary>Меняют сервер: текущий остаётся, пока не выбран новый</summary>
    public bool ChangingServer { get => Read(field); private set => Write(ref field, value); }
    private readonly Dictionary<long, Action> undos = [];

    public Client Core { get; }
    public Prefs Prefs { get; }
    public Player Player { get; }
    public Library Library { get; }
    public Router Router { get; } = new();
    public Friends Friends { get; }
    public JamHost Jam { get; }
    public PartyHost Party { get; }
    public Motion Motion { get; }
    public Computer Computer { get; }
    public Hook Hook { get; }
    /// <summary>События сервера — экраны сами решают, перечитать ли себя</summary>
    public event Action<ServerEvent>? Live;
    /// <summary>Открыть адрес в браузере</summary>
    public Action<string> Browse { get; set; } = _ => { };
    /// <summary>Показать окно: сюда вернулся вход из браузера или пришла ссылка</summary>
    public Action Front { get; set; } = () => { };
    /// <summary>Вошли, и настройки человека уже известны</summary>
    public Action Settled { get; set; } = () => { };
    /// <summary>Событие ядра, которое касается окна: `updates.restart`, `drive`</summary>
    public Action<string, JsonNode?> HostEvent { get; set; } = (_, _) => { };

    /// <summary>`post` выполняет работу в потоке окна</summary>
    public AppModel(JsonObject config, ICoreHost host, Prefs prefs, Action<Action> post) {
        var levels = new LevelMeter();
        Core = new Client(config, host, (name, data) => {
            // Уровни идут мимо потока окна: их читает только волна
            if (name == "player.level") { if (Json.Try<SoundLevel>(data) is { } l) levels.Put(l); }
            else post(() => Event(name, data));
        });
        Prefs = prefs;
        Player = new(Core, levels); Library = new(Core); Friends = new(Core); Jam = new(Core); Party = new(Core, Jam); Motion = new(Core, Library, prefs); Computer = new(this); Hook = new(this);
        Jam.OnReaction = name => Show("jam.reacted", [("name", name)], "heart");
        Jam.OnError = key => Show(key, error: true);
        Party.OnError = () => Show("party.failed", error: true);
        Party.OnDj = () => { if (Player.Now.Device.Dj && Player.Now.Transition != "dj") Player.Transition("dj"); };
    }

    public bool IsDemo => Me?.Demo == true;
    public bool IsAdmin => Me?.Permissions.Contains(Permission.Admin) == true;
    public User? User => Me?.User ?? Session?.User;

    private sealed record Boot { public ServerInfo Server { get; init; } = new(); public AppSession? Session { get; init; } public OfflineStatus? Offline { get; init; } public JsonNode? Player { get; init; } public UserSettings? Account { get; init; } public EqState? Eq { get; init; } }
    public async Task Start() {
        try {
            var boot = await Core.Call<Boot>("state");
            (Server, Session, Account, Eq) = (boot.Server, boot.Session, boot.Account, boot.Eq ?? new());
            if (boot.Offline is { } o) Library.Offline = o;
            Player.Apply(boot.Player);
            await Settle();
            _ = Computer.Load();
        } catch (CoreError e) { Fail(e.Message); }
    }
    private void Fail(string text) => (Broken, Phase) = (text, Phase.Broken);

    /// <summary>Какой экран показывать: сервер, вход, ожидание доступа или приложение</summary>
    public async Task Settle() {
        if (!Server.Chosen || ChangingServer) { Phase = Phase.Server; return; }
        if (Session == null) { (Me, Phase) = (null, Phase.Login); return; }
        try {
            var fresh = await Core.Get<Me>("/api/auth/me");
            Me = fresh;
            Core.Send("auth.save", new JsonObject { ["user"] = Json.Node(fresh.User) });
            Phase = fresh.Roles.Count == 0 ? Phase.Waiting : Phase.Ready;
        } catch (CoreError e) {
            if (e.Status == 401) { (Session, Me, Phase) = (null, null, Phase.Login); return; }
            // Сервер молчит, но вход был: приложение открывается и без сети
            Phase = Phase.Ready;
        }
        if (Phase != Phase.Ready) return;
        var (c, n, v, a) = (Core.Maybe<ServerConfig>("/api/config"), Core.Maybe<NotificationPage>("/api/notifications?limit=1"), Core.Maybe<Privacy>("/api/friends/privacy"), Core.Maybe<UserSettings>("/api/settings"));
        await Task.WhenAll(Library.Load(), Friends.Load(), Jam.Load(), Party.Load(), c, n, v, a);
        Account = a.Result ?? Account;
        Unread = n.Result?.Unread ?? Unread;
        Privacy = v.Result ?? Privacy;
        Config = c.Result ?? Config;
        Settled();
    }

    private void Event(string name, byte[] data) {
        if (Player.Event(name, data) || Library.Event(name, data)) return;
        var j = name is "live" or "toast" ? null : Json.Node(data);
        switch (name) {
            case "toast": if (Json.Try<CoreToast>(data) is { } t) Show(t); break;
            case "toast.dismiss": if (j.Long("id") is { } id) Dismiss(id); break;
            case "session":
                var (server, session) = (j.At("server").To<ServerInfo>() ?? Server, j.At("session").To<AppSession>());
                var changed = server.Url != Server.Url || session?.User?.Id != Session?.User?.Id;
                (Server, Session) = (server, session);
                if (changed) { Me = null; Library.Reset(); Friends.Reset(); Jam.Reset(); Party.Reset(); Motion.Reset(); Router.Reset(); Hook.Close(); }
                _ = Settle();
                break;
            case "upload.progress": if (j.Str("id") is { } up) Uploads[up] = j.Num("progress") ?? 0; break;
            case "auth.expired": (Session, Me, Phase) = (null, null, Phase.Login); break;
            case "live": if (Json.Try<ServerEvent>(data) is { } e) Heard(e); break;
            case "live.open": if (j.Flag("again") == true) { Library.ReloadSoon(); _ = Friends.Load(); _ = Jam.Load(); _ = Party.Load(); } break;
            case "fatal": Fail(j.Str("message") ?? ""); break;
            default: if (!Computer.Event(name, j)) HostEvent(name, j); break;
        }
    }
    private void Heard(ServerEvent e) {
        switch (e) {
            case ServerEvent.LibraryChangedCase: Library.ReloadSoon(); break;
            case ServerEvent.FriendsChangedCase: _ = Friends.Load(); break;
            case ServerEvent.FriendsActivityCase { Value: var a }: Friends.Apply(a); break;
            case ServerEvent.NotificationNewCase: Unread++; break;
            case ServerEvent.NotificationReadCase { Value: var r }: Unread = r.Unread; break;
        }
        Jam.Apply(e);
        Party.Apply(e);
        Live?.Invoke(e);
    }

    // Сервер и вход

    public sealed record ServerCheck { public string Url { get; init; } = ""; public string? Name { get; init; } public string? Version { get; init; } }
    public Task<ServerCheck> Check(string url) => Core.Call<ServerCheck>("server.check", new JsonObject { ["url"] = url });
    public async Task Choose(ServerCheck s) { ChangingServer = false; await Core.Data("server.set", new JsonObject { ["url"] = s.Url, ["name"] = s.Name }); await Settle(); }
    public void LeaveServer() => (ChangingServer, Phase) = (true, Phase.Server);
    public void KeepServer() { ChangingServer = false; _ = Settle(); }
    public async void Forget(string url) { try { Server = await Core.Call<ServerInfo>("server.forget", new JsonObject { ["url"] = url }); } catch (CoreError) { } }

    /// <summary>Ждём, пока страница входа в браузере вернёт человека сюда ссылкой dalywave://auth</summary>
    public bool Waiting { get => Read(field); private set => Write(ref field, value); }
    private TaskCompletionSource<string?>? back;
    private async Task<string?> Through(string url) {
        back?.TrySetResult(null);
        var mine = back = new(TaskCreationOptions.RunContinuationsAsynchronously);
        Waiting = true;
        Browse(url);
        var link = await mine.Task;
        if (back == mine) { back = null; Waiting = false; }
        return link;
    }
    public void StopWaiting() => back?.TrySetResult(null);
    /// <summary>Войти: страница входа открывается в браузере и возвращает сюда</summary>
    public async Task SignIn(bool demo = false) {
        var url = await Core.Call<string>("auth.begin", new JsonObject { ["redirect"] = "dalywave://auth", ["demo"] = demo });
        if (await Through(url) is { } link) await Core.Data("auth.complete", new JsonObject { ["url"] = link });
        else if (back == null) Core.Send("auth.cancel");
    }
    public async void SignOut() { try { await Core.Data("auth.logout"); } catch (CoreError) { Show("auth.logoutFailed", error: true); } }

    /// <summary>Ссылка dalywave://… из браузера, уведомления или другой программы</summary>
    public void Open(string link) {
        if (AppLink.Of(link) is not { } u) return;
        switch (u.Host) {
            case "server": if (u["url"] is { } url) { OfferedServer = url; LeaveServer(); } break;
            case "auth": if (back is { } b) b.TrySetResult(link); else Core.Send("auth.complete", new JsonObject { ["url"] = link }); break;
            // Ссылка на песню или текст, в котором она есть
            case "share": if ((u["url"] ?? u["text"])?.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).FirstOrDefault(x => x.StartsWith("http://") || x.StartsWith("https://")) is { } song) Router.Sheet = new Sheet.Link(song); break;
            default: Follow(u); break;
        }
        Front();
    }
    /// <summary>Место или музыка по ссылке. Сервер по ней не меняем: незнакомый адрес — смотрим, есть ли такое у нас</summary>
    private async void Follow(AppLink link) {
        // Приложение могло запуститься от этого нажатия
        for (var i = 0; i < 200 && Phase == Phase.Starting; i++) await Task.Delay(50);
        if (Phase != Phase.Ready) { Show("link.signIn", error: true); return; }
        try {
            if (link.Elsewhere(Server.Url)) {
                if (link.Probe is not { } probe) { Show("link.elsewhere", error: true); return; }
                try { await Core.Get<JsonNode>(probe); } catch (CoreError e) when (e.Status == 404) { Show("link.elsewhere", error: true); return; }
            }
            switch (link.Host) {
                case "play": if (link.Play is { } p) await Listen(p); break;
                case "wave": Player.StartWave(link.Wave); break;
                default: Visit(link.Path); break;
            }
        } catch (CoreError) { Show("pl.failed", error: true); }
    }
    private async Task Listen(AppLink.Listen p) {
        if (p.Type == null) { if (Player.Now.Current == null) Player.StartWave(); else Player.Play(); return; }
        var (tracks, from) = p.Type switch {
            "album" => await Core.Get<AlbumDetail>($"/api/albums/{p.Id}") is var d ? ((IEnumerable<Track>)d.Tracks, PlayFrom.Of(ContextType.Album, p.Id, d.Album.Title)) : default,
            "artist" => await Core.Get<ArtistDetail>($"/api/artists/{p.Id}") is var d ? (d.TopTracks, PlayFrom.Of(ContextType.Artist, p.Id, d.Artist.Name)) : default,
            "playlist" => await Core.Get<PlaylistDetail>($"/api/playlists/{p.Id}") is var d ? (d.Items.Select(i => i.Track), PlayFrom.Of(ContextType.Playlist, p.Id, d.Playlist.Name)) : default,
            "track" => await Core.Get<Track>($"/api/tracks/{p.Id}") is var x ? ([x], PlayFrom.Of(ContextType.Search, null, x.Title)) : default,
            _ => ((await Core.Get<LikedTrackPage>("/api/library/tracks?limit=200")).Items.Select(i => i.Track), PlayFrom.Of(ContextType.Library, "liked", L("pages.liked.title"))),
        };
        var all = tracks.ToList();
        Player.Play(all, from, at: all.FindIndex(x => x.Id == p.Track) is >= 0 and var at ? at : null);
    }

    /// <summary>Ссылка из уведомления или другого приложения: трек — окном, админка — на сайте</summary>
    public async void Visit(string path) {
        switch (path.Split('?')[0].Split('/', StringSplitOptions.RemoveEmptyEntries)) {
            case ["track", var id, ..]: try { Router.Sheet = new Sheet.Credits(await Core.Get<Track>($"/api/tracks/{id}")); } catch (CoreError) { Show("common.loadFailed", error: true); } break;
            case ["admin", ..]: OpenSite(path); break;
            default: Router.Open(path); break;
        }
    }

    /// <summary>Отправить файл с ходом загрузки: он виден в `Uploads[id]`</summary>
    public async Task<T> Upload<T>(string method, string path, string file, string mime, string id) {
        Uploads[id] = 0d;
        try { return await Core.Call<T>("upload", new JsonObject { ["method"] = method, ["path"] = path, ["file"] = file, ["mime"] = mime, ["id"] = id }); } finally { Uploads.Remove(id); }
    }

    /// <summary>Поменять настройку: на экране сразу, при отказе сервера — обратно</summary>
    public async void SetAccount(string key, JsonNode? value) {
        var before = Account;
        if (Json.Node(Account) is JsonObject o) { o[key] = value?.DeepClone(); Account = o.To<UserSettings>() ?? Account; }
        try { Account = await Core.Api<UserSettings>("PATCH", "/api/settings", new JsonObject { [key] = value }); } catch (CoreError) { Account = before; Show("settingsSync.failed", error: true); }
    }
    public void SetEq(EqState v) { Eq = v; Core.Send("audio.eq", Json.Node(v)); }
    /// <summary>`hours6`, `until_off`, `off`</summary>
    public async void SetPrivate(string mode) {
        try { Privacy = await Core.Api<Privacy>("PATCH", "/api/friends/privacy", new JsonObject { ["privateSession"] = mode }); Show(mode == "off" ? "friends.privateOff" : "friends.privateOn", icon: "check"); } catch (CoreError) { Show("friends.failed", error: true); }
    }
    public void Keep(Privacy p) => Privacy = p;

    /// <summary>Короткое действие с друзьями: сделать и перечитать список</summary>
    public async void Act(string method, string path, JsonNode? body = null, string? done = null) {
        try { await Core.Run(method, path, body); if (done != null) Show(done, icon: "check"); } catch (CoreError) { Show("friends.failed", error: true); }
        await Friends.Load();
    }
    /// <summary>Дать доступ к списку друзей или привязать вход: окно провайдера, без нового входа в приложение</summary>
    public async Task Connect(string provider, string purpose) {
        try {
            var ticket = await Core.Api<BrowserTicket>("POST", $"/api/auth/oidc/{Client.Q(provider)}/connect", new JsonObject { ["purpose"] = purpose, ["redirectUri"] = "dalywave://auth" });
            if (await Through(Url(ticket.Url)) is not { } link) return;
            if (AppLink.Of(link)?["error"] is { } error && error != "cancelled") Show($"connect.error.{error}", error: true);
            await Friends.Load();
        } catch (CoreError) { Show("friends.failed", error: true); }
    }
    /// <summary>Страница сайта в браузере, уже со входом. Старый сервер так не умеет — просто адрес</summary>
    public async void OpenSite(string path) { BrowserTicket? t = null; try { t = await Core.Api<BrowserTicket>("POST", "/api/auth/site", new JsonObject { ["next"] = path }); } catch (CoreError) { } Browse(Url(t?.Url ?? path)); }

    /// <summary>Треки в плейлист — с «Отменить»</summary>
    public async void Put(IReadOnlyCollection<string> ids, PlaylistSummary into, string? title = null) {
        try {
            var before = await Core.Get<PlaylistDetail>($"/api/playlists/{into.Id}");
            await Core.Run("POST", $"/api/playlists/{into.Id}/items", new JsonObject { ["trackIds"] = Json.List(ids) });
            Library.ReloadSoon();
            var after = await Core.Get<PlaylistDetail>($"/api/playlists/{into.Id}");
            var old = before.Items.Select(i => i.Id).ToHashSet();
            var fresh = after.Items.Where(i => !old.Contains(i.Id)).ToList();
            var name = title ?? (fresh.Count == 1 ? fresh[0].Track.Title : null);
            Show(name == null ? "pl.addedMany" : "pl.added", [("title", name ?? ""), ("n", Format.Count(ids.Count, "track")), ("playlist", into.Name)], "check", undo: () => {
                Act("POST", $"/api/playlists/{into.Id}/items/remove", new JsonObject { ["itemIds"] = Json.List(fresh.Select(i => i.Id)) });
                Library.ReloadSoon();
            });
        } catch (CoreError) { Show("pl.addFailed", error: true); }
    }
    public async void ChangeFolder(PlaylistFolder f, string method, JsonNode? body = null) { try { await Core.Run(method, $"/api/playlist-folders/{f.Id}", body); await Library.Load(); } catch (CoreError) { Show("folder.failed", error: true); } }

    // Короткие сообщения

    public async void Show(CoreToast t) {
        Toasts.Set(Toasts.Where(x => x.Key != t.Key && x.Id != t.Id).Append(t).TakeLast(2));
        await Task.Delay((int)(t.DurationMs ?? 4000));
        Dismiss(t.Id);
    }
    /// <summary>Своё сообщение экрана, без ядра</summary>
    public void Show(string key, (string, object?)[]? args = null, string? icon = null, bool error = false, Action? undo = null) {
        var id = -(long)Random.Shared.Next(1, int.MaxValue);
        if (undo != null) undos[id] = undo;
        var o = new JsonObject();
        foreach (var (k, v) in args ?? []) o[k] = v?.ToString();
        Show(new CoreToast { Id = id, Key = key, Args = o, Icon = icon, Error = error, Undo = undo == null ? null : id, DurationMs = undo == null ? null : 6000 });
    }
    public void Dismiss(long id) { if (Toasts.FirstOrDefault(t => t.Id == id) is { } t) Toasts.Remove(t); undos.Remove(id); }
    public void Act(long id, CoreToast toast) {
        // Свои «Отменить» экрана — с отрицательным номером, остальные знает ядро
        if (undos.TryGetValue(id, out var undo)) undo(); else Core.Signal("act", id);
        Dismiss(toast.Id);
    }

    /// <summary>Адрес картинки или страницы сервера</summary>
    public string Url(string path) => path.Contains("://") ? path : Uri.TryCreate(new Uri(Server.Url is { Length: > 0 } s ? s : "http://localhost"), path, out var u) ? u.AbsoluteUri : path;
}

/// <summary>Службы этого компьютера: их ведёт ядро, здесь — последние снимки (docs/native/desktop.md)</summary>
public sealed class Computer(AppModel app) : Model {
    public JsonNode? Downloader { get => Read(field); private set => Write(ref field, value); }
    public JsonNode? Trainer { get => Read(field); private set => Write(ref field, value); }
    public JsonNode? Updates { get => Read(field); private set => Write(ref field, value); }
    public JsonNode? Discord { get => Read(field); private set => Write(ref field, value); }
    public JsonNode? Home { get => Read(field); private set => Write(ref field, value); }
    // Службы нет в этой сборке — раздела тоже нет
    public async Task Load() { foreach (var name in (string[])["downloader.state", "trainer.state", "updates.state", "discord.state", "home.state"]) { JsonNode? v = null; try { v = await app.Core.Call<JsonNode?>(name); } catch (CoreError) { } Event(name, v); } }
    internal bool Event(string name, JsonNode? value) {
        switch (name) {
            case "downloader.state": Downloader = value; break;
            case "trainer.state": Trainer = value; break;
            case "updates.state": Updates = value; break;
            case "discord.state": Discord = value; break;
            case "home.state": Home = value; break;
            default: return false;
        }
        return true;
    }
    public async void Call(string name, JsonNode? args, string failed) {
        try {
            var r = await app.Core.Call<JsonNode?>(name, args);
            if (r is JsonObject && name.Split('.')[0] is { } service && service != "updates") Event(service + ".state", r);
        } catch (CoreError) { app.Show(failed, error: true); }
    }
    public bool UpdateReady => Updates.Str("status") == "ready";
    public void Install() => Call("updates.install", null, "components.shell.AppUpdateRow.failed");
    /// <summary>Домашний агент одной строкой. Он один на компьютер и общий с DalyCinema</summary>
    public string HomeLine {
        get {
            const string key = "components.shell.HomeAgent.";
            var hub = ("hub", "DalyHub"); // не имя дома: «Дом у озера не отвечает» — не о программе
            return Home.Str("phase") switch {
                "no-account" => L(key + "noAccount", hub),
                "connecting" => L(key + "state.connecting"),
                "active" => Home.Str("through") is { } app ? L(key + "state.through", ("app", app)) : L(key + "state.active"),
                "standby" => Home.Str("primary") is { } name ? L(key + "state.standby", ("name", name), hub) : L(key + "state.standbyUnknown", hub),
                "offline" => L(key + "state.offline", hub),
                "refused" => L(key + "state." + Home.Str("reason") switch { "unlinked" or "broken" => "unlinked", "replaced" => "replaced", "old_agent" => "oldAgent", "insecure" => "insecure", _ => "other" }, hub),
                _ => L(key + (Home.Flag("foreign") == true ? "foreign" : "about"), hub),
            };
        }
    }
    /// <summary>Загрузчик одной строкой</summary>
    public string DownloaderLine {
        get {
            const string key = "components.shell.DownloaderSettings.state.";
            var s = Downloader.At("summary");
            return (s.Str("kind") ?? "disabled") switch {
                "working" when s.Str("track") is not { } => L(key + "workingUnknown"),
                "working" when s.Flag("finishing") == true => L(key + "finishing"),
                "working" when s.Str("artist") is { } a => L(key + "working", ("track", s.Str("track") ?? ""), ("artist", a)),
                "working" => L(key + "workingTrack", ("track", s.Str("track") ?? "")),
                "token-rejected" => L(key + "token"),
                var k => L(key + k),
            };
        }
    }
}
