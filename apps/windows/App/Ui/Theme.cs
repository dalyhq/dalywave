using Microsoft.UI;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.Text;

namespace DalyWave.Ui;

/// <summary>Набор кистей одной темы. Сменилась тема или настроение — меняется цвет кисти, а экран не перестраивается</summary>
sealed class Tint {
    private readonly List<(SolidColorBrush brush, Color dark, Color light)> all = [];
    private SolidColorBrush Add((Rgba Dark, Rgba Light) c) => Add(Ink.Of(c.Dark), Ink.Of(c.Light));
    private SolidColorBrush Add(Color dark, Color light) { var b = new SolidColorBrush(dark); all.Add((b, dark, light)); return b; }

    public SolidColorBrush Text1 { get; } public SolidColorBrush Text2 { get; } public SolidColorBrush Text3 { get; } public SolidColorBrush Text4 { get; }
    public SolidColorBrush Fill1 { get; } public SolidColorBrush Fill2 { get; } public SolidColorBrush Fill3 { get; }
    public SolidColorBrush Hair { get; } public SolidColorBrush Line { get; }
    public SolidColorBrush Page { get; } public SolidColorBrush Bar { get; } public SolidColorBrush Side { get; } public SolidColorBrush Sheet { get; } public SolidColorBrush Pop { get; } public SolidColorBrush Empty { get; }
    public SolidColorBrush OnText { get; } public SolidColorBrush Danger { get; } public SolidColorBrush Success { get; }
    public SolidColorBrush Accent { get; } = new();
    public bool Dark { get; private set; } = true;
    private string mood = "any";

    public Tint() {
        static Color W(double a) => Ink.White(a);
        Text1 = Add(Palette.Text1); Text2 = Add(Palette.Text2); Text3 = Add(Palette.Text3); Text4 = Add(Palette.Text4);
        // Размеры и заливки окна Windows — из макета design/native
        Fill1 = Add(W(0.055), Ink.Of(Palette.Fill1.Light)); Fill2 = Add(W(0.1), Ink.Of(Palette.Fill2.Light)); Fill3 = Add(W(0.16), Ink.Of(Palette.Fill3.Light));
        Hair = Add(Palette.Hair); Line = Add(Palette.Line);
        Page = Add(Ink.Rgb(0x0D0E12), Ink.Of(Palette.Ink1.Light)); Bar = Add(Ink.Rgb(0x16171E), Ink.Rgb(0xF6F6F9)); Side = Add(Ink.Rgb(0x15161F), Ink.Of(Palette.SideBg.Light));
        Sheet = Add(Palette.SheetSolid); Pop = Add(Ink.Rgb(0x23252F), Colors.White); Empty = Add(Ink.Rgb(0x1B1D26), Ink.Of(Palette.Ink3.Light));
        OnText = Add(Palette.OnLight); Danger = Add(Palette.Danger); Success = Add(Palette.Success);
        Paint();
    }
    public void Set(bool dark, string mood) { if (dark == Dark && mood == this.mood) return; (Dark, this.mood) = (dark, mood); Paint(); }
    private void Paint() {
        foreach (var (b, d, l) in all) b.Color = Dark ? d : l;
        var a = MoodPalette.Accent.GetValueOrDefault(mood, MoodPalette.Accent["any"]);
        Accent.Color = Ink.Of(Dark ? a.Dark : a.Light);
    }
}

/// <summary>Цвета DalyWave. Полный плеер и сцена вечеринки тёмные в любой теме: им дают свой `Tint`, и всё внутри берёт цвета из него</summary>
static class Ink {
    /// <summary>Тема окна</summary>
    public static readonly Tint Main = new();
    /// <summary>Всегда тёмная</summary>
    public static readonly Tint Dark = new();
    public static Tint Now => Maybe<Tint>() ?? Main;

