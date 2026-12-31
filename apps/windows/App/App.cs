using DalyWave.Ui;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.XamlTypeInfo;

namespace DalyWave;

static class Program {
    [STAThread]
    private static void Main(string[] args) {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        var a = new Args(args);
        // Обе просьбы — от установщика: окна у них нет
        if (a["quit"] != null) { Single.Quit(); return; }
        if (a["goodbye"] != null) { Single.Goodbye(); return; }
        if (!Single.First()) return;
        // Тот же ключ стоит в ярлыке: закреплённый значок и окно — одна кнопка на панели задач
        _ = SetCurrentProcessExplicitAppUserModelID(Places.Id);
        Application.Start(start => {
            SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            _ = new App(a);
        });
    }
    [System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] private static extern int SetCurrentProcessExplicitAppUserModelID(string id);
}

/// <summary>`--имя значение` из командной строки; `--имя` без значения — просто есть</summary>
sealed class Args(string[] all) {
    public string? this[string name] => Array.IndexOf(all, "--" + name) is >= 0 and var i ? i + 1 < all.Length && !all[i + 1].StartsWith("--") ? all[i + 1] : "" : null;
    /// <summary>Адрес dalywave://…, с которым приложение открыл браузер</summary>
    public string? Link => all.FirstOrDefault(a => a.StartsWith("dalywave://", StringComparison.OrdinalIgnoreCase));
}

sealed partial class App : Application, IXamlMetadataProvider {
    public static App Now { get; private set; } = null!;
    private readonly XamlControlsXamlMetaDataProvider types = new();
    private readonly DispatcherQueue queue = DispatcherQueue.GetForCurrentThread();
    public Args Args { get; }
    public AppModel Model { get; private set; } = null!;
    public MainWindow Window { get; private set; } = null!;
    public Sheets Sheets { get; private set; } = null!;
    public MiniWindow Mini { get; private set; } = null!;
    public Crashes Crashes { get; } = new();
    private Tray? tray;
    public Tray? Tray => tray;
    private MediaKeys? keys;

    public App(Args args) {
        (Now, Args) = (this, args);
        RequestedTheme = ApplicationTheme.Dark;
        UnhandledException += (_, e) => { Caught(e.Exception); e.Handled = true; };
        TaskScheduler.UnobservedTaskException += (_, e) => { Caught(e.Exception); e.SetObserved(); };
        AppDomain.CurrentDomain.UnhandledException += (_, e) => { if (e.ExceptionObject is Exception x) { Crashes.Fall(x); Log(x); } };
    }
    public IXamlType GetXamlType(Type type) => types.GetXamlType(type);
    public IXamlType GetXamlType(string fullName) => types.GetXamlType(fullName);
    public XmlnsDefinition[] GetXmlnsDefinitions() => types.GetXmlnsDefinitions();

    /// <summary>Чуть позже, в потоке окна. Звать можно из любого потока</summary>
    public static void Later(Action work) => Now.queue.TryEnqueue(() => Safe(work));
    /// <summary>Ошибку из очереди окна WinUI не отдаёт в UnhandledException, а закрывает приложение: ловим сами</summary>
    private static void Safe(Action work) { try { work(); } catch (Exception e) { Caught(e); } }
    /// <summary>Неожиданная ошибка, которую пережили</summary>
    private static void Caught(Exception e) { Now.Crashes.Hear(e); Log(e); }

