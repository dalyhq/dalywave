using System.Collections.ObjectModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace DalyWave.Ui;

/// <summary>Длинные списки: строится только то, что видно. Ушедшее с экрана уходит вместе со своими загрузками</summary>
static class Lazy {
    private sealed partial class Maker(Owner? outer, Func<object, UIElement> make, Action<object>? seen) : IElementFactory {
        private readonly Dictionary<UIElement, Owner> owners = [];
        // Список не отпускает своих детей: пустые рамки ждут следующего содержимого, а не копятся
        private readonly Stack<Border> spare = new();
        public UIElement GetElement(ElementFactoryGetArgs a) {
            var o = new Owner(outer);
            var place = spare.TryPop(out var was) ? was : new Border();
            // Строку просит раскладка WinUI: ошибка отсюда закрыла бы приложение. Не построилась — остаётся пустой
            try { place.Child = o.Do(() => make(a.Data)); } catch (Exception e) { App.Log(e); }
            owners[place] = o;
            seen?.Invoke(a.Data);
            return place;
        }
        public void RecycleElement(ElementFactoryRecycleArgs a) {
            if (!owners.Remove(a.Element, out var o)) return;
            o.Dispose();
            var place = (Border)a.Element;
            place.Child = null;
            spare.Push(place);
        }
    }
    /// <summary>`end` — видно почти конец: пора просить продолжение</summary>
    private static ItemsRepeater Repeat<T, K>(Layout layout, Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, Action? end) where T : notnull where K : notnull {
        var shown = new ObservableCollection<object>();
        var outer = Owner.Now;
        var r = new ItemsRepeater {
            Layout = layout, ItemsSource = shown, HorizontalAlignment = HorizontalAlignment.Stretch, VerticalAlignment = VerticalAlignment.Top,
            ItemTemplate = new Maker(outer, x => make((T)x), end == null ? null : x => { if (shown.IndexOf(x) >= shown.Count - 12) App.Later(() => outer?.Do(end)); }),
        };
        Effect(() => {
            var next = items().DistinctBy(key).ToList();
            // Начало прежнее — трогаем только хвост: прокрутка и картинки остаются на месте
            var same = 0;
            while (same < next.Count && same < shown.Count && EqualityComparer<T>.Default.Equals((T)shown[same], next[same])) same++;
            while (shown.Count > same) shown.RemoveAt(shown.Count - 1);
            foreach (var x in next.Skip(same)) shown.Add(x);
        });
        return r;
    }

    /// <summary>Сетка во всю ширину: колонок столько, сколько не уже `least`, и все одинаковые. `make` получает ширину ячейки. `extra` — высота под картинкой</summary>
    public static ItemsRepeater Grid<T, K>(Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, double least, double aspect, double extra, double gap = Metrics.Gap, double under = 22, Action? end = null) where T : notnull where K : notnull {
        var layout = new UniformGridLayout { MinItemWidth = least, MinItemHeight = least / aspect + extra, MinColumnSpacing = gap, MinRowSpacing = under, ItemsStretch = UniformGridLayoutItemsStretch.None };
        var r = Repeat(layout, items, key, make, end);
        // Высоту ячейки раскладка сама из новой ширины не выведет
        r.SizeChanged += (_, e) => {
            var n = Math.Max(1, Math.Floor((e.NewSize.Width + gap) / (least + gap)));
            var w = Math.Floor((e.NewSize.Width - gap * (n - 1)) / n);
            if (w > 0 && Math.Abs(layout.MinItemWidth - w) > 0.5) { layout.MinItemWidth = w; layout.MinItemHeight = Math.Ceiling(w / aspect + extra); }
        };
        return r;
    }
    /// <summary>Строки друг под другом</summary>
    public static ItemsRepeater Rows<T, K>(Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, double gap = 0, Action? end = null) where T : notnull where K : notnull =>
        Repeat(new StackLayout { Spacing = gap }, items, key, make, end);

    /// <summary>
    /// Ряд карточек со стрелками по краям. Колесо мыши листает страницу, а не ряд; Shift и горизонтальное движение по тачпаду — ряд.
    /// `height` — высота картинки: по её середине стоят стрелки.
    /// </summary>
    public static Grid Strip<T, K>(Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, double height, double gap = Metrics.Gap, Func<double>? pad = null, Action? end = null) where T : notnull where K : notnull {
        var space = Here<Space>();
        var side = pad ?? (() => space.Pad);
        var r = Repeat(new StackLayout { Orientation = Orientation.Horizontal, Spacing = gap }, items, key, make, end).Bind(x => x.Margin = new(side(), 4, side(), 4));
        r.TabFocusNavigation = KeyboardNavigationMode.Once; r.XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled;
        var view = new ScrollView { Content = r, ContentOrientation = ScrollingContentOrientation.Horizontal, HorizontalScrollBarVisibility = ScrollingScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollingScrollBarVisibility.Hidden, VerticalScrollMode = ScrollingScrollMode.Disabled, IgnoredInputKinds = ScrollingInputKinds.MouseWheel, IsTabStop = false };
        view.PointerWheelChanged += (_, e) => {
            var p = e.GetCurrentPoint(view).Properties;
            if (!p.IsHorizontalMouseWheel && !e.KeyModifiers.HasFlag(Windows.System.VirtualKeyModifiers.Shift)) return;
            e.Handled = true;
            view.ScrollBy(p.IsHorizontalMouseWheel ? p.MouseWheelDelta : -p.MouseWheelDelta, 0, new ScrollingScrollOptions(ScrollingAnimationMode.Disabled));
        };
        // Клавиатура и чтение с экрана ходят по самим карточкам, стрелки — для мыши
        Press Arrow(string icon, string label, int way) {
            var b = new Press(() => view.ScrollBy(way * Math.Max(200, view.ViewportWidth - side() * 2), 0), Sign(icon, 20).Center().Mid()) { Label = label, Fill = Ink.Pop, Radius = 20, Width = 40, Height = 40, IsTabStop = false, VerticalAlignment = VerticalAlignment.Top };
            b.Margin = new(8, 4 + height / 2 - 20, 8, 0);
            return (way < 0 ? b.Left() : b.Right()).FadeIn(140).FadeOut(120).Mute();
        }
        var (left, right) = (Arrow(Ic.left, L("common.scrollLeft"), -1), Arrow(Ic.right, L("common.scrollRight"), 1));
        var over = new State<bool>(); var at = new State<(bool left, bool right)>();
        void Edges() => at.Value = (view.HorizontalOffset > 8, view.HorizontalOffset < view.ScrollableWidth - 8);
        view.ViewChanged += (_, _) => Edges(); view.ExtentChanged += (_, _) => Edges(); view.SizeChanged += (_, _) => Edges();
        var g = Kit.Box(view, left.ShowIf(() => over.Value && at.Value.left), right.ShowIf(() => over.Value && at.Value.right));
        g.PointerEntered += (_, e) => over.Value = e.Pointer.PointerDeviceType != Microsoft.UI.Input.PointerDeviceType.Touch;
        g.PointerExited += (_, _) => over.Value = false;
        return g;
    }
}
