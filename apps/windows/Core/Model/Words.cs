using System.Text.RegularExpressions;

namespace DalyWave.Core;

/// <summary>Эквалайзер; те же усиления, что в ядре (crates/client/audio/src/eq.rs)</summary>
public sealed record EqState {
    public string Preset { get; init; } = "off";
    public Arr<double> Gains { get; init; } = [];
    public static readonly (string name, double[] gains)[] Presets = [
        ("off", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), ("bass-boost", [6, 5.5, 4.5, 2.5, 0.5, 0, 0, 0, 0, 0]), ("bass-cut", [-6, -5.5, -4.5, -2.5, -0.5, 0, 0, 0, 0, 0]), ("vocal", [-2, -2, -1.5, 0, 2, 3.5, 3.5, 2, 0, -1]),
        ("acoustic", [3, 3, 2.5, 1, 1, 0.5, 1.5, 2.5, 2.5, 2]), ("electronic", [4.5, 4, 1.5, 0, -1.5, 1, 0.5, 1.5, 4, 4.5]), ("loudness", [5, 4, 2, 0, -1, -1, 0, 1, 3, 4]),
    ];
}

public static partial class ModelWords {
    [GeneratedRegex(@"^Микс дня (\d+)$")] private static partial Regex Daily { get; }
    /// <summary>Имена миксов сервер собирает по-русски (apps/ui/app/utils/mixTitles.ts)</summary>
    public static string Mix(string title) => Code == "ru" ? title : Daily.Match(title) is { Success: true } m ? L("utils.mixTitles.dailyMix", ("n", m.Groups[1].Value)) : title switch {
        "Открытия недели" => L("utils.mixTitles.title.discover_weekly"), "На повторе" => L("utils.mixTitles.title.on_repeat"), "Старые хиты на повторе" => L("utils.mixTitles.title.repeat_rewind"), _ => title,
    };
    extension(PlaylistSummary p) {
        public string Name => Mix(p.Title);
        public string KindLine => L(p.Kind is PlaylistKind.User or PlaylistKind.System ? "pages.library.kind.playlist" : p.Kind == PlaylistKind.Smart ? "pages.library.kind.smart" : "pages.library.kind.mix");
        public string Line => $"{p.KindLine} · {Format.Count(p.TracksCount, "track")}";
    }
    extension(JamTrack x) {
        public string FullTitle => x.Version == "" ? x.Title : $"{x.Title} {x.Version}";
        public string ArtistLine => string.Join(", ", x.Artists);
    }
}