    public static Color White(double alpha) => Color.FromArgb((byte)(alpha * 255), 255, 255, 255);
    public static Color Black(double alpha) => Color.FromArgb((byte)(alpha * 255), 0, 0, 0);
    public static Color Rgb(uint rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
    public static Color Of(Rgba c) => Color.FromArgb((byte)Math.Round(c.A * 255), (byte)Math.Round(c.R * 255), (byte)Math.Round(c.G * 255), (byte)Math.Round(c.B * 255));
    private static readonly Dictionary<Color, SolidColorBrush> made = [];
    /// <summary>Кисть, которая от темы не зависит</summary>
    public static SolidColorBrush Of(Color c) => made.TryGetValue(c, out var b) ? b : made[c] = new SolidColorBrush(c);
    public static SolidColorBrush Hex(uint rgb) => Of(Rgb(rgb));

    public static SolidColorBrush Clear => Of(Colors.Transparent);
    public static SolidColorBrush Snow => Of(Colors.White);
    public static SolidColorBrush Text1 => Now.Text1;
    public static SolidColorBrush Text2 => Now.Text2;
    public static SolidColorBrush Text3 => Now.Text3;
    public static SolidColorBrush Text4 => Now.Text4;
    public static SolidColorBrush Fill1 => Now.Fill1;
    public static SolidColorBrush Fill2 => Now.Fill2;
    public static SolidColorBrush Fill3 => Now.Fill3;
    public static SolidColorBrush Hair => Now.Hair;
    public static SolidColorBrush Line => Now.Line;
    /// <summary>Лист с содержимым</summary>
    public static SolidColorBrush Page => Now.Page;
    /// <summary>Панель плеера</summary>
    public static SolidColorBrush Bar => Now.Bar;
    /// <summary>Разделы там, где Mica выключена</summary>
    public static SolidColorBrush Side => Now.Side;
    public static SolidColorBrush Sheet => Now.Sheet;
    /// <summary>Меню и короткие сообщения</summary>
    public static SolidColorBrush Pop => Now.Pop;
    /// <summary>Место, где картинки ещё нет</summary>
    public static SolidColorBrush Empty => Now.Empty;
    /// <summary>Текст на заливке цвета текста: главная кнопка</summary>
    public static SolidColorBrush OnText => Now.OnText;
    public static SolidColorBrush Danger => Now.Danger;
    public static SolidColorBrush Success => Now.Success;
    /// <summary>Цвет настроения волны: включённое и выбранное</summary>
    public static SolidColorBrush Accent => Now.Accent;
    /// <summary>Подложка «Любимых треков»</summary>
    public static SolidColorBrush Loved => Hex(0xC92C66);
}

/// <summary>Размеры — из макета Windows (design/native)</summary>
static class Metrics {
    public const double Cap = 48, Side = 252, SideThin = 68, Dock = 84;
    public const double Radius = 6, Gap = 20, Card = 164;
    /// <summary>Шире строка не читается: название и значение теряют друг друга</summary>
    public const double Column = 680;
}

/// <summary>Место под экран — без боковой панели. `Compact` — окно сузили</summary>
sealed class Space : Model {
    public double Width { get => Read(field); set => Write(ref field, value); } = 1100;
    public double Height { get => Read(field); set => Write(ref field, value); } = 700;
    public bool Compact => Memo(ref compact, () => Width < 720);
    /// <summary>Поле экрана слева и справа</summary>
    public double Pad => Memo(ref pad, () => Width < 640 ? 20 : Width < 860 ? 28 : 36);
    // Ширина меняется с каждым движением края окна, а раскладке важны только переходы
    private State<bool>? compact; private State<double>? pad;
    private readonly Owner owner = new();
    private T Memo<T>(ref State<T>? s, Func<T> work) { s ??= owner.Do(() => Flow.Memo(work)); return s.Value; }
}

static class Weight {
    public static FontWeight Normal => FontWeights.Normal;
    public static FontWeight Medium => FontWeights.Medium;
    public static FontWeight Semi => FontWeights.SemiBold;
    public static FontWeight Bold => FontWeights.Bold;
    private static readonly Dictionary<ushort, FontFamily> faces = [];
    public static FontFamily Face(FontWeight w) {
        if (!faces.TryGetValue(w.Weight, out var f)) faces[w.Weight] = f = new FontFamily($"ms-appx:///Assets/fonts/onest_{w.Weight switch { >= 700 => "bold", >= 600 => "semibold", >= 500 => "medium", _ => "regular" }}.ttf#Onest");
        return f;
    }
}
