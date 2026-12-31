using System.Diagnostics;
using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace DalyWave;

/// <summary>Настройки: короткий список, подробности — на своих страницах</summary>
static class SettingsScreens {
    private const string P = "pages.settings.";
    private static UIElement Page(string title, Func<UIElement> content) => Screen(() => title, content, column: Metrics.Column);

    public static UIElement Root() => Page(L(P + "title"), () => {
        var (app, r) = (App.Now.Model, App.Now.Model.Router);
        UIElement Row1(string key, string icon, Route to) => FormRow(L(key), () => r.Go(to), icon);
        UIElement Of(string key, string icon, SettingsPage p) => Row1(key, icon, new Route.Page(p));
        var line = app.IsDemo ? L(P + "demo") : app.User?.Email;
        return Column(30,
            Column(8, Row(14, Avatar(app.User?.Name ?? "", app.User?.AvatarUrl, 56), Column(2, Txt(app.User?.Name ?? "", 19, Weight.Semi, lines: 1), line == null ? null : Txt(line, 13, color: Ink.Text3, lines: 1)).Grow()), app.IsDemo ? FormNote(L(P + "demoNote")) : null),
            Column(0, Row1("pages.history.title", Ic.history, new Route.History()), Row1("pages.taste.title", Ic.equalizer, new Route.Taste()), Live(() => app.Unread, n => FormRow(L("notify.title"), () => r.Go(new Route.Notifications()), Ic.bell, note: n > 0 ? $"{n}" : null)), RewindScreen.Years(app)),
            Column(0, Of(P + "playback", Ic.play, SettingsPage.Playback), Of(P + "quality", Ic.sliders, SettingsPage.Quality), Of("components.settings.Downloads.title", Ic.download, SettingsPage.Downloads), Of(P + "wave", Ic.wave, SettingsPage.Wave), Of(P + "appearance", Ic.palette, SettingsPage.Look),
                app.IsDemo ? null : Of("notify.kinds", Ic.bell, SettingsPage.Notify), Of("win.computer", Ic.desktopTower, SettingsPage.Computer)),
            Column(0, Of(P + "library", Ic.library, SettingsPage.Library), Of("pages.friends.index.privacy", Ic.shown, SettingsPage.Privacy), app.IsDemo ? null : Of("components.settings.SignIn.title", Ic.key, SettingsPage.SignIn), Of(P + "about", Ic.info, SettingsPage.About),
                app.IsAdmin ? FormRow(L("nav.admin"), () => app.OpenSite("/admin"), Ic.star, arrow: false, trailing: Sign(Ic.@out, 15, Ink.Text4)) : null),
            TextButton(L(P + "logout"), () => Ask(L(P + "logout"), null, new Item(L(P + "logout"), app.SignOut) { Danger = true }), Ic.signOut, danger: true).Left());
    });
    public static UIElement Of(SettingsPage p) => p switch {
        SettingsPage.SignIn => SignIn(), SettingsPage.Privacy => Privacy(), SettingsPage.Playback => Playback(), SettingsPage.Equalizer => Page(L("sound.eq"), () => Equalizer(App.Now.Model)), SettingsPage.Quality => Quality(), SettingsPage.Downloads => Downloads(),
        SettingsPage.Wave => Wave(), SettingsPage.Look => Look(), SettingsPage.Notify => Notify(), SettingsPage.Library => Library(), SettingsPage.About => About(), _ => Computer(),
    };

