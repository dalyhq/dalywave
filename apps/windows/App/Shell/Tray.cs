using System.Runtime.InteropServices;
using DalyWave.Ui;

namespace DalyWave;

/// <summary>Значок у часов: нажатие открывает окно, правая кнопка — что играет, управление, загрузчик и выход. Невидимое окно ловит нажатия и перезапуск проводника</summary>
sealed class Tray : IDisposable {
    private const int Message = 0x8001;
    private readonly AppModel app;
    private readonly Proc proc;
    private readonly uint reborn = RegisterWindowMessage("TaskbarCreated");
    private readonly IntPtr window;
    private readonly Owner owner;
    private readonly IntPtr icon;
    private bool wanted = true, shown;
    private string tip = "";

    public Tray(AppModel app) {
        this.app = app;
        proc = Heard;
        var look = new Class { Size = Marshal.SizeOf<Class>(), Proc = Marshal.GetFunctionPointerForDelegate(proc), Instance = GetModuleHandle(null), Name = "DalyWaveTray" };
        RegisterClassEx(ref look);
        window = CreateWindowEx(0, look.Name, "DalyWave", 0, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, look.Instance, IntPtr.Zero);
        var size = Math.Max(16, GetSystemMetricsForDpi(49, GetDpiForSystem()));
        icon = LoadImage(IntPtr.Zero, Places.Asset("DalyWave.ico"), 1, size, size, 0x10);
        // Под курсором — что играет
        owner = new Owner(null, () => Effect(() => app.Player.Track is { } x ? $"{x.FullTitle} — {x.ArtistLine}" : Places.Name, t => { tip = t; Tell(shown ? 1 : 0); }));
    }
    private async void Tell(int what) {
        // При входе в Windows часов ещё может не быть: пробуем, пока не появятся
        for (var i = 0; wanted && i < 30; i++) {
            var d = Data();
            if (Shell_NotifyIcon(what, ref d)) { if (what == 0) { shown = true; d.Version = 4; Shell_NotifyIcon(4, ref d); } return; }
            if (what == 1) { what = 0; continue; }
            await Task.Delay(2000);
            if (shown) return;
        }
    }
    private void Hide() { if (!shown) return; shown = false; var d = Data(); Shell_NotifyIcon(2, ref d); }
    // MESSAGE | ICON | TIP | SHOWTIP
    private Icon Data() => new() { Size = Marshal.SizeOf<Icon>(), Window = window, Id = 1, Flags = 0x87, Callback = Message, Picture = icon, Tip = tip.Length > 127 ? tip[..127] : tip, Info = "", Title = "" };

