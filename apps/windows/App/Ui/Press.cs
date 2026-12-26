using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;

namespace DalyWave.Ui;

/// <summary>Как нажимаемое отвечает на курсор</summary>
enum Lit {
    /// <summary>Никак само: карточки решают сами, что показать (`Over`)</summary>
    None,
    /// <summary>Появляется тихая заливка: строки, меню, значки</summary>
    Row,
    /// <summary>Своя заливка светлеет: кнопки</summary>
    Ring,
}

/// <summary>
/// Всё, что нажимается: `new Press(() => …, что внутри) { Label = "…" }`. Обычная кнопка Windows без её вида:
/// Enter, пробел, Tab, рамка фокуса и чтение с экрана достаются от неё. `Label` — подпись, если внутри нет слов.
/// </summary>
partial class Press : Button {
    private const string Bare = """
        <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="ButtonBase">
          <ContentPresenter x:Name="ContentPresenter" Content="{TemplateBinding Content}" Background="{TemplateBinding Background}" CornerRadius="{TemplateBinding CornerRadius}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}"
            Padding="{TemplateBinding Padding}" HorizontalContentAlignment="{TemplateBinding HorizontalContentAlignment}" VerticalContentAlignment="{TemplateBinding VerticalContentAlignment}" />
        </ControlTemplate>
        """;
    private static ControlTemplate? bare;
    internal static ControlTemplate Template0 => bare ??= (ControlTemplate)XamlReader.Load(Bare);

    private readonly State<bool> over = new(), down = new();
    /// <summary>Курсор здесь</summary>
    public bool Over => over.Value;
    private Brush? fill;
    private Lit lit = Lit.Row;
    private readonly Owner? owner = Owner.Now;
    private readonly Tint tint = Ink.Now;

    public Press(Action? run, UIElement? inside = null) {
        Bareness(this);
        Content = inside;
        Click += (_, _) => { if (!Busy) Within(run ?? (() => { })); };
        PointerEntered += (_, _) => Hover(true);
        PointerExited += (_, _) => Hover(false);
        PointerCanceled += (_, _) => Hover(false);
        RegisterPropertyChangedCallback(IsPressedProperty, (_, _) => { down.Value = IsPressed; Paint(); });
    }
    internal void Hover(bool on) { over.Value = on; Paint(); }
    /// <summary>Нажатие выполняется от имени той части экрана, где кнопка построена: оттуда находится Here</summary>
    private void Within(Action work) { if (owner is { Gone: false }) owner.Do(work); else if (owner == null) work(); }

    internal static void Bareness(ButtonBase b) {
        b.Template = Template0;
        b.Background = Ink.Clear; b.BorderThickness = new(0); b.Padding = new(0); b.MinWidth = 0; b.MinHeight = 0; b.CornerRadius = new(5);
        b.HorizontalAlignment = HorizontalAlignment.Stretch; b.VerticalAlignment = VerticalAlignment.Stretch;
        b.HorizontalContentAlignment = HorizontalAlignment.Stretch; b.VerticalContentAlignment = VerticalAlignment.Stretch;
        b.UseSystemFocusVisuals = true; b.FocusVisualPrimaryBrush = Ink.Text1; b.FocusVisualSecondaryBrush = Ink.Clear; b.FocusVisualPrimaryThickness = new(2); b.FocusVisualMargin = new(-2);
    }

    /// <summary>Заливка в покое</summary>
    public Brush? Fill { get => fill; set { fill = value; Paint(); } }
    public Lit Lit { get => lit; set { lit = value; Paint(); } }
    public double Radius { get => CornerRadius.TopLeft; set => CornerRadius = new(value); }
    public string? Label { get; set { field = value; if (value != null) AutomationProperties.SetName(this, value); } }
    /// <summary>Занятая кнопка молчит, но не выключается: выключенная роняет фокус</summary>
    public bool Busy { get; set; }
    /// <summary>Правая кнопка мыши, клавиша меню или долгое нажатие пальцем: получает место, где нажали</summary>
    public Action<FrameworkElement, Windows.Foundation.Point?>? More {
        get;
        set {
            if (field == null && value != null) ContextRequested += (_, e) => { e.Handled = true; var p = e.TryGetPosition(this, out var at) ? at : (Windows.Foundation.Point?)null; Within(() => More?.Invoke(this, p)); };
            field = value;
        }
    }

    protected override Microsoft.UI.Xaml.Automation.Peers.AutomationPeer OnCreateAutomationPeer() => new Peer(this);
    /// <summary>Своей подписи нет — чтение с экрана называет кнопку словами, которые на ней написаны</summary>
    private sealed partial class Peer(Press p) : Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(p) {
        protected override string GetNameCore() => p.Label ?? (base.GetNameCore() is { Length: > 0 } n ? n : string.Join(", ", Words(p)));
        private static IEnumerable<string> Words(DependencyObject e) {
            if (e is UIElement { Visibility: Visibility.Collapsed }) yield break;
            if (e is TextBlock { Text.Length: > 0 } t) yield return t.Text;
            for (var i = 0; i < VisualTreeHelper.GetChildrenCount(e); i++) foreach (var w in Words(VisualTreeHelper.GetChild(e, i))) yield return w;
        }
    }

