using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;

namespace DalyWave;

/// <summary>Окна поверх экранов: какое открыть — говорит Router.Sheet</summary>
static partial class Dialogs {
    public static Layer Open(Sheet sheet) {
        var app = App.Now.Model;
        return sheet switch {
            Sheet.Devices => DevicesSheet.Open(app),
            Sheet.WaveSettings => WaveWords.Sheet(app),
            Sheet.AddToPlaylist { Tracks: var all } => AddTo(app, all),
            Sheet.Sleep => Sleep(app),
            Sheet.Credits { Track: var x } => Panel(L("track.about"), s => Column(18, Top(x, 60), About(app, () => x)), 480),
            Sheet.NewPlaylist => AskName(L("pl.new"), L("pl.newName"), "", L("pl.create"), async name => { try { app.Router.Go(new Route.Playlist((await app.Library.Create(name)).Id)); } catch (CoreError) { app.Show("pages.library.createFailed", error: true); } }, 200),
            Sheet.NewFolder => AskName(L("folder.new"), L("folder.newName"), "", L("folder.create"), async name => { try { await app.Core.Run("POST", "/api/playlist-folders", new JsonObject { ["title"] = name }); await app.Library.Load(); } catch (CoreError) { app.Show("folder.failed", error: true); } }),
            Sheet.Rename { Folder: var f } => AskName(L("folder.renameTitle"), L("folder.newName"), f.Title, L("folder.save"), name => app.ChangeFolder(f, "PATCH", new JsonObject { ["title"] = name })),
            Sheet.People { Playlist: var p } => People(app, p),
            Sheet.BuildSet { Playlist: var p } => Set(app, p),
            Sheet.Invite => Invite(app),
            Sheet.Jam => Jam(app),
            Sheet.Why { Track: var x } => Why(app, x),
            Sheet.Report { Track: var x } => Report(app, x),
            Sheet.Problem => Problem(app),
            Sheet.Story { Track: var x } => StoryDialog.Open(app, x),
            Sheet.Link { Url: var url } => Link(app, url),
            Sheet.Equalizer => Panel(L("sound.eq"), _ => SettingsScreens.Equalizer(app), 620),
            Sheet.Tv { Code: var code } => Tv(app, code),
            // Распознавания песен в Windows нет, и открыть его неоткуда
            _ => Panel("", s => { App.Later(s.Close); return new Grid(); }),
        };
    }
    private static Flex Top(Track x, double size) => Row(14, Cover(x.Album?.Image, size, 6), Column(3, Head(x.FullTitle, 18, lines: 2), Txt(x.ArtistLine, 14, color: Ink.Text2, lines: 1)).Mid().Grow());

    // Про трек

    /// <summary>Длительность, темп, авторы и лейбл — в окне и вкладкой плеера</summary>
    public static Flex About(AppModel app, Func<Track?> track) {
        var (credits, analysis) = (new State<TrackCredits?>(null), new State<TrackAnalysis?>(null));
        Launch(() => track()?.Id, async (id, stop) => {
            (credits.Value, analysis.Value) = (null, null);
            if (id == null) return;
            try { analysis.Value = await app.Core.Call<TrackAnalysis?>("analysis", new JsonObject { ["trackId"] = id }); } catch (CoreError) { }
            // Авторов сервер ищет сам: пока ищет — переспросим
            for (var i = 0; i < 4 && !stop.IsCancellationRequested; i++) {
                if (await app.Core.Maybe<TrackCredits>($"/api/tracks/{id}/credits") is { } c && !stop.IsCancellationRequested) credits.Value = c;
                if (credits.Value?.Resolving != true) return;
                await Task.Delay(5000, stop);
            }
        });
        static UIElement Fact(string name, string value, Action? run = null) => Row(16, Txt(name, 14, color: Ink.Text3).Grow(), run == null ? Txt(value, 14) : TextButton(value, run)).Least(height: 34);
        return Column(4, Live(() => track() is not { } x ? null : Column(4, Fact(L("about.duration"), Format.Clock(x.DurationMs)), x.TrackPosition is { } n ? Fact(L("about.position"), $"{n}") : null)),
            Live(() => analysis.Value?.Bpm is { } bpm ? Fact(L("about.tempo"), $"{Math.Round(bpm)} BPM") : null),
            Live(() => credits.Value is not { } c ? null : Column(4, [.. c.Writing.Concat(c.Production).Select(p => Fact(string.Join(", ", p.Roles.Select(r => L($"components.music.TrackCredits.role.{r.Word()}", 1))), p.Name, p.ArtistId is { } a ? () => app.Router.Go(new Route.Artist(a)) : null)),
                c.Label is { } l ? Fact(L("components.music.TrackCredits.label"), l) : null, c.Year is { } y ? Fact(L("components.music.TrackCredits.year"), $"{y}") : null])));
    }

