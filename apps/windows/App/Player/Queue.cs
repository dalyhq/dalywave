using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Очередь: сперва добавленное вручную, потом то, что выбрала волна или плейлист. Своё переставляют мышью</summary>
static class QueueView {
    public static FrameworkElement Make(AppModel app) {
        var p = app.Player;
        var saving = new State<bool>();
        void Out(Entry e) { if (e.Suggested) p.Drop(e); else p.Remove(e); }
        // Подобранное — в плейлист, который играет, если он свой; иначе — спросить, куда
        void Add(Entry e) {
            if (p.Context is not { Type: ContextType.Playlist } c || app.Library.Editable.FirstOrDefault(x => x.Id == c.Id) is not { } own) { app.Router.Sheet = new Sheet.AddToPlaylist([e.Track]); return; }
            app.Put([e.Track.Id], own, e.Track.Title); p.Keep(e);
        }
        // Волна не сохраняется сама — то, что в очереди сейчас, можно забрать в плейлист
        async void Save() {
            var ids = p.Queue.Manual.Concat(p.Queue.Upcoming).Prepend(p.Current).OfType<Entry>().Select(e => e.Track.Id).Distinct();
            var title = $"{L("wave.title")} — {Format.Day(DateTime.Now)}";
            saving.Value = true;
            try { await app.Core.Run("POST", "/api/playlists", new JsonObject { ["title"] = title, ["trackIds"] = Json.List(ids) }); await app.Library.Load(); app.Show("queue.saved", [("title", title)], "check"); } catch (CoreError) { app.Show("queue.saveFailed", error: true); }
            saving.Value = false;
        }
        FrameworkElement Line(Entry e) {
            var x = e.Track;
            string Sub() => e.Suggested ? $"{L("player.suggested")} · {x.ArtistLine}" : app.Jam.AddedBy(x.Id) is { } who ? $"{x.ArtistLine} · {L("jam.addedBy", ("name", who))}" : FullPlayer.Why(e.Reason) is { } why ? $"{x.ArtistLine} · {why}" : x.ArtistLine;
            var over = new State<bool>();
            var time = Txt(Format.Clock(x.DurationMs), 13, color: Ink.Text3, lines: 1, digits: true).Bind(t => t.Opacity = over.Value ? 0 : 1);
            var press = new Press(() => p.Jump(e), Row(12, Cover(x.Album?.Image, 44, 5), Column(2, Txt(x.FullTitle, 15, Weight.Medium, lines: 1), Txt(Sub, 13, color: Ink.Text3, lines: 1)).Grow(),
                time).Mid()) { MinHeight = 60, Padding = new(10, 0, 10, 0), Label = $"{x.FullTitle}, {x.ArtistLine}" };
            press.More = (el, at) => Menu(el, [.. Menus.Track(x), Item.Line, new(L("track.removeFromQueue"), () => Out(e), Ic.minus) { Danger = true }], at);
            // Кнопки — под курсором и с клавиатуры: сама очередь остаётся списком песен
            var tools = Row(0, e.Suggested ? SignButton(Ic.plus, L("player.suggestAdd"), () => Add(e), 16, 32, Ink.Text2) : null, SignButton(Ic.close, $"{L("track.removeFromQueue")}: {x.Title}", () => Out(e), 13, 32, Ink.Text3)).Right().Mid().Margin(right: 6).Bind(t => t.Opacity = over.Value ? 1 : 0);
            var g = Box(press, tools);
            g.PointerEntered += (_, _) => over.Value = true; g.PointerExited += (_, _) => over.Value = false;
            tools.GotFocus += (_, _) => over.Value = true; tools.LostFocus += (_, _) => over.Value = false;
            g.Margin = new(-10, 0, -10, 0);
            return g;
        }
        TextBlock Title(string s) => Txt(s, 13, Weight.Medium, Ink.Text3, 1);
        var manual = Column(4, Row(8, Title(L("queue.manual")).Grow(), TextButton(L("queue.clear"), p.ClearManual, quiet: true)), Each(() => p.Queue.Manual, e => e.Uid, e => Line(e).Carried(e.Track, () => Quiet(() => p.Queue.Manual).ToList().FindIndex(k => k.Uid == e.Uid), p.Move))).ShowIf(() => p.Queue.Manual.Count > 0);
        var next = Column(4, Row(8, Txt(() => L(p.Wave.Active ? "queue.fromWave" : "queue.fromContext"), 13, Weight.Medium, Ink.Text3, 1).Grow(), TextButton(L("queue.saveAsPlaylist"), Save, quiet: true).ShowIf(() => p.Wave.Active).Bind(b => b.IsEnabled = !saving.Value)).Least(height: 32),
            Each(() => p.Queue.Upcoming, e => e.Uid, Line), Txt(() => L("queue.andMore", ("n", $"{p.Queue.UpcomingTotal - p.Queue.Upcoming.Count}")), 13, color: Ink.Text3).ShowIf(() => p.Queue.UpcomingTotal > p.Queue.Upcoming.Count)).ShowIf(() => p.Queue.Upcoming.Count > 0);
        return Live(() => p.Queue.Manual.Count + p.Queue.Upcoming.Count == 0, none => none ? EmptyView(Ic.queue, L("queue.empty"), L("queue.emptyHint"), Quiet(() => p.Wave.Active) ? null : Soft(L("wave.title"), () => p.StartWave(), compact: true))
            : Scroll(Column(18, manual, next).Margin(10, 12, 24, 24)).Margin(left: -10));
    }
}
