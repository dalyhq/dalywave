using DalyWave.Ui;
using Microsoft.Win32;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;

namespace DalyWave;

/// <summary>Ссылки dalywave://… открываются здесь: так возвращается вход из браузера</summary>
static class Links {
    private const string Key = @"Software\Classes\dalywave";
    public static void Register() {
        // Проверка в своей папке чужих ссылок не забирает; сборка для разработки — только если выпуска на компьютере нет
        if (Places.Apart || Environment.ProcessPath is not { } exe) return;
        var line = $"\"{exe}\" \"%1\"";
        using (var was = Registry.CurrentUser.OpenSubKey(Key + @"\shell\open\command")) if (was?.GetValue("") is string s && (s == line || !Places.Shipped)) return;
        using var k = Registry.CurrentUser.CreateSubKey(Key);
        k.SetValue("", "URL:DalyWave"); k.SetValue("URL Protocol", "");
        using (var i = k.CreateSubKey("DefaultIcon")) i.SetValue("", $"\"{exe}\",0");
        using var c = k.CreateSubKey(@"shell\open\command");
        c.SetValue("", line);
    }
}

/// <summary>Уведомления Windows: приглашение, новый релиз, ответ друга. Окно перед глазами — хватает точки в приложении</summary>
static class Notices {
    private static bool on;
    public static void Begin(AppModel app) {
        app.Live += e => { if (e is ServerEvent.NotificationNewCase { Value: var n } && !App.Now.Window.Active) Show(n.Title, n.Body, n.Link); };
        if (Places.Apart) return;
        try {
            if (!AppNotificationManager.IsSupported()) return;
            var m = AppNotificationManager.Default;
            // Подписываются до Register: иначе нажатие запустило бы второй экземпляр
            m.NotificationInvoked += (_, e) => Pressed(app, e);
            m.Register(Places.Name, new Uri(Places.Asset("DalyWave.ico")));
            on = true;
            if (AppInstance.GetCurrent().GetActivatedEventArgs() is { Kind: ExtendedActivationKind.AppNotification, Data: AppNotificationActivatedEventArgs e }) Pressed(app, e);
        } catch (Exception e) { App.Log(e); }
    }
    private static void Pressed(AppModel app, AppNotificationActivatedEventArgs e) {
        var link = e.Arguments.TryGetValue("link", out var l) ? l : "";
        App.Later(() => { App.Now.Window.Summon(); if (link.Length > 0) app.Visit(link); });
    }
    private static void Show(string title, string? body, string? link) {
        if (!on) return;
        try {
            var b = new AppNotificationBuilder().AddArgument("link", link ?? "").AddText(title);
            if (body is { Length: > 0 }) b.AddText(body);
            // Музыка важнее звука уведомления
            AppNotificationManager.Default.Show(b.MuteAudio().BuildNotification());
        } catch (Exception e) { App.Log(e); }
    }
    public static void Stop() { if (on) try { AppNotificationManager.Default.Unregister(); } catch (Exception e) { App.Log(e); } }
}
