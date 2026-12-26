using DalyWave.Ui;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using Windows.System;

namespace DalyWave;

/// <summary>Окно: Mica под разделами, полоса заголовка с поиском, кнопки Windows поверх. Помнит размер и место</summary>
sealed partial class MainWindow : Window {
    private readonly AppModel app;
    private readonly Sheets sheets;
    private readonly State<bool> full = new(), front = new(true), open = new(true);
    /// <summary>Виды окна заводятся по одному на всю жизнь: обычное помнит, что было развёрнуто, а выброшенные системе роняли приложение при выходе</summary>
    private readonly AppWindowPresenter usual; private AppWindowPresenter? whole;
    /// <summary>Во весь экран: плеер и сцена вечеринки</summary>
    public bool Full { get => full.Value; set { if (full.Value == value) return; full.Value = value; AppWindow.SetPresenter(value ? whole ??= FullScreenPresenter.Create() : usual); } }
    /// <summary>Окно на экране: свёрнутое и спрятанное не рисует волну и не перечитывает сервер</summary>
    public bool Front => front.Value && open.Value;
    /// <summary>Окно не спрятано к часам; свёрнутое — тоже открытое</summary>
    public bool Open => open.Value;
    /// <summary>Человек работает именно в этом окне: оно поверх других</summary>
    public bool Active { get => active.Value; private set => active.Value = value; }
    private readonly State<bool> active = new();
    public Root Root { get; private set; } = null!;
    /// <summary>Полоса, за которую двигают окно</summary>
    private readonly Grid strip = new() { Height = Metrics.Cap, VerticalAlignment = VerticalAlignment.Top, Background = Ink.Clear };
    private FrameworkElement? search;
    private readonly Windows.UI.ViewManagement.UISettings system = new();
    private readonly State<bool> night = new(true);

    /// <summary>`quiet` — окна пока не показывают, только значок у часов</summary>
    public MainWindow(AppModel app, Sheets sheets, bool quiet = false) {
        (this.app, this.sheets) = (app, sheets);
        front.Value = open.Value = !quiet;
        Title = Places.Name;
        usual = AppWindow.Presenter;
        ExtendsContentIntoTitleBar = true;
        SystemBackdrop = new MicaBackdrop();
        AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        if (File.Exists(Places.Asset("DalyWave.ico"))) AppWindow.SetIcon(Places.Asset("DalyWave.ico"));
        Night();
        system.ColorValuesChanged += (_, _) => App.Later(Night);
        Restore(quiet);
    }
    private void Night() => night.Value = system.GetColorValue(Windows.UI.ViewManagement.UIColorType.Background).R < 128;

    /// <summary>Содержимое — отдельным шагом: экраны сразу спрашивают App.Now.Window, а внутри конструктора его ещё нет</summary>
    public void Fill() {
        // Цвета ставятся раньше первого экрана
        _ = new Owner(null, () => Effect(Look));
        Root = new Root(app);
        var view = Box(Root.View, strip, sheets.View);
        Content = view;
        Behind = view;
        _ = new Owner(null, () => { Strip(); Effect(Look); });
        view.Loaded += (_, _) => { view.XamlRoot.Changed += (_, _) => { Least(); Hole(); }; Hole(); };
        SetTitleBar(strip);
        view.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;
        view.PreviewKeyDown += (_, e) => e.Handled = Pressed(e.Key, typing: true);
        view.KeyDown += (_, e) => { if (!e.Handled) e.Handled = Pressed(e.Key, typing: false); };
        // Боковые кнопки мыши — «назад» и «вперёд», как в браузере
        view.PointerPressed += (_, e) => { var p = e.GetCurrentPoint(view).Properties; if (p.IsXButton1Pressed) e.Handled = Back(); else if (p.IsXButton2Pressed) e.Handled = app.Router.Forward(); };
        view.PointerMoved += (_, _) => Touched();
        VisibilityChanged += (_, e) => { front.Value = e.Visible; Tell(); };
        Activated += (_, e) => { Active = e.WindowActivationState != WindowActivationState.Deactivated; if (Active) Touched(); };
        AppWindow.Closing += (_, e) => {
            // Музыка играет и без окна: оно прячется к часам. Выйти — из меню значка
            e.Cancel = true;
            Full = false;
            Keep();
            Vanish();
        };
        AppWindow.Changed += (_, e) => { if (e.DidPresenterChange) full.Value = AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen; };
    }
    private long touched;
    /// <summary>Человек за компьютером: ядро решает, где продолжать музыку</summary>
    private void Touched() { if (Environment.TickCount64 - touched < 15_000) return; touched = Environment.TickCount64; app.Core.Signal("touched"); }
    private void Tell() => app.Core.Signal("visible", Front);

