using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace DalyWave;

/// <summary>Главная: живая волна во весь верх, ниже — полки, порядок которых решает сервер</summary>
static class HomeScreen {
    public static UIElement Make() {
        var (app, place) = (App.Now.Model, Here<Place>());
        var home = Fetch<Home>(() => "/api/home", () => app.Library.Version);
        return Screen((Func<string>?)null, () => Column(26, Hero(app, place), RewindScreen.Card(app), Steady(home, now => Live(() => now().Shelves.Count == 0
            ? EmptyView(Ic.wave, L("pages.index.emptyTitle"), L("pages.index.emptyText"), Soft(L("pages.index.find"), () => { app.Router.Tab = Tab.Search; app.Router.FocusSearch++; }))
            : Column(30, now().Shelves.Where(s => s.Items.Count > 0).Select(s => s.Kind == ShelfKind.RecentLikes ? Likes(app, s) : (UIElement)Shelf(Name(s), s.Items.Where(i => KeyOf(i) != ""), KeyOf, ShelfCard, More(s))))))), under: true);
    }
    private static string Name(Shelf s) => Has($"home.shelf.{s.Id}") ? L($"home.shelf.{s.Id}") : s.Title;
    private static Route? More(Shelf s) => s.Kind == ShelfKind.RecentlyAdded ? new Route.Recent() : null;

    /// <summary>Недавно понравилось — строками: карточки с обложкой альбома путали бы трек с альбомом</summary>
    private static Flex Likes(AppModel app, Shelf s) {
        var all = s.Items.OfType<ShelfItem.TrackCase>().Select(i => i.Value).ToList();
        var space = Here<Space>();
        return Column(6, SectionTitle(L("home.shelf.recent-likes"), new Route.Liked()), Live(() => space.Compact, small => {
            var g = new Grid { ColumnSpacing = 40, ColumnDefinitions = { new(), new() } };
            var shown = all.Take(small ? 5 : 10).ToList();
            if (small) g.ColumnDefinitions.RemoveAt(1);
            for (var i = 0; i < shown.Count; i++) {
                var at = i;
                if (small || i % 2 == 0) g.RowDefinitions.Add(new() { Height = GridLength.Auto });
                var row = TrackRow(shown[i], () => app.Player.Play(all, PlayFrom.Of(ContextType.Library, null, L("pages.liked.title")), at));
                Grid.SetColumn(row, small ? 0 : i % 2); Grid.SetRow(row, small ? i : i / 2);
                g.Children.Add(row);
            }
            return g;
        })).Side();
    }

