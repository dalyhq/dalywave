using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>Поле поиска в заголовке окна: результаты — на экране поиска. Уходят на другой раздел — поле снова пустое</summary>
static class SearchBox {
    public static FrameworkElement Make(AppModel app) {
        var r = app.Router;
        void Show() { r.ClosePlayer(); if (r.Tab != Tab.Search) r.Tab = Tab.Search; r.Home(); }
        var text = new State<string>(Quiet(() => r.Tab == Tab.Search ? r.Query : ""));
        var clear = SignButton(Ic.close, L("pages.describe.clear"), () => { r.Query = ""; r.FocusSearch++; }, 12, 26, Ink.Text3).ShowIf(() => text.Value.Length > 0);
        var field = (Grid)Field(text, L("search.placeholder"), limit: 200, plain: true, icon: Ic.search, done: () => app.Prefs.Searched(r.Query), trailing: clear);
        var box = field.Children.OfType<TextBox>().First();
        (box.MinHeight, box.Height, box.Padding, box.FontSize) = (0, 32, new(38, 7, 34, 4), 13);
        field.Children.Add(new Border { BorderBrush = Ink.Hair, BorderThickness = new(1), CornerRadius = new(5), IsHitTestVisible = false });
        if (field.Children.OfType<SignView>().FirstOrDefault() is { } sign) sign.Margin = new(12, 0, 0, 0);
        box.GotFocus += (_, e) => { if (box.FocusState != FocusState.Unfocused) Show(); };
        // Отпустить ввод: пробел и буквы снова управляют плеером. «Снять фокус» в WinUI нельзя — отдаём его пустому месту
        var rest = new ContentControl { Width = 0, Height = 0, IsTabStop = false, UseSystemFocusVisuals = false };
        rest.LostFocus += (_, _) => rest.IsTabStop = false;
        field.Children.Add(rest);
        void Leave() { if (box.FocusState == FocusState.Unfocused) return; rest.IsTabStop = true; rest.Focus(FocusState.Programmatic); }
        box.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Escape) { e.Handled = true; Leave(); } };
        Effect(() => r.Tab, t => { if (t != Tab.Search) Leave(); }, first: false);
        // Из поля вниз — к результатам
        box.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Down) { e.Handled = true; Microsoft.UI.Xaml.Input.FocusManager.TryMoveFocus(Microsoft.UI.Xaml.Input.FocusNavigationDirection.Next, new() { SearchRoot = box.XamlRoot.Content }); } };
        Effect(() => text.Value, v => { if (r.Tab == Tab.Search || v.Length > 0) { r.Query = v; if (v.Length > 0) Show(); } }, first: false);
        Effect(() => r.Tab == Tab.Search ? r.Query : "", v => text.Value = v);
        Effect(() => r.FocusSearch, _ => { Show(); App.Later(() => { box.Focus(FocusState.Keyboard); box.SelectAll(); }); }, first: false);
        return field;
    }
}
