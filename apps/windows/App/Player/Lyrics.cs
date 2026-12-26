using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;

namespace DalyWave;

/// <summary>Текст песни сценой: текущая строка яркая, слова загораются по очереди, нажатие перематывает</summary>
static class LyricsView {
    /// <summary>`size` — крупнее для сцены вечеринки: читают с дивана</summary>
    public static FrameworkElement Make(AppModel app, double size = 30) {
        var p = app.Player;
        var data = Fetch<TrackLyrics>(() => p.Track is { } x ? $"/api/tracks/{x.Id}/lyrics" : null);
        FrameworkElement None() => EmptyView(Ic.lyrics, L("components.music.LyricsView.none"));
        return Box(Live(() => (data.Value, failed: data.Value == null && data.Error != null), k => {
            if (k.failed) return EmptyView(Ic.warning, L("components.music.LyricsView.failed"), action: Soft(L("common.retry"), () => _ = data.Again(), compact: true));
            if (k.Value is not { } l) return LoadingView();
            var items = l.Kind == LyricsKind.Synced ? LyricItem.Build(l.Lines, Quiet(() => p.Duration)) : [];
            if (items.Count > 0) return Synced(app, items, size);
            return l.Kind == LyricsKind.Instrumental ? EmptyView(Ic.wave, L("components.music.LyricsView.instrumental")) : l.Plain is { Length: > 0 } text ? Plain(text, size * 0.7) : None();
        }, fade: true)).Named(L("components.music.LyricsView.region"));
    }

