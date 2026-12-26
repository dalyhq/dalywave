using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace DalyWave.Ui;

/// <summary>Настройки и вопросы: строки, выключатели, выбор, поля</summary>
static partial class Kit {
    // Строка ложится вровень с текстом над ней, а подсветка под курсором выходит за края
    private const double Out = 12;

    /// <summary>Подпись над группой строк</summary>
    public static TextBlock FormHead(string text) => Head(text, 13, Weight.Medium).Also(t => t.Foreground = Ink.Text3).Margin(top: 28, bottom: 6);
    /// <summary>Пояснение под строками</summary>
    public static TextBlock FormNote(string text) => Txt(text, 13, color: Ink.Text3).Margin(top: 8);

    private static Flex Line(string name, string? sub, UIElement? start, UIElement? end, bool danger = false) => Row(16, start,
        Column(2, Txt(name, 15, color: danger ? Ink.Danger : Ink.Text1), sub == null ? null : Txt(sub, 13, color: Ink.Text3)).Grow(), end);

    /// <summary>Строка настроек: значок, название, значение, стрелка. `arrow = false` — просто действие</summary>
    public static Flex FormRow(string name, Action run, string? icon = null, string? note = null, string? sub = null, bool arrow = true, bool danger = false, UIElement? trailing = null) =>
        Column(0,
            new Press(run, Line(name, sub, icon == null ? null : Sign(icon, 21, Ink.Text3),
                Row(12, trailing, note == null ? null : Txt(note, 14, color: Ink.Text3, lines: 1, digits: true), arrow ? Sign(Ic.right, 13, Ink.Text4) : null), danger).Mid()) { MinHeight = 50, Padding = Pads(Out, 7), Margin = new(-Out, 0, -Out, 0), Label = note == null ? name : $"{name}, {note}" },
            Hair(icon == null ? 0 : 37));
    /// <summary>«Имя — значение»: нажать нельзя</summary>
    public static Flex FormFact(string name, Func<string> value) => Column(0, Row(16, Txt(name, 15).Grow(), Txt(value, 14, color: Ink.Text2, digits: true)).Least(height: 50), Hair());
    public static Flex FormFact(string name, string value) => FormFact(name, () => value);

    /// <summary>Выключатель строкой. `sub` — пояснение, `enabled` — когда его можно трогать</summary>
    public static Flex Toggle(string name, Func<bool> on, Action<bool> set, string? sub = null, Func<bool>? enabled = null) {
        var t = new Tick(Line(name, sub, null, Knob(on)).Mid()) { MinHeight = 50, Padding = Pads(Out, 7), Margin = new(-Out, 0, -Out, 0) };
        AutomationProperties.SetName(t, name);
        if (sub != null) AutomationProperties.SetHelpText(t, sub);
        var owner = Owner.Now;
        // Сервер мог отказать: включённым выключатель делает не нажатие, а само состояние
        t.Click += (_, _) => { var want = !Quiet(on); t.IsChecked = Quiet(on); if (owner != null) owner.Do(() => set(want)); else set(want); };
        t.Bind(x => { x.IsChecked = on(); x.IsEnabled = enabled?.Invoke() ?? true; x.Opacity = x.IsEnabled ? 1 : 0.4; });
        return Column(0, t, Hair());
    }
    public static UIElement Knob(Func<bool> on) {
        var dot = Plate(null, Ink.Snow, 9).Size(18, 18).Left().Mid();
        var plate = Plate(dot, null, 12).Size(42, 24);
        var move = new Microsoft.UI.Xaml.Media.TranslateTransform();
        dot.RenderTransform = move;
        return plate.Bind(p => { var x = on(); p.Background = x ? Ink.Accent : Ink.Fill3; move.X = x ? 21 : 3; });
    }

    /// <summary>Выбор одного из нескольких: значение справа, варианты — в меню</summary>
    public static Flex Pick<V>(string name, Func<V> value, IReadOnlyList<(V value, string name)> options, Action<V> set, string? sub = null, Func<bool>? enabled = null) {
        string Chosen() => options.Where(o => EqualityComparer<V>.Default.Equals(o.value, value())).Select(o => o.name).FirstOrDefault() ?? "";
        Press? p = null;
        p = new Press(() => Menu(p!, [.. options.Select(o => new Item(o.name, () => { if (!EqualityComparer<V>.Default.Equals(Quiet(value), o.value)) set(o.value); }) { On = EqualityComparer<V>.Default.Equals(Quiet(value), o.value) })], end: true),
            Line(name, sub, null, Row(8, Txt(Chosen, 14, color: Ink.Text2, lines: 1), Sign(Ic.updown, 13, Ink.Text4))).Mid()) { MinHeight = 50, Padding = Pads(Out, 7), Margin = new(-Out, 0, -Out, 0) };
        p.Bind(x => { x.Label = $"{name}, {Chosen()}"; x.On = enabled?.Invoke() ?? true; });
        return Column(0, p, Hair());
    }

