using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Друзья: кто слушает сейчас, недавнее, запросы и страница друга</summary>
static class FriendScreens {
    private const string K = "pages.friends.index.", R = "components.friends.PersonRow.";
    private static void Play(Track x) => App.Now.Model.Player.Play([x], PlayFrom.Of(ContextType.Library, null, x.Title));
    private static Item Remove(PersonRef p, bool outside = false) => new(L(K + "remove"), () => Ask(L(K + "removeTitle", ("name", p.Name)), L(K + (outside ? "removeOutsideText" : "removeText")), new Item(L(K + "remove"), () => App.Now.Model.Act("DELETE", $"/api/friends/{p.Id}")) { Danger = true }), Ic.personRemove) { Danger = true };
    private static Press Together(string code) => Soft(L("friends.listenTogether"), () => App.Now.Model.Router.Go(new Route.Jam(code)), Ic.headphones, compact: true);
    private static UIElement[] Answer(string id) => [Soft(L(R + "accept"), () => App.Now.Model.Act("POST", $"/api/friends/requests/{id}/accept"), compact: true), SignButton(Ic.close, L(R + "decline"), () => App.Now.Model.Act("POST", $"/api/friends/requests/{id}/decline"), 15, 40)];
    private static FrameworkElement Line(PersonRef p, string? text, Func<IReadOnlyList<Item>>? menu = null, params UIElement[] end) => CoverRow(p.Name, text ?? "", Avatar(p.Name, p.AvatarUrl, 40), () => App.Now.Model.Router.Go(new Route.Friend(p.Id)), end.Length == 0 ? null : Row(8, end), menu, 62);
    private static UIElement Block(string title, Func<UIElement> rows) => Column(10, SectionTitle(title), rows()).Side();

