using System;

namespace DalyWave.Setup;

/// <summary>
/// Ключи — как у установщика прежнего приложения (NSIS из Tauri): обновление запускает нас словами
/// `/P /UPDATE /R /ARGS …` (crates/client/desktop/src/install.rs), и старые сборки — теми же.
/// </summary>
sealed class Options {
    /// <summary>`/S` — без окна</summary>
    public bool Silent { get; private set; }
    /// <summary>`/P` — окно без вопросов, `/UPDATE` — приложение уже закрывается само</summary>
    public bool Passive { get; private set; }
    public bool Update { get; private set; }
    /// <summary>`/R` — потом открыть приложение</summary>
    public bool Relaunch { get; private set; }
    /// <summary>`/D=папка`</summary>
    public string? Folder { get; private set; }
    /// <summary>Всё после `/ARGS` — приложению, как было</summary>
    public string Rest { get; private set; } = "";
    /// <summary>Программа удаления, запущенная из временной папки: где приложение</summary>
    public string? Moved { get; private set; }

    /// <summary>`line` — строка запуска без имени самой программы: кавычки в хвосте `/ARGS` должны дойти целыми</summary>
    public static Options Read(string line) {
        var o = new Options();
        line = line.Trim();
        while (line.Length > 0) {
            if (Starts(line, "/ARGS")) { o.Rest = line.Substring(5).Trim(); break; }
            // `/D=` у NSIS — без кавычек и до конца строки, но путь в кавычках тоже поймём
            if (line.StartsWith("/D=", StringComparison.OrdinalIgnoreCase)) { o.Folder = Path(line.Substring(3), out line); continue; }
            if (line.StartsWith("--moved=", StringComparison.OrdinalIgnoreCase)) { o.Moved = Path(line.Substring(8), out line); continue; }
            var end = line.IndexOf(' '); var word = end < 0 ? line : line.Substring(0, end);
            switch (word.ToUpperInvariant()) { case "/S": o.Silent = true; break; case "/P": o.Passive = true; break; case "/UPDATE": o.Update = true; break; case "/R": o.Relaunch = true; break; }
            line = end < 0 ? "" : line.Substring(end).TrimStart();
        }
        return o;
    }
    private static bool Starts(string line, string word) => line.StartsWith(word, StringComparison.OrdinalIgnoreCase) && (line.Length == word.Length || line[word.Length] == ' ');
    private static string Path(string line, out string rest) {
        if (line.StartsWith("\"") && line.IndexOf('"', 1) is > 0 and var end) { rest = line.Substring(end + 1).TrimStart(); return line.Substring(1, end - 1); }
        rest = ""; return line.Trim();
    }
    /// <summary>Строка запуска без имени программы</summary>
    public static string Tail(string line) {
        line = line.TrimStart();
        var end = line.StartsWith("\"") ? line.IndexOf('"', 1) + 1 : line.IndexOf(' ');
        return end <= 0 ? "" : line.Substring(end).Trim();
    }
}
