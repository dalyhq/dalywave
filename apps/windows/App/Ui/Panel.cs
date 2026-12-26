using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;

namespace DalyWave.Ui;

/// <summary>Окна поверх экрана. Закрываются клавишей Esc, нажатием мимо и крестиком; верхнее — первым</summary>
sealed class Sheets {
    public Grid View { get; } = new();
    private readonly List<Layer> all = [];
    private readonly State<int> count = new();
    public bool Any => count.Value > 0;

    /// <summary>`from` — от чьего имени строить: окно находит то же, что и экран, который его открыл</summary>
    public Layer Open(Func<Layer, FrameworkElement> build, Owner? from = null, bool dim = true) {
        var s = new Layer(this, from ?? Owner.Now);
        var back = Kit.Plate(null, dim ? Ink.Of(Ink.Black(0.5)) : Ink.Clear);
        back.PointerPressed += (_, e) => { e.Handled = true; if (s.Dismissable) s.Close(); };
        var body = s.Owner.Do(() => build(s));
        s.View = Box(back, body).FadeIn(160).FadeOut(140);
        // Tab не уходит под окно
        s.View.TabFocusNavigation = KeyboardNavigationMode.Cycle;
        s.View.Loaded += (_, _) => { if (FocusManager.GetFocusedElement(s.View.XamlRoot) is not UIElement f || !Inside(f, s.View)) (FocusManager.FindFirstFocusableElement(body) as Control)?.Focus(FocusState.Programmatic); };
        s.Before = View.XamlRoot is { } root ? FocusManager.GetFocusedElement(root) as Control : null;
        View.Children.Add(s.View);
        all.Add(s); count.Value = all.Count;
        return s;
    }
    public static bool Inside(DependencyObject? x, DependencyObject outer) { for (; x != null; x = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(x)) if (x == outer) return true; return false; }
    internal void Remove(Layer s) {
        if (!all.Remove(s)) return;
        View.Children.Remove(s.View); s.Owner.Dispose(); count.Value = all.Count;
        // Фокус возвращается туда, откуда окно открыли
        if (all.Count == 0) s.Before?.Focus(FocusState.Programmatic);
    }
    /// <summary>Esc и «назад»: закрыло окно — дальше не идёт</summary>
    public bool Back() { if (all.LastOrDefault() is not { } s) return false; if (s.Dismissable) s.Close(); return true; }
    public void Clear() { foreach (var s in all.ToArray()) s.Close(); }
}
sealed class Layer(Sheets all, Owner? from) {
    internal Grid View = null!;
    internal Control? Before;
    public Owner Owner { get; } = new(from);
    /// <summary>Нажатие мимо и Esc закрывают. Выключают, пока идёт дело, которое нельзя бросить</summary>
    public bool Dismissable { get; set; } = true;
    public event Action? Closed;
    private bool shut;
    /// <summary>То, откуда окно открыли, могло уже уйти с экрана: окно всё равно закрывается</summary>
    public void Close() { if (shut) return; shut = true; all.Remove(this); Closed?.Invoke(); }
}

/// <summary>Пункт меню. `Head` — подпись над следующими, нажать её нельзя; `Item.Line` — черта</summary>
sealed class Item(string text, Action? run = null, string? icon = null) {
    public string Text => text;
    public Action? Run => run;
    public string? Icon => icon;
    public bool On { get; init; }
    public bool Danger { get; init; }
    public bool Enabled { get; init; } = true;
    public bool Head { get; init; }
    public string? Note { get; init; }
    public IReadOnlyList<Item>? Inside { get; init; }
    public static readonly Item Line = new("");
}

static partial class Kit {
    /// <summary>
    /// Окно с одним делом посередине. `build` получает само окно, чтобы закрыть его: `Panel("Поделиться", s => Column(…))`.
    /// `scroll = false` — внутри свой список; `actions` — справа в заголовке.
    /// </summary>
    public static Layer Panel(string title, Func<Layer, UIElement> build, double width = 560, bool scroll = true, Func<Layer, UIElement?>? actions = null) => App.Now.Sheets.Open(s => {
        var body = build(s);
        var head = Row(8, Head(title, 18, lines: 1).Grow(), actions?.Invoke(s), SignButton(Ic.close, L("common.close"), s.Close, 16, 36, Ink.Text2)).Margin(24, 14, 14, 6);
        var inner = scroll ? (FrameworkElement)Scroll(new Border { Child = body, Padding = new(24, 6, 24, 24) }) : new Border { Child = body, Padding = new(24, 6, 24, 24) };
        var g = new Grid { RowDefinitions = { new() { Height = GridLength.Auto }, new() { Height = new(1, GridUnitType.Star) } } };
        Grid.SetRow(inner, 1);
        g.Children.Add(head); g.Children.Add(inner);
        var plate = Plate(g, Ink.Sheet, 8, line: Ink.Line).Max(width, 760).Margin(24, Metrics.Cap, 24, 24).Center().Mid();
        plate.MinWidth = Math.Min(width, 360); AutomationProperties.SetName(plate, title); AutomationProperties.SetIsDialog(plate, true);
        // Без растягивания окно сжалось бы до самой узкой строки
        plate.SizeChanged += (_, _) => { };
        g.Width = double.NaN; plate.HorizontalAlignment = HorizontalAlignment.Stretch;
        // Нажатие по самому окну его не закрывает
        plate.PointerPressed += (_, e) => e.Handled = true;
        return plate;
    });