    public static UIElement Root() {
        var (app, place, space) = (App.Now.Model, Here<Place>(), Here<Space>());
        var f = app.Friends;
        // Живое приходит событиями; раз в минуту сверяем время «20 минут назад»
        Launch(() => place.Shown, async (on, stop) => { while (on) { await f.Load(); await Task.Delay(60_000, stop); } });
        string Said(Friend x) => x.Activity is { } a ? $"{a.Track.Title} — {a.Track.ArtistLine}" : L("components.friends.ActivityRow.nothing");
        FrameworkElement Recent(Friend x) => Line(x.Person, Said(x), () => [x.Activity?.JamCode is { } code ? new(L("friends.listenTogether"), () => app.Router.Go(new Route.Jam(code)), Ic.headphones) : new(L("common.play"), () => { if (x.Activity is { } a) Play(a.Track); }, Ic.play) { Enabled = x.Activity != null }, new(L(K + "open"), () => app.Router.Go(new Route.Friend(x.Person.Id)), Ic.person), Item.Line, Remove(x.Person)],
            x.Activity is { } a ? [Txt(Format.Ago(a.At), 13, color: Ink.Text3, lines: 1)] : []);
        return Screen(() => L("friends.title"), () => Column(28,
            Live(() => app.Privacy?.PrivateSession == true, on => on ? Hidden(app) : null),
            Live(() => f.List.Incoming, all => all.Count == 0 ? null : Column(0, all.Select(r => Line(r.Person, L(K + "wants"), null, Answer(r.Person.Id)))).Side()),
            Live(() => f.List.Shared, s => s.Provider is not { } p ? null : s.State == SharedState.Login ? Row(14, Column(3, Txt(L(K + "connectTitle", ("provider", p.Title)), 15, Weight.Medium), Txt(L(K + "connectText"), 13, color: Ink.Text3)).Grow(), Soft(L(K + "connect"), () => app.Connect(p.Id, "friends"), compact: true)).Side()
                : s.State == SharedState.Down ? Txt(L(K + "sharedDown", ("provider", p.Title)), 13, color: Ink.Text3).Side() : null),
            Live(() => (live: f.List.Friends.Where(x => x.Activity?.Now == true).ToArr(), across: space.Width < 640 ? 2 : 3), k => k.live.Count == 0 ? null : Block(L("friends.activity"), () => Across(k.across, k.live.Select(x => Card(x, x.Activity!))))),
            Live(() => f.List.Friends.Where(x => x.Activity?.Now != true).OrderByDescending(x => x.Activity?.At ?? "", StringComparer.Ordinal).ToArr(), rest => rest.Count == 0 ? null : Block(L("pages.friends.recent"), () => Column(0, rest.Select(Recent)))),
            Live(() => f.List.Outside, all => all.Count == 0 ? null : Block(L(K + "outside"), () => Column(0, all.Select(x => Line(x.Person, x.Relation == Relation.Incoming ? L(K + "wants") : x.Relation == Relation.Outgoing ? L(R + "sent") : null, () => [Remove(x.Person, true)],
                x.Relation == Relation.Incoming ? Answer(x.Person.Id) : x.Relation == Relation.Outgoing ? [Cancel(x.Person)] : []))))),
            Live(() => (f.Loaded, none: f.List.Friends.Count == 0, f.Error), k => k.Loaded ? k.none ? EmptyView(Ic.friends, L("friends.empty"), L(K + "emptyText"), Soft(L(K + "invite"), () => app.Router.Sheet = new Sheet.Invite(), compact: true)) : null : k.Error is { } e ? FailView(e, () => _ = f.Load()) : LoadingView()),
            Live(() => f.List.Outgoing, all => all.Count == 0 ? null : Block(L(K + "outgoing"), () => Column(0, all.Select(r => Line(r.Person, L(R + "sent"), null, Cancel(r.Person))))))
        ), () => SignButton(Ic.personAdd, L(K + "invite"), () => app.Router.Sheet = new Sheet.Invite(), 21, 40));
    }
    private static Press Cancel(PersonRef p) => Soft(L("common.cancel"), () => App.Now.Model.Act("DELETE", $"/api/friends/requests/{p.Id}"), compact: true);
    private static FrameworkElement Hidden(AppModel app) => Row(14, Sign(Ic.hidden, 20, Ink.Text2), Column(2, Txt(L("friends.private"), 15, Weight.Medium), Txt(L("friends.privateHint"), 13, color: Ink.Text3)).Grow(), Soft(L("friends.privateStop"), () => app.SetPrivate("off"), compact: true)).Side();
    /// <summary>Поровну в ряд, сколько поместится</summary>
    private static Grid Across(int n, IEnumerable<UIElement> all) {
        var g = new Grid { ColumnSpacing = 20, RowSpacing = 24 };
        for (var i = 0; i < n; i++) g.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) });
        foreach (var (e, i) in all.Select((e, i) => (e, i))) { if (i % n == 0) g.RowDefinitions.Add(new() { Height = GridLength.Auto }); Grid.SetColumn((FrameworkElement)e, i % n); Grid.SetRow((FrameworkElement)e, i / n); g.Children.Add(e); }
        return g;
    }
    /// <summary>Кто слушает сейчас — карточкой, три в ряд</summary>
    private static UIElement Card(Friend f, FriendActivity a) {
        var x = a.Track;
        var art = Cover(x.Album?.Image, 0, Metrics.Radius);
        var play = new Press(() => Play(x), art) { Lit = Lit.None, Label = $"{L("common.play")}: {x.FullTitle}" };
        play.SizeChanged += (_, e) => play.Height = Math.Round(e.NewSize.Width / 1.15);
        play.Context(() => Menus.Track(x));
        var who = new Press(() => App.Now.Model.Router.Go(new Route.Friend(f.Person.Id)), Row(8, Avatar(f.Person.Name, f.Person.AvatarUrl, 24), Txt(f.Person.Name, 15, Weight.Medium, lines: 1).Grow(), Bars(() => true, Ink.Accent))) { Lit = Lit.None, Label = f.Person.Name };
        return Column(0, play, who.Margin(top: 12, bottom: 8), Txt(x.FullTitle, 18, Weight.Semi, lines: 1), Txt(x.ArtistLine, 13, color: Ink.Text3, lines: 1).Margin(top: 2), a.JamCode is { } code ? Together(code).Left().Margin(top: 12) : null);
    }

    public static UIElement Friend(string id) {
        var app = App.Now.Model;
        var data = Fetch<FriendProfile>(() => $"/api/friends/{id}", () => app.Friends.Version);
        UIElement? Artists(string key, IEnumerable<ArtistSummary> all) => all.Any() ? Shelf(L($"pages.friends._id.{key}"), all.ToList(), a => a.Id, a => ArtistCard(a)) : null;
        UIElement? Does(FriendProfile p) {
            switch (p.Relation) {
                case Relation.None: return Soft(L("friends.add"), () => app.Act("POST", "/api/friends/requests", new JsonObject { ["userId"] = p.Person.Id }, "friends.sent"), Ic.personAdd);
                case Relation.Outgoing: return Soft(L(R + "cancel"), () => app.Act("DELETE", $"/api/friends/requests/{p.Person.Id}"));
                case Relation.Incoming: return Row(8, Answer(p.Person.Id));
                case Relation.Friend: Press? b = null; b = Soft(L("pages.friends._id.friend"), () => Menu(b!, [Remove(p.Person)]), Ic.check, compact: true); return Row(10, p.Activity?.JamCode is { } code ? Together(code) : null, b);
                default: return null;
            }
        }
        return Screen(L("pages.friends._id.person"), () => Loadable(data, p => Column(30,
            Column(12, Avatar(p.Person.Name, p.Person.AvatarUrl, 112).Center(), Head(p.Person.Name, 28, Weight.Bold).Center(), p.TasteMatch is { } m ? Txt($"{L("pages.friends._id.match")} · {m.Percent}%", 15, color: Ink.Text2).Center() : null, Does(p) is FrameworkElement e ? e.Center() : null).Side(),
            p.Relation == Relation.Friend ? p.Activity is { } a ? Column(6, SectionTitle(a.Now ? L("pages.friends._id.nowPlaying") : L("pages.friends._id.lastPlayed", ("when", Format.Ago(a.At)))).Side(), TrackLines(() => [a.Track], PlayFrom.Of(ContextType.Library, null, a.Track.Title))) : EmptyView(Ic.moon, L("pages.friends._id.quietTitle"), L("pages.friends._id.quietText"), height: 200)
                : p.Relation == Relation.Me ? null : EmptyView(Ic.@lock, L("pages.friends._id.closedTitle"), L("pages.friends._id.closedText"), height: 240),
            p.Relation != Relation.Friend ? null : Artists("common", p.CommonArtists), p.Relation != Relation.Friend ? null : Artists("top", p.TopArtists.Select(t => t.Artist)),
            p.Relation == Relation.Friend && p.Playlists.Count > 0 ? Shelf(L("pages.friends._id.playlists"), p.Playlists, x => x.Id, x => PlaylistCard(x)) : null)));
    }
}
