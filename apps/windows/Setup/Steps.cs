using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Threading;
using Microsoft.Win32;

namespace DalyWave.Setup;

/// <summary>Что происходит с диском и реестром. Всё — внутри профиля человека, права администратора не нужны</summary>
static class Steps {
#if SHIPPED
    private const string Name = "DalyWave", Id = "rest.daly.wave";
    private static readonly bool Shipped = true;
#else
    private const string Name = "DalyWave Dev", Id = "rest.daly.wave.dev";
    private static readonly bool Shipped = false;
#endif
    private const string Uninstall = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\" + Name, Kept = @"Software\Zakhar Stupak\" + Name, Link = @"Software\Classes\dalywave";
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run", Approved = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    private static string At(Environment.SpecialFolder f, params string[] more) => Path.Combine([Environment.GetFolderPath(f), .. more]);

    /// <summary>
    /// Папка приложения — та же, что у прежнего: значок на панели задач и автозапуск продолжают работать. В ней же лежат журналы и
    /// данные загрузчика, поэтому папка целиком не меняется никогда — только то, что положили мы.
    /// </summary>
    public static string Target { get; private set; } = "";
    private static string Exe => Path.Combine(Target, "DalyWave.exe");
    private static string List => Path.Combine(Target, "installed.txt");
    /// <summary>Что лежало в папке у прежнего приложения: списка оно не оставляло</summary>
    private static readonly string[] before = ["DalyWave.exe", "dalywave-fetcher.exe", "deno.exe", "ffmpeg.exe", "ffprobe.exe", "fpcalc.exe", "bgutil-server", "uninstall.exe"];
    private static string StartMenu => At(Environment.SpecialFolder.Programs, Name + ".lnk");
    private static string Desktop => At(Environment.SpecialFolder.DesktopDirectory, Name + ".lnk");

    public static void Find(Options o) {
        string? Said(string key, string value) { using var k = Registry.CurrentUser.OpenSubKey(key); return (k?.GetValue(value) as string)?.Trim('"') is { Length: > 3 } s && Path.IsPathRooted(s) ? s : null; }
        Target = Path.GetFullPath(o.Moved ?? o.Folder ?? Said(Kept, "") ?? Said(Uninstall, "InstallLocation") ?? At(Environment.SpecialFolder.LocalApplicationData, Name)).TrimEnd('\\');
    }

    public static Stream? Payload => Assembly.GetExecutingAssembly().GetManifestResourceStream("payload.zip");
    /// <summary>Почему поставить нельзя; null — можно</summary>
    public static string? Unfit() {
        if (!Environment.Is64BitOperatingSystem) return Words.L("win.setup.only64");
        using var v = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        return int.TryParse(v?.GetValue("CurrentBuildNumber") as string, out var n) && n < 19041 ? Words.L("win.setup.oldWindows") : null;
    }