    private static Grid Hero(AppModel app, Place place) {
        var p = app.Player;
        Effect(() => p.Wave.Settings.Mood, m => WaveEngine.Shared.SetMood((m ?? WaveMood.Any).Word()));
        var play = PlayCircle(() => p.Wave.Active && p.IsPlaying, () => { if (p.Wave.Active) p.Toggle(); else { WaveEngine.Shared.Start(); p.StartWave(); } }, 64, () => p.Wave.Loading);
        var line = Row(8, Txt(() => p.Wave.Prep is { } w ? L("components.music.WavePrepNote.preparing", ("name", p.Wave.Starting ?? L("wave.title"))) + (w.Need > 1 ? " · " + L("components.music.WavePrepNote.of", ("ready", $"{Math.Min(w.Ready, w.Need)}"), ("need", $"{w.Need}")) : "") : WaveWords.Line(p.Wave.Settings), 15, color: Ink.Text2, lines: 1),
            SignButton(Ic.close, L("common.cancel"), p.CancelWave, 12, 24, Ink.Text3).ShowIf(() => p.Wave.Prep != null));
        var title = Column(4, Head(L("wave.title"), 56, Weight.Bold, 1).Also(t => t.CharacterSpacing = -30), line);
        var moods = Row(24, [.. WaveWords.Moods.Select(m => {
            var t = Txt(L($"wave.mood.{m.Word()}"), 15, lines: 1);
            return new Press(() => p.SetWave(p.Wave.Settings with { Mood = m }), Row(8, MoodDot(m, 10), t).Mid()) { Lit = Lit.None, Height = 44, Label = L($"wave.mood.{m.Word()}"), HorizontalAlignment = HorizontalAlignment.Left }
                .Bind(b => { var on = (p.Wave.Settings.Mood ?? WaveMood.Any) == m; t.Foreground = on ? Ink.Text1 : Ink.Text2; t.FontWeight = on ? Weight.Semi : Weight.Normal; t.FontFamily = Weight.Face(t.FontWeight); });
        }), SignButton(Ic.sliders, L("pages.index.settings"), () => app.Router.Sheet = new Sheet.WaveSettings(), 19, 40, Ink.Text2)]);
        return Box(new WaveView(WaveLayout.Hero, () => place.Shown), Shade(Ink.Page, true, (0, 0.25), (0.22, 0), (0.48, 0), (0.78, 0.72), (1, 1)),
            Column(16, Row(22, play, title.Grow()), moods).Side(bottom: 6).Bottom()).Size(height: 430);
    }
    /// <summary>Цвет настроения; «любое» — все сразу</summary>
    public static FrameworkElement MoodDot(WaveMood m, double size) {
        uint? one = m switch { WaveMood.Energetic => 0xff6a1a, WaveMood.Happy => 0xff4fa8, WaveMood.Calm => 0x1d8cbc, WaveMood.Sad => 0x5b50c4, _ => null };
        if (one is { } c) return Plate(null, Ink.Hex(c), size / 2).Size(size, size);
        // Кругового градиента у Windows нет: дольки с переходом цвета
        uint[] all = [0x4b21ff, 0xb01cf0, 0xff3d7a, 0xff9a3c, 0x4b21ff];
        var g = new Canvas { Width = size, Height = size };
        const int parts = 24;
        for (var i = 0; i < parts; i++) {
            var (at, r) = ((double)i / parts * 4, size / 2);
            var (a, b, k) = (all[(int)at], all[(int)at + 1], at - (int)at);
            byte Mix(int shift) => (byte)((a >> shift & 255) * (1 - k) + (b >> shift & 255) * k);
            string At(double x) => string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{r + r * Math.Sin(x * Math.Tau / parts):0.###} {r - r * Math.Cos(x * Math.Tau / parts):0.###}");
            g.Children.Add(new Microsoft.UI.Xaml.Shapes.Path { Data = Kit.Shape(string.Create(System.Globalization.CultureInfo.InvariantCulture, $"M{r} {r}L{At(i)}L{At(i + 1.15)}Z")), Fill = Ink.Of(Windows.UI.Color.FromArgb(255, Mix(16), Mix(8), Mix(0))) });
        }
        return g.Mute();
    }
}

/// <summary>Слова настроек волны (apps/ui/app/utils/wave-options.ts)</summary>
static class WaveWords {
    public static readonly WaveMood[] Moods = [WaveMood.Any, WaveMood.Energetic, WaveMood.Happy, WaveMood.Calm, WaveMood.Sad];
    public static readonly WaveActivity[] Activities = [WaveActivity.Any, WaveActivity.Wake, WaveActivity.Road, WaveActivity.Work, WaveActivity.Sport, WaveActivity.Rest, WaveActivity.Sleep, WaveActivity.Party];
    public static readonly WaveCharacter[] Characters = [WaveCharacter.Fav, WaveCharacter.Mix, WaveCharacter.New, WaveCharacter.Pop, WaveCharacter.Rare];
    public static readonly WaveLanguage[] Languages = [WaveLanguage.Any, WaveLanguage.Ru, WaveLanguage.Foreign, WaveLanguage.None];

    /// <summary>«Знакомое и новое, для работы»: настроение уже видно в строке ниже</summary>
    public static string Line(WaveSettings s) {
        const string w = "utils.waveOptions.summary";
        var parts = new List<string> { L($"{w}.character.{(s.Character ?? WaveCharacter.Mix).Word()}") };
        if (s.Activity is { } a and not WaveActivity.Any) parts.Add(L($"{w}.activity.{a.Word()}"));
        parts.Add(s.Language is { } l and not WaveLanguage.Any ? L($"{w}.language.{l.Word()}") : L("wave.language.anyLong").ToLower(Culture));
        var line = string.Join(", ", parts);
        return line[..1].ToUpper(Culture) + line[1..];
    }
    public static bool Same(WaveSettings a, WaveSettings b) => (a.Mood ?? WaveMood.Any) == (b.Mood ?? WaveMood.Any) && (a.Activity ?? WaveActivity.Any) == (b.Activity ?? WaveActivity.Any) && (a.Character ?? WaveCharacter.Mix) == (b.Character ?? WaveCharacter.Mix) && (a.Language ?? WaveLanguage.Any) == (b.Language ?? WaveLanguage.Any);
    /// <summary>Имя, которое напрашивается само</summary>
    public static string Suggested(WaveSettings s) {
        var parts = ((string group, string? word, string skip)[])[("activity", s.Activity?.Word(), "any"), ("mood", s.Mood?.Word(), "any"), ("language", s.Language?.Word(), "any"), ("character", s.Character?.Word(), "mix")];
        var all = parts.Where(p => p.word != null && p.word != p.skip).Select(p => L($"utils.waveOptions.short.{p.group}.{p.word}")).Take(2).ToList();
        return all.Count == 0 ? L("utils.waveOptions.myWave") : string.Join(" · ", all);
    }
    /// <summary>Три первых сочетания завёл сервер — их имена переводятся</summary>
    public static string Preset(string name) => name switch { "Работа" => L("utils.mixTitles.preset.work"), "Дорога" => L("utils.mixTitles.preset.road"), "Ночь" => L("utils.mixTitles.preset.night"), _ => name };
    public static string Icon(string name) => name switch {
        "laptop" => Ic.laptop, "car" => Ic.car, "moon-stars" => Ic.moon, "coffee" => Ic.home, "barbell" or "lightning" => Ic.bolt, "sun-horizon" => Ic.clock, "confetti" => Ic.party, "headphones" => Ic.headphones, "waves" => Ic.wave, "heart" => Ic.heart, "book-open" => Ic.log, _ => Ic.sparkle,
    };