    private void Look() {
        var dark = app.Prefs.Theme switch { Theme.Light => false, Theme.System => night.Value, _ => true };
        var mood = app.Player.Wave.Settings.Mood is { } m && m != WaveMood.Unknown ? m.Word() : "any";
        Ink.Main.Set(dark, mood); Ink.Dark.Set(true, mood);
        // Поверх полного плеера и вечеринки кнопки окна светлые в любой теме
        var over = dark || app.Router.Player || app.Router.Party || app.Router.Immersive;
        if (Content is FrameworkElement f) f.RequestedTheme = dark ? ElementTheme.Dark : ElementTheme.Light;
        var (one, three) = (over ? Ink.Dark.Text1.Color : Ink.Main.Text1.Color, over ? Ink.Dark.Text3.Color : Ink.Main.Text3.Color);
        var bar = AppWindow.TitleBar;
        bar.ButtonBackgroundColor = bar.ButtonInactiveBackgroundColor = Microsoft.UI.Colors.Transparent;
        (bar.ButtonForegroundColor, bar.ButtonInactiveForegroundColor, bar.ButtonHoverForegroundColor, bar.ButtonPressedForegroundColor) = (one, three, one, one);
        bar.ButtonHoverBackgroundColor = over ? Ink.Dark.Fill2.Color : Ink.Main.Fill2.Color; bar.ButtonPressedBackgroundColor = over ? Ink.Dark.Fill3.Color : Ink.Main.Fill3.Color;
    }

    /// <summary>Знак и имя слева, поиск посередине</summary>
    private void Strip() {
        bool Plain() => !app.Router.Player && !app.Router.Party && !app.Router.Immersive;
        strip.Children.Add(Row(10, Glyph(18), Txt(Places.Name, 13, Weight.Medium, Ink.Text2, 1)).Left().Mid().Margin(left: 20).ShowIf(() => app.Phase != Phase.Ready || Plain()));
        strip.Children.Add(Live(() => (on: app.Phase == Phase.Ready && Plain(), Words.Version), k => {
            search = null;
            if (!k.on) { App.Later(Hole); return null; }
            var s = SearchBox.Make(app).Size(440, 32).Center().Mid();
            s.Loaded += (_, _) => Hole(); s.SizeChanged += (_, _) => Hole();
            // Место под знак и кнопки окна остаётся всегда
            // Полоса после плеера собирается заново, а её размер прежний: события не будет, ширину берём сразу
            void Fit(double all) { if (all > 0) s.Width = Math.Clamp(all - 520, 180, 440); }
            Fit(strip.ActualWidth);
            strip.SizeChanged += (_, e) => { Fit(e.NewSize.Width); Hole(); };
            search = s;
            return s;
        }));
    }
    /// <summary>В поле поиска щёлкают мышью, а не двигают за него окно</summary>
    private void Hole() {
        if (Content?.XamlRoot is not { } root) return;
        var all = new List<RectInt32>();
        if (search is { IsLoaded: true, ActualWidth: > 0 } s) {
            var (p, d) = (s.TransformToVisual(null).TransformPoint(new(0, 0)), root.RasterizationScale);
            all.Add(new((int)(p.X * d), (int)(p.Y * d), (int)(s.ActualWidth * d), (int)(s.ActualHeight * d)));
        }
        InputNonClientPointerSource.GetForWindowId(AppWindow.Id).SetRegionRects(NonClientRegionKind.Passthrough, [.. all]);
    }

