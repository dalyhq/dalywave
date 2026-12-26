using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Windows.UI.Text;

namespace DalyWave.Ui;

/// <summary>
/// Из чего складываются экраны: `using static DalyWave.Ui.Kit`.
/// Элемент создаётся один раз. То, что меняется, — либо `Live(() => …)` (часть строится заново), либо `.Bind(e => …)` (меняется одно свойство).
/// </summary>
static partial class Kit {
    // Меняющееся

    /// <summary>Часть экрана, которая строится заново, когда изменится прочитанное внутри. null — места не занимает</summary>
    public static Grid Live(Func<UIElement?> build, bool fade = false) {
        var g = new Grid();
        Effect(() => {
            var e = build();
            g.Children.Clear();
            if (e != null) { g.Children.Add(e); if (fade) e.FadeIn(); }
            g.Visibility = e == null ? Visibility.Collapsed : Visibility.Visible;
        });
        return g;
    }
    /// <summary>То же, но строится заново, только когда сменился ключ: внутри можно держать поле ввода и прокрутку</summary>
    public static Grid Live<K>(Func<K> key, Func<K, UIElement?> build, bool fade = false) {
        var g = new Grid();
        Effect(key, k => {
            var e = build(k);
            g.Children.Clear();
            if (e != null) { g.Children.Add(e); if (fade) e.FadeIn(); }
            g.Visibility = e == null ? Visibility.Collapsed : Visibility.Visible;
        });
        return g;
    }
    /// <summary>Строки, которые живут, пока их ключ в списке: новые добавляются, ушедшие уходят, остальные не трогаются</summary>
    public static Flex Each<T, K>(Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, double gap = 0, bool down = true) where K : notnull {
        var box = new Flex { Down = down, Gap = gap };
        var known = new Dictionary<K, (Owner owner, T item, UIElement view)>();
        var outer = Owner.Now;
        Effect(() => {
            var list = items().DistinctBy(key).ToList();
            var keys = list.Select(key).ToHashSet();
            foreach (var k in known.Keys.Where(k => !keys.Contains(k)).ToList()) { known[k].owner.Dispose(); box.Children.Remove(known[k].view); known.Remove(k); }
            for (var i = 0; i < list.Count; i++) {
                var (x, k) = (list[i], key(list[i]));
                // Та же строка с другим содержимым строится заново
                if (known.TryGetValue(k, out var was) && !EqualityComparer<T>.Default.Equals(was.item, x)) { was.owner.Dispose(); box.Children.Remove(was.view); known.Remove(k); }
                if (!known.TryGetValue(k, out var now)) { var o = new Owner(outer); known[k] = now = (o, x, o.Do(() => make(x))); }
                var at = box.Children.IndexOf(now.view);
                if (at == i) continue;
                if (at >= 0) box.Children.RemoveAt(at);
                box.Children.Insert(i, now.view);
            }
        });
        return box;
    }

    // Раскладка

    /// <summary>Ряд: по высоте — посередине, если у элемента не сказано другое</summary>
    public static Flex Row(double gap, params IEnumerable<UIElement?> all) {
        var f = new Flex { Gap = gap };
        foreach (var e in all) if (e != null) { if (e is FrameworkElement { VerticalAlignment: VerticalAlignment.Stretch } x) x.VerticalAlignment = VerticalAlignment.Center; f.Children.Add(e); }
        return f;
    }
    public static Flex Column(double gap, params IEnumerable<UIElement?> all) {
        var f = new Flex { Gap = gap, Down = true };
        foreach (var e in all) if (e != null) f.Children.Add(e);
        return f;
    }
    /// <summary>Друг поверх друга</summary>
    public static Grid Box(params IEnumerable<UIElement?> all) {
        var g = new Grid();
        foreach (var e in all) if (e != null) g.Children.Add(e);
        return g;
    }
    public static Wrap Wrapped(double gap, double under, params IEnumerable<UIElement?> all) {
        var w = new Wrap { Gap = gap, Under = under };
        foreach (var e in all) if (e != null) w.Children.Add(e);
        return w;
    }
    /// <summary>Пустое место, которое забирает всё свободное</summary>
    public static UIElement Spring() => new Grid().Grow();
    public static UIElement Room(double size) => new Grid { Width = size, Height = size };
    /// <summary>Подложка с заливкой, скруглением и полями</summary>
    public static Border Plate(UIElement? child, Brush? fill = null, double radius = 0, Thickness pad = default, Brush? line = null) =>
        new() { Child = child, Background = fill, CornerRadius = new(radius), Padding = pad, BorderBrush = line, BorderThickness = new(line == null ? 0 : 1) };
    /// <summary>Тонкая черта между строками; отступ — под подпись, а не под значок</summary>
    public static UIElement Hair(double start = 0) => new Border { Height = 1, Background = Ink.Hair, Margin = new(start, 0, 0, 0) };
    public static Thickness Pads(double side, double updown) => new(side, updown, side, updown);

