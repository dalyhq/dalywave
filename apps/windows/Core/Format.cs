using System.Globalization;

namespace DalyWave.Core;

public static class Format {
    /// <summary>3:07, 1:02:07</summary>
    public static string Clock(double ms) {
        var s = Math.Max(0, (long)(ms / 1000));
        return s >= 3600 ? $"{s / 3600}:{s / 60 % 60:00}:{s % 60:00}" : $"{s / 60}:{s % 60:00}";
    }
    /// <summary>1 ч 12 мин</summary>
    public static string Length(long ms) {
        var m = Math.Max(1, ms / 60000);
        return m >= 60 ? L("format.duration.hours", ("h", $"{m / 60}"), ("m", $"{m % 60}")) : L("format.duration.minutes", ("m", $"{m}"));
    }
    public static string Count(long n, string noun) => $"{Number(n)} {L($"format.noun.{noun}", n)}";

    /// <summary>Время этого компьютера</summary>
    public static DateTime? Date(string? iso) => DateTimeOffset.TryParse(iso, CultureInfo.InvariantCulture, iso?.Length <= 10 ? DateTimeStyles.AssumeLocal : DateTimeStyles.AssumeUniversal, out var d) ? d.LocalDateTime : null;
    /// <summary>«только что», «5 мин назад», «вчера», «3 марта»</summary>
    public static string Ago(string? iso, DateTime? now = null) {
        if (Date(iso) is not { } d) return "";
        var n = now ?? DateTime.Now;
        var m = (long)(n - d).TotalMinutes;
        if (m < 1) return L("format.relative.justNow");
        if (m < 60) return L("format.relative.minutes", ("n", $"{m}"));
        if (d.Date == n.Date) return L("format.relative.hours", ("n", $"{m / 60}"));
        return d.Date == n.Date.AddDays(-1) ? L("format.relative.yesterday") : Day(d, n);
    }
    public static string Day(DateTime d, DateTime? now = null) => L(d.Year == (now ?? DateTime.Now).Year ? "format.date.dayMonth" : "format.date.dayMonthYear", ("d", $"{d.Day}"), ("month", L($"format.monthLong.{d.Month - 1}")), ("y", $"{d.Year}"));
    public static string Bytes(long n) {
        var (v, i) = ((double)n, 0);
        while (v >= 1024 && i < 4) { v /= 1024; i++; }
        return $"{v.ToString(v < 10 && i > 1 ? "0.#" : "0", Culture)} {L($"format.bytes.{i}")}";
    }
    /// <summary>Для поиска на устройстве: регистр, ударения и «ё» не важны</summary>
    public static string Fold(string s) => string.Concat(string.Concat(s.EnumerateRunes()).Normalize(System.Text.NormalizationForm.FormD).Where(c => CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark)).ToLowerInvariant();
    /// <summary>Жанр — на языке интерфейса, если он нам известен</summary>
    public static string Genre(string name) => Has($"genres.{name}") ? L($"genres.{name}") : name;
}

public static class TrackWords {
    extension(Track x) {
        /// <summary>Исполнители одной строкой</summary>
        public string ArtistLine => string.Join(", ", x.Artists.Select(a => a.Name));
        public string FullTitle => x.Version.Length == 0 ? x.Title : $"{x.Title} {x.Version}";
    }
}
