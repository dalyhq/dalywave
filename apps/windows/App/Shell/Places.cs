namespace DalyWave;

/// <summary>Кто мы и где лежит наше. У выпуска — папки, вход и автозапуск прежнего приложения; у сборки для разработки всё своё, как `rest.daly.wave.dev` на Mac</summary>
static class Places {
#if SHIPPED
    public static readonly bool Shipped = true;
    public const string Id = "rest.daly.wave", Name = "DalyWave";
#else
    public static readonly bool Shipped = false;
    public const string Id = "rest.daly.wave.dev", Name = "DalyWave Dev";
#endif
    public static string? Env(string name) => Environment.GetEnvironmentVariable(name) is { Length: > 0 } v ? v : null;
    /// <summary>Проверкам — отдельная папка: свои данные им не мешают</summary>
    private static readonly string? own = Shipped ? null : Env("DW_HOME");
    public static readonly bool Checking = own != null;
    /// <summary>Проверка в своей папке: реестр и записи Windows не трогает</summary>
    public static readonly bool Apart = own != null && Env("DW_SYSTEM") == null;
    private static string Under(Environment.SpecialFolder f, string name) => Path.Combine(Environment.GetFolderPath(f), name);

    /// <summary>База, загрузки и настройки: `%APPDATA%\rest.daly.wave`</summary>
    public static readonly string Data = own ?? Under(Environment.SpecialFolder.ApplicationData, Id);
    public static readonly string Cache = own == null ? Under(Environment.SpecialFolder.LocalApplicationData, Id) : Path.Combine(own, "cache");
    /// <summary>Загрузчик и журналы: `%LOCALAPPDATA%\DalyWave`</summary>
    public static readonly string Work = own == null ? Under(Environment.SpecialFolder.LocalApplicationData, Shipped ? "DalyWave" : "DalyWave Dev") : Path.Combine(own, "work");
    public static readonly string Logs = Path.Combine(Work, "logs");
    /// <summary>Папка самого приложения</summary>
    public static readonly string App = AppContext.BaseDirectory;
    public static string Asset(string name) => Path.Combine(App, "Assets", name);
    public static string Version => typeof(Places).Assembly.GetName().Version is { } v ? $"{v.Major}.{v.Minor}.{v.Build}" : "0.0.0";
}
