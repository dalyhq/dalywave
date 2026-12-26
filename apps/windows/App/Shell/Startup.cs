using Microsoft.Win32;

namespace DalyWave;

/// <summary>Запуск при входе в Windows: без окна, только значок у часов</summary>
static class Startup {
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run", Approved = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", Name = Places.Name;
    /// <summary>У проверки автозапуск только на словах</summary>
    private static bool pretend;
    private static string Line => $"\"{Environment.ProcessPath}\" --tray";

    public static bool On { get { if (Places.Apart) return pretend; using var k = Registry.CurrentUser.OpenSubKey(Run); return k?.GetValue(Name) != null; } }
    /// <summary>Человек выключил нас в параметрах Windows: решение его, сами мы его не отменяем</summary>
    public static bool Blocked { get { if (Places.Apart) return false; using var k = Registry.CurrentUser.OpenSubKey(Approved); return k?.GetValue(Name) is byte[] { Length: > 0 } b && (b[0] & 1) != 0; } }
    public static void Set(bool on) {
        if (Places.Apart) { pretend = on; return; }
        using var k = Registry.CurrentUser.CreateSubKey(Run);
        if (on) k.SetValue(Name, Line); else k.DeleteValue(Name, false);
    }
    /// <summary>Приложение переехало в другую папку — запись едет за ним</summary>
    public static void Tidy() { if (!Places.Apart && On) { using var k = Registry.CurrentUser.CreateSubKey(Run); if (k.GetValue(Name) as string != Line) k.SetValue(Name, Line); } }
}