    /// <summary>Красит себя, ничего не читая от чужого имени: иначе экран, построивший кнопку, следил бы за курсором и под ним перестраивал бы её —
    /// нажатие началось бы на одной кнопке, а кончилось на другой</summary>
    private void Paint() => Quiet(() => {
        var hot = over.Value && IsEnabled;
        Background = lit switch { Lit.Row => down.Value && hot ? tint.Fill2 : hot ? fill is null ? tint.Fill1 : tint.Fill3 : fill ?? Ink.Clear, _ => fill ?? Ink.Clear };
        Opacity = !IsEnabled ? 0.4 : down.Value ? 0.72 : lit == Lit.Ring && hot ? 0.88 : 1;
    });
    /// <summary>Выключить и включить — вместе с видом</summary>
    public bool On { get => IsEnabled; set { IsEnabled = value; Paint(); } }
}

/// <summary>Выключатель строкой: чтение с экрана говорит «включено» и «выключено»</summary>
sealed partial class Tick : ToggleButton {
    public Tick(UIElement inside) {
        Press.Bareness(this);
        Content = inside;
        var hover = Ink.Fill1;
        PointerEntered += (_, _) => Background = hover;
        PointerExited += (_, _) => Background = Ink.Clear;
    }
}

static partial class Kit {
    /// <summary>Главное действие экрана: заливка цвета текста</summary>
    public static Press Solid(string text, Action run, string? icon = null, string? note = null, bool compact = false) => Face(text, run, icon, note, compact, Ink.Text1, Ink.OnText);
    public static Press Soft(string text, Action run, string? icon = null, string? note = null, bool compact = false, bool danger = false) => Face(text, run, icon, note, compact, Ink.Fill2, danger ? Ink.Danger : Ink.Text1);
    private static Press Face(string text, Action run, string? icon, string? note, bool compact, Brush fill, Brush ink) {
        var size = 14;
        var inside = Row(10, icon == null ? null : Sign(icon, compact ? 16 : 18, ink), Txt(text, size, Weight.Semi, ink, 1), note == null ? null : Txt(note, size, Weight.Medium, ink, 1).Fade(0.72)).Center();
        return new Press(run, inside.Mid()) { Label = note == null ? text : $"{text}, {note}", Fill = fill, Lit = Lit.Ring, Radius = 5, MinHeight = compact ? 32 : 40, Padding = Pads(compact ? 14 : 20, 5), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
    }
    /// <summary>Во всю ширину</summary>
    public static Press Wide(this Press p) { p.HorizontalAlignment = HorizontalAlignment.Stretch; return p; }
    /// <summary>Занята, пока идёт дело: вместо слов — кружок ожидания того же размера</summary>
    public static Press Wait(this Press p, Func<bool> busy) {
        var words = (UIElement)p.Content;
        p.Content = null;
        var ring = Spin(18, p.Fill == Ink.Text1 ? Ink.OnText : Ink.Text1).Center().Mid();
        p.Content = Box(words, ring);
        return p.Bind(x => { var b = busy(); x.Busy = b; words.Opacity = b ? 0 : 1; ring.IsActive = b; ring.Visibility = b ? Visibility.Visible : Visibility.Collapsed; });
    }
    /// <summary>Доступна, пока условие верно</summary>
    public static Press When(this Press p, Func<bool> on) => p.Bind(x => x.On = on());

    /// <summary>Тихая кнопка-строчка рядом с текстом</summary>
    public static Press TextButton(string text, Action run, string? icon = null, bool quiet = false, bool danger = false) {
        var ink = danger ? Ink.Danger : quiet ? Ink.Text2 : Ink.Text1;
        return new Press(run, Row(8, icon == null ? null : Sign(icon, 17, ink), Txt(text, 14, Weight.Semi, ink, 1)).Mid()) {
            Radius = 8, MinHeight = 34, Padding = Pads(10, 4), Margin = new(-10, 0, -10, 0), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center,
        };
    }
    /// <summary>Один значок: шапка, плеер, строки списка. Подпись видна под курсором</summary>
    public static Press SignButton(string icon, string label, Action run, double size = 20, double side = 40, Brush? color = null, Brush? fill = null) =>
        new Press(run, Sign(icon, size, color).Center().Mid()) { Label = label, Fill = fill, Radius = side / 2, Width = side, Height = side, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center }.Tip(label);
    /// <summary>Значок, который бывает включён: рисунок, подпись и цвет меняются сами</summary>
    public static Press SignButton(Func<string> icon, Func<string> label, Action run, Func<bool>? on = null, double size = 20, double side = 40, Brush? fill = null, Brush? color = null) {
        var sign = Sign(Quiet(icon), size).Center().Mid();
        return new Press(run, sign) { Fill = fill, Radius = side / 2, Width = side, Height = side, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center }
            .Bind(p => { p.Label = label(); p.Tip(label()); sign.Icon = icon(); sign.Color = on?.Invoke() == true ? Ink.Accent : color ?? Ink.Text1; });
    }
}