    private sealed class Row {
        public required FrameworkElement View;
        public required LyricItem Item;
        public required Action<double> Tick;
        public double Bright;
    }
    private static Grid Synced(AppModel app, List<LyricItem> items, double size) {
        var p = app.Player;
        var current = new State<int?>(null);
        // Человек листает сам: лента стоит до этого момента
        var free = new State<bool>();
        var hands = DateTime.MinValue;
        var stack = new StackPanel { Spacing = size * 0.8, Padding = new(0, 40, 24, 200) };
        var all = items.Select(i => Line(app, i, size, () => { hands = DateTime.MinValue; free.Value = false; p.Seek(i.Start); })).ToList();
        foreach (var x in all) stack.Children.Add(x.View);
        var scroll = Scroll(stack);
        scroll.VerticalScrollBarVisibility = ScrollBarVisibility.Hidden;
        void Mine() { hands = DateTime.Now.AddSeconds(LyricItem.Resume); free.Value = true; }
        scroll.AddHandler(UIElement.PointerWheelChangedEvent, new Microsoft.UI.Xaml.Input.PointerEventHandler((_, _) => Mine()), true);
        scroll.DirectManipulationStarted += (_, _) => Mine();
        void Follow(bool smooth) {
            if (current.Value is not { } i || i >= all.Count) return;
            var e = all[i].View;
            if (e.ActualHeight == 0) return;
            var y = e.TransformToVisual(stack).TransformPoint(default).Y - scroll.ViewportHeight * 0.32 + e.ActualHeight / 2;
            scroll.ChangeView(null, Math.Max(0, y), null, !smooth || Calm);
        }
        // Яркость строк: у краёв они тают
        void Paint() {
            foreach (var (x, i) in all.Select((x, i) => (x, i))) {
                double y; try { y = x.View.TransformToVisual(scroll).TransformPoint(new(0, x.View.ActualHeight / 2)).Y; } catch (Exception) { return; }
                var far = current.Value is { } c && !free.Value ? Math.Max(0, Math.Abs(i - c) - 1) : 0;
                x.View.Opacity = Math.Clamp(Math.Min((y + 10) / 60, (scroll.ViewportHeight - y) / 90), 0, 1) * (1 - Math.Min(0.45, far * 0.09));
            }
        }
        scroll.ViewChanged += (_, _) => Paint();
        var first = true;
        scroll.SizeChanged += (_, _) => App.Later(() => { Follow(false); Paint(); });
        Launch(() => App.Now.Window.Front && p.Position.Moving, async (moving, stop) => {
            while (true) {
                var ms = Quiet(() => p.PositionMs);
                var next = LyricItem.Current(items, ms);
                var back = free.Value && hands <= DateTime.Now;
                if (back) free.Value = false;
                if (next != current.Value || back || first) { first = false; current.Value = next; foreach (var (x, i) in all.Select((x, i) => (x, i))) x.Bright = i == next ? 1 : 0; foreach (var x in all) x.Tick(ms); if (!free.Value) Follow(true); Paint(); }
                else if (next is { } n) all[n].Tick(ms);
                // На паузе хватает одного раза — но перемотка должна быть видна
                await Task.Delay(moving ? 40 : 300, stop);
            }
        });
        return Box(scroll, Soft(L("components.music.LyricsView.back"), () => { hands = DateTime.MinValue; free.Value = false; Follow(true); Paint(); }, compact: true).Center().Bottom().Margin(bottom: 10).ShowIf(() => free.Value && current.Value != null));
    }
    private static SolidColorBrush Light(double a) => new(Ink.White(a));
    private static Row Line(AppModel app, LyricItem item, double size, Action seek) {
        if (item.Kind == LyricItem.Kinds.End) return new() { View = new Grid { Height = 1 }, Item = item, Tick = _ => { } };
        Row row = null!;
        if (item.Kind == LyricItem.Kinds.Pause) {
            // Проигрыш: три точки наполняются до следующей строки
            var dots = Enumerable.Range(0, 3).Select(_ => Plate(null, Light(0.25), 5.5).Size(11, 11)).ToArray();
            row = new() { Item = item, View = Ui.Kit.Row(9, dots).Size(height: 26).Named(L("components.music.LyricsView.break")), Tick = ms => {
                var part = row.Bright > 0 ? Math.Clamp((ms - item.Start) / Math.Max(1, item.End - item.Start), 0, 1) : 0;
                for (var i = 0; i < 3; i++) dots[i].Background = Light(row.Bright > 0 ? 0.25 + 0.75 * Math.Clamp(part * 3 - i, 0, 1) : 0.12);
            } };
            return row;
        }
        var text = Txt("", size, Weight.Bold, line: 1.2);
        var words = item.Words.Select(w => (w, ink: Light(0.34))).ToArray();
        var whole = Light(0.34);
        if (words.Length == 0) text.Inlines.Add(new Run { Text = item.Main, Foreground = whole });
        else foreach (var ((w, ink), i) in words.Select((x, i) => (x, i))) text.Inlines.Add(new Run { Text = (i == 0 ? "" : " ") + w.Text, Foreground = ink });
        var under = item.Backing.Length == 0 ? null : Txt(item.Backing, size * 0.68, Weight.Semi);
        if (under != null) under.Foreground = Light(0.24);
        var press = new Press(seek, Column(6, text, under)) { Lit = Lit.None, Label = item.Main, IsTabStop = false, HorizontalContentAlignment = HorizontalAlignment.Stretch };
        row = new() { Item = item, View = press, Tick = ms => {
            var on = row.Bright > 0;
            if (words.Length == 0) whole.Color = Ink.White(on ? 1 : 0.34);
            else foreach (var (w, ink) in words) ink.Color = Ink.White(on ? 0.38 + 0.62 * w.Progress(ms) : 0.34);
            if (under?.Foreground is SolidColorBrush b) b.Color = Ink.White(on ? 0.7 : 0.24);
        } };
        // Правой кнопкой — забрать строку с собой
        press.More = (e, at) => Menu(e, [new(L("components.music.LyricsView.copyLine"), () => { var d = new Windows.ApplicationModel.DataTransfer.DataPackage(); d.SetText(item.Main); Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(d); app.Show("share.textCopied", icon: "check"); }, Ic.copy)], at);
        return row;
    }
    /// <summary>Текст без времени: строфами, повторный припев — одним словом</summary>
    private static ScrollViewer Plain(string text, double size) => Scroll(Column(26, LyricStanza.Build(text).Select(s => s.Repeated ? Txt(L("components.music.LyricsView.chorus"), 15, Weight.Medium, Ink.Text3)
        : Txt(string.Join("\n", s.Lines), size, Weight.Semi, Ink.Of(Ink.White(0.88)), line: 1.5).Also(t => t.IsTextSelectionEnabled = true))).Margin(0, 20, 24, 40));
}