    protected override void OnLaunched(LaunchActivatedEventArgs args) {
        // Не открылось — говорим и выходим: невидимый процесс мешал бы и новому запуску, и удалению
        try { Start(); } catch (Exception e) { Crashes.Fall(e); Log(e); if (Args["tray"] == null && Args["steps"] == null) MessageBox(0, e.Message, Places.Name, 0x10); Environment.Exit(1); }
    }
    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] private static extern int MessageBox(nint window, string text, string title, uint kind);
    private void Start() {
        Resources.MergedDictionaries.Add(new XamlControlsResources());
        Pulse.Later = work => queue.TryEnqueue(DispatcherQueuePriority.High, () => Safe(work));
        Owner.Failed = Caught; if (!Places.Shipped) Missing = k => Log(new KeyNotFoundException($"нет слова «{k}»"));
        // Человек мог уже перейти на другой экран, а ошибка сети — обычное дело: в журнал, не на экран
        Client.Log = line => System.Diagnostics.Debug.WriteLine(line);
        Sheets = new Sheets();
        var prefs = new Prefs(new Store(Path.Combine(Places.Data, "windows.json")));
        Speak(prefs.Locale);
        var host = new Host();
        Model = new AppModel(Host.Config(prefs), host, prefs, Later) { Browse = Host.Browse, HostEvent = Heard, Settled = () => Crashes.Send(Model) };
        Effect(() => Model.Phase == Phase.Ready ? Model.Router.Here : Steps.Word($"{Model.Phase}"), Steps.Screen);
        host.Attach(Model);
        WaveEngine.Shared.Levels = Model.Player.Levels;
        // Запустила сама Windows: окна никто не просил
        var quiet = Args["tray"] != null;
        Window = new MainWindow(Model, Sheets, quiet);
        Model.Front = Window.Summon;
        Mini = new MiniWindow(Model);
        Window.Fill();
        // Проверка не отбирает у человека клавиатуру и встаёт под его окна
        if (Args["steps"] != null) Window.Under(); else if (!quiet) Window.Activate();
        _ = Pictures.Tidy();
        Model.Library.CoverWanted = path => _ = Pictures.Data(Model.Url(path));
        _ = Begin();
        keys = new MediaKeys(Model, Window);
        tray = new Tray(Model);
        Links.Register();
        Startup.Tidy();
        Notices.Begin(Model);
        Single.Listen(c => Later(() => Asked(c)));
        Checks.Begin(this);
    }
    private async Task Begin() { await Model.Start(); if (Args.Link is { } link) Model.Open(link); }
    /// <summary>Приложение запустили ещё раз</summary>
    private void Asked(Single.Call c) {
        if (c.Quit) { Quit(); return; }
        if (c.Tray) return;
        Window.Summon();
        if (c.Link is { } link) Model.Open(link);
    }
    private void Heard(string name, JsonNode? data) {
        switch (name) {
            // Установщик уже запущен и ждёт, пока мы закроемся; новую версию он откроет сам
            case "updates.restart": Quit(); break;
            case "drive": Checks.Drive(data); break;
        }
    }

    private bool leaving;
    /// <summary>Закрыться по-человечески: досчитать прослушивание, дождаться загрузчика, поставить обновление. Окно при этом уже спрятано</summary>
    public async void Quit() {
        if (leaving) return;
        leaving = true;
        Window.Keep(); Window.Vanish(); Mini.Hide();
        tray?.Dispose(); keys?.Dispose();
        // Загрузчик с заданием закрывается до 18 с: музыка не должна играть всё это время. Чужое устройство не трогаем.
        // Ядро сообщает о паузе серверу не сразу: без ожидания он считал бы, что музыка идёт, и место уехало бы к концу трека
        if (Model.Player is { IsPlaying: true, Now.Device.Mirrored: false }) { Model.Player.Pause(); await Task.Delay(700); }
        await Task.WhenAny(Task.Run(() => { try { Model.Core.Close(); Model.Core.Stop(); } catch (Exception e) { Log(e); } }), Task.Delay(30_000));
        // Всё сохранено. Application.Exit после полного экрана и маленького окна иногда падает внутри самой WinUI, и Windows показывала бы сбой
        Environment.Exit(0);
    }

    /// <summary>Сколько неожиданных ошибок было: проверки ждут нуля</summary>
    public static int Faults => faults;
    private static int faults;
    private static readonly Lock writing = new();
    /// <summary>Неожиданные ошибки окна — рядом с журналом ядра, не больше мегабайта. Токенов и адресов в них нет</summary>
    public static void Log(Exception e) {
        Interlocked.Increment(ref faults);
        System.Diagnostics.Debug.WriteLine(e);
        try { lock (writing) { Directory.CreateDirectory(Places.Logs); var f = Path.Combine(Places.Logs, "errors.log"); if (new FileInfo(f) is { Exists: true, Length: > 1 << 20 }) File.Delete(f); File.AppendAllText(f, $"{DateTime.Now:s} {Places.Version} {e}\n\n"); } } catch (IOException) { }
    }
}