    private IntPtr Heard(IntPtr w, uint m, IntPtr a, IntPtr b) {
        // Ошибка, вышедшая отсюда в Windows, закрыла бы приложение
        try {
            if (m == reborn && reborn != 0) { shown = false; if (wanted) Tell(0); }
            else if (m == Message) switch ((int)(b.ToInt64() & 0xFFFF)) {
                case 0x400 or 0x401: App.Later(App.Now.Mini.Shown ? App.Now.Mini.Close : App.Now.Window.Summon); break;
                case 0x7B: Choose((short)(a.ToInt64() & 0xFFFF), (short)(a.ToInt64() >> 16 & 0xFFFF)); break;
            }
        } catch (Exception e) { App.Log(e); }
        return DefWindowProc(w, m, a, b);
    }
    /// <summary>Меню Windows, а не своё: своё без открытого окна показать негде</summary>
    private void Choose(int x, int y) {
        var (runs, menu, p, c) = (new List<Action?>(), CreatePopupMenu(), app.Player, app.Computer);
        void Line(string? text, Action? run = null, IntPtr to = 0) { runs.Add(run); AppendMenu(to == 0 ? menu : to, text == null ? 0x800u : run == null ? 0x3u : 0, (nuint)runs.Count, text?.Replace("&", "&&")); }
        if (app.Phase == Phase.Ready) {
            if (c.UpdateReady) { Line(L("mac.updateReady"), c.Install); Line(null); }
            if (p.Track is { } now) { Line($"{now.FullTitle} — {now.ArtistLine}"); }
            Line(L(p.IsPlaying ? "common.pause" : "common.play"), p.PlayPause);
            if (p.Track != null) { Line(L("mac.next"), p.Next); Line(L("mac.previous"), p.Previous); }
            Line(null);
        }
        Line(L("mac.show"), App.Now.Mini.Shown ? App.Now.Mini.Close : App.Now.Window.Summon);
        if (app.Phase == Phase.Ready) Line(L("mac.mini"), App.Now.Mini.Toggle);
        if (c.Downloader is { } d && d.Flag("enabled") == true) {
            const string key = "components.shell.DownloaderSettings.";
            var inside = CreatePopupMenu();
            Line(c.DownloaderLine, null, inside); Line(null, null, inside);
            var stopped = d.Flag("paused") == true;
            if (d.Flag("canPause") == true) Line(L(key + (stopped ? "resume" : "pause")), () => c.Call("downloader.setPaused", new JsonObject { ["paused"] = !stopped }, key + "failed"), inside);
            Line(L(key + "log"), () => c.Call("downloader.openLog", null, key + "failed"), inside);
            AppendMenu(menu, 0x10, (nuint)inside, L(key + "titlePc"));
        }
        Line(null);
        Line(L("mac.quit"), App.Now.Quit);
        // Иначе меню не закроется от нажатия мимо
        SetForegroundWindow(window);
        var picked = TrackPopupMenuEx(menu, 0x100 | 0x80 | 0x2 | (uint)(GetSystemMetrics(40) != 0 ? 0x8 : 0), x, y, window, IntPtr.Zero);
        PostMessage(window, 0, 0, 0);
        DestroyMenu(menu);
        if (picked > 0 && picked <= runs.Count && runs[picked - 1] is { } run) App.Later(run);
    }
    /// <summary>Что было бы в меню — для проверок</summary>
    public bool Alive => shown;
    public void Dispose() { owner.Dispose(); wanted = false; Hide(); if (icon != IntPtr.Zero) DestroyIcon(icon); DestroyWindow(window); }

    private delegate IntPtr Proc(IntPtr window, uint message, IntPtr a, IntPtr b);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Class { public int Size; public uint Style; public IntPtr Proc; public int More, Extra; public IntPtr Instance, Icon, Cursor, Back; public string? Menu; public string Name; public IntPtr Small; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Icon {
        public int Size; public IntPtr Window; public int Id, Flags, Callback; public IntPtr Picture;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public int State, Mask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info;
        public int Version;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Title;
        public int Kind; public Guid Item; public IntPtr Balloon;
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, EntryPoint = "Shell_NotifyIconW")] private static extern bool Shell_NotifyIcon(int what, ref Icon data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "RegisterClassExW")] private static extern ushort RegisterClassEx(ref Class look);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "CreateWindowExW")] private static extern IntPtr CreateWindowEx(int ex, string name, string title, int style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr more);
    [DllImport("user32.dll", EntryPoint = "DefWindowProcW")] private static extern IntPtr DefWindowProc(IntPtr window, uint message, IntPtr a, IntPtr b);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "RegisterWindowMessageW")] private static extern uint RegisterWindowMessage(string name);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, EntryPoint = "GetModuleHandleW")] private static extern IntPtr GetModuleHandle(string? name);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "LoadImageW")] private static extern IntPtr LoadImage(IntPtr instance, string name, uint kind, int w, int h, uint flags);
    [DllImport("user32.dll")] private static extern bool DestroyIcon(IntPtr icon);
    [DllImport("user32.dll")] private static extern bool DestroyWindow(IntPtr window);
    [DllImport("user32.dll")] private static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] private static extern int GetSystemMetricsForDpi(int what, uint dpi);
    [DllImport("user32.dll")] private static extern int GetSystemMetrics(int what);
    [DllImport("user32.dll")] private static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll")] private static extern bool DestroyMenu(IntPtr menu);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "AppendMenuW")] private static extern bool AppendMenu(IntPtr menu, uint flags, nuint id, string? text);
    [DllImport("user32.dll")] private static extern int TrackPopupMenuEx(IntPtr menu, uint flags, int x, int y, IntPtr window, IntPtr limits);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll", EntryPoint = "PostMessageW")] private static extern bool PostMessage(IntPtr window, uint message, nint a, nint b);
}