    /// <summary>Ставит или обновляет. Прежняя версия остаётся на месте, пока новая не распакована целиком</summary>
    public static void Install(Options o, Action<double> progress) {
        var (fresh, old) = (Path.Combine(Target, ".new"), Path.Combine(Target, ".old"));
        var first = !File.Exists(Exe);
        Directory.CreateDirectory(Target);
        Patient(() => Wipe(fresh)); Patient(() => Wipe(old));
        Unpack(fresh, p => progress(p * 0.92));
        Quit(o.Update);
        Swap(fresh, old);
        progress(0.97);
        Shortcut(StartMenu);
        // При обновлении на рабочий стол не возвращаемся: человек мог убрать значок сам
        if (first) Shortcut(Desktop);
        Register();
        try { Wipe(fresh); Wipe(old); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        progress(1);
    }
    /// <summary>Имена в папке приложения, которые положили мы</summary>
    private static List<string> Ours() => File.Exists(List) ? [.. File.ReadAllLines(List).Where(n => n.Length > 0 && n.IndexOfAny(Path.GetInvalidFileNameChars()) < 0 && n != "." && n != "..")] : [.. before];
    /// <summary>Прежнее — в сторону, новое — на его место. Не вышло — всё возвращается, как было</summary>
    private static void Swap(string fresh, string old) {
        var names = Directory.EnumerateFileSystemEntries(fresh).Select(Path.GetFileName).ToList();
        Directory.CreateDirectory(old);
        var moved = new Stack<(string from, string to)>();
        void Take(string from, string to) { Patient(() => Move(from, to)); moved.Push((from, to)); }
        try {
            foreach (var n in Ours().Union(names, StringComparer.OrdinalIgnoreCase)) if (Exists(Path.Combine(Target, n))) Take(Path.Combine(Target, n), Path.Combine(old, n));
            foreach (var n in names) Take(Path.Combine(fresh, n), Path.Combine(Target, n));
            File.WriteAllLines(List, names);
        } catch {
            while (moved.Count > 0) { var (from, to) = moved.Pop(); try { Patient(() => Move(to, from)); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
            throw;
        }
    }
    private static bool Exists(string path) => File.Exists(path) || Directory.Exists(path);
    private static void Move(string from, string to) { if (Directory.Exists(from)) Directory.Move(from, to); else File.Move(from, to); }

    private static void Unpack(string to, Action<double> progress) {
        using var zip = new ZipArchive(Payload ?? throw new InvalidDataException("payload"), ZipArchiveMode.Read);
        var root = Path.GetFullPath(to) + Path.DirectorySeparatorChar;
        long all = Math.Max(1, zip.Entries.Sum(e => e.Length)), done = 0;
        var buffer = new byte[1 << 20];
        foreach (var e in zip.Entries) {
            var file = Path.GetFullPath(Path.Combine(root, e.FullName));
            if (!file.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException(e.FullName);
            if (e.Name.Length == 0) { Directory.CreateDirectory(file); continue; }
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            using var from = e.Open();
            using var into = File.Create(file);
            for (int n; (n = from.Read(buffer, 0, buffer.Length)) > 0; progress((double)(done += n) / all)) into.Write(buffer, 0, n);
        }
    }
    private static void Register() {
        var version = FileVersionInfo.GetVersionInfo(Exe).ProductVersion ?? "";
        using (var k = Registry.CurrentUser.CreateSubKey(Kept)) k.SetValue("", Target);
        using (var k = Registry.CurrentUser.CreateSubKey(Uninstall)) {
            k.SetValue("DisplayName", Name); k.SetValue("DisplayVersion", version); k.SetValue("Publisher", "Zakhar Stupak"); k.SetValue("DisplayIcon", $"\"{Exe}\""); k.SetValue("InstallLocation", $"\"{Target}\""); k.SetValue("MainBinaryName", "DalyWave.exe");
            k.SetValue("UninstallString", $"\"{Path.Combine(Target, "uninstall.exe")}\""); k.SetValue("QuietUninstallString", $"\"{Path.Combine(Target, "uninstall.exe")}\" /S");
            foreach (var n in new[] { "URLInfoAbout", "URLUpdateInfo", "HelpLink" }) k.SetValue(n, "https://wave.daly.rest");
            long Size(string path) => File.Exists(path) ? new FileInfo(path).Length : Directory.Exists(path) ? new DirectoryInfo(path).EnumerateFiles("*", SearchOption.AllDirectories).Sum(f => f.Length) : 0;
            k.SetValue("EstimatedSize", (int)(Ours().Sum(n => Size(Path.Combine(Target, n))) / 1024), RegistryValueKind.DWord);
            k.SetValue("NoModify", 1, RegistryValueKind.DWord); k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
        // Возврат со входа и приглашения: dalywave://… Сборка для разработки ссылок у настоящего приложения не забирает
        if (!Shipped) return;
        using (var k = Registry.CurrentUser.CreateSubKey(Link)) { k.SetValue("", "URL:DalyWave"); k.SetValue("URL Protocol", ""); }
        using (var k = Registry.CurrentUser.CreateSubKey(Link + @"\DefaultIcon")) k.SetValue("", $"\"{Exe}\",0");
        using (var k = Registry.CurrentUser.CreateSubKey(Link + @"\shell\open\command")) k.SetValue("", $"\"{Exe}\" \"%1\"");
    }
    /// <summary>`Id` в ярлыке тот же, что у окна: закреплённый значок и открытое приложение — одна кнопка на панели задач</summary>
    private static void Shortcut(string at) => Lnk.Write(at, Exe, Target, Id);
    public static void Launch(string args) { if (File.Exists(Exe)) using (Process.Start(new ProcessStartInfo(Exe, args) { WorkingDirectory = Target, UseShellExecute = true })) { } }

    /// <summary>При обновлении приложение закрывается само — досчитывает прослушивание и ждёт загрузчик. Иначе просим; прежнее просьбы не знает</summary>
    private static void Quit(bool update) {
        if (!Running().Any()) return;
        if (!update && File.Exists(List)) Ask("--quit", 35_000);
        for (var i = 0; i < (update ? 400 : 30) && Running().Any(); i++) Thread.Sleep(100);
        Close();
    }
    private static void Close() {
        foreach (var p in Running()) try { p.Kill(); p.WaitForExit(3000); } catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { }
    }
    private static void Ask(string what, int wait) { try { using var p = Process.Start(new ProcessStartInfo(Exe, what) { UseShellExecute = false }); p?.WaitForExit(wait); } catch (Exception e) when (e is IOException or System.ComponentModel.Win32Exception) { } }
    /// <summary>Только запущенное из нашей папки: чужие программы с таким же именем не трогаем</summary>
    private static List<Process> Running() => [.. new[] { "DalyWave", "dalywave-fetcher", "deno", "ffmpeg", "ffprobe", "fpcalc" }.SelectMany(Process.GetProcessesByName).Where(p => {
        try { return p.MainModule?.FileName.StartsWith(Target + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase) == true; } catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { return false; }
    })];

    /// <summary>Убирает приложение и вход; `everything` — ещё и скачанную музыку, настройки и кэш. Идёт из временной папки: из своей себя не удалить</summary>
    public static void Remove(bool everything) {
        Quit(false);
        // Токены в хранилище Windows, уведомления и автозапуск приложение убирает само
        if (File.Exists(Exe) && File.Exists(List)) Ask("--goodbye", 10_000);
        Close();
        foreach (var f in new[] { StartMenu, Desktop }) File.Delete(f);
        foreach (var at in new[] { Run, Approved }) using (var k = Registry.CurrentUser.OpenSubKey(at, true)) k?.DeleteValue(Name, false);
        if (Shipped) {
            bool mine; using (var k = Registry.CurrentUser.OpenSubKey(Link + @"\shell\open\command")) mine = (k?.GetValue("") as string)?.IndexOf(Exe, StringComparison.OrdinalIgnoreCase) >= 0;
            if (mine) Registry.CurrentUser.DeleteSubKeyTree(Link, false);
        }
        // Тихое удаление ждёт нас прямо из этой папки: запущенный файл не удалить, зато можно унести
        var self = Path.Combine(Target, "uninstall.exe");
        if (File.Exists(self)) try { File.Move(self, Path.Combine(Path.GetTempPath(), $"DalyWave-{Guid.NewGuid():N}.old")); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        foreach (var n in Ours().Concat(["installed.txt", ".new", ".old"])) Patient(() => { var p = Path.Combine(Target, n); if (File.Exists(p)) File.Delete(p); else Wipe(p); });
        // Журналы и данные загрузчика приложение держит здесь, куда бы его ни поставили (App/Shell/Places.cs)
        var work = At(Environment.SpecialFolder.LocalApplicationData, Name);
        foreach (var n in new[] { "fetcher", "logs" }) Patient(() => Wipe(Path.Combine(work, n)));
        foreach (var d in new[] { Target, work }) if (Directory.Exists(d) && !Directory.EnumerateFileSystemEntries(d).Any()) Patient(() => Directory.Delete(d));
        if (everything) foreach (var f in new[] { Environment.SpecialFolder.ApplicationData, Environment.SpecialFolder.LocalApplicationData }) try { Wipe(At(f, Id)); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        Registry.CurrentUser.DeleteSubKeyTree(Uninstall, false); Registry.CurrentUser.DeleteSubKeyTree(Kept, false);
    }
    private static void Wipe(string dir) { if (Directory.Exists(dir)) Directory.Delete(dir, true); }
    /// <summary>Антивирус держит только что записанные файлы пару секунд</summary>
    private static void Patient(Action work) { for (var i = 0; ; i++) try { work(); return; } catch (Exception e) when (e is IOException or UnauthorizedAccessException && i < 40) { Thread.Sleep(250); } }
}