    public static TextBlock FieldLabel(string text) => Txt(text, 13, Weight.Medium, Ink.Text3);

    /// <summary>
    /// Поле ввода: `var name = new State&lt;string&gt;("")`, `Field(name, "Имя")`. `secret` — пароль или ключ: точками; `plain` — имя, код или адрес: ошибки не подчёркивать;
    /// `lines` больше одной — Enter переносит строку; `done` — Enter в однострочном.
    /// </summary>
    public static FrameworkElement Field(State<string> text, string label, string? hint = null, int limit = 100, int lines = 1, bool secret = false, bool plain = false, string? icon = null, Action? done = null, bool focus = false, UIElement? trailing = null) {
        Control box;
        var owner = Owner.Now;
        if (secret) {
            var p = new PasswordBox { PlaceholderText = hint ?? label, MaxLength = limit, Password = Quiet(() => text.Value), PasswordRevealMode = PasswordRevealMode.Peek };
            p.PasswordChanged += (_, _) => text.Value = p.Password;
            box = p.Bind(x => { if (x.Password != text.Value) x.Password = text.Value; });
        } else {
            var t = new TextBox { PlaceholderText = hint ?? label, MaxLength = limit, Text = Quiet(() => text.Value), AcceptsReturn = lines > 1, TextWrapping = lines > 1 ? TextWrapping.Wrap : TextWrapping.NoWrap, IsSpellCheckEnabled = !plain && lines > 1, IsTextPredictionEnabled = !plain };
            t.TextChanged += (_, _) => text.Value = t.Text.Replace("\r\n", "\n").Replace('\r', '\n');
            if (lines > 1) { t.MinHeight = 24 + lines * 20; ScrollViewer.SetVerticalScrollBarVisibility(t, ScrollBarVisibility.Auto); t.MaxHeight = 24 + lines * 20 + 120; }
            box = t.Bind(x => { var v = text.Value; if (x.Text.Replace("\r\n", "\n").Replace('\r', '\n') != v) { x.Text = v; x.SelectionStart = v.Length; } });
        }
        Quieten(box, icon != null, trailing != null);
        AutomationProperties.SetName(box, label);
        if (done != null && lines == 1) box.KeyDown += (_, e) => { if (e.Key == VirtualKey.Enter) { e.Handled = true; if (owner != null) owner.Do(done); else done(); } };
        if (focus) box.Loaded += (_, _) => { box.Focus(FocusState.Programmatic); if (box is TextBox t) t.SelectionStart = t.Text.Length; };
        if (icon == null && trailing == null) return box;
        return Box(box, icon == null ? null : Sign(icon, 18, Ink.Text3).Left().Mid().Margin(left: 14).Also(s => s.IsHitTestVisible = false), trailing is FrameworkElement f ? f.Right().Mid().Margin(right: 6) : trailing);
    }
    /// <summary>Вид поля DalyWave: тихая заливка вместо рамки Windows</summary>
    private static void Quieten(Control c, bool icon, bool trailing) {
        c.FontFamily = Weight.Face(Weight.Normal); c.FontSize = 14; c.Foreground = Ink.Text1; c.MinHeight = 40; c.Padding = new(icon ? 42 : 12, 12, trailing ? 46 : 12, 8); c.CornerRadius = new(5); c.BorderThickness = new(0); c.HorizontalAlignment = HorizontalAlignment.Stretch;
        foreach (var (k, v) in new (string, object)[] {
            ("TextControlBackground", Ink.Fill1), ("TextControlBackgroundPointerOver", Ink.Fill2), ("TextControlBackgroundFocused", Ink.Fill2), ("TextControlBackgroundDisabled", Ink.Fill1),
            ("TextControlForeground", Ink.Text1), ("TextControlForegroundPointerOver", Ink.Text1), ("TextControlForegroundFocused", Ink.Text1), ("TextControlForegroundDisabled", Ink.Text4),
            ("TextControlPlaceholderForeground", Ink.Text4), ("TextControlPlaceholderForegroundPointerOver", Ink.Text4), ("TextControlPlaceholderForegroundFocused", Ink.Text4),
            ("TextControlBorderBrush", Ink.Clear), ("TextControlBorderBrushPointerOver", Ink.Clear), ("TextControlBorderBrushFocused", Ink.Clear), ("TextControlBorderBrushDisabled", Ink.Clear),
            ("TextControlBorderThemeThicknessFocused", new Thickness(0)), ("TextControlSelectionHighlightColor", Ink.Of(Windows.UI.Color.FromArgb(120, 0xFF, 0x7E, 0xB3))),
        }) c.Resources[k] = v;
    }
}
