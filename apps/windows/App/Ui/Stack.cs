using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace DalyWave.Ui;

/// <summary>Экраны одного раздела друг над другом: сколько их и какие, решает Router. Экран не разбирают, пока он в стопке: вернулись назад — прокрутка, поля и фокус на месте</summary>
sealed class Stack {
    public Grid View { get; } = new();
    public Space Space { get; } = new();
    private readonly Dictionary<Place, (Owner owner, FrameworkElement view)> made = [];
    private readonly Dictionary<Place, Control> stood = [];

    public Stack(AppModel app, Tab tab, Func<bool> front) {
        View.SizeChanged += (_, e) => { Space.Width = e.NewSize.Width; Space.Height = e.NewSize.Height; };
        var outer = Owner.Now;
        Effect(() => app.Router.Path(tab), path => {
            foreach (var gone in made.Keys.Where(p => !path.Contains(p)).ToList()) { gone.Shown = false; made[gone].owner.Dispose(); View.Children.Remove(made[gone].view); made.Remove(gone); stood.Remove(gone); }
            var top = path[^1];
            foreach (var (p, m) in made) if (p != top && m.view.Visibility == Visibility.Visible) { if (View.XamlRoot is { } x && FocusManager.GetFocusedElement(x) is Control c) stood[p] = c; m.view.Visibility = Visibility.Collapsed; }
            if (made.TryGetValue(top, out var was)) { was.view.Visibility = Visibility.Visible; if (stood.TryGetValue(top, out var f)) f.Focus(FocusState.Programmatic); return; }
            // Строится только верхний: до нижних дело дойдёт, когда к ним вернутся
            var o = new Owner(outer);
            o.Give(top); o.Give(Space);
            var view = Box(o.Do(() => top.Route is { } r ? Screens.Of(r) : Screens.Root(tab)));
            if (top.Route != null) view.FadeIn(180, 8);
            made[top] = (o, view);
            View.Children.Add(view);
        });
        Effect(() => (app.Router.Path(tab), front()), k => { foreach (var p in k.Item1) p.Shown = k.Item2 && p == k.Item1[^1]; });
    }
}

static partial class Kit {
    /// <summary>
    /// Экран: прокрутка, в ней заголовок и содержимое. Во вложенном слева от заголовка стрелка назад. Поля по бокам `content` ставит сам через `Side()`, а при `column` они уже есть и строки не шире этого.
    /// `under` — заголовка нет: экран начинается с картинки. `end` — долистали почти до низа.
    /// </summary>
    public static Grid Screen(Func<string>? title, Func<UIElement> content, Func<UIElement?>? actions = null, double column = 0, bool under = false, Action? end = null) {
        var (space, place) = (Here<Space>(), Here<Place>());
        var deep = place.Route != null;
        var back = deep ? BackButton() : null;
        var head = title == null ? (deep && !under ? new Border { Child = back?.Margin(left: -8), MinHeight = 36 } : null) : new Border { Child = Row(10, back?.Margin(left: -8), Head("", deep ? 24 : 34, Weight.Bold, 1).Bind(t => t.Text = title()).Grow(), actions?.Invoke()), MinHeight = 48 };
        var inner = Column(18, head == null ? null : column > 0 ? head : head.Side(), content());
        var body = new Border { Child = inner }.Bind(b => b.Padding = new(column > 0 ? space.Pad : 0, under ? 0 : deep ? 20 : title == null ? 24 : 28, column > 0 ? space.Pad : 0, 40));
        var s = Scroll(column > 0 ? new Amid { Children = { body } }.Bind(a => a.Most = column + space.Pad * 2) : body);
        var owner = Owner.Now;
        s.ViewChanged += (_, _) => { if (end != null && s.VerticalOffset > s.ScrollableHeight - 900) owner?.Do(end); };
        return Box(s, under && deep ? BackButton(Ink.Of(Ink.Black(0.28))).Left().Top().Margin(16, 14, 0, 0) : null);
    }
    public static Grid Screen(string title, Func<UIElement> content, Func<UIElement?>? actions = null, double column = 0, Action? end = null) => Screen(() => title, content, actions, column, end: end);
    public static Press BackButton(Brush? fill = null) => SignButton(Ic.back, L("nav.back"), () => App.Now.Model.Router.Back(), 18, 36, fill == null ? null : Ink.Snow, fill);
    /// <summary>Поля экрана слева и справа</summary>
    public static T Side<T>(this T e, double top = 0, double bottom = 0) where T : FrameworkElement { var s = Here<Space>(); return e.Bind(x => x.Margin = new(s.Pad, top, s.Pad, bottom)); }

    /// <summary>Затемнение к цвету страницы: `(место, сколько)`</summary>
    public static Border Shade(Brush page, bool down, params (double at, double much)[] all) {
        var b = new LinearGradientBrush { StartPoint = new(0, 0), EndPoint = down ? new(0, 1) : new(1, 0) };
        var ink = (SolidColorBrush)page;
        foreach (var (at, _) in all) b.GradientStops.Add(new GradientStop { Offset = at });
        void Paint() { var c = ink.Color; for (var i = 0; i < all.Length; i++) b.GradientStops[i].Color = Windows.UI.Color.FromArgb((byte)(all[i].much * 255), c.R, c.G, c.B); }
        Paint();
        // Сменилась тема — кисть страницы стала другого цвета
        var watch = ink.RegisterPropertyChangedCallback(SolidColorBrush.ColorProperty, (_, _) => Paint());
        OnGone(() => ink.UnregisterPropertyChangedCallback(SolidColorBrush.ColorProperty, watch));
        return new Border { Background = b, IsHitTestVisible = false };
    }
}