    /// <summary>Вопрос перед необратимым: заголовок, пояснение и ответы. «Отмена» добавляется сама и стоит под фокусом</summary>
    public static Layer Ask(string title, string? text, params Item[] answers) => App.Now.Sheets.Open(s => {
        var no = Soft(L("common.cancel"), s.Close, compact: true);
        no.Loaded += (_, _) => no.Focus(FocusState.Programmatic);
        var plate = Plate(Column(8, Head(title, 18), text == null ? null : Txt(text, 14, color: Ink.Text2),
            Wrapped(10, 10, [.. answers.Select(a => Soft(a.Text, () => { s.Close(); a.Run?.Invoke(); }, compact: true, danger: a.Danger)), no]).Margin(top: 14)), Ink.Sheet, 8, new(24), Ink.Line).Max(440).Least(width: 340).Margin(24, 24, 24, 24).Center().Mid();
        AutomationProperties.SetIsDialog(plate, true); AutomationProperties.SetName(plate, title);
        plate.PointerPressed += (_, e) => e.Handled = true;
        return plate;
    });

    /// <summary>Меню у того, во что нажали; `at` — место курсора для правой кнопки мыши. `end` — вровень с правым краем</summary>
    public static void Menu(FrameworkElement anchor, IReadOnlyList<Item> items, Windows.Foundation.Point? at = null, bool end = false) {
        var owner = Owner.Now;
        var m = new MenuFlyout { Placement = end ? FlyoutPlacementMode.BottomEdgeAlignedRight : FlyoutPlacementMode.BottomEdgeAlignedLeft, AreOpenCloseAnimationsEnabled = !Calm };
        m.MenuFlyoutPresenterStyle = MenuLook;
        foreach (var x in items) m.Items.Add(MenuItem(x, owner));
        m.ShowAt(anchor, at == null ? new FlyoutShowOptions() : new FlyoutShowOptions { Position = at });
    }
    private static Style MenuLook => new(typeof(MenuFlyoutPresenter)) { Setters = {
        new Setter(FrameworkElement.RequestedThemeProperty, Ink.Now.Dark ? ElementTheme.Dark : ElementTheme.Light),
        new Setter(Control.BackgroundProperty, Ink.Pop), new Setter(Control.BorderBrushProperty, Ink.Hair), new Setter(Control.CornerRadiusProperty, new CornerRadius(8)), new Setter(Control.PaddingProperty, new Thickness(4)),
        new Setter(FrameworkElement.MinWidthProperty, 200.0), new Setter(FrameworkElement.MaxWidthProperty, 380.0), new Setter(ScrollViewer.VerticalScrollBarVisibilityProperty, ScrollBarVisibility.Auto), new Setter(ScrollViewer.VerticalScrollModeProperty, ScrollMode.Auto),
    } };
    private static MenuFlyoutItemBase MenuItem(Item x, Owner? owner) {
        if (x == Item.Line) return new MenuFlyoutSeparator();
        var ink = x.Danger ? Ink.Danger : Ink.Text1;
        IconElement? icon = x.Icon == null ? null : new PathIcon { Data = Shape($"F1 M0 0ZM256 256Z{x.Icon[3..]}"), Foreground = ink };
        if (x.Inside != null) {
            var sub = new MenuFlyoutSubItem { Text = x.Text, Icon = icon, FontFamily = Weight.Face(Weight.Normal), FontSize = 14, Foreground = ink };
            foreach (var y in x.Inside) sub.Items.Add(MenuItem(y, owner));
            return sub;
        }
        var i = x.On ? new ToggleMenuFlyoutItem { IsChecked = true } : new MenuFlyoutItem();
        i.Text = x.Text; i.Icon = icon; i.IsEnabled = x.Enabled && !x.Head; i.FontFamily = Weight.Face(Weight.Normal); i.FontSize = x.Head ? 13 : 14; i.Foreground = ink;
        if (x.Note != null) i.KeyboardAcceleratorTextOverride = x.Note;
        i.Click += (_, _) => { if (owner != null) owner.Do(() => x.Run?.Invoke()); else x.Run?.Invoke(); };
        return i;
    }

    /// <summary>Прокрутка по вертикали; ширина содержимого — по месту</summary>
    public static ScrollViewer Scroll(UIElement content) => new() {
        Content = content, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollMode = ScrollMode.Disabled, HorizontalContentAlignment = HorizontalAlignment.Stretch, IsTabStop = false,
    };
}
