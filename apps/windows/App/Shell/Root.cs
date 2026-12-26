using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace DalyWave;

/// <summary>Содержимое окна: до входа — одно действие на живой волне, после — разделы слева, экран справа, плеер снизу и всё, что поверх</summary>
sealed class Root {
    public Grid View { get; } = new();
    private readonly AppModel app;

    public Root(AppModel app) {
        this.app = app;
        _ = new Owner(null, () => {
            // Сменились язык или человек — всё строится заново
            Effect(() => (app.Phase, Words.Version, app.Session?.User?.Id), k => {
                View.Children.Clear();
                Kept.Clear();
                View.Children.Add(k.Phase == Phase.Ready ? Shell() : new Border { Background = Ink.Page, Child = Gate.Make(app, k.Phase) });
                View.Children.Add(Toasts().Center().Bottom().Bind(t => t.Margin = new(16, 0, 16, app.Phase == Phase.Ready && app.Player.Track != null && !app.Router.Immersive ? Metrics.Dock + 14 : 24)));
            });
            Effect(() => app.Router.Sheet, Open);
            // Волна знает, играет ли музыка и в какой доле она сейчас
            Effect(() => app.Player.IsPlaying, WaveEngine.Shared.SetPlaying);
            Launch(() => app.Player.Track?.Id, Rhythm);
        });
    }
    private async Task Rhythm(string? id, CancellationToken stop) {
        WaveEngine.Shared.Grid = null;
        if (id == null) return;
        TrackAnalysis? a = null;
        try { a = await app.Core.Call<TrackAnalysis?>("analysis", new JsonObject { ["trackId"] = id }); } catch (CoreError) { }
        if (a?.Bpm is not { } bpm || stop.IsCancellationRequested) return;
        WaveEngine.Shared.Grid = (bpm, a.DownbeatsMs.Concat(a.BeatsMs).FirstOrDefault());
    }

    private Layer? sheet;
    private void Open(Sheet? s) {
        var was = sheet; sheet = null; was?.Close();
        if (s == null) return;
        var opened = Dialogs.Open(s);
        sheet = opened;
        opened.Closed += () => { if (sheet == opened) { sheet = null; app.Router.Sheet = null; } };
    }

    private Grid Shell() {
        var r = app.Router;
        var bodies = new Grid();
        var known = new Dictionary<Tab, (Owner owner, Stack stack)>();
        var last = new List<Tab>();
        var outer = Owner.Now;
        // Открытые разделы живут, пока открыто окно: вернулись — место и результаты там же. Плейлистов может быть много — держим последние
        Effect(() => r.Tab, tab => {
            last.Remove(tab); last.Add(tab);
            if (!known.ContainsKey(tab)) { var o = new Owner(outer); var s = o.Do(() => new Stack(app, tab, () => r.Tab == tab && !r.Player && !r.Party && App.Now.Window.Front)); known[tab] = (o, s); bodies.Children.Add(s.View); }
            while (last.Count > 8) { var (o, s) = known[last[0]]; o.Dispose(); bodies.Children.Remove(s.View); known.Remove(last[0]); last.RemoveAt(0); }
            foreach (var (t, k) in known) k.stack.View.Visibility = t == tab ? Visibility.Visible : Visibility.Collapsed;
        });
        var page = Plate(bodies, Ink.Page, line: Ink.Hair);
        var g = new Grid { ColumnDefinitions = { new() { Width = GridLength.Auto }, new() { Width = new(1, GridUnitType.Star) } }, RowDefinitions = { new() { Height = new(Metrics.Cap) }, new() { Height = new(1, GridUnitType.Star) }, new() { Height = GridLength.Auto } } };
        var wide = new State<bool>(true);
        g.SizeChanged += (_, e) => wide.Value = e.NewSize.Width >= 1000;
        var side = Sidebar.Make(app, () => wide.Value && app.Prefs.Sidebar);
        var dock = Dock.Make(app);
        Grid.SetRow(side, 1); Grid.SetRow(dock, 2); Grid.SetColumnSpan(dock, 2);
        g.Children.Add(side); g.Children.Add(page); g.Children.Add(dock);
        Effect(() => (all: r.Immersive, dock: app.Player.Track != null), k => {
            Grid.SetRow(page, k.all ? 0 : 1); Grid.SetRowSpan(page, k.all ? 3 : 1); Grid.SetColumn(page, k.all ? 0 : 1); Grid.SetColumnSpan(page, k.all ? 2 : 1);
            page.CornerRadius = new(k.all ? 0 : 8, 0, 0, 0); page.BorderThickness = k.all ? new(0) : new(1, 1, 0, 0);
            side.Visibility = k.all ? Visibility.Collapsed : Visibility.Visible; dock.Visibility = !k.all && k.dock ? Visibility.Visible : Visibility.Collapsed;
        });
        // Полный плеер и вечеринка закрывают всё: под ними Tab не ходит
        g.Bind(x => x.Visibility = r.Player && app.Player.Track != null || r.Party ? Visibility.Collapsed : Visibility.Visible);
        return Box(g, Live(() => r.Player && app.Player.Track != null, on => on ? Night(() => FullPlayer.Make(app)) : null, fade: true), Live(() => r.Party, on => on ? Night(() => PartyScreen.Make(app)) : null, fade: true));
    }
    /// <summary>Тёмное в любой теме</summary>
    private static UIElement Night(Func<FrameworkElement> make) { var e = With(Ink.Dark, make); e.RequestedTheme = ElementTheme.Dark; return e; }

