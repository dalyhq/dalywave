using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave.Ui;

static partial class Kit {
    /// <summary>Вариант из нескольких: выбранный залит</summary>
    public static Press Choice(string text, Func<bool> on, Action run, string? icon = null, double height = 40) {
        var (words, sign) = (Txt(text, 14, Weight.Medium, lines: 1), icon == null ? null : Sign(icon, 16));
        return new Press(run, Row(8, sign, words).Center().Mid()) { Lit = Lit.Ring, Radius = 5, Height = height, Padding = Pads(16, 0), Label = text, HorizontalAlignment = HorizontalAlignment.Left }.Bind(p => {
            var x = on();
            p.Fill = x ? Ink.Text1 : Ink.Fill2; words.Foreground = x ? Ink.OnText : Ink.Text1; if (sign != null) sign.Color = words.Foreground;
            AutomationProperties.SetItemStatus(p, x ? "✓" : "");
        });
    }
    /// <summary>Группа вариантов с подписью</summary>
    public static Flex ChoiceGroup(string title, params IEnumerable<UIElement?> all) => Column(10, FieldLabel(title), Wrapped(8, 8, all));
    /// <summary>Маленькая подпись над крупным словом</summary>
    public static TextBlock Kicker(string text) => Txt(text, 13, Weight.Medium, Ink.Text3, 1);
    /// <summary>Поле «найти здесь»</summary>
    public static FrameworkElement SearchLine(State<string> text, string hint) => Field(text, hint, hint, plain: true, icon: Ic.search, trailing: SignButton(Ic.close, L("pages.describe.clear"), () => text.Value = "", 13, 32, Ink.Text3).ShowIf(() => text.Value != ""));
    /// <summary>Имя и, если надо, пояснение в одно поле: спросить и сделать</summary>
    public static Layer AskName(string title, string label, string was, string done, Action<string> run, int limit = 100) => Panel(title, s => {
        var name = new State<string>(was);
        void Go() { var v = name.Value.Trim(); if (v.Length == 0) return; s.Close(); run(v); }
        return Column(16, Field(name, label, limit: limit, done: Go, focus: true), Row(10, Solid(done, Go).When(() => name.Value.Trim().Length > 0), Soft(L("common.cancel"), s.Close)));
    }, 440);
}