    private static Layer Why(AppModel app, Track x) => Panel(L("components.music.WhyTrack.title"), _ => {
        var (why, failed) = (new State<WhyTrack?>(null), new State<bool>());
        Launch(async _ => { try { why.Value = await app.Core.Get<WhyTrack>($"/api/wave/why?trackId={x.Id}" + (app.Player.Wave.Session is { } s ? $"&sessionId={Client.Q(s)}" : "")); } catch (CoreError) { failed.Value = true; } });
        static string Mark(WhyKind k) => k switch { WhyKind.Artist => Ic.person, WhyKind.Recent => Ic.history, WhyKind.Facet or WhyKind.Seed => Ic.wave, WhyKind.Familiar => Ic.heart, WhyKind.New or WhyKind.Explore => Ic.sparkle, WhyKind.Release => Ic.calendar, WhyKind.Moment => Ic.clock, _ => Ic.compass };
        return Column(18, Top(x, 56), Live(() => why.Value is { } w ? Column(12, w.Lines.Select(l => Row(12, Sign(Mark(l.Kind), 18, Ink.Accent).Top().Margin(top: 1), Txt(l.Text, 15).Grow())))
            : failed.Value ? Txt(L("components.music.WhyTrack.failed"), 14, color: Ink.Text2) : LoadingView(120)));
    }, 480);

    private static Layer Report(AppModel app, Track x) => Panel(L("components.music.ReportRecording.title"), s => {
        const string key = "components.music.ReportRecording.";
        var (reason, comment, busy) = (new State<WrongRecordingReason?>(null), new State<string>(""), new State<bool>());
        async void Send() {
            if (reason.Value is not { } r) return;
            busy.Value = true;
            try {
                await app.Core.Run("POST", $"/api/tracks/{x.Id}/wrong-recording", new JsonObject { ["reason"] = r.Word(), ["comment"] = comment.Value.Trim() is { Length: > 0 } c ? c : null });
                s.Close(); app.Show(key + "thanks", icon: "check");
            } catch (CoreError e) { app.Show(key + (e.Status == 409 ? "notReady" : "failed"), error: true); }
            busy.Value = false;
        }
        WrongRecordingReason[] all = [WrongRecordingReason.WrongSong, WrongRecordingReason.WrongVersion, WrongRecordingReason.BadQuality, WrongRecordingReason.Cut];
        return Column(18, Top(x, 56), Column(0, all.Select(r => Chosen(L($"{key}reason.{r.Word()}"), () => reason.Value == r, () => reason.Value = r))), Field(comment, L(key + "comment"), limit: 500, lines: 2), Solid(L(key + "send"), Send).Wait(() => busy.Value).When(() => reason.Value != null));
    }, 480);
    /// <summary>«Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет</summary>
    private static Layer Problem(AppModel app) => Panel(L("components.settings.Problem.title"), s => {
        const string key = "components.settings.Problem.";
        var (text, busy) = (new State<string>(""), new State<bool>());
        async void Send() {
            busy.Value = true;
            try {
                await app.Core.Run("POST", "/api/problems", new JsonObject { ["text"] = text.Value.Trim(), ["app"] = Places.Version, ["system"] = $"Windows {Environment.OSVersion.Version.ToString(3)}" });
                s.Close(); app.Show(key + "sent", icon: "check");
            } catch (CoreError) { app.Show(key + "failed", error: true); }
            busy.Value = false;
        }
        return Column(18, Field(text, L(key + "what"), L(key + "hint"), limit: 2000, lines: 5, focus: true), Txt(L(key + (app.Me?.Problems == ProblemReaders.Developers && app.Account?.ShareProblems != false ? "toDevelopers" : "toAdmin")), 13, color: Ink.Text3), Solid(L(key + "send"), Send).Wait(() => busy.Value).When(() => text.Value.Trim().Length > 0));
    }, 480);
    /// <summary>Строка выбора: у выбранной галочка справа</summary>
    public static Flex Chosen(string name, Func<bool> on, Action run, string? sub = null) {
        var row = new Press(run, Row(16, Column(2, Txt(name, 15), sub == null ? null : Txt(sub, 13, color: Ink.Text3)).Grow(), Sign(Ic.check, 17, Ink.Accent).ShowIf(on)).Mid()) { MinHeight = 48, Padding = Pads(12, 7), Margin = new(-12, 0, -12, 0), Label = name };
        return Column(0, row.Bind(r => AutomationProperties.SetItemStatus(r, on() ? "✓" : "")), Hair());
    }