    // Текст и рисунки

    /// <summary>Текст приложения. `lines` — не больше стольких строк; одна строка не переносится</summary>
    public static TextBlock Txt(string text, double size = 15, FontWeight? weight = null, Brush? color = null, int lines = 0, bool middle = false, bool digits = false, double line = 0) {
        var w = weight ?? Weight.Normal;
        var t = new TextBlock {
            Text = text, FontSize = size, FontWeight = w, FontFamily = Weight.Face(w), Foreground = color ?? Ink.Text1, MaxLines = lines, TextTrimming = lines > 0 ? TextTrimming.CharacterEllipsis : TextTrimming.None,
            TextWrapping = lines == 1 ? TextWrapping.NoWrap : TextWrapping.WrapWholeWords, TextAlignment = middle ? TextAlignment.Center : TextAlignment.Left,
            LineHeight = Math.Round(size * (line > 0 ? line : size >= 24 ? 1.14 : 1.38)), LineStackingStrategy = LineStackingStrategy.BlockLineHeight, CharacterSpacing = size >= 24 ? -20 : 0,
        };
        if (digits) Typography.SetNumeralAlignment(t, FontNumeralAlignment.Tabular);
        return t;
    }
    /// <summary>Текст, который меняется сам</summary>
    public static TextBlock Txt(Func<string> text, double size = 15, FontWeight? weight = null, Brush? color = null, int lines = 0, bool middle = false, bool digits = false, double line = 0) =>
        Txt("", size, weight, color, lines, middle, digits, line).Bind(t => t.Text = text());
    /// <summary>Заголовок: чтение с экрана ходит по ним</summary>
    public static TextBlock Head(string text, double size = 20, FontWeight? weight = null, int lines = 0) {
        var t = Txt(text, size, weight ?? Weight.Semi, lines: lines);
        AutomationProperties.SetHeadingLevel(t, size >= 24 ? AutomationHeadingLevel.Level1 : AutomationHeadingLevel.Level2);
        return t;
    }

