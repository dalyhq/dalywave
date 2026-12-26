using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Боковая навигация Windows 11: разделы, плейлисты с папками и человек внизу. Узкая — одни значки</summary>
static class Sidebar {
    public static FrameworkElement Make(AppModel app, Func<bool> wide) {
        var (r, lib) = (app.Router, app.Library);
        var full = Memo(wide);
        void Go(Tab t) { if (r.Tab == t) r.Home(); else r.Tab = t; }

        // Строка: выбранная — тихая заливка и полоска цветом настроения, как в навигации Windows 11
        FrameworkElement Line(Tab tab, UIElement start, string name, double height, UIElement? end = null, double inset = 0, Action<bool>? lit = null) {
            var words = Txt(name, 14, lines: 1);
            var mark = Plate(null, Ink.Accent, 1.5).Size(3, 16).Left().Mid();
            var row = new Press(() => Go(tab), Row(12, start, words.Grow(), end).Mid()) { Height = height, Label = name };
            return Box(row, mark.Also(m => m.IsHitTestVisible = false)).Bind(_ => {
                var (on, w) = (r.Tab == tab, full.Value);
                row.Fill = on ? Ink.Fill2 : null; row.Padding = w ? new(12 + inset, 0, 10, 0) : new((44 - (start is FrameworkElement f ? f.Width : 20)) / 2, 0, 0, 0);
                words.Foreground = on ? Ink.Text1 : Ink.Text2; words.Visibility = w ? Visibility.Visible : Visibility.Collapsed;
                if (end != null) end.Opacity = w ? 1 : 0;
                mark.Visibility = on ? Visibility.Visible : Visibility.Collapsed;
                if (w) ToolTipService.SetToolTip(row, null); else row.Tip(name);
                AutomationProperties.SetItemStatus(row, on ? "✓" : "");
                lit?.Invoke(on);
            });
        }
        FrameworkElement Part(Tab tab, string name, string icon, string on, Func<int>? badge = null) {
            var sign = Sign(icon, 20);
            var count = badge == null ? null : Txt(() => $"{badge()}", 13, Weight.Medium, Ink.Accent, 1).ShowIf(() => badge() > 0 && full.Value);
            return Line(tab, sign, name, 36, count, lit: x => { sign.Icon = x ? on : icon; sign.Color = x ? Ink.Text1 : Ink.Text2; });
        }
        FrameworkElement List(PlaylistSummary p, bool inside = false) {
            var place = Plate(null, Ink.Accent, 1).Size(height: 2).Top().Also(x => { x.Visibility = Visibility.Collapsed; x.IsHitTestVisible = false; });
            var row = Line(Tab.Of(p.Id), PlaylistCover(p, 28, 5), p.Name, 40, p.Pinned ? Sign(Ic.pinFill, 12, Ink.Text4) : null, inside ? 18 : 0);
            row.Context(() => Menus.Playlist(p)).Dragged(() => Drag.Of(p));
            var back = Plate(null, Ink.Fill3, 5).Also(x => { x.Visibility = Visibility.Collapsed; x.IsHitTestVisible = false; });
            var mine = p.Kind == PlaylistKind.User && p.Access != PlaylistAccess.Viewer;
            return Box(back, row, place).Drops(d => d.List != null || d.Folder != null ? lib.Sort == PlaylistSort.Custom && d.List?.Id != p.Id && (d.Folder == null || !inside) ? L("plSort.custom") : null : mine ? L("pl.added", ("title", d.Title), ("playlist", p.Name)) : null,
                (d, _) => { if (d.List is { } l) Move(l.Id, p.FolderId, p.Id); else if (d.Folder is { } f) Move(f.Id, null, p.Id); else Put(d, p); },
                over => { var moving = Drag.Now is { List: not null } or { Folder: not null }; back.Visibility = over != null && !moving ? Visibility.Visible : Visibility.Collapsed; place.Visibility = over != null && moving ? Visibility.Visible : Visibility.Collapsed; });
        }
        async void Move(string id, string? folder, string? before = null) { try { await lib.Move(id, folder, before); } catch (CoreError) { app.Show("folder.failed", error: true); } }
        async void Put(Drag d, PlaylistSummary into) {
            if (d.Tracks.Count > 0) { app.Put(d.Tracks, into, d.Tracks.Count == 1 ? d.Title : null); return; }
            if (d.Album is { } a && await app.Core.Maybe<AlbumDetail>($"/api/albums/{a.Id}") is { } full) app.Put([.. full.Tracks.Select(x => x.Id)], into);
        }
        FrameworkElement Folder(PlaylistFolder f) {
            var (sign, arrow, words) = (Sign(Ic.folder, 18, Ink.Text2), Sign(Ic.right, 12, Ink.Text4), Txt(f.Title, 14, color: Ink.Text2, lines: 1));
            var head = new Press(() => { if (!Quiet(() => full.Value)) r.Go(new Route.Folder(f.Id)); else lib.Fold(f, !Quiet(() => lib.Folded(f))); }, Row(12, Box(sign.Center().Mid()).Size(28, 28), words.Grow(), arrow).Mid()) { Height = 40, Label = f.Title };
            head.Bind(p => { var (w, shut) = (full.Value, lib.Folded(f)); p.Padding = w ? new(12, 0, 10, 0) : new(8, 0, 0, 0); words.Visibility = arrow.Visibility = w ? Visibility.Visible : Visibility.Collapsed; arrow.Icon = shut ? Ic.right : Ic.down; AutomationProperties.SetHelpText(p, L(shut ? "folder.expand" : "folder.collapse")); if (w) ToolTipService.SetToolTip(p, null); else p.Tip(f.Title); });
            head.More = (e, at) => Menu(e, Menus.Folder(f), at);
            var back = Plate(null, Ink.Fill3, 5).Also(x => { x.Visibility = Visibility.Collapsed; x.IsHitTestVisible = false; });
            var top = Box(back, head).Dragged(() => Drag.Of(f)).Drops(d => d.List is { } l && l.FolderId != f.Id && l.Kind == PlaylistKind.User ? L("folder.moveTo") : null, (d, _) => Move(d.List!.Id, f.Id), over => back.Visibility = over != null ? Visibility.Visible : Visibility.Collapsed);
            return Column(0, top, Live(() => lib.Folded(f) || !full.Value ? null : Each(() => lib.Inside(f.Id), p => p.Id, p => List(p, true))));
        }

        var head = Row(4, Txt(L("pages.library.filter.playlists"), 12, Weight.Medium, Ink.Text3, 1).Grow(), MoreButton(() => [.. Menus.Create, Item.Line, .. Menus.Sorting], 28, Ink.Text3, Ic.plus, L("pages.library.create")));
        var liked = Line(Tab.Of("liked"), LikedCover(28, 5), L("nav.liked"), 40);
        var lists = Column(0, liked, Each(() => lib.Tree, n => n.Id, n => n is Library.Node.List l ? List(l.It) : Folder(((Library.Node.Folder)n).It)));
        // Бросили мимо папок — плейлист из неё выходит
        var room = new Border { Background = Ink.Clear, Child = lists, Padding = new(0, 0, 0, 24) }.Drops(d => d.List is { FolderId: not null } ? L("folder.moveOut") : null, (d, _) => Move(d.List!.Id, null));
        var me = new Press(() => r.Go(new Route.Settings()), null) { Height = 48, Label = L("nav.settings") };
        me.Bind(p => {
            var (u, w) = (app.User, full.Value);
            var face = Avatar(u?.Name ?? "", u?.AvatarUrl, 28);
            p.Content = Row(12, Box(face, app.Unread > 0 ? Plate(null, Ink.Accent, 4).Size(8, 8).Right().Top().Margin(right: -1, top: -1) : null).Size(28, 28), w ? Txt(u?.Name ?? "", 14, color: Ink.Text2, lines: 1).Grow() : null).Mid();
            p.Padding = w ? new(12, 0, 12, 0) : new(8, 0, 0, 0); p.Label = u?.Name is { } n ? $"{n}, {L("nav.settings")}" : L("nav.settings"); p.Tip(L("nav.settings"));
        });
        var body = Column(0, Part(Tab.Home, L("nav.home"), Ic.home, Ic.homeFill), Part(Tab.Library, L("nav.library"), Ic.library, Ic.libraryFill), Part(Tab.Friends, L("friends.title"), Ic.friends, Ic.friendsFill, () => app.Friends.List.Incoming.Count),
            Live(() => full.Value ? head.Margin(12, 16, 0, 4) : Hair().Also(h => ((FrameworkElement)h).Margin = new(6, 12, 6, 8))),
            Scroll(room).Also(s => s.VerticalScrollBarVisibility = ScrollBarVisibility.Auto).Grow(), me.Margin(top: 4));
        return new Border { Child = body, Padding = new(12, 4, 12, 6) }.Bind(b => b.Width = full.Value ? Metrics.Side : Metrics.SideThin).Named(L("nav.main"));
    }
}
