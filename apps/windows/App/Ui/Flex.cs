using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace DalyWave.Ui;

/// <summary>Ряд или столбец: промежутки только между видимыми, `Grow` делит оставшееся место</summary>
sealed partial class Flex : Panel {
    public static readonly DependencyProperty GrowProperty = DependencyProperty.RegisterAttached("Grow", typeof(double), typeof(Flex), new PropertyMetadata(0.0));
    public static double GrowOf(UIElement e) => (double)e.GetValue(GrowProperty);

    public bool Down { get; init; }
    public double Gap { get; set { field = value; InvalidateMeasure(); } }

    private double Main(Size s) => Down ? s.Height : s.Width;
    private double Cross(Size s) => Down ? s.Width : s.Height;
    private Size Make(double main, double cross) => Down ? new(cross, main) : new(main, cross);
    private List<UIElement> Shown => [.. Children.Where(c => c.Visibility == Visibility.Visible)];

    protected override Size MeasureOverride(Size room) {
        var all = Shown;
        // Спрятанные меряем тем же местом, а не нулём: показавшись, элемент пересчитывается по прежней мерке, и ноль остался бы нулём
        foreach (var c in Children) if (c.Visibility != Visibility.Visible) c.Measure(room);
        double limit = Main(room), side = Cross(room), used = Gap * Math.Max(0, all.Count - 1), tall = 0, shares = 0;
        var stretch = !double.IsInfinity(limit);
        foreach (var c in all) {
            if (stretch && GrowOf(c) is > 0 and var g) { shares += g; continue; }
            c.Measure(Make(Math.Max(0, limit - used), side));
            used += Main(c.DesiredSize);
            tall = Math.Max(tall, Cross(c.DesiredSize));
        }
        if (shares > 0) {
            var left = Math.Max(0, limit - used);
            foreach (var c in all) if (GrowOf(c) is > 0 and var g) {
                c.Measure(Make(left * g / shares, side));
                tall = Math.Max(tall, Cross(c.DesiredSize));
            }
            used = Math.Max(used, limit);
        }
        return Make(Math.Min(used, limit), Math.Min(tall, side));
    }
    protected override Size ArrangeOverride(Size size) {
        var all = Shown;
        double used = Gap * Math.Max(0, all.Count - 1), shares = 0, at = 0;
        foreach (var c in all) if (GrowOf(c) is > 0 and var g) shares += g; else used += Main(c.DesiredSize);
        var left = Math.Max(0, Main(size) - used);
        foreach (var c in all) {
            var n = GrowOf(c) is > 0 and var g ? left * g / shares : Main(c.DesiredSize);
            c.Arrange(Down ? new Rect(0, at, size.Width, n) : new Rect(at, 0, n, size.Height));
            at += n + Gap;
        }
        return size;
    }
}

/// <summary>Слова и кнопки, которые переходят на новую строку</summary>
sealed partial class Wrap : Panel {
    public double Gap { get; init; }
    public double Under { get; init; }
    /// <summary>Строки посередине</summary>
    public bool Middle { get; init; }

    private IEnumerable<(List<UIElement> all, double width, double height)> Lines(double limit) {
        var line = new List<UIElement>(); double w = 0, h = 0;
        foreach (var c in Children) {
            if (c.Visibility != Visibility.Visible) continue;
            var d = c.DesiredSize;
            if (line.Count > 0 && w + Gap + d.Width > limit + 0.5) { yield return (line, w, h); line = []; w = 0; h = 0; }
            w += (line.Count > 0 ? Gap : 0) + d.Width; h = Math.Max(h, d.Height);
            line.Add(c);
        }
        if (line.Count > 0) yield return (line, w, h);
    }
    protected override Size MeasureOverride(Size room) {
        foreach (var c in Children) c.Measure(new(room.Width, double.PositiveInfinity));
        double w = 0, h = 0; var n = 0;
        foreach (var l in Lines(room.Width)) { w = Math.Max(w, l.width); h += l.height + (n++ > 0 ? Under : 0); }
        return new(Math.Min(w, room.Width), h);
    }
    protected override Size ArrangeOverride(Size size) {
        double y = 0;
        foreach (var l in Lines(size.Width)) {
            var x = Middle ? Math.Max(0, (size.Width - l.width) / 2) : 0;
            foreach (var c in l.all) { c.Arrange(new Rect(x, y, Math.Min(c.DesiredSize.Width, size.Width), l.height)); x += c.DesiredSize.Width + Gap; }
            y += l.height + Under;
        }
        return size;
    }
}

/// <summary>
/// Колонка посередине: не шире `Most`, а у́же — только вместе с окном. Просто MaxWidth не годится: содержимое, которому хватило бы меньшего
/// места, WinUI ставит по его собственной ширине, и пустой экран уезжает вправо
/// </summary>
sealed partial class Amid : Panel {
    public double Most { get; set { field = value; InvalidateMeasure(); } } = double.PositiveInfinity;

    protected override Size MeasureOverride(Size room) {
        var (wide, tall) = (Math.Min(room.Width, Most), 0.0);
        foreach (var c in Children) { c.Measure(new(wide, room.Height)); tall = Math.Max(tall, c.DesiredSize.Height); wide = double.IsFinite(wide) ? wide : c.DesiredSize.Width; }
        return new(double.IsFinite(room.Width) ? room.Width : wide, tall);
    }
    protected override Size ArrangeOverride(Size room) {
        var wide = Math.Min(room.Width, Most);
        foreach (var c in Children) c.Arrange(new((room.Width - wide) / 2, 0, wide, room.Height));
        return room;
    }
}
