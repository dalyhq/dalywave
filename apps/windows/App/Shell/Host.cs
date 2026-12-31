using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Windows.Networking.Connectivity;

namespace DalyWave;

/// <summary>Ответы Windows ядру: сеть, наушники, простой компьютера, учётные данные. Спрашивают из потоков ядра</summary>
sealed class Host : ICoreHost {
    private volatile bool headphones;

    public static JsonObject Config(Prefs prefs) {
        Directory.CreateDirectory(Places.Data);
        // Прежние настройки читаются первыми: среди них язык, а на нём подписи для ядра
        var legacy = Legacy.Read(prefs);
        return new JsonObject {
            ["dataDir"] = Places.Data, ["configDir"] = Places.Data, ["logDir"] = Places.Logs, ["platform"] = "windows", ["kind"] = Portable ? "laptop" : "desktop", ["version"] = Places.Version, ["deviceName"] = Environment.MachineName,
            ["defaultServer"] = Places.Shipped ? null : Places.Env("DALYWAVE_DEFAULT_SERVER"), ["demoServer"] = Places.Shipped ? null : Places.Env("DALYWAVE_DEMO_SERVER"),
            ["strings"] = ForCore(), ["locale"] = Code, ["volumeCap"] = !Places.Shipped && double.TryParse(Places.Env("DW_VOLUME"), System.Globalization.CultureInfo.InvariantCulture, out var v) ? v : null,
            ["legacy"] = legacy, ["desktop"] = Desktop(),
        };
    }
    /// <summary>Чем ядро ведёт службы компьютера (docs/native/desktop.md). Чего в сборке нет, того нет и в настройках</summary>
    private static JsonObject Desktop() {
        var o = new JsonObject { ["fetcherDir"] = Path.Combine(Places.Work, "fetcher"), ["fetcherLog"] = Path.Combine(Places.Logs, "fetcher.log"), ["cacheDir"] = Places.Cache };
        // Проверка не подменяет статус человека, за чьим компьютером она идёт
        if (!Places.Checking || Places.Env("DW_DISCORD") != null) o["discordClientId"] = "1570333340383445002";
        void Add(string key, string? path) { if (File.Exists(path)) o[key] = path; }
        Add("fetcherPath", Places.Shipped ? null : Places.Env("DW_FETCHER"));
        if (o["fetcherPath"] == null) Add("fetcherPath", Path.Combine(Places.App, "dalywave-fetcher.exe"));
        // Домашний агент один на все приложения Daly; у сборки для разработки он свой
        if (!Places.Shipped) o["sharedDir"] = Places.Env("DW_SHARED") ?? Path.Combine(Places.Work, "daly");
        // Сборка для разработки сама себя не обновляет
        if (Places.Shipped) Add("appPath", Environment.ProcessPath);
        else if (Places.Env("DW_UPDATE_SERVER") is { } u) { o["updateServer"] = u; Add("appPath", Environment.ProcessPath); }
        return o;
    }

    public void Attach(AppModel app) {
        NetworkChange.NetworkAddressChanged += (_, _) => app.Core.Signal("network");
        NetworkChange.NetworkAvailabilityChanged += (_, _) => app.Core.Signal("network");
        app.Player.Changed += () => headphones = app.Player.Output?.Kind is "headphones" or "bluetooth";
        // Экран заблокирован давно, а к телефону подключили наушники — «Продолжить здесь?»
        SystemEvents.SessionSwitch += (_, e) => {
            if (e.Reason is SessionSwitchReason.SessionLock or SessionSwitchReason.SessionUnlock) app.Core.Send("connect.locked", new JsonObject { ["on"] = e.Reason == SessionSwitchReason.SessionLock });
        };
    }

    public JsonNode? Ask(string what, JsonNode? args) => what switch {
        "network" => Network(), "headphones" => headphones, "idle" => Idle(), "systemDownloads" => false, "backup.exclude" => null,
        _ => Vault.Answer(what, args),
    };
    /// <summary>`wifi` — можно качать; платная связь (раздача с телефона) — `cellular`</summary>
    private static string Network() {
        if (!NetworkInterface.GetIsNetworkAvailable()) return "none";
        try { return NetworkInformation.GetInternetConnectionProfile()?.GetConnectionCost()?.NetworkCostType is NetworkCostType.Fixed or NetworkCostType.Variable ? "cellular" : "wifi"; } catch (COMException) { return "wifi"; }
    }
    private static double Idle() { var i = new Input { Size = 8 }; return GetLastInputInfo(ref i) ? unchecked((uint)Environment.TickCount - i.Time) : 0; }
    private static bool Portable => GetSystemPowerStatus(out var p) && p.Battery is not (128 or 255);

    /// <summary>Открыть адрес в браузере человека</summary>
    public static void Browse(string url) {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var u) || u.Scheme is not ("https" or "http")) return;
        // Проверкам браузер не нужен: адрес входа забирают из журнала
        if (!Places.Shipped && Places.Env("DW_NO_BROWSER") != null) { Checks.Address = url; return; }
        try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(u.AbsoluteUri) { UseShellExecute = true })?.Dispose(); } catch (System.ComponentModel.Win32Exception e) { App.Log(e); }
    }

    private struct Input { public int Size; public uint Time; }
    private struct Power { public byte Line, Battery, Percent, Saver; public int Left, Full; }
    [DllImport("user32.dll")] private static extern bool GetLastInputInfo(ref Input i);
    [DllImport("kernel32.dll")] private static extern bool GetSystemPowerStatus(out Power p);
}
