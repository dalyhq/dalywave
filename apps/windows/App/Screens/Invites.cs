using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;

namespace DalyWave;

/// <summary>Экраны по ссылке: совместный плейлист, «добавь меня в друзья», «Слушать вместе» у друга</summary>
static class InviteScreens {
    private static Grid Page<T>(Remote<T> data, string expired, Func<T, UIElement?> content) where T : class => Screen((Func<string>?)null, () => Live(() => {
        if (data.Error is { Code: "invite_expired" }) return EmptyView(Ic.link, L(expired + "expired"), L(expired + "expiredText"));
        if (data.Value == null) return data.Error is { } e ? FailView(e, () => _ = data.Again()) : LoadingView();
        return content(data.Value);
    }), column: 420);
    private static Flex Middle(double gap, params IEnumerable<UIElement?> all) { var c = Column(gap, all); foreach (var e in c.Children) if (e is FrameworkElement f) { f.HorizontalAlignment = HorizontalAlignment.Center; if (f is TextBlock t) t.TextAlignment = TextAlignment.Center; } return c.Margin(top: 48); }

    public static UIElement Playlist(string code) {
        const string key = "pages.playlist.join._code.";
        var (app, data, busy) = (App.Now.Model, Fetch<PlaylistInvite>(() => $"/api/playlists/join/{Client.Q(code)}"), new State<bool>());
        void Open(string id) { app.Router.Pop(); app.Router.Go(new Route.Playlist(id)); }
        async void Join() {
            busy.Value = true;
            try { var p = await app.Core.Api<PlaylistSummary>("POST", $"/api/playlists/join/{Client.Q(code)}"); await app.Library.Load(); app.Show(key + "joined", [("title", p.Name)], "check"); Open(p.Id); } catch (CoreError) { app.Show("friends.failed", error: true); }
            busy.Value = false;
        }
        return Page(data, key, d => Middle(14, PlaylistCover(d.Playlist, 200), Txt(L(key + "from", ("name", d.Owner.Name)), 15, color: Ink.Text2), Head(d.Playlist.Name, 28, Weight.Bold), Txt(d.Playlist.Line, 15, color: Ink.Text3), d.Joined ? null : Txt(L(key + "text"), 16, color: Ink.Text2),
            Solid(L(key + (d.Joined ? "open" : "join")), () => { if (d.Joined) Open(d.Playlist.Id); else Join(); }).Bind(b => b.IsEnabled = !busy.Value).Margin(top: 8)));
    }
    public static UIElement Friend(string code) {
        const string key = "pages.friends.add._code.";
        var (app, data, busy) = (App.Now.Model, Fetch<PersonCard>(() => $"/api/friends/invite/{Client.Q(code)}"), new State<bool>());
        void Open(string id) { app.Router.Pop(); app.Router.Go(new Route.Friend(id)); }
        async void Add() { busy.Value = true; try { Open((await app.Core.Api<PersonCard>("POST", $"/api/friends/invite/{Client.Q(code)}")).Person.Id); } catch (CoreError) { app.Show("friends.failed", error: true); } busy.Value = false; }
        return Page(data, key, d => Middle(14, Avatar(d.Person.Name, d.Person.AvatarUrl, 112), Head(d.Person.Name, 28, Weight.Bold), Txt(L(key + (d.Relation switch { Relation.Me => "mine", Relation.Friend => "already", _ => "invites" })), 16, color: Ink.Text2),
            d.Relation == Relation.Friend ? Soft(L(key + "open"), () => Open(d.Person.Id)).Margin(top: 8) : d.Relation == Relation.Me ? null : Solid(L("friends.add"), Add).Bind(b => b.IsEnabled = !busy.Value).Margin(top: 8)));
    }

    // «Слушать вместе» у друга: что играет у него, общая очередь, свои треки и тот же звук у себя

    private const string K = "pages.jam._code.";
    public static UIElement Jam(string code) {
        var (app, sound) = (App.Now.Model, new GuestSound());
        var visit = new JamVisit(code, app.Server.Url, app.Core, sound) { OnError = k => app.Show(K + k, error: true), OnListen = app.Player.Pause };
        OnGone(() => { visit.Close(); sound.Dispose(); });
        // Включили свою музыку — чужая замолкает
        Effect(() => app.Player.IsPlaying, on => { if (on && Quiet(() => visit.Listening) != JamVisit.Hearing.Off) visit.ToggleListen(); });
        _ = visit.Start();
        return Live(() => visit.Phase, k => k switch {
            JamVisit.Phases.Loading => LoadingView(),
            JamVisit.Phases.Ended or JamVisit.Phases.Removed => Screen((Func<string>?)null, () => EmptyView(Ic.people, L(K + (k == JamVisit.Phases.Removed ? "removedTitle" : "endedTitle")), L(K + (k == JamVisit.Phases.Removed ? "removedText" : "endedText")))),
            JamVisit.Phases.Join => Enter(app, visit), _ => Inside(app, visit) });
    }
    private static Grid Enter(AppModel app, JamVisit visit) => Screen((Func<string>?)null, () => {
        var i = visit.Invite;
        var name = new State<string>(i?.MemberName ?? app.User?.Name ?? "");
        void Join() { if (name.Value.Trim() != "") _ = visit.Join(name.Value); }
        var field = Field(name, L(K + "nameLabel"), L(K + "namePlaceholder"), 32, done: Join);
        var c = Middle(14, Avatar(i?.HostName ?? "?", i?.HostAvatar, 96), Head(L(K + "invite", ("name", i?.HostName ?? "")), 26, Weight.Bold), Txt(L(K + "inviteText"), 16, color: Ink.Text2), i?.Current is { } x ? Line(x, null, Bars(() => true, Ink.Accent)) : null, field,
            Solid(L(K + "join"), Join).Bind(b => b.IsEnabled = !visit.Busy && name.Value.Trim() != ""));
        foreach (var e in c.Children.OfType<FrameworkElement>().Where(e => e == field || e is Flex)) e.HorizontalAlignment = HorizontalAlignment.Stretch;
        return c;
    }, column: 400);
    private static Flex Line(JamTrack x, string? text, UIElement? end = null) => Row(12, Cover(x.Image, 48), Column(2, Txt(x.FullTitle, 15, Weight.Medium, lines: 1), Txt(text ?? x.ArtistLine, 13, color: Ink.Text3, lines: 1)).Grow(), end).Least(height: 60);

