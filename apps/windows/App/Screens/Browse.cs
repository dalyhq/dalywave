using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave;

/// <summary>«Настроения и жанры» на экране поиска: настроение включает волну, жанр ищет по каталогу.
/// Плитки — ровной заливкой: цвет несут шар настроения и фото артиста этого жанра</summary>
static class Browse {
    private sealed record Tile(string Id, string Name, uint Color, WaveMood? Mood = null, string Query = "", string Seed = "");
    private static readonly (WaveMood mood, uint color)[] moods = [(WaveMood.Energetic, 0x9a3a12), (WaveMood.Happy, 0x8a2468), (WaveMood.Calm, 0x14557a), (WaveMood.Sad, 0x363080)];
    private static readonly (string id, string query, string seed, uint color)[] genres = [
        ("ruRap", "русский рэп", "Mzlff", 0x331ba3), ("hyperpop", "hyperpop", "5opka", 0x72179a), ("phonk", "phonk", "Kordhell", 0x7e1430), ("alt", "альтернатива", "Lowborn", 0x1f474a),
        ("popPunk", "pop punk", "кис-кис", 0xa32c52), ("electronic", "electronic", "Moderat", 0x1b4087), ("indie", "indie", "Хадн Дадн", 0x7c421a), ("rock", "рок", "Кино", 0x3d404b)];

    public static FrameworkElement Make(AppModel app) {
        Launch(stop => Faces.Load(app, stop));
        List<Tile> all = [.. moods.Select(m => new Tile(m.mood.Word(), L($"wave.mood.{m.mood.Word()}"), m.color, m.mood)), .. genres.Select(g => new Tile(g.id, L($"components.search.Browse.genre.{g.id}"), g.color, null, g.query, g.seed))];
        return Column(12, SectionTitle(L("components.search.Browse.title")), Lazy.Grid(() => all, t => t.Id, t => View(app, t), 190, double.PositiveInfinity, 112, 16, 16)).Side();
    }
    private static Press View(AppModel app, Tile t) {
        bool On() => t.Mood is { } m && app.Player.Wave.Active && app.Player.Wave.Settings.Mood == m;
        // Картинка заходит за край плитки: край её и обрезает
        var corner = t.Mood is { } mood ? HomeScreen.MoodDot(mood, 76).Right().Bottom().Margin(right: -14, bottom: -18)
            : Live(() => Faces.Items[t.Id], i => i == null ? null : Cover(i, 72, 6).Also(c => { c.CenterPoint = new(36, 36, 0); c.Rotation = 24; })).Right().Bottom().Margin(right: -12, bottom: -6);
        var face = new Grid { Height = 112, CornerRadius = new(Metrics.Radius), Background = Ink.Hex(t.Color), Children = {
            corner.Mute(), Txt(t.Name, 16, Weight.Bold, Ink.Snow, 2).Left().Top().Margin(12, 12, 56, 0), Sign(Ic.wave, 18, Ink.Snow).Left().Bottom().Margin(left: 12, bottom: 12).ShowIf(On) } };
        return new Press(() => { if (t.Mood is { } m) app.Player.StartWave(new WaveSettings { Mood = m }); else app.Router.Query = t.Query; }, face) { Lit = Lit.None, Label = t.Name, Radius = Metrics.Radius };
    }

    /// <summary>Фото артистов для плиток жанров: берутся из каталога и помнятся неделю</summary>
    private static class Faces {
        private const string Key = "genreArt";
        public static readonly LiveMap<string, ImageSet> Items = new();
        private static DateTime at;
        private static bool busy, read;
        public static async Task Load(AppModel app, CancellationToken stop) {
            var store = app.Prefs.Store;
            if (!read) {
                read = true;
                if (store[Key] is JsonObject was) { at = Format.Date(was.Str("at")) ?? default; foreach (var (k, v) in was["items"] as JsonObject ?? []) if (v.To<ImageSet>() is { } i) Items[k] = i; }
            }
            var fresh = DateTime.Now - at < TimeSpan.FromDays(7);
            var wanted = genres.Where(g => !fresh || Items[g.id] == null).ToList();
            if (busy || wanted.Count == 0) return;
            busy = true;
            try {
                if (!fresh) at = DateTime.Now;
                // Каждое найденное фото сохраняется сразу: ушли с экрана — остальные догрузятся в другой раз
                foreach (var g in wanted) {
                    if (stop.IsCancellationRequested) return;
                    if (await app.Core.Maybe<SearchResults>($"/api/search?q={Client.Q(g.seed)}&scope=catalog&limit=3") is not { } r) continue;
                    if ((r.Artists.FirstOrDefault(a => Format.Fold(a.Name) == Format.Fold(g.seed)) ?? r.Artists.FirstOrDefault())?.Image is not { } image) continue;
                    Items[g.id] = image;
                    store[Key] = new JsonObject { ["at"] = at.ToUniversalTime().ToString("O"), ["items"] = new JsonObject(genres.Where(x => Items[x.id] != null).Select(x => KeyValuePair.Create(x.id, Json.Node(Items[x.id])))) };
                }
            } finally { busy = false; }
        }
    }
}
