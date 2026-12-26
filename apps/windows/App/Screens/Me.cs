using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Мои экраны: история, вкус, уведомления</summary>
static class MeScreens {
    // История

    private sealed record Line(string Key, string? Head, HistoryItem? Item, int At);
    public static UIElement History() {
        const string K = "pages.history.";
        var app = App.Now.Model;
        var (query, before, items, loaded, error, version) = (new State<string>(""), new State<DateTime?>(null), new State<Arr<HistoryItem>>([]), new State<bool>(), new State<CoreError?>(null), new State<int>());
        string? cursor = null; var busy = false;
        string Path(string? c) => "/api/me/history?limit=50" + (query.Value.Trim() is { Length: > 0 } q ? $"&q={Client.Q(q)}" : "")
            // «По день» включает и сам день
            + (before.Value is { } d ? $"&before={Client.Q(d.Date.AddDays(1).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ"))}" : "") + (c == null ? "" : $"&cursor={Client.Q(c)}");
        Launch(() => (query.Value, before.Value, version.Value), async (_, stop) => {
            if (loaded.Value) await Task.Delay(250, stop);
            try { var p = await app.Core.Get<HistoryPage>(Path(null)); if (stop.IsCancellationRequested) return; cursor = p.NextCursor; (items.Value, error.Value) = (p.Items, null); } catch (CoreError e) { if (!stop.IsCancellationRequested) error.Value = e; }
            loaded.Value = true;
        });
        async void More() {
            if (cursor is not { } c || busy) return;
            busy = true;
            if (await app.Core.Maybe<HistoryPage>(Path(c)) is { } p && c == cursor) { items.Value = items.Value.Concat(p.Items).DistinctBy(i => i.Id).ToArr(); cursor = p.NextCursor; }
            busy = false;
        }
        async void Hide(HistoryItem i) {
            var was = items.Value;
            items.Value = was.Where(x => x.Id != i.Id).ToArr();
            try { await app.Core.Run("DELETE", $"/api/me/history/{i.Id}"); app.Show(K + "hidden", icon: "check"); } catch (CoreError) { items.Value = was; app.Show(K + "hideFailed", error: true); }
        }
        async void Clear() { try { await app.Core.Run("DELETE", "/api/me/history"); cursor = null; items.Value = []; app.Show(K + "cleared", icon: "check"); } catch (CoreError) { app.Show(K + "clearFailed", error: true); } }
        void Jump() => Panel(L(K + "jump"), s => {
            var c = new CalendarView { SelectionMode = CalendarViewSelectionMode.Single, MaxDate = DateTimeOffset.Now, FirstDayOfWeek = (Windows.Globalization.DayOfWeek)(int)Culture.DateTimeFormat.FirstDayOfWeek, Language = Code, HorizontalAlignment = HorizontalAlignment.Stretch, BorderThickness = new(0), Background = Ink.Clear };
            Launch(async _ => { if (await app.Core.Maybe<HistoryDays>($"/api/me/history/days?offsetMin={(int)TimeZoneInfo.Local.GetUtcOffset(DateTime.Now).TotalMinutes}") is { Days.Count: > 0 } d && Format.Date(d.Days.Min(x => x.Day)) is { } first) c.MinDate = first; });
            c.SelectedDatesChanged += (_, e) => { if (e.AddedDates.Count > 0) { before.Value = e.AddedDates[0].DateTime.Date; s.Close(); } };
            return c;
        }, 360);
        static string Day(DateTime d) => d.Date == DateTime.Today ? L(K + "today") : d.Date == DateTime.Today.AddDays(-1) ? L(K + "yesterday") : Format.Day(d);
        IEnumerable<Line> Lines() {
            DateTime? last = null;
            foreach (var (i, at) in items.Value.Select((i, at) => (i, at))) {
                var d = (Format.Date(i.StartedAt) ?? DateTime.Now).Date;
                if (d != last) { last = d; yield return new("day" + d.ToString("yyyyMMdd"), Day(d), null, 0); }
                yield return new(i.Id, null, i, at);
            }
        }
        return Screen(() => L(K + "title"), () => Live(() => loaded.Value ? error.Value != null && items.Value.Count == 0 ? 1 : items.Value.Count == 0 && query.Value.Trim() == "" && before.Value == null ? 2 : 3 : 0, k => k switch {
            0 => LoadingView(), 1 => FailView(Quiet(() => error.Value!), () => version.Value++), 2 => EmptyView(Ic.history, L(K + "empty"), L(K + "emptyText"), Soft(L("wave.title"), () => app.Player.StartWave(), compact: true)),
            _ => Column(6, SearchLine(query, L(K + "search")), Live(() => before.Value, d => d is not { } x ? null : Soft(L(K + "until", ("day", Format.Day(x))), () => before.Value = null, Ic.close, compact: true).Tip(L(K + "resetDay")).Left().Margin(top: 6)),
                Live(() => items.Value.Count == 0, none => none ? EmptyView(Ic.search, L(K + "nothing"), Quiet(() => query.Value.Trim()) is { Length: > 0 } q ? L(K + "nothingFor", ("q", q)) : null) : null),
                Lazy.Rows(Lines, x => x.Key, x => x.Item is not { } i ? SectionTitle(x.Head!).Margin(top: 24, bottom: 8)
                    : TrackRow(i.Track, () => PlayAt([.. items.Value.Select(t => t.Track)], PlayFrom.Of(ContextType.Library, "history", L(K + "title")), items.Value.ToList().FindIndex(t => t.Id == i.Id)), menu: () => [.. Menus.Track(i.Track), Item.Line, new(L(K + "hide"), () => Hide(i), Ic.hidden) { Danger = true }]), end: More)).Side() }),
            () => MoreButton(() => [new(L(K + "jump"), Jump, Ic.calendar), new(L(K + "clear"), () => Ask(L(K + "clearTitle"), L(K + "clearText"), new Item(L(K + "clear"), Clear) { Danger = true }), Ic.trash) { Danger = true }], 40, Ink.Text1).ShowIf(() => items.Value.Count > 0), end: More);
    }

    // Вкус

    private static readonly int[] tones = [0x8b7bff, 0xff6f9c, 0xffb057, 0x4fc3b0, 0x5aa7ff, 0xc98bff];
    private static Microsoft.UI.Xaml.Media.Brush Tone(int i) => Ink.Hex((uint)tones[i % tones.Length]);
    public static UIElement Taste() {
        const string K = "pages.taste.", F = "components.taste.FacetCard.";
        var (app, version) = (App.Now.Model, new State<int>());
        var data = Fetch<TasteOverview>(() => "/api/taste", () => version.Value);
        var blocked = Fetch<BlockedList>(() => "/api/library/blocked", () => version.Value);
        async void Run(string method, string path, JsonNode? body, string done, params (string, object?)[] args) { try { await app.Core.Run(method, path, body); version.Value++; app.Show(done, args, "check"); } catch (CoreError) { app.Show(K + "failed", error: true); } }
        UIElement Facets(TasteOverview o) {
            var line = new Grid { ColumnSpacing = 3, Height = 12 };
            foreach (var (f, i) in o.Facets.Select((f, i) => (f, i))) { line.ColumnDefinitions.Add(new() { Width = new(Math.Max(0.004, f.Share), GridUnitType.Star), MinWidth = 4 }); var p = Plate(null, Tone(i), 3).Fade(1 - f.Damped * 0.7); Grid.SetColumn(p, i); line.Children.Add(p); }
            return Column(18, [line.Mute(), .. o.Facets.Select((f, i) => Row(14, Box(Cover(f.Examples.FirstOrDefault()?.Album?.Image, 60), Plate(null, Tone(i), 7, line: Ink.Page).Also(b => b.BorderThickness = new(2.5)).Size(17, 17).Right().Bottom().Margin(right: -5, bottom: -5)),
                Column(3, Txt(f.Label, 15, Weight.Medium, lines: 1), Txt(string.Join(", ", f.Artists.Take(3).Select(a => a.Name)), 13, color: Ink.Text3, lines: 1)).Grow(), Txt($"{Math.Round(f.Share * 100)}%", 15, Weight.Medium, Ink.Text2, digits: true),
                MoreButton(() => [.. f.Examples.Count > 0 ? (Item[])[new(L(F + "listen"), () => app.Player.StartWave(seed: new JsonObject { ["type"] = "track", ["id"] = f.Examples[0].Id }, title: f.Label), Ic.play)] : [],
                    f.DamperId is { } d ? new(L(F + "undo"), () => Run("DELETE", $"/api/taste/dampers/{d}", null, K + "undoDone"), Ic.undo) : new(L(F + "lessBtn"), () => Run("POST", $"/api/taste/facets/{f.Id}/less", null, K + "lessDone", ("label", f.Label)), Ic.minus)])).Fade(f.DamperId == null ? 1 : 0.55))]).Side();
        }
        IEnumerable<UIElement?> Month(ListeningStats s) {
            if (s.Plays == 0) return [Txt(L(K + "noPlays"), 15, color: Ink.Text3).Side()];
            var month = (Format.Date(s.Since) ?? DateTime.Now).AddDays(2).ToString("MMMM", Culture);
            return [Column(4, Head(Culture.TextInfo.ToTitleCase(month)), Txt($"{s.Minutes / 60} {L(K + "h")} {s.Minutes % 60} {L(K + "min")}", 40, Weight.Bold), Txt($"{Format.Count(s.Tracks, "track")} · {Format.Count(s.Artists, "artist")}", 13, color: Ink.Text3)).Side(),
                s.TopArtists.Count == 0 ? null : Shelf(L(K + "topArtists"), s.TopArtists, a => a.Artist.Id, a => ArtistCard(a.Artist)),
                s.TopGenres.Count == 0 ? null : Column(12, [SectionTitle(L(K + "topGenres")), .. s.TopGenres.Select(g => Row(0, Txt(Format.Genre(g.Id) is var n && n == g.Id ? g.Name : n, 16).Grow(), Txt($"{Math.Round(g.Share * 100)}%", 15, color: Ink.Text3, digits: true)))]).Side()];
        }
        return Screen(L(K + "title"), () => Loadable(data, o => Column(34, [o.Facets.Count == 0 ? EmptyView(Ic.wave, L(K + "emptyTitle"), L(K + "emptyText")) : Facets(o), .. Month(o.Stats),
            Column(10, SectionTitle(L(K + "blocked")), Live(() => blocked.Value?.Items ?? [], all => all.Count == 0 ? Txt(L(K + "blockedEmpty"), 15, color: Ink.Text3) : Column(0, all.Select(b => {
                var name = b.Track?.Title ?? b.Artist?.Name ?? "";
                return Row(12, Cover(b.Track?.Album?.Image ?? b.Artist?.Image, 44, round: b.Kind == BlockedKind.Artist), Column(2, Txt(name, 15, Weight.Medium, lines: 1), Txt(b.Track?.ArtistLine ?? L(K + "artist"), 13, color: Ink.Text3, lines: 1)).Grow(), SignButton(Ic.close, $"{L(K + "unblock")}: {name}", () => Run("DELETE", $"/api/library/blocked/{b.Kind.Word()}/{b.Id}", null, K + "unblocked", ("name", name)), 14, 40, Ink.Text3)).Least(height: 60);
            })))).Side(),
            TextButton(L(K + "reset"), () => Ask(L(K + "resetSure"), L(K + "resetDesc"), new Item(L(K + "resetBtn"), () => Run("POST", "/api/taste/reset", new JsonObject { ["confirm"] = true }, K + "resetDone")) { Danger = true }), danger: true).Left().Side()])));
    }

    // Уведомления

    public static UIElement Notifications() {
        var app = App.Now.Model;
        var (items, loaded, error, open) = (new State<Arr<AppNotification>>([]), new State<bool>(), new State<CoreError?>(null), new LiveMap<string, bool>());
        string? next = null; var busy = false;
        async Task Load() { try { var p = await app.Core.Get<NotificationPage>("/api/notifications?limit=30"); next = p.Next; (items.Value, error.Value, app.Unread) = (p.Items, null, (int)p.Unread); } catch (CoreError e) { error.Value = e; } loaded.Value = true; }
        async void More() { if (next is not { } c || busy) return; busy = true; if (await app.Core.Maybe<NotificationPage>($"/api/notifications?limit=30&before={Client.Q(c)}") is { } p && c == next) { items.Value = items.Value.Concat(p.Items).DistinctBy(i => i.Id).ToArr(); next = p.Next; } busy = false; }
        async void Read(string[]? ids) {
            items.Value = items.Value.Select(n => n.ReadAt == null && ids?.Contains(n.Id) != false ? n with { ReadAt = DateTime.UtcNow.ToString("o") } : n).ToArr();
            try { app.Unread = (int)(await app.Core.Api<NotificationsRead>("POST", "/api/notifications/read", new JsonObject { ["ids"] = ids == null ? null : Json.List(ids) })).Unread; } catch (CoreError) { app.Show("notify.readFailed", error: true); await Load(); }
        }
        void Heard(ServerEvent e) { if (e is ServerEvent.NotificationNewCase) _ = Load(); }
        app.Live += Heard; OnGone(() => app.Live -= Heard);
        _ = Load();
        static string Icon(NotificationKind k) => k switch { NotificationKind.Release => Ic.sparkle, NotificationKind.Import => Ic.import, NotificationKind.Rewind => Ic.calendar, NotificationKind.Friends => Ic.friends, NotificationKind.SharedPlaylist => Ic.playlist, NotificationKind.Review => Ic.flag, NotificationKind.Sources => Ic.radio, _ => Ic.bell };
        static FrameworkElement Art(string? url, string icon, double size) => Picture(() => url, Metrics.Radius, icon, size * 0.4, Ink.Fill2).Size(size, size);
        UIElement One(AppNotification n) {
            var row = new Press(() => { if (n.ReadAt == null) Read([n.Id]); if (n.Items.Count > 1) open[n.Id] = !(open.TryGet(n.Id, out var was) && was); else if (n.Link is { } l && l.StartsWith('/')) app.Visit(l); },
                Row(14, Art(n.Image, Icon(n.Kind), 48).Top(), Column(3, Txt(n.Title, 15, Weight.Medium), n.Body == "" ? null : Txt(n.Body, 14, color: Ink.Text2, lines: 2), Txt(Format.Ago(n.CreatedAt), 13, color: Ink.Text3)).Grow(), n.ReadAt == null ? Plate(null, Ink.Accent, 4).Size(8, 8).Top().Margin(top: 6).Named(L("notify.unread", ("n", "1"))) : null)) { Padding = Pads(10, 10), Label = $"{n.Title}. {n.Body}", Margin = new(-10, 0, -10, 0) };
            return Column(0, row, Live(() => open.TryGet(n.Id, out var o) && o, o => !o ? null : Column(0, n.Items.Select(i => new Press(() => { if (i.Link is { } l) app.Visit(l); }, Row(12, Art(i.Image, Ic.note, 40), Column(2, Txt(i.Title, 15, lines: 1), i.Subtitle is { } s ? Txt(s, 13, color: Ink.Text3, lines: 1) : null).Grow())) { Padding = new(10, 5, 10, 5), Margin = new(52, 0, -10, 0), Label = i.Title }))));
        }
        return Screen(() => L("notify.title"), () => Live(() => !loaded.Value ? 0 : error.Value != null && items.Value.Count == 0 ? 1 : items.Value.Count == 0 ? 2 : 3, k => k switch {
            0 => LoadingView(), 1 => FailView(Quiet(() => error.Value!), () => _ = Load()), 2 => EmptyView(Ic.bell, L("notify.empty"), L("notify.emptyText")), _ => Each(() => items.Value, n => n.Id, One, 2) }),
            () => MoreButton(() => [new(L("notify.readAll"), () => Read(null), Ic.check) { Enabled = app.Unread > 0 }, .. app.IsDemo ? [] : (Item[])[new(L("notify.kinds"), () => app.Router.Go(new Route.Page(SettingsPage.Notify)), Ic.sliders)]], 40, Ink.Text1), column: Metrics.Column, end: More);
    }
}