    public static Geometry Shape(string path) => (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), path);
    /// <summary>Значок из `Ic`. Сам по себе он — украшение: подпись несёт кнопка вокруг</summary>
    public static SignView Sign(string icon, double size = 20, Brush? color = null) => new(icon, size, color ?? Ink.Text1);
    /// <summary>Знак DalyWave — волна</summary>
    public static Canvas Glyph(double size, Brush? color = null) {
        var g = new Canvas { Width = size, Height = size };
        g.Children.Add(new Microsoft.UI.Xaml.Shapes.Path { Data = Shape("M16 31C18.83 37.33 27.33 67.33 33 69C38.67 70.67 44.33 41 50 41C55.67 41 61.33 70.67 67 69C72.67 67.33 81.17 37.33 84 31"), Stroke = color ?? Ink.Text1, StrokeThickness = 11.5, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round, RenderTransform = new ScaleTransform { ScaleX = size / 100, ScaleY = size / 100 } });
        AutomationProperties.SetAccessibilityView(g, AccessibilityView.Raw);
        return g;
    }
    public static ProgressRing Spin(double size = 28, Brush? color = null) => new() { Width = size, Height = size, MinWidth = 0, MinHeight = 0, IsActive = true, Foreground = color ?? Ink.Text2, Background = Ink.Clear };

    // Приписки к элементу: возвращают его же

    /// <summary>Свойства, которые меняются сами: `.Bind(t => t.Text = model.Name)`</summary>
    public static T Bind<T>(this T e, Action<T> set) { Effect(() => set(e)); return e; }
    public static T Also<T>(this T e, Action<T> set) { set(e); return e; }
    /// <summary>Видно, пока условие верно; иначе места не занимает</summary>
    public static T ShowIf<T>(this T e, Func<bool> on) where T : UIElement => e.Bind(x => x.Visibility = on() ? Visibility.Visible : Visibility.Collapsed);
    public static T Grow<T>(this T e, double share = 1) where T : UIElement { e.SetValue(Flex.GrowProperty, share); return e; }
    public static T Margin<T>(this T e, double left = 0, double top = 0, double right = 0, double bottom = 0) where T : FrameworkElement { e.Margin = new(left, top, right, bottom); return e; }
    public static T Size<T>(this T e, double width = double.NaN, double height = double.NaN) where T : FrameworkElement { e.Width = width; e.Height = height; return e; }
    public static T Max<T>(this T e, double width = double.PositiveInfinity, double height = double.PositiveInfinity) where T : FrameworkElement { e.MaxWidth = width; e.MaxHeight = height; return e; }
    public static T Least<T>(this T e, double width = 0, double height = 0) where T : FrameworkElement { e.MinWidth = width; e.MinHeight = height; return e; }
    public static T Left<T>(this T e) where T : FrameworkElement { e.HorizontalAlignment = HorizontalAlignment.Left; return e; }
    public static T Right<T>(this T e) where T : FrameworkElement { e.HorizontalAlignment = HorizontalAlignment.Right; return e; }
    public static T Center<T>(this T e) where T : FrameworkElement { e.HorizontalAlignment = HorizontalAlignment.Center; return e; }
    public static T Top<T>(this T e) where T : FrameworkElement { e.VerticalAlignment = VerticalAlignment.Top; return e; }
    public static T Bottom<T>(this T e) where T : FrameworkElement { e.VerticalAlignment = VerticalAlignment.Bottom; return e; }
    /// <summary>Посередине по высоте</summary>
    public static T Mid<T>(this T e) where T : FrameworkElement { e.VerticalAlignment = VerticalAlignment.Center; return e; }
    public static T Fade<T>(this T e, double opacity) where T : UIElement { e.Opacity = opacity; return e; }
    /// <summary>Подпись для чтения с экрана</summary>
    public static T Named<T>(this T e, string name) where T : UIElement { AutomationProperties.SetName(e, name); return e; }
    /// <summary>Украшение: чтение с экрана его пропускает</summary>
    public static T Mute<T>(this T e) where T : UIElement { AutomationProperties.SetAccessibilityView(e, AccessibilityView.Raw); return e; }
    /// <summary>Подсказка под курсором</summary>
    public static T Tip<T>(this T e, string text) where T : UIElement { ToolTipService.SetToolTip(e, text); return e; }

    /// <summary>Появляется плавно — и при первом показе, и когда снова становится видимым</summary>
    public static T FadeIn<T>(this T e, int ms = 220, float rise = 0) where T : UIElement {
        if (!Calm) {
            var c = ElementCompositionPreview.GetElementVisual(e).Compositor;
            var group = c.CreateAnimationGroup();
            var fade = c.CreateScalarKeyFrameAnimation();
            fade.Target = "Opacity"; fade.InsertKeyFrame(0, 0); fade.InsertKeyFrame(1, 1); fade.Duration = TimeSpan.FromMilliseconds(ms);
            group.Add(fade);
            if (rise != 0) {
                ElementCompositionPreview.SetIsTranslationEnabled(e, true);
                var move = c.CreateScalarKeyFrameAnimation();
                move.Target = "Translation.Y"; move.InsertKeyFrame(0, rise); move.InsertKeyFrame(1, 0); move.Duration = fade.Duration;
                group.Add(move);
            }
            ElementCompositionPreview.SetImplicitShowAnimation(e, group);
        }
        return e;
    }
    public static T FadeOut<T>(this T e, int ms = 180) where T : UIElement {
        if (!Calm) {
            var c = ElementCompositionPreview.GetElementVisual(e).Compositor;
            var fade = c.CreateScalarKeyFrameAnimation();
            fade.Target = "Opacity"; fade.InsertKeyFrame(1, 0); fade.Duration = TimeSpan.FromMilliseconds(ms);
            ElementCompositionPreview.SetImplicitHideAnimation(e, fade);
        }
        return e;
    }
    /// <summary>Человек выключил движение в настройках Windows</summary>
    public static bool Calm => calm ??= !new Windows.UI.ViewManagement.UISettings().AnimationsEnabled;
    private static bool? calm;
}

/// <summary>Значок: цвет и рисунок можно менять</summary>
sealed partial class SignView : Canvas {
    private readonly Microsoft.UI.Xaml.Shapes.Path path = new();
    private string icon = "";
    public SignView(string icon, double size, Brush color) {
        (Width, Height) = (size, size);
        path.RenderTransform = new ScaleTransform { ScaleX = size / 256, ScaleY = size / 256 };
        path.Fill = color;
        Icon = icon;
        Children.Add(path);
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
    }
    public string Icon { get => icon; set { if (icon == value) return; icon = value; path.Data = Kit.Shape(value); } }
    public Brush Color { get => path.Fill; set => path.Fill = value; }
}
