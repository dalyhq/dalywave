using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>До входа: живая волна, знак и одно действие</summary>
static class Gate {
    public static FrameworkElement Make(AppModel app, Phase phase) => phase switch {
        Phase.Server => Server(app), Phase.Login => Login(app), Phase.Waiting => Waiting(app),
        Phase.Broken => Box(EmptyView(Ic.warning, L("common.loadFailed"), app.Broken, Soft(L("common.retry"), () => _ = app.Start(), compact: true)).Mid()),
        _ => Box(Glyph(72, Ink.Text3).Center().Mid()),
    };
    private static Grid Stage(Func<UIElement?> content) => Box(new WaveView(WaveLayout.Stage, () => App.Now.Window.Front), Shade(Ink.Page, true, (0.3, 0), (0.62, 0.75), (0.9, 1)), new Amid { Most = 420, Children = { Live(content).Margin(24, 0, 24, 56).Bottom() } });
    private static Flex Title(string title, string text) => Column(8, Head(title, 38, Weight.Bold), Txt(text, 16, color: Ink.Text2)).Margin(bottom: 8);
    private static Press Quiet(string text, Action run) => TextButton(text, run, quiet: true).Center().Margin(top: 2);
    private static string Say(string? code, string section) { var key = $"{section}.{code ?? "unknown"}"; return L(Has(key) ? key : $"{section}.unknown"); }

    private static Grid Server(AppModel app) {
        var (address, found, failure, busy) = (new State<string>(""), new State<AppModel.ServerCheck?>(), new State<string?>(), new State<bool>());
        Effect(() => app.OfferedServer, s => { if (s == null) return; address.Value = s; app.OfferedServer = null; });
        async void Run(Func<Task> work) { if (busy.Value) return; (busy.Value, failure.Value) = (true, null); try { await work(); } catch (CoreError e) { failure.Value = Say(e.Code, "pages.server.errors"); } busy.Value = false; }
        void Check(string url) { if (url.Trim().Length > 0) Run(async () => found.Value = await app.Check(url.Trim())); }
        string Host(string url) => Uri.TryCreate(url, UriKind.Absolute, out var u) ? u.Host : url;
        return Stage(() => found.Value is { } f
            ? Column(12, Title(f.Name ?? "DalyWave", L("pages.server.foundVersion", ("host", Host(f.Url)), ("version", f.Version ?? "—"))), Solid(L("pages.server.connect"), () => Run(() => app.Choose(f))).Wide().Wait(() => busy.Value), Quiet(L("pages.server.other"), () => found.Value = null))
            : Column(12, Title(L(app.ChangingServer ? "pages.server.change" : "pages.server.title"), L(app.Session != null ? "pages.server.changeText" : "pages.server.lead")),
                Field(address, L("pages.server.address"), L("pages.server.placeholder"), limit: 200, plain: true, done: () => Check(address.Value), focus: true),
                Txt(() => failure.Value ?? "", 14, color: Ink.Danger).ShowIf(() => failure.Value != null),
                Solid(L("pages.server.continue"), () => Check(address.Value)).Wide().Wait(() => busy.Value).When(() => address.Value.Trim().Length > 0),
                Live(() => app.Server.Recent.Count == 0 ? null : Column(0, FieldLabel(L("pages.server.recent")).Margin(top: 8, bottom: 4), Column(0, app.Server.Recent.Take(3).Select(r => Row(4,
                    TextButton(r.Name ?? Host(r.Url), () => { address.Value = r.Url; Check(r.Url); }).Grow(), SignButton(Ic.close, L("pages.server.forget", ("name", r.Name ?? r.Url)), () => app.Forget(r.Url), 13, 34, Ink.Text3)))))),
                app.Server.Demo.Length == 0 ? null : Quiet(L("pages.server.demo"), () => Check(app.Server.Demo)),
                app.ChangingServer ? Quiet(L("pages.server.cancel"), app.KeepServer) : null));
    }
    private static Grid Login(AppModel app) {
        var failure = new State<string?>();
        var demo = app.Server.Url == app.Server.Demo;
        async void Go(bool demo) { failure.Value = null; try { await app.SignIn(demo); } catch (CoreError e) { failure.Value = e.Code; } }
        return Stage(() => {
            var (why, wait) = (failure.Value, app.Waiting);
            return Column(12, why != null ? Title(L(why switch { "cancelled" => "pages.login.cancelled.title", "disabled" => "pages.login.disabled.title", "not_registered" => "pages.login.notRegistered.title", _ => "pages.login.failed" }), Say(why, "pages.login.errors"))
                    : Title("DalyWave", L(wait ? "pages.login.app.waitAny" : demo ? "pages.login.demo.note" : "pages.login.lead")),
                wait ? Soft(L("pages.login.app.cancel"), app.StopWaiting).Wide() : Solid(L(demo ? "pages.login.demo.button" : why == null ? "pages.login.signIn" : "pages.login.retry"), () => Go(demo)).Wide(),
                demo && !wait ? Quiet(L("pages.login.signIn"), () => Go(false)) : null,
                wait ? null : Quiet(L("pages.login.changeServer", ("host", app.Server.Host)), app.LeaveServer));
        });
    }
    /// <summary>Аккаунт есть, доступа ещё нет: экран сам заметит, когда его откроют</summary>
    private static Grid Waiting(AppModel app) {
        var (still, busy) = (new State<bool>(), new State<bool>());
        Launch(() => App.Now.Window.Front, async (front, stop) => { while (front && !stop.IsCancellationRequested) { await Task.Delay(30_000, stop); await app.Settle(); } });
        async void Check() { if (busy.Value) return; busy.Value = true; await app.Settle(); (still.Value, busy.Value) = (true, false); }
        return Stage(() => Column(12, Title(app.User is { } u ? L("pages.waiting.heading", ("name", u.Name)) : L("pages.waiting.headingAnon"), L(still.Value ? "pages.waiting.still" : "pages.waiting.text")),
            Solid(L("pages.waiting.check"), Check).Wide().Wait(() => busy.Value), Quiet(L("pages.waiting.logout"), app.SignOut)));
    }
}
