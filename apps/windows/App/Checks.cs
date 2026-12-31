using System.Runtime.InteropServices.WindowsRuntime;
using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;

namespace DalyWave;

/// <summary>
/// Проверка без мыши: `DalyWave.exe --steps "wait:2 tab:library shot:library open:/album/1 tap:Слушать size:900x700 shot:narrow" --out C:\shots`.
/// Снимок делает само приложение, поэтому волны и меню на нём не видно: для них — `grab`. В выпуске проверок нет.
/// </summary>
static class Checks {
    /// <summary>Адрес, который приложение открыло бы в браузере (`DW_NO_BROWSER`)</summary>
    public static string? Address { get; set; }
    public static async void Begin(App app) {
        if (Places.Shipped) return;
        if (app.Args["steps"] is not { Length: > 0 } steps) return;
        var dir = app.Args["out"] is { Length: > 0 } o ? o : Path.Combine(Places.Data, "shots");
        Directory.CreateDirectory(dir);
        var log = new StreamWriter(Path.Combine(dir, "log.txt")) { AutoFlush = true };
        for (var i = 0; i < 100 && app.Model.Phase == Phase.Starting; i++) await Task.Delay(100);
        await Task.Delay(1200);
        foreach (var step in steps.Split(' ', StringSplitOptions.RemoveEmptyEntries)) {
            // Пробел внутри шага — подчёркивание
            var (name, arg) = step.Split(':', 2) is [var a, var b] ? (a, b.Replace('_', ' ')) : (step, "");
            try { log.WriteLine($"{step}: {await Do(app, name, arg, dir)}"); } catch (Exception e) { log.WriteLine($"{step}: ОШИБКА {e}"); }
        }
        log.Dispose();
        // Тем же путём, что и человек: выход при открытом плеере — тоже проверка
        app.Quit();
    }
    private static async Task<string> Do(App app, string name, string arg, string dir) {
        switch (name) {
            case "wait": await Task.Delay(TimeSpan.FromSeconds(double.Parse(arg, System.Globalization.CultureInfo.InvariantCulture))); return "ждали";
            case "size": var s = arg.Split('x'); var d = app.Window.Dots; app.Window.AppWindow.ResizeClient(new((int)(int.Parse(s[0]) * d), (int)(int.Parse(s[1]) * d))); await Task.Delay(500); return "размер";
            case "tab": app.Model.Router.ClosePlayer(); app.Model.Router.Tab = arg switch { "library" => Tab.Library, "friends" => Tab.Friends, "search" => Tab.Search, _ => Tab.Home }; await Task.Delay(900); return "раздел";
            case "open": app.Model.Visit(arg); await Task.Delay(1500); return "экран";
            case "sheet": app.Model.Router.Sheet = arg switch { "devices" => new Sheet.Devices(), "wave" => new Sheet.WaveSettings(), "sleep" => new Sheet.Sleep(), "jam" => new Sheet.Jam(), "eq" => new Sheet.Equalizer(), "invite" => new Sheet.Invite(), "playlist" => new Sheet.NewPlaylist(), "folder" => new Sheet.NewFolder(), "add" => new Sheet.AddToPlaylist([app.Model.Player.Track!]), "credits" => new Sheet.Credits(app.Model.Player.Track!), "why" => new Sheet.Why(app.Model.Player.Track!), "report" => new Sheet.Report(app.Model.Player.Track!), "problem" => new Sheet.Problem(), "story" => new Sheet.Story(app.Model.Player.Track!), _ => null }; await Task.Delay(1500); return "окно";
            case "page": app.Model.Router.Go(new Route.Page(Enum.Parse<SettingsPage>(arg, true))); await Task.Delay(1200); return "настройки";
            case "player": app.Model.Router.Pane = Enum.Parse<PlayerPane>(arg, true); app.Model.Router.Player = true; await Task.Delay(1800); return "плеер";
            case "link": app.Model.Open(arg); await Task.Delay(1500); return "ссылка";
            case "key": { var (mod, k) = arg.LastIndexOf('+') is > 0 and var i ? (arg[..i].ToLowerInvariant(), arg[(i + 1)..]) : ("", arg); return app.Window.Press(Enum.Parse<Windows.System.VirtualKey>(k, true), mod.Contains("ctrl"), mod.Contains("shift"), mod.Contains("alt")) ? "сработало" : "мимо"; }
            case "mini": app.Mini.Toggle(); await Task.Delay(1200); return app.Mini.Shown ? "мини-плеер" : "главное окно";
            case "state": { var p = app.Model.Player; var r2 = app.Model.Router; return $"играет={p.IsPlaying} трек={p.Track?.Title} место={p.PositionMs:0} отрывок={p.Now.Preview} источник={p.Context?.Type}/{p.Context?.Id} «{p.Context?.Title}» раздел={r2.Tab.Kind} экран={r2.Path(r2.Tab)[^1].Route} плеер={r2.Player} вечеринка={r2.Party} адрес={Address != null}"; }
            // Сидит ли человек за компьютером: от этого зависит, можно ли показать окно поверх
            case "idle": { var li = new Last { Size = 8 }; GetLastInputInfo(ref li); return $"без ввода {(Environment.TickCount64 - li.Time) / 1000} с"; }
            // Монитор уснул — Windows ничего не рисует, и снимок выходит чёрным. Мышь при этом стоит на месте
            case "wake": SetThreadExecutionState(0x80000003); mouse_event(1, 0, 0, 0, 0); await Task.Delay(2500); return "экран включён";
            case "top": SetWindowPos(WinRT.Interop.WindowNative.GetWindowHandle(app.Window), arg == "off" ? -2 : -1, 0, 0, 0, 0, 0x13); await Task.Delay(400); return "поверх";
            case "theme": app.Model.Prefs.Theme = Enum.Parse<Theme>(arg, true); await Task.Delay(700); return arg;
            // Карточка Windows над громкостью: что в ней и слушаются ли клавиши. `media`, `media:pause`
            case "media": {
                var all = await Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
                var title = app.Model.Player.Track?.FullTitle;
                foreach (var m in all.GetSessions()) {
                    var about = await m.TryGetMediaPropertiesAsync();
                    // Чужие плееры не трогаем и не называем
                    if (about.Title != title || about.Artist != app.Model.Player.Track?.ArtistLine) continue;
                    var done = arg switch { "pause" => await m.TryPauseAsync(), "play" => await m.TryPlayAsync(), "next" => await m.TrySkipNextAsync(), "previous" => await m.TrySkipPreviousAsync(), "seek" => await m.TryChangePlaybackPositionAsync(TimeSpan.FromSeconds(30).Ticks), _ => true };
                    await Task.Delay(900);
                    var (time, i) = (m.GetTimelineProperties(), m.GetPlaybackInfo());
                    return $"{arg} принято={done}; «{about.Title}» {about.Artist} / {about.AlbumTitle}, обложка={about.Thumbnail != null}, {i.PlaybackStatus}, {time.Position.TotalSeconds:0}/{time.EndTime.TotalSeconds:0} с, вперёд={i.Controls.IsNextEnabled}";
                }
                throw new("нашей карточки нет");
            }
            // Крестик окна: музыка играет дальше, окно прячется к часам
            case "close": PostMessage(WinRT.Interop.WindowNative.GetWindowHandle(app.Window), 0x10, 0, 0); await Task.Delay(800); return $"видно={app.Window.AppWindow.IsVisible}";
            case "front": app.Window.AppWindow.Show(false); await Task.Delay(500); return $"видно={app.Window.AppWindow.IsVisible}";
            case "startup": { var at = arg == "on"; Startup.Set(at); using var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run"); return $"{Startup.On}: {k?.GetValue(Places.Name)}"; }
            case "notices": return string.Join(" | ", (await Microsoft.Windows.AppNotifications.AppNotificationManager.Default.GetAllAsync()).Select(n => n.Payload)) is { Length: > 0 } all0 ? all0 : "нет";
            case "forget": await Microsoft.Windows.AppNotifications.AppNotificationManager.Default.RemoveAllAsync(); return "убрано";
            case "pick": Files.Chosen = [.. arg.Split('|')]; return arg;
            case "sleep": app.Model.Player.SetSleep(new JsonObject { ["mode"] = "minutes", ["ms"] = double.Parse(arg, System.Globalization.CultureInfo.InvariantCulture) * 1000 }); await Task.Delay(300); return $"до {app.Model.Player.Sleep.EndsAtMs}";
            case "tray": return app.Tray?.Alive == true ? "значок у часов есть" : throw new("значка нет");
            // Вход как у человека: адрес уходит наружу файлом, ответ возвращается вторым запуском приложения по ссылке
            case "relay": {
                for (var i = 0; i < 50 && Address == null; i++) await Task.Delay(100);
                File.WriteAllText(Path.Combine(dir, "address.part"), Address ?? throw new("адреса нет")); File.Move(Path.Combine(dir, "address.part"), Path.Combine(dir, "address.txt"), true);
                var answer = Path.Combine(dir, "answer.txt");
                for (var i = 0; i < 300 && !File.Exists(answer); i++) await Task.Delay(100);
                using (var second = System.Diagnostics.Process.Start(Environment.ProcessPath!, File.ReadAllText(answer).Trim())) { await second.WaitForExitAsync(); }
                File.Delete(answer); File.Delete(Path.Combine(dir, "address.txt"));
                await Task.Delay(3000);
                return $"{app.Model.Phase}, {(app.Model.User != null ? "вошли" : "не вошли")}";
            }
            case "back": app.Window.Back(); await Task.Delay(500); return "назад";
            case "lang": app.Model.Prefs.Locale = arg == "auto" ? null : arg; await Task.Delay(1500); return Code;
            case "tap": var t = Find(app.Window.Content, e => Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)) ?? throw new($"нет «{arg}»"); Tap(t); await Task.Delay(700); return Named(t);
            case "more": { var e = Find(app.Window.Content, e => e is Press { More: not null } && Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)) as Press ?? throw new($"нет меню у «{arg}»"); e.More!(e, null); await Task.Delay(700); return Named(e); }
            case "hide": { var n = 0; void Walk(DependencyObject o) { for (var i = 0; i < Microsoft.UI.Xaml.Media.VisualTreeHelper.GetChildrenCount(o); i++) { var c = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetChild(o, i); if (c.GetType().Name == arg) { ((UIElement)c).Visibility = Visibility.Collapsed; n++; } else Walk(c); } } Walk(app.Window.Content); await Task.Delay(300); return $"{n}"; }
            case "hit": return Hit(app.Window, Find(app.Window.Content, e => Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)) as FrameworkElement ?? throw new($"нет «{arg}»"));
            // Навели курсор — кнопка должна остаться той же самой: перестроилась — нажатие мышью в неё не попадёт
            case "steady": {
                var (bad, all) = (new List<string>(), All(app.Window.Content).OfType<Press>().ToList());
                foreach (var x in all) {
                    if (x.XamlRoot == null || !x.IsLoaded) continue;
                    x.Hover(true); await Task.Delay(30);
                    if (!x.IsLoaded) bad.Add(Named(x) is { Length: > 0 } n ? n : string.Join(" ", All(x).OfType<TextBlock>().Select(t => t.Text)));
                    x.Hover(false); await Task.Delay(10);
                }
                return bad.Count == 0 ? $"кнопок {all.Count}, все на месте" : throw new($"под курсором перестроились {bad.Count} из {all.Count}: {string.Join(", ", bad)}");
            }
            case "type": var box = Find(app.Window.Content, e => e is TextBox) as TextBox ?? throw new("нет поля"); box.Text = arg; await Task.Delay(1500); return "написано";
            // Дошла бы мышь до каждой кнопки, которую видно на экране
            case "reach": return Reach(app, app.Window.Content);
            // Меню живут в отдельных окнах: на снимке их нет, а в дереве — отдельно от экрана
            case "menu": {
                var open = VisualTreeHelper.GetOpenPopupsForXamlRoot(app.Window.Content.XamlRoot).Where(x => x.Child != null).SelectMany(x => All(x.Child)).ToList();
                if (open.Count == 0) throw new("меню не открыто");
                if (arg.Length > 0) { Tap(open.FirstOrDefault(e => e is Control && Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)) ?? open.FirstOrDefault(e => Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)) ?? throw new($"нет «{arg}»")); await Task.Delay(1000); return $"выбрано «{arg}»"; }
                return string.Join(" | ", open.OfType<TextBlock>().Select(t => t.Text).Where(t => t.Length > 0).Distinct());
            }
            // Поиск как у человека: слово по букве, стереть, следующее. `search:night|привет|Їжак_є|ночь_night_🎧`
            case "search": {
                app.Model.Router.ClosePlayer(); app.Model.Router.Tab = Tab.Search; await Task.Delay(600);
                var line = Find(app.Window.Content, e => e is TextBox) as TextBox ?? throw new("нет поля");
                bool Tabs() => Find(app.Window.Content, e => e is Press && Named(e) == L("pages.search.tracks")) != null;
                var (was, words) = (App.Faults, arg.Split('|'));
                foreach (var w in words) {
                    // Нарочно по одному char: половинки эмодзи приходят так же
                    for (var i = 1; i <= w.Length; i++) { line.Text = w[..i]; await Task.Delay(60); }
                    await Task.Delay(1200);
                    if (App.Faults > was) throw new($"«{w}»: ошибка в журнале");
                    if (app.Model.Router.Query != w || !Tabs()) throw new($"«{w}»: экран поиска не открылся");
                    if (w == words[^1]) break;
                    for (var i = w.Length - 1; i >= 0; i--) { line.Text = w[..i]; await Task.Delay(30); }
                    await Task.Delay(300);
                    if (App.Faults > was || Tabs()) throw new($"«{w}» стёрли: экран не вернулся к началу");
                }
                return $"запросов {words.Length}, ошибок нет";
            }
            // Настоящие нажатия, только внутри своего окна: `keys:ru|привет`, `<` — стереть букву
            case "keys": {
                var (to, line) = (arg.Split('|', 2), Find(app.Window.Content, e => e is TextBox) as TextBox ?? throw new("нет поля"));
                line.Focus(FocusState.Programmatic); await Task.Delay(300);
                var at = GetFocus(); if (at == 0) { SetFocus(WinRT.Interop.WindowNative.GetWindowHandle(app.Window)); line.Focus(FocusState.Programmatic); await Task.Delay(300); at = GetFocus(); }
                if (at == 0) throw new("окно не берёт ввод");
                line.SelectionStart = line.Text.Length;
                // Раскладка меняется только у нашего потока
                var (was, faults) = (GetKeyboardLayout(0), App.Faults);
                var now = LoadKeyboardLayout(to[0] switch { "ru" => "00000419", "uk" => "00020422", _ => "00000409" }, 0x80);
                ActivateKeyboardLayout(now, 0);
                foreach (var c in to[1]) {
                    var key = c == '<' ? 8 : VkKeyScanEx(c, now) & 0xFF;
                    var scan = (nint)(MapVirtualKeyEx((uint)key, 0, now) << 16 | 1);
                    PostMessage(at, 0x100, key, scan); await Task.Delay(35); PostMessage(at, 0x101, key, scan | unchecked((nint)0xC0000000)); await Task.Delay(35);
                }
                await Task.Delay(900); ActivateKeyboardLayout(was, 0);
                return App.Faults > faults ? throw new("ошибка в журнале") : $"в поле «{line.Text}»";
            }
            case "typed": return $"в поле «{(Find(app.Window.Content, e => e is TextBox) as TextBox ?? throw new("нет поля")).Text}»";
            case "scroll": var v = Find(app.Window.Content, e => e is ScrollViewer { ScrollableHeight: > 0 }) as ScrollViewer ?? throw new("нечего крутить"); v.ChangeView(null, v.VerticalOffset + double.Parse(arg), null, true); await Task.Delay(700); return $"{v.VerticalOffset}";
            // Почему элемент не там или не того размера: он и все, кто вокруг
            case "chain": { var o = new System.Text.StringBuilder(); for (var x = Find(app.Window.Content, e => Named(e).Contains(arg, StringComparison.CurrentCultureIgnoreCase)); x != null; x = VisualTreeHelper.GetParent(x)) if (x is FrameworkElement f) o.Append($"\n  {f.GetType().Name} {f.Visibility} {f.ActualWidth:0}×{f.ActualHeight:0} хочет {f.DesiredSize.Width:0}×{f.DesiredSize.Height:0}"); return o.ToString(); }
            case "tree": return "\n" + string.Join("\n", All(app.Window.Content).Select(e => (Named(e), e)).Where(x => x.Item1.Length > 0).Select(x => $"  {x.e.GetType().Name} «{x.Item1}»"));
            case "shot": await Shot(app.Window.Content, Path.Combine(dir, arg + ".png")); return "снято";
            case "minigrab": await Grab(app.Mini.Window ?? throw new("окна нет"), Path.Combine(dir, arg + ".png")); return "снято";
            case "grab": await Grab(app.Window, Path.Combine(dir, arg + ".png")); return "снято";
            default: throw new($"не знаю шага {name}");
        }
    }
    /// <summary>`drive` от ядра: команда отладки пришла через стенд</summary>
    public static void Drive(JsonNode? data) { }
    public static async Task Shot(UIElement what, string file) {
        var r = new RenderTargetBitmap();
        await r.RenderAsync(what);
        var px = await r.GetPixelsAsync();
        await Save(px.ToArray(), r.PixelWidth, r.PixelHeight, BitmapAlphaMode.Premultiplied, file);
    }
    private static async Task Save(byte[] px, int w, int h, BitmapAlphaMode alpha, string file) {
        using var f = File.Create(file);
        using var s = f.AsRandomAccessStream();
        var e = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, s);
        e.SetPixelData(BitmapPixelFormat.Bgra8, alpha, (uint)w, (uint)h, 96, 96, px);
        await e.FlushAsync();
    }
    /// <summary>Снимок окна средствами Windows: видны волна, видео и Mica. Снимается только это окно, даже если оно под чужими</summary>
    private static async Task Grab(Window window, string file) {
        var item = Windows.Graphics.Capture.GraphicsCaptureItem.TryCreateFromWindowId(new(window.AppWindow.Id.Value)) ?? throw new("окно не снимается");
        using var device = Device();
        using var pool = Windows.Graphics.Capture.Direct3D11CaptureFramePool.CreateFreeThreaded(device, Windows.Graphics.DirectX.DirectXPixelFormat.B8G8R8A8UIntNormalized, 2, item.Size);
        using var session = pool.CreateCaptureSession(item);
        session.IsCursorCaptureEnabled = false;
        try { session.IsBorderRequired = false; } catch (Exception) { }
        Windows.Graphics.Capture.Direct3D11CaptureFrame? last = null;
        var n = 0;
        pool.FrameArrived += (p, _) => { if (p.TryGetNextFrame() is { } f) { n++; Interlocked.Exchange(ref last, f)?.Dispose(); } };
        session.StartCapture();
        for (var i = 0; i < 60 && (n < 2 && i < 15 || n == 0); i++) await Task.Delay(50);
        using var frame = Interlocked.Exchange(ref last, null) ?? throw new("кадр не пришёл");
        using var map = await SoftwareBitmap.CreateCopyFromSurfaceAsync(frame.Surface, BitmapAlphaMode.Ignore);
        using var f = File.Create(file);
        using var s = f.AsRandomAccessStream();
        var e = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, s);
        e.SetSoftwareBitmap(map);
        await e.FlushAsync();
    }
    [System.Runtime.InteropServices.DllImport("d3d11.dll")] private static extern int D3D11CreateDevice(nint adapter, int driver, nint software, uint flags, nint levels, uint count, uint sdk, out nint device, nint level, nint context);
    [System.Runtime.InteropServices.DllImport("d3d11.dll")] private static extern int CreateDirect3D11DeviceFromDXGIDevice(nint dxgi, out nint device);
    private static Windows.Graphics.DirectX.Direct3D11.IDirect3DDevice Device() {
        System.Runtime.InteropServices.Marshal.ThrowExceptionForHR(D3D11CreateDevice(0, 1, 0, 0x20, 0, 0, 7, out var d, 0, 0));
        var id = new Guid("54ec77fa-1377-44e6-8c32-88fd5f44c84c");
        System.Runtime.InteropServices.Marshal.ThrowExceptionForHR(System.Runtime.InteropServices.Marshal.QueryInterface(d, in id, out var dxgi));
        System.Runtime.InteropServices.Marshal.ThrowExceptionForHR(CreateDirect3D11DeviceFromDXGIDevice(dxgi, out var made));
        System.Runtime.InteropServices.Marshal.Release(dxgi); System.Runtime.InteropServices.Marshal.Release(d);
        return WinRT.MarshalInterface<Windows.Graphics.DirectX.Direct3D11.IDirect3DDevice>.FromAbi(made);
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool PostMessage(nint window, uint what, nint a, nint b);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern void mouse_event(uint flags, int x, int y, uint data, nint extra);
    [System.Runtime.InteropServices.DllImport("kernel32.dll")] private static extern uint SetThreadExecutionState(uint flags);
    private struct Last { public uint Size, Time; }
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool GetLastInputInfo(ref Last l);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool SetWindowPos(nint window, nint after, int x, int y, int w, int h, uint flags);
    private static string Named(DependencyObject e) => e is not UIElement u ? "" : AutomationProperties.GetName(u) is { Length: > 0 } n ? n : u is TextBlock t ? t.Text : "";
    private static IEnumerable<DependencyObject> All(DependencyObject e) {
        if (e is UIElement { Visibility: Visibility.Collapsed }) yield break;
        yield return e;
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(e); i++) foreach (var x in All(VisualTreeHelper.GetChild(e, i))) yield return x;
    }
    /// <summary>Последнее подходящее: окна лежат поверх экрана и стоят позже</summary>
    private static DependencyObject? Find(DependencyObject from, Func<DependencyObject, bool> what) { var all = All(from).Where(what).ToList(); return all.FirstOrDefault(e => e is Control) ?? all.FirstOrDefault(); }
    private static string Reach(App app, UIElement where) {
        var (root, all, bad) = ((FrameworkElement)app.Window.Content, 0, new List<string>());
        foreach (var x in All(where).OfType<Press>().Where(x => x.IsEnabled && x.ActualWidth > 0)) {
            var at = x.TransformToVisual(root).TransformPoint(new(x.ActualWidth / 2, x.ActualHeight / 2));
            if (at.X < 0 || at.Y < 0 || at.X > root.ActualWidth || at.Y > root.ActualHeight) continue;
            all++;
            var under = VisualTreeHelper.FindElementsInHostCoordinates(at, root).ToList();
            if (under.OfType<Press>().FirstOrDefault() != x) bad.Add($"«{Named(x)}» {at.X:0},{at.Y:0}: {string.Join(" < ", under.Take(5).Select(e => $"{e.GetType().Name} «{Named(e)}»"))}");
        }
        return bad.Count == 0 ? $"мышь попадает во все кнопки: {all}" : throw new($"мышь не попадает в {bad.Count} из {all}:\n    {string.Join("\n    ", bad)}");
    }
    /// <summary>Дошла бы сюда мышь: `tap` нажимает в обход её. Кто лежит под курсором и чьим считает это место сама Windows</summary>
    private static string Hit(Window window, FrameworkElement e) {
        var at = e.TransformToVisual(window.Content).TransformPoint(new(e.ActualWidth / 2, e.ActualHeight / 2));
        var under = VisualTreeHelper.FindElementsInHostCoordinates(at, window.Content).Select(x => $"{x.GetType().Name} «{Named(x)}»").Take(8);
        var h = WinRT.Interop.WindowNative.GetWindowHandle(window);
        var d = window.Content.XamlRoot.RasterizationScale;
        var p = new Point { X = (int)(at.X * d), Y = (int)(at.Y * d) };
        ClientToScreen(h, ref p);
        var o = new System.Text.StringBuilder($"{e.ActualWidth:0}×{e.ActualHeight:0} в {at.X:0},{at.Y:0}; масштаб {d}; под курсором: {string.Join(" < ", under)}");
        void Ask(IntPtr w) { var name = new System.Text.StringBuilder(200); GetClassName(w, name, 200); GetWindowRect(w, out var r); o.Append($"\n    {name} {r.Left},{r.Top}–{r.Right},{r.Bottom} видно={IsWindowVisible(w)} включено={IsWindowEnabled(w)} место={SendMessage(w, 0x84, IntPtr.Zero, (IntPtr)((p.Y << 16) | (p.X & 0xFFFF)))}"); }
        Ask(h);
        EnumChildWindows(h, (w, _) => { Ask(w); return true; }, IntPtr.Zero);
        o.Append($"\n    сверху на экране: "); Ask(WindowFromPoint(p));
        return o.ToString();
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern nint GetFocus();
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern nint SetFocus(nint w);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern nint GetKeyboardLayout(uint thread);
    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] private static extern nint LoadKeyboardLayout(string id, uint flags);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern nint ActivateKeyboardLayout(nint layout, uint flags);
    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] private static extern short VkKeyScanEx(char c, nint layout);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern uint MapVirtualKeyEx(uint code, uint kind, nint layout);
    private struct Point { public int X, Y; }
    private struct Area { public int Left, Top, Right, Bottom; }
    private delegate bool Each(IntPtr w, IntPtr _);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool ClientToScreen(IntPtr w, ref Point p);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr w, out Area r);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr w);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool IsWindowEnabled(IntPtr w);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern IntPtr WindowFromPoint(Point p);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr w, Each f, IntPtr x);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] private static extern int GetClassName(IntPtr w, System.Text.StringBuilder name, int max);
    private static void Tap(DependencyObject e) {
        for (var x = e; x != null; x = VisualTreeHelper.GetParent(x)) if (x is Control c && FrameworkElementAutomationPeer.CreatePeerForElement(c) is { } p) {
            if (p.GetPattern(PatternInterface.Invoke) is IInvokeProvider i) { i.Invoke(); return; }
            if (p.GetPattern(PatternInterface.Toggle) is IToggleProvider t) { t.Toggle(); return; }
        }
        throw new("не нажимается");
    }
}
