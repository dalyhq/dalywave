using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;
using Windows.ApplicationModel.Activation;

namespace DalyWave;

/// <summary>Приложение одно на человека: второй запуск отдаёт первому свою просьбу и выходит. У проверок (`Places.Apart`) — свой экземпляр</summary>
static class Single {
    /// <summary>С чем запустили: адрес dalywave://…, `--quit`, `--tray` или просто так</summary>
    public sealed record Call(string? Link, bool Quit, bool Tray) {
        public static Call Of(string line) => new(Regex.Match(line, @"dalywave://[^\s""]+", RegexOptions.IgnoreCase) is { Success: true } m ? m.Value : null, Has(line, "quit"), Has(line, "tray"));
        private static bool Has(string line, string name) => Regex.IsMatch(line, $@"(^|\s)--{name}(\s|$)");
    }
    private static string Key => Places.Apart ? $"{Places.Id}.{Places.Data.ToLowerInvariant().Replace('\\', '.')}" : Places.Id;
    private static readonly Lock door = new();
    private static readonly List<Call> early = [];
    private static Action<Call>? listener;
    /// <summary>Держим сами: соберёт мусорщик — и просьбы перестанут приходить</summary>
    private static AppInstance? me;

    /// <summary>true — работать этому процессу. Зовут до окна</summary>
    public static bool First() {
        // Прежний мог как раз закрываться: тогда занимаем его место
        for (var i = 0; i < 3; i++) try {
            var main = AppInstance.FindOrRegisterForKey(Key);
            if (main.IsCurrent) { (me = main).Activated += (_, e) => Heard(e); return true; }
            if (Tell(main) && Alive(main.ProcessId)) return false;
        } catch (COMException) { return true; }
        return false;
    }
    /// <summary>Просит работающее приложение закрыться и ждёт. Прослушивание досчитывается, загрузчик закрывается</summary>
    public static void Quit() {
        try {
            if (AppInstance.GetInstances().FirstOrDefault(i => i.Key == Key && !i.IsCurrent) is not { } main || !Tell(main)) return;
            using var p = Process.GetProcessById((int)main.ProcessId);
            p.WaitForExit(30_000);
        } catch (Exception e) when (e is COMException or ArgumentException or InvalidOperationException) { }
    }
    private static bool Tell(AppInstance main) {
        AllowSetForegroundWindow(main.ProcessId);
        // Ждать в этом потоке нельзя: ответ приходит через него же
        try { return Task.Run(() => main.RedirectActivationToAsync(AppInstance.GetCurrent().GetActivatedEventArgs()).AsTask()).Wait(5000); } catch (AggregateException) { return false; }
    }
    private static bool Alive(uint id) { try { using var p = Process.GetProcessById((int)id); return !p.HasExited; } catch (Exception e) when (e is ArgumentException or InvalidOperationException) { return false; } }

    private static void Heard(AppActivationArguments e) {
        Call call;
        try { call = Call.Of((e.Data as ILaunchActivatedEventArgs)?.Arguments ?? (e.Data as IProtocolActivatedEventArgs)?.Uri.AbsoluteUri ?? ""); } catch (COMException) { call = new(null, false, false); }
        lock (door) if (listener == null) early.Add(call); else listener(call);
    }
    /// <summary>Окно готово: просьбы, пришедшие раньше него, — тоже сюда. `how` зовут из чужого потока</summary>
    public static void Listen(Action<Call> how) { lock (door) { listener = how; early.ForEach(how); early.Clear(); } }

    /// <summary>Перед удалением: токены, автозапуск и уведомления. Файлы убирает установщик</summary>
    public static void Goodbye() {
        void Try(Action work) { try { work(); } catch (Exception e) { Debug.WriteLine(e); } }
        Try(Vault.Wipe);
        Try(() => Startup.Set(false));
        Try(() => { if (AppNotificationManager.IsSupported()) AppNotificationManager.Default.UnregisterAll(); });
    }
    [DllImport("user32.dll")] private static extern bool AllowSetForegroundWindow(uint process);
}