    private static UIElement Inside(AppModel app, JamVisit visit) => Screen(() => visit.View?.HostName ?? visit.Invite?.HostName ?? "", () => {
        var space = Here<Space>();
        var (q, found) = (new State<string>(""), new State<Arr<JamTrack>?>(null));
        Launch(() => q.Value.Trim(), async (text, stop) => { if (text.Length < 2) { found.Value = null; return; } await Task.Delay(350, stop); if (await visit.Search(text) is { } items && !stop.IsCancellationRequested) found.Value = items; });
        async void Put(JamTrack x) { if (await visit.Add(x) is { } queued) app.Show(K + (queued ? "added" : "sentForApproval"), [("title", x.Title)], "check"); }

        // Слева — что у хозяина
        var (cover, sky) = (Cover(() => visit.Now?.Current?.Track.Image, 0, 8), new Canvas { IsHitTestVisible = false });
        var art = Box(cover, sky).Size(320, 320);
        // Сердце с именем всплывает над обложкой
        var seen = new HashSet<long>();
        Effect(() => visit.Hearts.ToArr(), all => { foreach (var h in all) if (seen.Add(h.Id)) Fly(sky, h); });
        var place = new State<double>();
        Launch(async stop => { while (true) { place.Value = visit.PositionMs(); await Task.Delay(500, stop); } });
        var fill = new Border { Background = Ink.Text1, CornerRadius = new(2), HorizontalAlignment = HorizontalAlignment.Left }.Bind(b => b.Width = 320 * Math.Clamp(place.Value / Math.Max(1, visit.Now?.DurationMs ?? 1), 0, 1));
        var line = Column(6, Box(Plate(null, Ink.Fill3, 2), fill).Size(height: 4), Row(0, Txt(() => Format.Clock(place.Value), 12, color: Ink.Text3, digits: true), Spring(), Txt(() => visit.Now is not { } n ? "" : !n.Live ? L(K + "hostAway") : !n.Playing ? L(K + "paused") : "", 12, color: Ink.Text3), Spring(), Txt(() => Format.Clock(visit.Now?.DurationMs ?? 0), 12, color: Ink.Text3, digits: true))).Margin(top: 10).ShowIf(() => visit.Now?.Current != null);
        Press Act(Func<string> icon, Func<string> title, Func<bool> on, Action run, Func<bool>? off = null) {
            var (s, t) = (Sign(Ic.heart, 22).Center(), Txt("", 13, lines: 2, middle: true));
            return new Press(run, Column(8, s, t).Mid()) { Lit = Lit.None, MinHeight = 64 }.Bind(b => { (s.Icon, t.Text, b.Label) = (icon(), title(), title()); s.Color = t.Foreground = on() ? Ink.Accent : Ink.Text1; b.IsEnabled = visit.Now?.Current != null && off?.Invoke() != true; b.Opacity = b.IsEnabled ? 1 : 0.4; });
        }
        var acts = new Grid { ColumnDefinitions = { new() { Width = new(1, GridUnitType.Star) }, new() { Width = new(1, GridUnitType.Star) }, new() { Width = new(1, GridUnitType.Star) } }, Width = 320 };
        var hear = Act(() => Ic.headphones, () => L(K + (visit.Listening switch { JamVisit.Hearing.Off => "listenHere", JamVisit.Hearing.Loading => "connecting", JamVisit.Hearing.On => "listeningHere", _ => "notReady" })), () => visit.Listening != JamVisit.Hearing.Off, visit.ToggleListen);
        foreach (var (b, i) in ((UIElement[])[Act(() => Ic.heart, () => L(K + "like"), () => false, visit.React), Act(() => Ic.next, () => visit.View?.Skip is { Votes: > 0 } s ? L(K + "skipVotes", ("n", $"{s.Votes}"), ("of", $"{s.Needed}")) : L(K + "skip"), () => visit.View?.Skip.Voted == true, visit.Skip, () => visit.View?.Skip.Voted == true), hear.ShowIf(() => visit.View?.Settings.GuestsCanListen == true)]).Select((b, i) => (b, i))) { Grid.SetColumn((FrameworkElement)b, i); acts.Children.Add(b); }
        var now = Column(6, art, Txt(() => visit.Now?.Current is { } c ? c.Track.FullTitle : L(K + "silence"), 22, Weight.Bold, lines: 2, middle: true).Margin(top: 12), Txt(() => visit.Now?.Current is { } c ? c.Track.ArtistLine : L(K + "silenceText", ("name", visit.View?.HostName ?? "")), 16, color: Ink.Text2, lines: 2, middle: true),
            Txt(() => visit.Now?.Current?.AddedBy is { } by ? L(K + "addedBy", ("name", by)) : "", 13, color: Ink.Text3, middle: true).ShowIf(() => visit.Now?.Current?.AddedBy != null), line, acts.Margin(top: 14)).Size(width: 320).Top();

        // Справа — своё: поиск, что ждёт, что дальше
        UIElement End(JamTrack x) => Live(() => visit.Mark(x.Id), m => m == JamVisit.Marks.None ? SignButton(Ic.plus, L(K + "add"), () => Put(x), 18, 44).Bind(b => b.IsEnabled = !visit.Busy) : Row(6, Sign(m == JamVisit.Marks.Queued ? Ic.check : Ic.wait, 14, Ink.Text3), Txt(L(K + (m == JamVisit.Marks.Queued ? "inQueue" : "waiting")), 13, color: Ink.Text3)));
        var add = Live(() => visit.View?.Settings.GuestsCanAdd, on => on == null ? null : on == false ? Txt(L(K + "addingOff"), 15, color: Ink.Text3) : Column(8, Head(L(K + "addTitle"), 20), SearchLine(q, L(K + "searchPlaceholder")),
            Live(() => found.Value, items => items == null ? null : items.Count == 0 ? Txt(L(K + "nothingFound"), 15, color: Ink.Text3).Margin(top: 8) : Column(0, items.Select(x => Line(x, null, End(x)))))));
        var waiting = Live(() => visit.View?.Mine.Where(r => r.Status == JamRequestStatus.Pending).ToArr() ?? [], mine => mine.Count == 0 ? null : Column(4, [Head(L(K + "yourWaiting"), 20), .. mine.Select(r => Line(r.Track, L(K + "waitingHost")))]));
        var next = Column(4, Head(L(K + "next"), 20), Live(() => visit.Now?.Queue ?? [], items => items.Count == 0 ? Txt(L(K + "queueEmpty"), 15, color: Ink.Text3).Margin(top: 8) : Column(0, items.Select(i => Line(i.Track, i.AddedBy is { } by ? $"{i.Track.ArtistLine} · {L(K + "addedBy", ("name", by))}" : null)))));
        var side = Column(26, add, waiting, next);
        var both = new Grid { ColumnSpacing = 48, RowSpacing = 30, ColumnDefinitions = { new() { Width = GridLength.Auto }, new() { Width = new(1, GridUnitType.Star) } }, RowDefinitions = { new() { Height = GridLength.Auto }, new() { Height = GridLength.Auto } }, Children = { now, side } };
        both.Bind(_ => { var wide = space.Width >= 820; Grid.SetColumn(side, wide ? 1 : 0); Grid.SetRow(side, wide ? 0 : 1); Grid.SetColumnSpan(side, wide ? 1 : 2); Grid.SetColumnSpan(now, wide ? 1 : 2); now.HorizontalAlignment = wide ? HorizontalAlignment.Left : HorizontalAlignment.Center; });
        return Column(20, Txt(() => $"{L(K + "title")} · {L("jam.guests", visit.View?.Guests.Count ?? 0)}", 13, color: Ink.Text3).Margin(top: -14), both).Side();
    }, () => Soft(L(K + "leave"), async () => { await visit.Leave(); app.Router.Back(); }, compact: true));

    private static async void Fly(Canvas sky, JamVisit.Heart h) {
        var (move, one) = (new TranslateTransform(), Column(2, Sign(Ic.heartFill, 30, Ink.Snow).Center(), Txt(h.Name, 12, Weight.Semi, Ink.Snow, 1)));
        one.RenderTransform = move;
        Canvas.SetLeft(one, sky.ActualWidth * h.X); Canvas.SetTop(one, sky.ActualHeight * 0.75);
        sky.Children.Add(one);
        if (!Calm) {
            var time = new Duration(TimeSpan.FromMilliseconds(2100));
            var (up, off) = (new DoubleAnimation { To = -150, Duration = time, EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } }, new DoubleAnimation { To = 0, Duration = time });
            Storyboard.SetTarget(up, move); Storyboard.SetTargetProperty(up, "Y"); Storyboard.SetTarget(off, one); Storyboard.SetTargetProperty(off, "Opacity");
            new Storyboard { Children = { up, off } }.Begin();
        }
        await Task.Delay(2200);
        sky.Children.Remove(one);
    }
}