    private static Layer Sleep(AppModel app) => Panel(L("sound.sleep"), s => {
        var p = app.Player;
        var now = new State<double>(DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
        Launch(async stop => { while (true) { await Task.Delay(1000, stop); now.Value = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(); } });
        UIElement Row1(string name, JsonNode? timer) => new Press(() => { p.SetSleep(timer); s.Close(); }, Txt(name, 15).Mid()) { Height = 46, Padding = Pads(12, 0), Margin = new(-12, 0, -12, 0), Label = name };
        UIElement For(int m, string? name = null) => Row1(name ?? L("sound.minutes", ("n", $"{m}")), new JsonObject { ["mode"] = "minutes", ["ms"] = m * 60_000 });
        return Column(0, Live(() => p.Sleep.EndsAtMs is { } ends ? Txt(() => L("sound.sleepLeft", ("time", Format.Clock(Math.Max(0, ends - now.Value)))), 14, color: Ink.Accent, digits: true).Margin(bottom: 10) : null),
            For(5), For(10), For(15), For(30), For(45), For(60, L("sound.hour")), Row1(L("sound.endOfTrack"), new JsonObject { ["mode"] = "track" }), Live(() => p.Sleep.Timer != null, on => on ? Row1(L("sound.sleepOff"), null) : null));
    }, 380);

    /// <summary>Ссылка из Spotify, Apple Music, YouTube и других: нашли у себя — слушаем</summary>
    private static Layer Link(AppModel app, string url) => Panel(L("components.music.SharedLink.title"), _ => {
        const string key = "components.music.SharedLink.";
        var (found, problem) = (new State<ResolvedLink?>(null), new State<string?>(null));
        Launch(async stop => {
            try {
                var l = await app.Core.Api<ResolvedLink>("POST", "/api/resolve-link", new JsonObject { ["url"] = url });
                if (stop.IsCancellationRequested) return;
                // Артист и плейлист открываются сразу: в окне им показывать нечего
                if (l is { Artist: { } a, Track: null, Album: null }) app.Router.Go(new Route.Artist(a.Id));
                else if (l.PlaylistId is { } p) app.Router.Go(new Route.Playlist(p));
                else if (l is { Track: null, Album: null }) problem.Value = "not_found"; else found.Value = l;
            } catch (CoreError e) { problem.Value = e.Code is "unsupported_link" or "not_found" ? e.Code : e.Status == 404 ? "not_found" : "network"; }
        });
        return Live(() => found.Value switch {
            { Track: { } x } => Column(20, Top(x, 88), Wrapped(10, 10, Solid(L(key + "play"), () => { app.Player.Play([x], PlayFrom.Of(ContextType.Library, null, x.Title)); app.Router.Sheet = null; }, Ic.play),
                Live(() => app.Library.IsLiked(x), on => Soft(L(key + (on ? "liked" : "like")), () => app.Player.Like(x), on ? Ic.heartFill : Ic.heart)), Soft(L(key + "toPlaylist"), () => app.Router.Sheet = new Sheet.AddToPlaylist([x]), Ic.addTo))),
            { Album: { } a } => Column(20, Row(16, Cover(a.Image, 88, symbol: Ic.album), Column(3, Head(a.Title, 18, lines: 2), Txt(a.Artist.Name, 14, color: Ink.Text2)).Mid().Grow()), Solid(L(key + "openAlbum"), () => app.Router.Go(new Route.Album(a.Id)))),
            _ => problem.Value is { } p ? EmptyView(Ic.link, L($"{key}error.{p}"), L($"{key}errorText.{p}"), height: 180) : Column(14, Spin(22, Ink.Text3).Center(), Txt(L(key + "looking"), 14, color: Ink.Text2, middle: true)).Margin(top: 40, bottom: 40),
        });
    }, 480);

    // Плейлисты

    private static Layer AddTo(AppModel app, Arr<Track> tracks) => Panel(L("pl.add"), s => {
        var (lib, query) = (app.Library, new State<string>(""));
        async void Add(PlaylistSummary p) {
            s.Close();
            app.Put([.. tracks.Select(x => x.Id)], p, tracks.Count == 1 ? tracks[0].Title : null);
        }
        void Fresh() { s.Close(); AskName(L("pl.new"), L("pl.newName"), tracks.Count == 1 ? tracks[0].Title : "", L("pl.create"), async name => { try { Add(await lib.Create(name)); } catch (CoreError) { app.Show("pl.addFailed", error: true); } }, 200); }
        return Column(8, lib.Editable.Count() > 6 ? SearchLine(query, L("pl.pickSearch")) : null, CoverRow(L("pl.new"), "", TileCover(Ic.plus), Fresh),
            Each(() => lib.Editable.Where(p => query.Value.Trim() is { Length: 0 } || Format.Fold(p.Name).Contains(Format.Fold(query.Value.Trim()))), p => p.Id, p => CoverRow(p.Name, p.Line, PlaylistCover(p, 48), () => Add(p))));
    }, 460);

    private static Layer People(AppModel app, PlaylistSummary was) => Panel(L("components.music.PlaylistPeople.title"), s => {
        const string key = "components.music.PlaylistPeople.";
        PlaylistSummary P() => app.Library.Playlists.Items.FirstOrDefault(p => p.Id == was.Id) ?? was;
        var owner = (was.Access ?? PlaylistAccess.Owner) == PlaylistAccess.Owner;
        var link = new State<string?>(null);
        Launch(() => P().Collaborative == true, async (on, _) => { if (on && await app.Core.Maybe<InviteLink>($"/api/playlists/{was.Id}/invite") is { } l) link.Value = app.Url($"/playlist/join/{l.Code}"); });
        async Task Run(string method, string path, JsonNode? body = null) { try { await app.Core.Run(method, $"/api/playlists/{was.Id}{path}", body); await app.Library.Load(); } catch (CoreError) { app.Show("pl.failed", error: true); } }
        static Flex Person(PersonRef p, string? note, UIElement? end) => Row(12, Avatar(p.Name, p.AvatarUrl, 36), Txt(p.Name, 15, Weight.Medium, lines: 1).Mid(), note == null ? null : Txt(note, 13, color: Ink.Text3).Mid(), Spring(), end).Least(height: 50);
        return Column(18, !owner ? null : Column(0, Toggle(L(key + "collab"), () => P().Collaborative == true, v => _ = Run(v ? "PUT" : "DELETE", "/collaborative"), L(key + "collabDesc")), Toggle(L(key + "visible"), () => P().FriendsCanSee == true, v => _ = Run("PUT", "/visibility", new JsonObject { ["friendsCanSee"] = v }), L(key + "visibleDesc"))),
            Live(() => (P().Collaborative == true, P(), Friends: app.Friends.List.Friends), k => {
                var (on, p, friends) = k;
                if (!on) return null;
                var members = p.Members ?? [];
                var rest = friends.Select(f => f.Person).Where(f => members.All(m => m.Id != f.Id)).ToList();
                return Column(18, Live(() => link.Value is { } url ? Column(8, Soft(L(key + "byLink"), () => Menus.Copy(url), Ic.link), Txt(L(key + "linkHint"), 13, color: Ink.Text3)) : null),
                    Column(2, [FieldLabel(L(key + "people")), p.Owner is { } o ? Person(o, L(key + "owner"), null) : null, .. members.Where(m => m.Id != p.Owner?.Id).Select(m => Person(m, null, owner ? SignButton(Ic.close, L(key + "remove", ("name", m.Name)), () => _ = Run("DELETE", $"/members/{m.Id}"), 14, 34, Ink.Text3) : null))]),
                    rest.Count == 0 ? null : Column(2, [FieldLabel(L(key + "invite")), .. rest.Select(f => Person(f, null, Soft(L(key + "add"), async () => { await Run("POST", "/members", new JsonObject { ["userIds"] = Json.List((string[])[f.Id]) }); app.Show(key + "invited", [("name", f.Name)], "check"); }, compact: true)))]));
            }));
    }, 500);

    /// <summary>«Собрать как сет»: порядок по энергии и тональности</summary>
    private static Layer Set(AppModel app, PlaylistSummary p) => Panel(L("pl.set.title"), s => {
        var (curve, preview, busy) = (new State<SetCurve>(SetCurve.Rise), new State<SetPreview?>(null), new State<bool>());
        JsonObject Ask() => new() { ["curve"] = Quiet(() => curve.Value).Word() };
        Launch(() => curve.Value, async (_, stop) => { try { var x = await app.Core.Api<SetPreview>("POST", $"/api/playlists/{p.Id}/set/preview", Ask()); if (!stop.IsCancellationRequested) preview.Value = x; } catch (CoreError e) { app.Show(e.Code == "too_large" ? "pl.set.tooLong" : "pl.failed", error: true); } });
        async void Apply() { busy.Value = true; try { await app.Core.Run("POST", $"/api/playlists/{p.Id}/set", Ask()); app.Library.ReloadSoon(); app.Show("pl.set.applied", icon: "check"); s.Close(); } catch (CoreError) { app.Show("pl.failed", error: true); } busy.Value = false; }
        var bars = Live(() => {
            var all = preview.Value?.Entries ?? [];
            var g = new Grid { Height = 90, ColumnSpacing = all.Count > 60 ? 1 : 2 };
            foreach (var (e, i) in all.Take(160).Select((e, i) => (e, i))) { g.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) }); var b = Plate(null, e.Placed ? Ink.Text1 : Ink.Fill3, 2).Size(height: 8 + 82 * (e.Energy ?? 0.1)).Bottom(); Grid.SetColumn(b, i); g.Children.Add(b); }
            return g;
        }).Least(height: 90).Named(L("pl.set.energy"));
        return Column(16, TextTabs(((SetCurve[])[SetCurve.Rise, SetCurve.Wave, SetCurve.Flat]).Select(c => (c, L($"pl.set.{c.Word()}"))).ToList(), () => curve.Value, v => curve.Value = v), Txt(() => L($"pl.set.{curve.Value.Word()}Desc"), 14, color: Ink.Text3), bars,
            Txt(() => preview.Value is not { } x ? " " : x.Changed ? L("pl.set.smooth", ("after", $"{x.SmoothAfter}"), ("total", $"{Math.Max(0, x.Entries.Count - 1)}"), ("before", $"{x.SmoothBefore}")) : L("pl.set.same"), 13, color: Ink.Text3),
            Live(() => preview.Value?.ReadOnly == true, copy => Solid(L(copy ? "pl.set.applyCopy" : "pl.set.apply"), Apply).Wait(() => busy.Value).When(() => preview.Value?.Changed == true)));
    }, 520);

    // Люди

    /// <summary>QR-код: чёрным по белому, чтобы камера прочла в любой теме</summary>
    public static Border QrView(string text, double side = 180) {
        if (Qr.Make(text) is not { } q) return new Border();
        var n = q.GetLength(0);
        var k = 8; var px = n * k;
        var bytes = new byte[px * px * 4];
        for (var y = 0; y < px; y++) for (var x = 0; x < px; x++) { var v = q[y / k, x / k] ? (byte)0 : (byte)255; var i = (y * px + x) * 4; (bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]) = (v, v, v, 255); }
        var b = new WriteableBitmap(px, px);
        using (var s = System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions.AsStream(b.PixelBuffer)) s.Write(bytes);
        b.Invalidate();
        return Plate(new Image { Source = b, Stretch = Microsoft.UI.Xaml.Media.Stretch.Uniform }, Ink.Snow, 10, new(side * 0.07)).Size(side, side).Named(L("components.friends.InviteLink.qr"));
    }

    private static Layer Invite(AppModel app) => Panel(L("friends.add"), _ => {
        var (query, people, link) = (new State<string>(""), new State<Arr<PersonCard>>([]), new State<string?>(null));
        async Task Find(CancellationToken stop) { var q = Quiet(() => query.Value.Trim()); if (await app.Core.Maybe<PeopleList>("/api/friends/people" + (q.Length == 0 ? "" : $"?q={Client.Q(q)}")) is { } l && !stop.IsCancellationRequested) people.Value = l.Items; }
        async void Load(string method) { try { link.Value = (await app.Core.Api<InviteLink>(method, "/api/friends/invite")).Url; } catch (CoreError) { app.Show("friends.failed", error: true); } }
        async void Act(string method, string path, JsonNode? body = null) { try { await app.Core.Run(method, path, body); await Find(default); await app.Friends.Load(); } catch (CoreError) { app.Show("friends.failed", error: true); } }
        Launch(async _ => { Load("GET"); await Task.CompletedTask; });
        Launch(() => query.Value.Trim(), async (q, stop) => { if (q.Length > 0) await Task.Delay(200, stop); await Find(stop); });
        UIElement End(PersonCard p) => p.Relation switch {
            Relation.None => Soft(L("components.friends.PersonRow.add"), () => Act("POST", "/api/friends/requests", new JsonObject { ["userId"] = p.Person.Id }), compact: true),
            Relation.Outgoing => Txt(L("components.friends.PersonRow.sent"), 13, color: Ink.Text3).Mid(),
            Relation.Incoming => Soft(L("components.friends.PersonRow.accept"), () => Act("POST", $"/api/friends/requests/{p.Person.Id}/accept"), compact: true),
            _ => Sign(Ic.check, 16, Ink.Text3).Mid(),
        };
        return Column(18, SearchLine(query, L("pages.friends.index.search")),
            Live(() => query.Value.Trim().Length == 0 ? link.Value : null, url => url == null ? null : Column(14, QrView(url).Center(), Solid(L("components.friends.InviteLink.copy"), () => Menus.Copy(url), Ic.copy).Center(), Txt(L("pages.friends.index.inviteHint"), 13, color: Ink.Text3, middle: true), TextButton(L("components.friends.InviteLink.reset"), () => Load("POST"), quiet: true).Center())),
            Live(() => (q: query.Value.Trim(), people.Value), k => {
                var shown = k.Value.Where(p => p.Relation != Relation.Me && (k.q.Length > 0 || p.Relation == Relation.None)).ToList();
                return shown.Count == 0 ? k.q.Length == 0 ? null : Txt(L("pages.friends.index.noOne"), 14, color: Ink.Text3)
                    : Column(2, [k.q.Length == 0 ? FieldLabel(L("pages.friends.index.people")) : null, .. shown.Select(p => Row(12, Avatar(p.Person.Name, p.Person.AvatarUrl, 36), Txt(p.Person.Name, 15, Weight.Medium, lines: 1).Mid().Grow(), End(p)).Least(height: 50))]);
            }));
    }, 460);

    /// <summary>«Слушать вместе»: ссылка для гостей, их треки и права</summary>
    private static Layer Jam(AppModel app) => Panel(L("jam.title"), s => {
        const string key = "components.music.JamPanel.";
        var host = app.Jam;
        return Live(() => host.Jam != null, on => !on ? Column(16, Txt(L(key + "intro"), 14, color: Ink.Text2), Solid(L(key + "start"), host.Start).Wait(() => host.Busy)) : Column(20,
            Live(() => host.Jam?.Url, url => url == null ? null : Column(14, QrView(url).Center(), Solid(L(key + "copy"), () => Menus.Copy(url), Ic.copy).Center(), Txt(L(key + "scan"), 13, color: Ink.Text3, middle: true))),
            Live(() => host.Jam?.Requests.Where(r => r.Status == JamRequestStatus.Pending).ToArr(), all => all is not { Count: > 0 } ? null : Column(2, [FieldLabel(L(key + "pending")), .. all.Select(r => Row(12, Cover(r.Track.Image, 42, 5).Mid(), Column(1, Txt(r.Track.Title, 15, Weight.Medium, lines: 1), Txt($"{string.Join(", ", r.Track.Artists)} · {r.GuestName}", 13, color: Ink.Text3, lines: 1)).Mid().Grow(),
                SignButton(Ic.check, L(key + "approve"), () => host.Answer(r, true), 17, 36), SignButton(Ic.close, L(key + "decline"), () => host.Answer(r, false), 15, 36, Ink.Text3)).Least(height: 54))])),
            Live(() => host.Jam?.Guests, all => all == null ? null : Column(2, [FieldLabel(L(key + (all.Count == 0 ? "noGuests" : "listening"))), .. all.Select(g => Row(12, Avatar(g.Name, null, 32), Txt(g.Name, 15, Weight.Medium, lines: 1).Mid(), Txt(L(key + (g.Online ? "here" : "away")), 13, color: Ink.Text3).Mid(), Spring(), SignButton(Ic.close, L(key + "remove", ("name", g.Name)), () => host.Remove(g), 14, 34, Ink.Text3)).Least(height: 46))])),
            Column(0, Toggle(L(key + "canAdd"), () => host.Jam?.Settings.GuestsCanAdd == true, v => host.Update(new() { ["guestsCanAdd"] = v })), Toggle(L(key + "approval"), () => host.Jam?.Settings.Approval == true, v => host.Update(new() { ["approval"] = v })), Toggle(L(key + "canListen"), () => host.Jam?.Settings.GuestsCanListen == true, v => host.Update(new() { ["guestsCanListen"] = v }))),
            TextButton(L(key + "end"), () => { host.End(); s.Close(); }, danger: true)));
    }, 460);

    /// <summary>Подключить телевизор: код с его экрана — и подтвердить вход</summary>
    private static Layer Tv(AppModel app, string start) => Panel(L("pages.tv.title"), s => {
        const string key = "pages.tv.";
        static string Pretty(string raw) { var c = string.Concat(raw.ToUpperInvariant().Where(char.IsAsciiLetterOrDigit).Take(8)); return c.Length > 4 ? $"{c[..4]}-{c[4..]}" : c; }
        var (code, login, done, busy, problem) = (new State<string>(Pretty(start)), new State<TvLogin?>(null), new State<bool>(), new State<bool>(), new State<string?>(null));
        async void Run(Func<Task> work) { busy.Value = true; try { await work(); problem.Value = null; } catch (CoreError) { (problem.Value, login.Value) = (L(key + "unknown"), null); } busy.Value = false; }
        void Check() { var c = Quiet(() => code.Value).Replace("-", ""); if (c.Length != 8) { problem.Value = L(key + "short"); return; } Run(async () => login.Value = await app.Core.Get<TvLogin>($"/api/auth/tv/{c}")); }
        Effect(() => code.Value, v => { code.Value = Pretty(v); problem.Value = null; }, first: false);
        if (start.Length > 0) App.Later(Check);
        return Live(() => (done.Value, login.Value), k => k.Item1 ? EmptyView(Ic.checkCircle, L(key + "doneTitle"), L(key + "doneHint"), Soft(L("pl.done"), s.Close, compact: true), 200)
            : Column(16, k.Item2 is { } l ? Column(8, Head(L(key + "confirmTitle", ("name", l.DeviceName)), 18), Txt(L(key + "confirmHint"), 14, color: Ink.Text2), Txt(Pretty(l.UserCode), 28, Weight.Semi, digits: true)) : Column(12, Txt(L(key + "hint"), 14, color: Ink.Text2), Field(code, L(key + "code"), limit: 9, plain: true, done: Check, focus: true)),
                Live(() => problem.Value is { } p ? Txt(p, 14, color: Ink.Danger) : null),
                Row(10, k.Item2 is { } x ? Solid(L(key + "approve"), () => Run(async () => { await app.Core.Run("POST", "/api/auth/tv/approve", new JsonObject { ["userCode"] = x.UserCode }); done.Value = true; })).Wait(() => busy.Value) : Solid(L(key + "next"), Check).Wait(() => busy.Value), k.Item2 == null ? null : Soft(L(key + "cancel"), () => { login.Value = null; code.Value = ""; }))));
    }, 420);
}