    /// <summary>Коротко внизу: что вышло, «Отменить» или действие</summary>
    private Flex Toasts() => Column(8, Live(() => app.Hook.Track, x => x == null ? null : HookBar(x)), Notes());
    /// <summary>Пока звучит отрывок с припева: что это, «Слушать» целиком и крестик; снизу — сколько осталось</summary>
    private FrameworkElement HookBar(Track x) {
        var hook = app.Hook;
        var done = Plate(null, Ink.Accent).Size(height: 2).Left().Bottom().Mute();
        var row = Row(12, Cover(x.Album?.Image, 44, 6), Column(1, Txt(x.Title, 14, Weight.Medium, lines: 1), Txt(x.ArtistLine, 12, color: Ink.Text3, lines: 1)).Mid().Grow(), TextButton(L("hook.play"), hook.Listen).Mid(), SignButton(Ic.close, L("hook.close"), () => hook.Stop(), 14, 32, Ink.Text3).Mid());
        var bar = Box(row.Margin(10, 8, 8, 8), done).Size(width: 400);
        Launch(async stop => { while (!stop.IsCancellationRequested) { done.Width = Math.Max(0, hook.Done) * bar.ActualWidth; await Task.Delay(33, stop); } });
        // Включили другое — отрывок уже кончился
        var sounded = false;
        Effect(() => app.Player.Now.Preview, p => { if (p == x.Id) sounded = true; else if (sounded) hook.Close(); });
        return Plate(bar, Ink.Pop, 8, line: Ink.Line).Center().Named(L("hook.title")).FadeIn(160, 8).FadeOut(120);
    }
    private Grid Notes() => Box(Each(() => app.Toasts, t => t.Id, t => {
        var words = Txt(L(t.Key, [.. (t.Args ?? []).Select(a => (a.Key, a.Value?.ToString() ?? ""))]), 14, Weight.Medium, lines: 2);
        AutomationProperties.SetLiveSetting(words, AutomationLiveSetting.Polite);
        UIElement? act = t.Action is { } a ? Do(L(a.Key, [.. (a.Args ?? []).Select(x => (x.Key, x.Value?.ToString() ?? ""))]), () => app.Act(a.Id, t)) : t.Undo is { } u ? Do(L("common.undo"), () => app.Act(u, t)) : null;
        var p = Plate(Row(18, words, act), Ink.Pop, 8, Pads(16, 10), Ink.Line).Center();
        p.Tapped += (_, _) => app.Dismiss(t.Id);
        return p.FadeIn(160, 8).FadeOut(120);
    }, 8)).Max(520);
    private static Press Do(string word, Action run) => new(run, Txt(word, 14, Weight.Semi, Ink.Accent, 1)) { Lit = Lit.Ring, HorizontalAlignment = HorizontalAlignment.Left };
}