    public void Vanish() { AppWindow.Hide(); front.Value = open.Value = Active = false; Tell(); }
    /// <summary>Показать окно, где бы оно ни было: из-под других, свёрнутое или спрятанное к часам</summary>
    public void Summon() {
        if (App.Now.Args["steps"] != null) { Under(); return; }
        AppWindow.Show();
        if (widen) { widen = false; (AppWindow.Presenter as OverlappedPresenter)?.Maximize(); }
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } p) p.Restore();
        front.Value = open.Value = true;
        Activate();
        SetForegroundWindow(WinRT.Interop.WindowNative.GetWindowHandle(this));
        Tell();
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool SetForegroundWindow(nint window);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern nint GetForegroundWindow();
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool SetWindowPos(nint window, nint after, int x, int y, int w, int h, uint flags);
    /// <summary>Показать под всеми окнами, не забирая ввод: для проверок</summary>
    public void Under() {
        // Без Activate содержимое не появляется вовсе, поэтому ввод сразу возвращаем тому, у кого он был
        var (me, was) = (WinRT.Interop.WindowNative.GetWindowHandle(this), GetForegroundWindow());
        SetWindowPos(me, 1, 0, 0, 0, 0, 0x13);
        Activate();
        SetWindowPos(me, 1, 0, 0, 0, 0, 0x13);
        if (was != 0 && was != me) SetForegroundWindow(was);
        front.Value = open.Value = true;
        Tell();
    }

    /// <summary>Назад: сначала закрывается то, что поверх</summary>
    public bool Back() {
        var r = app.Router;
        if (sheets.Back()) return true;
        if (r.Party) { r.Party = false; return true; }
        if (r.Player) { r.Player = false; return true; }
        return r.Back();
    }
    // Клавиши — как на Mac, только Ctrl вместо ⌘

    private bool Pressed(VirtualKey key, bool typing) {
        static bool Down(VirtualKey k) => InputKeyboardSource.GetKeyStateForCurrentThread(k).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        var (ctrl, shift, alt) = (Down(VirtualKey.Control), Down(VirtualKey.Shift), Down(VirtualKey.Menu));
        // Правый Alt на европейских раскладках приходит вместе с Ctrl: это буква, а не клавиша приложения
        return !(Down(VirtualKey.RightMenu) && ctrl) && Does(key, ctrl, shift, alt, typing);
    }
    /// <summary>Нажатие для проверок: тот же путь, что у клавиатуры</summary>
    public bool Press(VirtualKey key, bool ctrl, bool shift, bool alt) => Does(key, ctrl, shift, alt, true) || Does(key, ctrl, shift, alt, false);
    private bool Does(VirtualKey key, bool ctrl, bool shift, bool alt, bool typing) {
        var (r, p) = (app.Router, app.Player);
        var write = FocusManager.GetFocusedElement(Content.XamlRoot) is TextBox or PasswordBox or RichEditBox;
        if (typing && !ctrl && !alt && !write && !sheets.Any && !r.Player && !r.Party && Local?.Invoke(key) == true) return true;
        if (typing) {
            // То, что работает и из поля ввода
            switch (key) {
                case VirtualKey.Escape: if (sheets.Back()) return true; if (Full) { Full = false; return true; } if (r.Party || r.Player) return Back(); if (r.Immersive) return r.Pop(); return false;
                case VirtualKey.F11: Full = !Full; return true;
                case VirtualKey.GoBack: return Back();
                case VirtualKey.Left when alt && !ctrl: return Back();
                case VirtualKey.Right when alt && !ctrl: return r.Forward();
            }
            if (!ctrl || app.Phase != Phase.Ready || write && key is VirtualKey.Left or VirtualKey.Right or VirtualKey.Up or VirtualKey.Down) return false;
            if (alt) switch (key) {
                case VirtualKey.L: Pane(PlayerPane.Lyrics); return true;
                case VirtualKey.U: Pane(PlayerPane.Queue); return true;
                case VirtualKey.B: app.Prefs.Sidebar = !app.Prefs.Sidebar; return true;
                default: return false;
            }
            if (sheets.Any) return false;
            switch (key) {
                case VirtualKey.N: r.Sheet = shift ? new Sheet.NewFolder() : new Sheet.NewPlaylist(); return true;
                case VirtualKey.F or VirtualKey.K: r.ClosePlayer(); r.FocusSearch++; return true;
                case VirtualKey.Number1: r.ClosePlayer(); r.Tab = Tab.Home; r.Home(); return true;
                case VirtualKey.Number2: r.ClosePlayer(); r.Tab = Tab.Library; r.Home(); return true;
                case VirtualKey.Number3: r.ClosePlayer(); r.Tab = Tab.Friends; r.Home(); return true;
                case VirtualKey.M when shift: App.Now.Mini.Toggle(); return true;
                case VirtualKey.Enter: if (p.Track != null) r.Player = !r.Player; return true;
                case VirtualKey.Right: p.Next(); return true;
                case VirtualKey.Left: p.Previous(); return true;
                case VirtualKey.Up: p.Volume(p.Now.Volume + 0.1); return true;
                case VirtualKey.Down: p.Volume(p.Now.Volume - 0.1); return true;
                case (VirtualKey)0xDB: return r.Back();
                case (VirtualKey)0xDD: return r.Forward();
                case (VirtualKey)0xBC: r.Go(new Route.Settings()); return true;
                case VirtualKey.Q: App.Now.Quit(); return true;
            }
            return false;
        }
        // Одиночные буквы — только когда не пишут и клавишу не забрал элемент под фокусом
        if (ctrl || alt || write || sheets.Any || app.Phase != Phase.Ready) return false;
        switch (key) {
            case VirtualKey.Space: p.PlayPause(); return true;
            case VirtualKey.Right when shift: p.Next(); return true;
            case VirtualKey.Left when shift: p.Previous(); return true;
            case VirtualKey.L: if (p.Track != null && !r.Immersive) p.Like(); return true;
            case VirtualKey.S: if (!p.Wave.Active) p.Shuffle(); return true;
            case VirtualKey.R: p.Loop(); return true;
            default: return false;
        }
    }
    /// <summary>Под экранами: здесь собираются картинки (Snap)</summary>
    public Grid Behind { get; private set; } = new();
    /// <summary>Клавиши экрана во весь экран: итоги, «Открытия»</summary>
    public Func<VirtualKey, bool>? Local { get; set; }
    private void Pane(PlayerPane pane) { if (app.Player.Track == null) return; var r = app.Router; if (r.Player && r.Pane == pane) r.Player = false; else { r.Pane = pane; r.Player = true; } }

    /// <summary>Развернуть спрятанное окно — значит показать его: ждём, пока попросят</summary>
    private bool widen;
    private void Restore(bool quiet) {
        var p = (OverlappedPresenter)AppWindow.Presenter;
        Least();
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        if (app.Prefs.Store["window"].Str()?.Split(',').Select(s => int.TryParse(s, out var n) ? n : 0).ToArray() is [var x, var y, var w, var h, var max] && w > 0 && DisplayArea.GetFromRect(new(x, y, w, h), DisplayAreaFallback.None) != null) {
            var was = Dots;
            AppWindow.MoveAndResize(new RectInt32(x, y, w, h));
            // Место — на экране с другим масштабом: переезд пересчитал размер, а наименьший остался от прежнего экрана
            if (Dots != was) { Least(); AppWindow.MoveAndResize(new RectInt32(x, y, w, h)); }
            if (max == 1) { if (quiet) widen = true; else p.Maximize(); }
        } else {
            var (w0, h0) = (Math.Min(area.Width, (int)(1280 * Dots)), Math.Min(area.Height, (int)(820 * Dots)));
            AppWindow.MoveAndResize(new RectInt32(area.X + (area.Width - w0) / 2, area.Y + (area.Height - h0) / 2, w0, h0));
        }
    }
    /// <summary>Наименьший размер окна. Система считает его в точках экрана, а не в наших: на масштабе 150 % их в полтора раза больше</summary>
    private void Least() { if (usual is OverlappedPresenter p) (p.PreferredMinimumWidth, p.PreferredMinimumHeight) = ((int)(760 * Dots), (int)(560 * Dots)); }
    /// <summary>Точек экрана в одной нашей. До первого кадра XamlRoot ещё молчит</summary>
    public double Dots => GetDpiForWindow(WinRT.Interop.WindowNative.GetWindowHandle(this)) / 96.0;
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern uint GetDpiForWindow(nint window);
    public void Keep() {
        if (AppWindow.Presenter is not OverlappedPresenter p || p.State == OverlappedPresenterState.Minimized || !open.Value) return;
        var max = p.State == OverlappedPresenterState.Maximized;
        // Развёрнутое помнит и свой обычный размер
        var was = app.Prefs.Store["window"].Str()?.Split(',');
        app.Prefs.Store["window"] = max && was is { Length: 5 } ? string.Join(',', [.. was[..4], "1"]) : $"{AppWindow.Position.X},{AppWindow.Position.Y},{AppWindow.Size.Width},{AppWindow.Size.Height},{(max ? 1 : 0)}";
    }
}