    /// <summary>Настройки волны: сохранённые сочетания и четыре группы</summary>
    public static Layer Sheet(AppModel app) => Panel(L("wave.title"), s => {
        const string key = "components.music.SavedCombos.", path = "/api/wave/presets";
        var (p, presets) = (app.Player, new Remote<WavePresetList>());
        Launch(_ => presets.Load(path));
        WaveSettings Now() => p.Wave.Settings;
        async void Change(string method, string at, JsonObject? body, string title, string? done = null) {
            try { await app.Core.Run(method, at, body); if (done != null) app.Show(key + done, [("name", title)], "check"); } catch (CoreError) { app.Show(key + "failed", error: true); }
            await presets.Again();
        }
        JsonObject Body(string name, string icon, WaveSettings v) => new() { ["name"] = name, ["icon"] = icon, ["settings"] = Json.Node(new WaveSettings { Activity = v.Activity, Character = v.Character, Language = v.Language, Mood = v.Mood }) };
        async void Remove(WavePreset x) {
            try { await app.Core.Run("DELETE", $"{path}/{x.Id}"); app.Show(key + "removed", [("name", Preset(x.Name))], "check", undo: () => Change("POST", path, Body(x.Name, x.Icon, x.Settings), x.Name)); } catch (CoreError) { app.Show(key + "failed", error: true); }
            await presets.Again();
        }
        Flex Group<V>(string name, V[] all, Func<WaveSettings, V> now, Func<WaveSettings, V, WaveSettings> set) where V : struct, Enum =>
            ChoiceGroup(L($"wave.{name}.label"), all.Select(v => Choice(L($"wave.{name}.{v.Word()}"), () => EqualityComparer<V>.Default.Equals(now(Now()), v), () => p.SetWave(set(Now(), v)))));
        return Column(24, Live(() => presets.Value is not { } l ? null : ChoiceGroup(L("wave.preset.saved"), [.. l.Items.Select(x => Choice(Preset(x.Name), () => Same(x.Settings, Now()), () => { app.Router.Sheet = null; WaveEngine.Shared.Start(); p.StartWave(x.Settings); }, Icon(x.Icon))
                .Also(c => c.More = (e, at) => Menu(e, [new(L(key + "rename"), () => AskName(L(key + "editTitle"), L("components.music.PresetEditor.name"), Preset(x.Name), L(key + "done"), n => Change("PATCH", $"{path}/{x.Id}", new() { ["name"] = n }, n), 40), Ic.edit), new(L(key + "remove"), () => Remove(x), Ic.trash) { Danger = true }], at))),
                Choice(L(key + "save"), () => false, () => AskName(L(key + "saveTitle"), L("components.music.PresetEditor.name"), Suggested(Now()), L(key + "done"), n => Change("POST", path, Body(n, Now().Activity switch { WaveActivity.Wake => "sun-horizon", WaveActivity.Road => "car", WaveActivity.Work => "laptop", WaveActivity.Sport => "barbell", WaveActivity.Rest => "coffee", WaveActivity.Sleep => "moon-stars", WaveActivity.Party => "confetti", _ => "sparkle" }, Now()), n, "savedToast"), 40), Ic.plus)
                    .ShowIf(() => l.Items.Count < 24 && !l.Items.Any(x => Same(x.Settings, Now())))])),
            Group("mood", Moods, w => w.Mood ?? WaveMood.Any, (w, v) => w with { Mood = v }), Group("activity", Activities, w => w.Activity ?? WaveActivity.Any, (w, v) => w with { Activity = v }),
            Group("character", Characters, w => w.Character ?? WaveCharacter.Mix, (w, v) => w with { Character = v }), Group("language", Languages, w => w.Language ?? WaveLanguage.Any, (w, v) => w with { Language = v }));
    }, 620);
}