    private static UIElement Playback() => Page(L(P + "playback"), () => {
        var (app, p) = (App.Now.Model, App.Now.Model.Player);
        return Column(0,
            Live(() => app.Eq.Preset, x => FormRow(L("sound.eq"), () => app.Router.Go(new Route.Page(SettingsPage.Equalizer)), note: L($"sound.preset.{x}"))),
            Toggle(L(P + "normalize"), () => p.Now.Normalize, p.Normalize),
            Pick(L(P + "scrubber"), () => app.Prefs.Scrubber, [.. Enum.GetValues<ScrubberKind>().Select(k => (k, L($"components.music.ScrubberStylePicker.{k.ToString().ToLowerInvariant()}")))], v => app.Prefs.Scrubber = v),
            Toggle(L(P + "explicit"), () => app.Account?.HideExplicit == true, v => app.SetAccount("hideExplicit", v), L(P + "explicitDesc")),
            FormHead(L("transition.title")), Column(0, ((string[])["gapless", "smooth", "smart", "dj"]).Select(m => (UIElement)Column(0, Dialogs.Chosen(L($"transition.{m}"), () => p.Now.Transition == m, () => p.Transition(m), L($"transition.{m}Desc"))))),
            Column(8, Row(0, Txt(L("transition.expressiveness"), 15).Grow(), Txt(() => L(p.Now.Expressiveness < 0.34 ? "transition.subtle" : p.Now.Expressiveness < 0.67 ? "transition.set" : "transition.bold"), 14, color: Ink.Text2)),
                LineSlide(L("transition.expressiveness"), () => p.Now.Expressiveness, p.Expressiveness, v => $"{Math.Round(v * 100)}%", live: false, thick: 4)).Margin(top: 14, bottom: 6).ShowIf(() => p.Now.Transition is "dj" or "smart"),
            FormHead(L("components.settings.Handoff.group")),
            Pick(L("components.settings.Handoff.title"), () => app.Account?.Handoff ?? HandoffMode.Suggest, [(HandoffMode.Off, L("sound.preset.off")), (HandoffMode.Suggest, L("components.settings.Handoff.ask")), (HandoffMode.Auto, L("devices.choiceAuto"))], v => app.SetAccount("handoff", v.Word()), L("components.settings.Handoff.desc")));
    });

