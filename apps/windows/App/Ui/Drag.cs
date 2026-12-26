using Microsoft.UI.Xaml;
using Windows.ApplicationModel.DataTransfer;

namespace DalyWave.Ui;

/// <summary>Что несут мышью: треки — на плейлист, плейлист или папку — на другое место</summary>
sealed record Drag(string Title, IReadOnlyList<string> Tracks, AlbumSummary? Album = null, PlaylistSummary? List = null, PlaylistFolder? Folder = null, int At = -1) {
    /// <summary>Несут прямо сейчас: до другой программы это не доезжает, а своим экранам пакет Windows не нужен</summary>
    public static Drag? Now { get; set; }
    public static Drag Of(IReadOnlyList<Track> all, int at = -1) => new(all.Count == 1 ? all[0].FullTitle : Format.Count(all.Count, "track"), [.. all.Select(x => x.Id)], At: at);
    public static Drag Of(AlbumSummary a) => new(a.Title, [], a);
    public static Drag Of(PlaylistSummary p) => new(p.Name, [], List: p);
    public static Drag Of(PlaylistFolder f) => new(f.Title, [], Folder: f);
}

static partial class Kit {
    public static T Dragged<T>(this T e, Func<Drag> what) where T : FrameworkElement {
        e.CanDrag = true;
        e.DragStarting += (_, a) => { var d = what(); Drag.Now = d; a.Data.SetText(d.Title); a.Data.RequestedOperation = DataPackageOperation.Copy | DataPackageOperation.Move; a.AllowedOperations = DataPackageOperation.Copy | DataPackageOperation.Move; };
        e.DropCompleted += (_, _) => Drag.Now = null;
        return e;
    }
    /// <summary>`fits` — можно ли бросить это сюда и как это назвать под курсором; `over` — подсветка: null — ушли, true — в верхнюю половину</summary>
    public static T Drops<T>(this T e, Func<Drag, string?> fits, Action<Drag, bool> drop, Action<bool?>? over = null) where T : FrameworkElement {
        var owner = Owner.Now;
        e.AllowDrop = true;
        e.DragOver += (_, a) => {
            if (Drag.Now is not { } d || fits(d) is not { } word) return;
            a.AcceptedOperation = DataPackageOperation.Copy; a.Handled = true;
            if (a.DragUIOverride is { } ui) { ui.Caption = word; ui.IsGlyphVisible = false; }
            over?.Invoke(a.GetPosition(e).Y < e.ActualHeight / 2);
        };
        e.DragLeave += (_, _) => over?.Invoke(null);
        e.Drop += (_, a) => { over?.Invoke(null); if (Drag.Now is not { } d || fits(d) == null) return; a.Handled = true; Drag.Now = null; var top = a.GetPosition(e).Y < e.ActualHeight / 2; owner?.Do(() => drop(d, top)); };
        return e;
    }
    /// <summary>Строку списка переставляют мышью: черта показывает, куда она встанет. `move` — с какого места на какое</summary>
    public static Microsoft.UI.Xaml.Controls.Grid Carried(this FrameworkElement e, Track x, Func<int> at, Action<int, int> move) {
        var line = Plate(null, Ink.Accent, 1).Size(height: 2).Also(l => { l.Visibility = Visibility.Collapsed; l.IsHitTestVisible = false; });
        var g = Box(e, line);
        g.Background = Ink.Clear;
        return g.Dragged(() => Drag.Of([x], at())).Drops(d => d.At >= 0 && d.At != at() ? L("pl.reorder") : null, (d, top) => { var to = at() + (top ? 0 : 1); move(d.At, to > d.At ? to - 1 : to); }, top => { line.Visibility = top == null ? Visibility.Collapsed : Visibility.Visible; line.VerticalAlignment = top == true ? VerticalAlignment.Top : VerticalAlignment.Bottom; });
    }
}