    /// <summary>Десять полос и готовые настройки: и страницей, и окном из плеера</summary>
    public static UIElement Equalizer(AppModel app) {
        string[] bands = ["31", "62", "125", "250", "500", "1", "2", "4", "8", "16"];
        double[] Shown() => app.Eq is { Preset: "custom", Gains.Count: 10 } e ? [.. e.Gains] : EqState.Presets.FirstOrDefault(p => p.name == app.Eq.Preset).gains ?? new double[10];
        var g = new Grid { Height = 210 };
        for (var i = 0; i < 10; i++) {
            var n = i;
            var name = i < 5 ? $"{bands[i]} {L("sound.hz")}" : L("sound.khz", ("n", bands[i]));
            void Set(double part) { var v = part * 24 - 12; var all = Quiet(Shown).ToArray(); all[n] = Math.Abs(v) < 0.7 ? 0 : Math.Round(Math.Clamp(v, -12, 12) * 2) / 2; if (all[n] != Quiet(Shown)[n]) app.SetEq(new() { Preset = "custom", Gains = all.ToArr() }); }
            var s = new Slide(name, () => (Shown()[n] + 12) / 24, Set, v => $"{(v * 24 - 12).ToString("0.#", Culture)} {L("sound.db")}", up: true) { Step = 1 / 24.0 };
            var (fill, dot, room) = (Plate(null, Ink.Text1, 2).Size(4).Top(), Plate(null, Ink.Text1, 8).Size(16, 16).Top(), new State<double>());
            s.Content = new Grid { Background = Ink.Clear, Children = { Plate(null, Ink.Fill2, 2).Size(4), fill, dot } };
            s.SizeChanged += (_, e) => room.Value = e.NewSize.Height;
            s.Bind(x => { var mid = room.Value / 2; var y = mid - (Math.Clamp(x.At, 0, 1) * 2 - 1) * (mid - 8); fill.Margin = new(0, Math.Max(0, Math.Min(y, mid)), 0, 0); fill.Height = Math.Abs(y - mid); dot.Margin = new(0, Math.Max(0, y - 8), 0, 0); });
            var col = new Grid { RowSpacing = 8, RowDefinitions = { new() { Height = new(1, GridUnitType.Star) }, new() { Height = GridLength.Auto } } };
            var word = Txt(i < 5 ? bands[i] : L("sound.khz", ("n", bands[i])), 12, color: Ink.Text3, lines: 1, middle: true); Grid.SetRow(word, 1);
            col.Children.Add(s); col.Children.Add(word);
            g.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) }); Grid.SetColumn(col, i); g.Children.Add(col);
        }
        return Column(20, g, Live(() => app.Eq.Preset == "custom", custom => Column(0, EqState.Presets.Select(p => p.name).Concat(custom ? ["custom"] : []).Select(p => Dialogs.Chosen(L($"sound.preset.{p}"), () => app.Eq.Preset == p, () => app.SetEq(new() { Preset = p, Gains = p == "custom" ? Shown().ToArr() : [] }))))));
    }

    private static UIElement Quality() => Page(L(P + "quality"), () => {
        var app = App.Now.Model;
        return Column(0, Pick(L(P + "quality"), () => app.Account?.QualityWifi ?? WifiQuality.High, [(WifiQuality.High, L(P + "q.high")), (WifiQuality.Normal, L(P + "q.normal"))], v => app.SetAccount("qualityWifi", v.Word())),
            Pick(L(P + "qualityDownload"), () => app.Account?.QualityDownload ?? DownloadQuality.High, [(DownloadQuality.High, L(P + "q.high")), (DownloadQuality.Normal, L(P + "q.normal"))], v => app.SetAccount("qualityDownload", v.Word())));
    });

    private static UIElement Downloads() => Page(L("components.settings.Downloads.title"), () => {
        const string K = "components.settings.Downloads.";
        var lib = App.Now.Model.Library;
        // Ползунок идёт по ступеням: мелкие значения важнее крупных
        long[] steps = [1, 2, 4, 8, 12, 16, 20, 24, 32, 48, 64];
        const long gb = 1L << 30;
        int Now() { var i = Array.FindIndex(steps, x => x * gb >= lib.Offline.Settings.LimitBytes - 1); return i < 0 ? steps.Length - 1 : i; }
        int At(double v) => (int)Math.Round(v * (steps.Length - 1));
        string State() {
            var (o, d) = (lib.Offline, lib.Offline.Downloads); var left = d.Active + d.Queued;
            string S(string w, long? n = null) => n is { } x ? L(K + "state." + w, ("n", Format.Count(x, "track"))) : L(K + "state." + w);
            return o.Settings.ForceOffline ? S("forced") : left > 0 && !o.Online ? S("offline") : d.WaitingForWifi ? S("wifi") : left > 0 ? S("downloading", left) : d.OverLimit > 0 ? S("overLimit", d.OverLimit) : d.Failed > 0 ? S("failed", d.Failed) : S("done");
        }
        var bar = new Grid { ColumnSpacing = 2 };
        for (var i = 0; i < 4; i++) { bar.ColumnDefinitions.Add(new()); if (i < 3) { var part = Plate(null, ((SolidColorBrush[])[Ink.Text1, Ink.Text2, Ink.Text3])[i]); Grid.SetColumn(part, i); bar.Children.Add(part); } }
        bar.Bind(b => { var u = lib.Offline.Usage; var all = Math.Max(1, Math.Max(lib.Offline.Settings.LimitBytes, u.TotalBytes)); double[] w = [u.PinnedBytes, u.ReserveBytes, u.CacheBytes, Math.Max(0, all - u.TotalBytes)]; for (var i = 0; i < 4; i++) b.ColumnDefinitions[i].Width = new(w[i] / (double)all, GridUnitType.Star); });
        var limit = LineSlide(L(K + "limit"), () => Now() / (steps.Length - 1.0), v => lib.SetOffline(new() { ["limitBytes"] = steps[At(v)] * gb }), v => Format.Bytes(steps[At(v)] * gb), live: false, thick: 4, step: 1 / (steps.Length - 1.0));
        return Column(0, Column(10, Txt(() => L(K + "used", ("used", Format.Bytes(lib.Offline.Usage.TotalBytes)), ("limit", Format.Bytes(lib.Offline.Settings.LimitBytes))), 17, Weight.Semi), Plate(bar, Ink.Fill2, 4).Size(height: 8).Mute(), Txt(State, 13, color: Ink.Text3)),
            Column(6, Row(0, Txt(L(K + "limit"), 15).Grow(), Txt(() => Format.Bytes(steps[At(limit.At)] * gb), 14, color: Ink.Text2, digits: true)), limit).Margin(top: 22, bottom: 14),
            Toggle(L(K + "reserve"), () => lib.Offline.Settings.ReserveEnabled, v => lib.SetOffline(new() { ["reserveEnabled"] = v }), L(K + "reserveDesc")),
            Live(() => lib.Offline.Settings.ReserveEnabled ? (lib.Offline.Reserve.Ready, lib.Offline.Reserve.Tracks) : ((long, long)?)null, k => k is not { } n ? null : FormRow(L(K + "reserveCount", ("ready", $"{n.Item1}"), ("total", $"{n.Item2}")), () => App.Now.Model.Router.Go(new Route.Reserve()))),
            Toggle(L(K + "forceOffline"), () => lib.Offline.Settings.ForceOffline, v => lib.SetOffline(new() { ["forceOffline"] = v }), L(K + "forceOfflineDesc")),
            TextButton(L(K + "remove"), () => Ask(L(K + "remove"), null, new Item(L(K + "remove"), async () => { try { await App.Now.Model.Core.Data("offline.clear"); App.Now.Model.Show("offline.cleared", icon: "check"); } catch (CoreError) { App.Now.Model.Show("offline.failed", error: true); } }) { Danger = true }), danger: true).Left().Margin(left: -10, top: 18).ShowIf(() => lib.Offline.Usage.Files > 0));
    });

    private static UIElement Wave() => Page(L(P + "wave"), () => {
        var app = App.Now.Model;
        return Column(0, FormRow(L(P + "taste"), () => app.Router.Go(new Route.Taste()), sub: L(P + "tasteDesc")), Live(() => WaveWords.Line(app.Player.Wave.Settings), line => FormRow(L(P + "waveRow"), () => app.Router.Sheet = new Sheet.WaveSettings(), note: line)),
            TextButton(L(P + "waveResetBtn"), () => { app.Player.SetWave(new()); app.Show(P + "waveReset", icon: "check"); }).Left().Margin(left: -10, top: 18));
    });

    private static UIElement Look() => Page(L(P + "appearance"), () => {
        var prefs = App.Now.Model.Prefs;
        return Column(0, Pick(L(P + "theme"), () => prefs.Theme, [(Theme.Dark, L(P + "themeDark")), (Theme.Light, L(P + "themeLight")), (Theme.System, L(P + "themeSystem"))], v => prefs.Theme = v),
            Pick(L(P + "language"), () => prefs.Locale, [((string?)null, L(P + "themeSystem")), .. Words.Available.Select(l => ((string?)l.Code, l.Name))], v => prefs.Locale = v),
            Toggle(L(P + "motion"), () => prefs.Motion, v => prefs.Motion = v, L(P + "motionDesc")),
            Pick(L(P + "clipStyle"), () => prefs.Clip, [.. Enum.GetValues<ClipStyle>().Select(c => (c, L($"components.music.ClipStylePicker.{c.ToString().ToLowerInvariant()}")))], v => prefs.Clip = v).ShowIf(() => prefs.Motion));
    });

    private static UIElement Notify() => Page(L("notify.title"), () => {
        var app = App.Now.Model;
        var s = new State<NotificationSettings?>(null);
        async void Load() { if (await app.Core.Maybe<NotificationSettings>("/api/notifications/settings") is { } x) s.Value = x; }
        async void Patch(JsonObject p) { try { s.Value = await app.Core.Api<NotificationSettings>("PATCH", "/api/notifications/settings", p); } catch (CoreError) { app.Show("settingsSync.failed", error: true); Load(); } }
        void Quieter(QuietHours q) => Patch(new() { ["quiet"] = Json.Node(q), ["utcOffsetMin"] = (int)TimeZoneInfo.Local.GetUtcOffset(DateTime.Now).TotalMinutes });
        Load();
        // Время — по полчаса, как его и называют
        (long, string)[] times = [.. Enumerable.Range(0, 48).Select(i => (i * 30L, DateTime.Today.AddMinutes(i * 30).ToString("t", Culture)))];
        return Live(() => s.Value != null, on => !on ? LoadingView() : Column(0, [FormHead(L("notify.kinds")).Margin(bottom: 6),
            .. Quiet(() => s.Value!.Kinds.Where(k => k.Kind is not (NotificationKind.Unknown or NotificationKind.Test)).Select(k => k.Kind).ToList()).Select(kind => Toggle(L($"notify.kind.{kind.Word()}"), () => s.Value!.Kinds.FirstOrDefault(k => k.Kind == kind)?.Enabled == true, v => Patch(new() { ["kinds"] = new JsonArray(Json.Node(new NotificationKindSetting { Kind = kind, Enabled = v })) }))),
            Toggle(L("notify.quiet"), () => s.Value!.Quiet.Enabled, v => Quieter(s.Value!.Quiet with { Enabled = v }), L("notify.quietDesc")).Margin(top: 24),
            Pick(L("notify.from"), () => s.Value!.Quiet.From / 30 * 30, times, v => Quieter(s.Value!.Quiet with { From = v })).ShowIf(() => s.Value!.Quiet.Enabled), Pick(L("notify.to"), () => s.Value!.Quiet.To / 30 * 30, times, v => Quieter(s.Value!.Quiet with { To = v })).ShowIf(() => s.Value!.Quiet.Enabled)]));
    });

    private static UIElement Library() => Page(L(P + "library"), () => {
        const string K = "components.settings.Export.";
        var (app, history, busy) = (App.Now.Model, new State<bool>(), new State<bool>());
        async void Save(string format) {
            if (busy.Value || await Files.Save($"DalyWave.{format}") is not { } to) return;
            busy.Value = true;
            try { await app.Core.Data("download", new JsonObject { ["path"] = $"/api/export/library?format={format}&history={(history.Value ? "true" : "false")}", ["to"] = to }); app.Show("export.saved", icon: "check"); } catch (CoreError e) { app.Show(e.Status == 429 ? "export.busy" : "export.failed", error: true); }
            busy.Value = false;
        }
        return Column(0, FormRow(L(P + "import"), () => app.Router.Go(new Route.Imports()), sub: L(P + "importDesc")), FormHead(L(K + "title")), FormRow(L(K + "zip"), () => Save("zip"), sub: L(K + "zipDesc"), arrow: false, trailing: Sign(Ic.save, 18, Ink.Text3)), FormRow(L(K + "json"), () => Save("json"), sub: L(K + "jsonDesc"), arrow: false, trailing: Sign(Ic.save, 18, Ink.Text3)),
            Toggle(L(K + "history"), () => history.Value, v => history.Value = v));
    });

    private static UIElement Privacy() => Page(L("pages.friends.index.privacy"), () => {
        var app = App.Now.Model;
        async void Load() { if (await app.Core.Maybe<Privacy>("/api/friends/privacy") is { } p) app.Keep(p); }
        async void Set(bool share) { try { app.Keep(await app.Core.Api<Privacy>("PATCH", "/api/friends/privacy", new JsonObject { ["shareListening"] = share })); } catch (CoreError) { app.Show("settingsSync.failed", error: true); } }
        Load();
        return Live(() => app.Privacy != null, on => !on ? LoadingView() : Column(0, Toggle(L("friends.share"), () => app.Privacy?.ShareListening == true, Set), FormNote(L("components.settings.Friends.shareOff")).ShowIf(() => app.Privacy?.ShareListening == false),
            Live(() => (on: app.Privacy?.PrivateSession == true, app.Privacy?.PrivateUntil), k => {
                if (k.on) return Column(0, FormFact(L("friends.private"), Format.Date(k.PrivateUntil) is { } d ? L("friends.privateUntil", ("time", d.ToString("t", Culture))) : ""), TextButton(L("friends.privateStop"), () => app.SetPrivate("off")).Left().Margin(left: -10, top: 8));
                FrameworkElement? row = null;
                return row = FormRow(L("friends.private"), () => Menu(row!, [new(L("friends.private6h"), () => app.SetPrivate("hours6")), new(L("friends.privateUntilOff"), () => app.SetPrivate("until_off"))], end: true), sub: L("friends.privateHint"));
            }).Margin(top: 20)));
    });

    private static UIElement SignIn() => Page(L("components.settings.SignIn.title"), () => {
        const string K = "components.settings.SignIn.";
        var app = App.Now.Model;
        var (account, name, current, fresh, failure, busy) = (Fetch<Account>(() => "/api/auth/account"), new State<string>(""), new State<string>(""), new State<string>(""), new State<string?>(null), new State<bool>());
        async void Unlink(LinkedIdentity i) { try { await app.Core.Run("DELETE", $"/api/auth/account/identities/{i.Id}"); await account.Again(); } catch (CoreError e) { app.Show(K + (e.Code == "last_sign_in_method" ? "lastMethod" : "failed"), error: true); } }
        async void Link(string id) { await app.Connect(id, "link"); await account.Again(); }
        async void Save(Account a) {
            (busy.Value, failure.Value) = (true, null);
            try {
                await app.Core.Run("POST", "/api/auth/account/password", new JsonObject { ["current"] = a.HasPassword ? current.Value : null, ["password"] = fresh.Value, ["username"] = a.Username == null ? name.Value : null });
                (current.Value, fresh.Value) = ("", ""); app.Show(K + "saved", icon: "check"); await account.Again();
            } catch (CoreError e) { failure.Value = e switch { { Status: 401 } => "wrong", { Code: "weak_password" } => "weak", { Code: "bad_username" } => "badUsername", { Code: "username_taken" } => "taken", { Status: 429 } => "rateLimited", _ => "failed" }; }
            busy.Value = false;
        }
        async void Delete() { try { await app.Core.Run("DELETE", "/api/auth/me"); app.SignOut(); } catch (CoreError e) { app.Show(P + (e.Code == "last_admin" ? "deleteLastAdmin" : "deleteFailed"), error: true); } }
        UIElement Way(string title, string? sub, string button, Action run) => Column(0, Row(16, Column(2, Txt(title, 15), sub == null ? null : Txt(sub, 13, color: Ink.Text3, lines: 1)).Grow(), Soft(button, run, compact: true)).Least(height: 54), Hair());
        return Loadable(account, a => Column(0,
            Column(0, [.. a.Identities.Select(i => Way(i.Title, i.Email, L(K + "unlink"), () => Unlink(i))), .. a.Linkable.Select(l => Way(l.Title, null, L(K + "link"), () => Link(l.Id)))]),
            !a.Local ? null : Column(12, FormHead(L(K + (a.HasPassword ? "changeTitle" : "setTitle"))), a.Username is { } u ? FormFact(L(K + "username"), u) : Field(name, L(K + "username"), limit: 32, plain: true), a.HasPassword ? Field(current, L(K + "current"), secret: true, limit: 200) : null, Field(fresh, L(K + "new"), secret: true, limit: 200),
                Live(() => failure.Value, f => f == null ? null : Txt(L(K + f), 13, color: Ink.Danger)), Soft(L(K + "save"), () => Save(a), compact: true).Left().Bind(b => b.On = !busy.Value && fresh.Value != "" && (!a.HasPassword || current.Value != "") && (a.Username != null || name.Value.Trim() != ""))),
            TextButton(L(P + "deleteAccount"), () => Ask(L(P + "deleteTitle"), L(P + "deleteText"), new Item(L(P + "deleteConfirm"), Delete) { Danger = true }), danger: true).Left().Margin(left: -10, top: 30)));
    });

    /// <summary>Показать файл в проводнике</summary>
    public static void Reveal(string file) { try { Process.Start(new ProcessStartInfo("explorer.exe", File.Exists(file) ? $"/select,\"{file}\"" : $"\"{Path.GetDirectoryName(file)}\"")); } catch (Exception e) { App.Log(e); } }
    private static UIElement About() => Page(L(P + "about"), () => {
        var app = App.Now.Model;
        return Column(0, FormFact(L(P + "version"), Places.Version), FormFact(L(P + "server"), app.Server.Host), app.Config is { } c ? FormFact($"{c.Name} · {L(P + "version").ToLower(Culture)}", c.Version) : null, FormRow(L("pages.server.change"), app.LeaveServer),
            // Что нажимали и что играло: без ссылок и ключей, сам никуда не уходит
            FormRow(L(P + "journal"), () => Reveal(Path.Combine(Places.Logs, "DalyWave.log")), arrow: false, trailing: Sign(Ic.log, 18, Ink.Text3)).Margin(top: 24), app.Me?.Problems == null ? null : FormRow(L("components.settings.Problem.title"), () => app.Router.Sheet = new Sheet.Problem(), arrow: false),
            app.Me?.Problems == ProblemReaders.Developers ? Toggle(L("components.settings.Problem.share"), () => app.Account?.ShareProblems != false, v => app.SetAccount("shareProblems", v), L("components.settings.Problem." + (app.Me.Errors == true ? "shareErrors" : "shareNote"))) : null,
            FormRow(L(P + "privacy"), () => app.Browse(app.Url("/privacy")), arrow: false, trailing: Sign(Ic.@out, 16, Ink.Text3)));
    });

    /// <summary>Этот ПК: обновление, автозапуск и службы, которые ведёт ядро</summary>
    private static UIElement Computer() => Page(L("win.computer"), () => {
        const string S = "components.shell.";
        var (app, c, startup) = (App.Now.Model, App.Now.Model.Computer, new State<int>());
        _ = c.Load();
        UIElement Update(JsonNode u) {
            const string k = S + "AppUpdateRow.";
            var (version, status) = (u.At("update").Str("version") ?? "", u.Str("status"));
            var state = status switch {
                "checking" => L(k + "checking"), "ready" => L(k + "ready", ("version", version)) + (u.Flag("installOnQuit") == true ? $". {L(k + "onQuit")}" : ""), "installing" => L(k + "installing"), "failed" => L(k + "failed"),
                "downloading" => L(k + "downloading", ("version", version)) + (u.Num("totalBytes") is { } total ? $" · {(int)((u.Num("downloadedBytes") ?? 0) / Math.Max(1, total) * 100)} %" : ""), _ => L(k + "upToDate"),
            };
            var busy = status is "checking" or "downloading" or "installing";
            return Column(0, Row(16, Column(2, Txt($"{L(k + "version")} {u.Str("currentVersion")}", 15), Txt(state, 13, color: Ink.Text3)).Grow(), busy ? null : Soft(L(k + (c.UpdateReady ? "restart" : "check")), () => { if (c.UpdateReady) c.Install(); else c.Call("updates.check", null, k + "failed"); }, compact: true)).Least(height: 58), Hair());
        }
        const string D = S + "DownloaderSettings.", T = S + "TrainerSettings.";
        UIElement Fetcher(JsonNode d) {
            var (on, phase) = (d.Flag("enabled") == true, d.Str("phase"));
            void Do(string what, JsonNode? args = null) => c.Call($"downloader.{what}", args, D + "failed");
            var percent = d.At("summary").Num("percent");
            return Column(0, FormHead(L(D + "titlePc")), Toggle(L(D + "switchPc"), () => on, v => Do("setEnabled", new JsonObject { ["enabled"] = v }), phase == "forbidden" ? L(D + "forbidden") : c.DownloaderLine, () => phase != "forbidden"),
                on && percent is { } p ? Row(10, new ProgressBar { Maximum = 100, Value = p, Foreground = Ink.Accent }.Named(L(D + "progress")).Grow(), Txt($"{Math.Round(p)} %", 13, color: Ink.Text3, digits: true)).Margin(top: 10) : null,
                !on ? null : Row(10, d.Flag("canPause") == true ? Soft(L(D + (d.Flag("paused") == true ? "resume" : "pause")), () => Do("setPaused", new JsonObject { ["paused"] = d.Flag("paused") != true }), compact: true) : null, phase == "token-rejected" ? Soft(L(D + "recreate"), () => Do("recreateToken"), compact: true) : null, d.Str("logFile") != null ? Soft(L(D + "log"), () => Do("openLog"), compact: true) : null).Margin(top: 12));
        }
        UIElement Agent(JsonNode h) {
            const string k = S + "HomeAgent.";
            var on = h.Flag("enabled") == true;
            void Do(string what, string key, bool v) => c.Call($"home.{what}", new JsonObject { [key] = v }, k + "failed");
            return Column(0, FormHead(L(k + "title")), Toggle(L(k + "switchPc"), () => on, v => Do("setEnabled", "enabled", v), c.HomeLine, () => h.Str("phase") != "no-account"),
                on ? Toggle(L(k + "homeNetwork"), () => h.Flag("homeNetwork") == true, v => Do("allow", "homeNetwork", v), L(k + "accessNote")) : null,
                on ? Toggle(L(k + "thisComputer"), () => h.Flag("thisComputer") == true, v => Do("allow", "thisComputer", v), L(k + "accessNote")) : null);
        }
        string? Trained(JsonNode t) {
            switch (t.Str("phase")) {
                case "fetching" or "training" or "sending": return L(T + "state.training");
                case "on-battery": return L(T + "state.battery");
                case "busy": return L(T + "state.busy");
                case "signed-out": return L(T + "state.signedOut");
                case "idle":
                    if (t.At("last").Num("atMs") is not { } ms || t.At("last").Str("outcome") is not { } how) return L(T + "state.waiting");
                    var at = DateTimeOffset.FromUnixTimeMilliseconds((long)ms).LocalDateTime; var time = at.ToString("t", Culture);
                    return L(T + $"last.{how}", ("when", at.Date == DateTime.Today ? L(T + "today", ("time", time)) : L(T + "onDate", ("date", Format.Day(at)), ("time", time))));
                default: return null;
            }
        }
        return Column(0, Live(() => c.Updates is JsonObject u ? Update(u) : null),
            Live(() => { _ = startup.Value; return Startup.Blocked; }, blocked => Toggle(L("win.startup"), () => { _ = startup.Value; return Startup.On && !blocked; }, v => { Startup.Set(v); startup.Value++; }, L(blocked ? "win.startupBlocked" : "win.startupDesc"), () => !blocked)),
            Live(() => c.Downloader is JsonObject d ? Fetcher(d) : null),
            Live(() => c.Home is JsonObject h && h.Str("phase") != "no-hub" ? Agent(h) : null),
            Live(() => c.Trainer is JsonObject t ? Column(0, FormHead(L(T + "titlePc")), Toggle(L(T + "switch"), () => t.Flag("enabled") ?? t.Str("phase") != "off", v => c.Call("trainer.setEnabled", new JsonObject { ["enabled"] = v }, T + "failed"), Trained(t) ?? L(T + "switchDesc"))) : null),
            Live(() => c.Discord.Flag("available") == true ? Column(0, FormHead(L("components.settings.Discord.group")), Toggle(L("components.settings.Discord.title"), () => c.Discord.Flag("enabled") == true, v => c.Call("discord.setEnabled", new JsonObject { ["enabled"] = v }, "components.settings.Discord.failed"))) : null));
    });
}
