using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;

namespace DalyWave.Ui;

/// <summary>Общие части экранов: полки, карточки, строки треков, шапки</summary>
static partial class Kit {
    private static AppModel Model => App.Now.Model;

    // Полки и карточки

    /// <summary>Заголовок полки; со стрелкой, если ведёт дальше</summary>
    public static FrameworkElement SectionTitle(string title, Route? route = null, Action? run = null) {
        if (route != null) run = () => Model.Router.Go(route);
        if (run == null) return Head(title, 20);
        return new Press(run, Row(6, Head(title, 20), Sign(Ic.right, 14, Ink.Text3))) { Lit = Lit.None, HorizontalAlignment = HorizontalAlignment.Left, Label = title };
    }
    public static Flex Shelf<T, K>(string title, IEnumerable<T> items, Func<T, K> key, Func<T, UIElement> make, Route? route = null, double height = Metrics.Card, Action? run = null) where T : notnull where K : notnull =>
        Column(10, SectionTitle(title, route, run).Side(), Lazy.Strip(() => items, key, make, height));

    /// <summary>Карточка: картинка и две строки. На картинке под курсором — «Слушать»</summary>
    public static FrameworkElement Card(string title, string subtitle, FrameworkElement art, Action open, double size, Func<IReadOnlyList<Item>>? menu = null, PlayFrom? from = null, bool centered = false, string? hint = null) {
        var inner = Column(2, art, Txt(title, 14, Weight.Medium, lines: 1, middle: centered).Margin(top: 7), Txt(subtitle, 13, color: Ink.Text3, lines: 1, middle: centered));
        var p = new Press(open, inner) { Lit = Lit.None, Radius = Metrics.Radius, Label = $"{title}, {subtitle}", VerticalAlignment = VerticalAlignment.Top };
        if (hint != null) p.Tip(hint);
        if (menu != null) p.More = (e, at) => Menu(e, menu(), at);
        var g = Box(p);
        if (from != null) {
            var play = new Press(() => { if (Model.Player.IsSource(from.Type, from.Id)) Model.Player.Toggle(); else Menus.Play(from, false); }, null) { Fill = Ink.Text1, Lit = Lit.Ring, Radius = 21, Width = 42, Height = 42, IsTabStop = false, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top };
            var sign = Sign(Ic.play, 17, Ink.OnText).Center().Mid();
            play.Content = sign;
            var over = new State<bool>();
            g.PointerEntered += (_, e) => over.Value = e.Pointer.PointerDeviceType != Microsoft.UI.Input.PointerDeviceType.Touch;
            g.PointerExited += (_, _) => over.Value = false;
            // Стоит в углу картинки, а она квадратная
            void Put(double w) => play.Margin = new(0, w - 50, 8, 0);
            if (size > 0) Put(size); else art.SizeChanged += (_, e) => Put(e.NewSize.Width);
            play.Bind(b => {
                var mine = Model.Player.IsSource(from.Type, from.Id);
                var now = mine && Model.Player.IsPlaying;
                (sign.Icon, b.Label) = (now ? Ic.pause : Ic.play, L(now ? "common.pause" : "common.play"));
                b.Visibility = over.Value ? Visibility.Visible : Visibility.Collapsed;
            }).FadeIn(120).FadeOut(100);
            g.Children.Add(play);
        }
        return size > 0 ? g.Size(width: size).Top() : g;
    }
    private static Action To(Route r) => () => Model.Router.Go(r);
    /// <summary>`size` 0 — по ширине ячейки сетки</summary>
    public static FrameworkElement Square(FrameworkElement art, double size) { if (size <= 0) art.SizeChanged += (_, e) => art.Height = e.NewSize.Width; return art; }
    public static FrameworkElement AlbumCard(AlbumSummary a, double size = Metrics.Card, string? subtitle = null) =>
        Card(a.Title, subtitle ?? a.Artist.Name, Square(Cover(a.Image, size), size), To(new Route.Album(a.Id)), size, () => Menus.Album(a), PlayFrom.Of(ContextType.Album, a.Id, a.Title)).Dragged(() => Drag.Of(a));
    public static FrameworkElement ArtistCard(ArtistSummary a, double size = Metrics.Card) =>
        Card(a.Name, L("pages.artist._id.title"), Square(Cover(a.Image, size, round: true, symbol: Ic.person), size), To(new Route.Artist(a.Id)), size, () => Menus.Artist(a), centered: true);
    public static FrameworkElement PlaylistCard(PlaylistSummary p, double size = Metrics.Card, string? subtitle = null) =>
        Card(p.Name, subtitle ?? p.KindLine, Square(PlaylistCover(p, size), size), To(new Route.Playlist(p.Id)), size, () => Menus.Playlist(p), PlayFrom.Of(ContextType.Playlist, p.Id, p.Name), hint: p.Description is { Length: > 0 } d ? d : null).Dragged(() => Drag.Of(p));
    public static FrameworkElement TrackCard(Track x, double size = Metrics.Card) =>
        Card(x.Title, x.ArtistLine, Square(Cover(x.Album?.Image, size), size), () => Model.Player.Play([x], PlayFrom.Of(ContextType.Library, null, x.Title)), size, () => Menus.Track(x)).Dragged(() => Drag.Of([x]));
    public static UIElement ShelfCard(ShelfItem i) => i switch {
        ShelfItem.AlbumCase { Value: var a } => AlbumCard(a), ShelfItem.ArtistCase { Value: var a } => ArtistCard(a), ShelfItem.PlaylistCase { Value: var p } => PlaylistCard(p), ShelfItem.TrackCase { Value: var x } => TrackCard(x), _ => new Grid(),
    };
    public static string KeyOf(ShelfItem i) => i switch { ShelfItem.AlbumCase { Value.Id: var a } => "a" + a, ShelfItem.ArtistCase { Value.Id: var a } => "r" + a, ShelfItem.PlaylistCase { Value.Id: var p } => "p" + p, ShelfItem.TrackCase { Value.Id: var x } => "t" + x, _ => "" };
    /// <summary>Сетка карточек экрана: не уже 158, сколько поместится</summary>
    public static FrameworkElement CardGrid<T, K>(Func<IEnumerable<T>> items, Func<T, K> key, Func<T, UIElement> make, Action? end = null) where T : notnull where K : notnull => Lazy.Grid(items, key, make, 158, 1, 47, 20, 24, end).Side();

    /// <summary>Строка списка с обложкой: альбом, плейлист, артист</summary>
    public static Press CoverRow(string title, string subtitle, FrameworkElement art, Action run, UIElement? trailing = null, Func<IReadOnlyList<Item>>? menu = null, double height = 64) {
        var p = new Press(run, Row(14, art, Column(2, Txt(title, 15, Weight.Medium, lines: 1), subtitle.Length == 0 ? null : Txt(subtitle, 13, color: Ink.Text3, lines: 1)).Mid().Grow(), trailing).Mid()) { MinHeight = height, Padding = Pads(10, 4), Margin = new(-10, 0, -10, 0), Label = subtitle.Length == 0 ? title : $"{title}, {subtitle}" };
        if (menu != null) p.More = (e, at) => Menu(e, menu(), at);
        return p;
    }
    public static SignView PinMark() => Sign(Ic.pinFill, 14, Ink.Text3).Also(s => s.Tip(L("nav.pinned")));

    // Треки

    private static readonly (float at, float height)[][] beats = [[(0, 0.3f), (0.35f, 1), (0.6f, 0.5f), (1, 0.3f)], [(0, 0.8f), (0.3f, 0.3f), (0.7f, 0.95f), (1, 0.8f)], [(0, 0.5f), (0.4f, 0.9f), (0.75f, 0.28f), (1, 0.5f)]];
    /// <summary>Столбики у играющего трека</summary>
    public static FrameworkElement Bars(Func<bool> playing, Brush? color = null) {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2.5, Width = 14, Height = 14, VerticalAlignment = VerticalAlignment.Center };
        for (var i = 0; i < 3; i++) row.Children.Add(new Border { Background = color ?? Ink.Accent, CornerRadius = new(1.5), Width = 3, Height = 14, VerticalAlignment = VerticalAlignment.Bottom });
        row.Loaded += (_, _) => Move(Quiet(playing));
        Effect(playing, Move);
        void Move(bool on) {
            for (var i = 0; i < 3; i++) {
                var v = ElementCompositionPreview.GetElementVisual(row.Children[i]);
                v.CenterPoint = new(1.5f, 14, 0);
                v.StopAnimation("Scale.Y");
                v.Scale = new(1, on ? 0.6f : 0.28f, 1);
                if (!on || Calm) continue;
                // Считает видеокарта: поток окна столбики не занимают
                var a = v.Compositor.CreateScalarKeyFrameAnimation();
                foreach (var (at, h) in beats[i]) a.InsertKeyFrame(at, h);
                a.Duration = TimeSpan.FromMilliseconds(((int[])[1130, 940, 1290])[i]); a.IterationBehavior = Microsoft.UI.Composition.AnimationIterationBehavior.Forever;
                v.StartAnimation("Scale.Y", a);
            }
        }
        return row.Mute();
    }
    public static UIElement ExplicitMark() => Plate(Txt("E", 9, Weight.Bold, Ink.Text3, 1).Center().Mid(), Ink.Fill3, 3).Size(14, 14).Left().Mid().Named(L("common.explicit"));
    private static UIElement? DownloadMark(string? state) => state switch {
        "ready" => Sign(Ic.downloaded, 13, Ink.Success).Named(L("offline.track.ready")), "downloading" or "queued" => Sign(Ic.download, 13, Ink.Text3).Named(L("offline.track.queued")), _ => null,
    };

    /// <summary>
    /// Строка трека: обложка или номер, название, исполнитель, сердце, время и меню. Нажали на играющий — пауза, а не с начала.
    /// `subtitle` — вторая строка вместо исполнителя, `note` — подпись справа
    /// </summary>
    public static FrameworkElement TrackRow(Track x, Action run, int? number = null, string? subtitle = null, Func<IReadOnlyList<Item>>? menu = null, UIElement? trailing = null, double height = 58) {
        var (player, lib) = (Model.Player, Model.Library);
        menu ??= () => Menus.Track(x);
        var over = new State<bool>();
        var mine = Memo(() => player.Track?.Id == x.Id);
        var start = number is { } n
            ? Box(Txt($"{n}", 15, color: Ink.Text3, lines: 1, middle: true, digits: true).Mid().ShowIf(() => !mine.Value), Live(() => mine.Value ? Bars(() => player.IsPlaying).Center() : null)).Size(width: 28)
            : Cover(x.Album?.Image, 42, 5).Mid();
        var name = Txt(x.FullTitle, 15, Weight.Medium, lines: 1).Bind(t => t.Foreground = mine.Value ? Ink.Accent : Ink.Text1);
        var artist = Txt(subtitle ?? x.ArtistLine, 13, color: Ink.Text3, lines: 1);
        var words = Column(2, x.Explicit ? new Hug(name, ExplicitMark(), 6) : name, Row(5, Live(() => DownloadMark(lib.Download(x.Id)?.State)), artist.Grow())).Mid();
        var end = Row(16, trailing, number == null ? Live(() => mine.Value ? Bars(() => player.IsPlaying) : null) : null,
            Live(() => lib.IsLiked(x) ? Sign(Ic.heartFill, 15, Ink.Accent).Named(L("player.liked")) : null),
            Txt(Format.Clock(x.DurationMs), 13, color: Ink.Text3, lines: 1, digits: true).Least(width: 38).Also(t => t.TextAlignment = TextAlignment.Right));
        var p = new Press(() => { if (Quiet(() => mine.Value)) player.Toggle(); else run(); }, Row(14, start, words.Grow(), end).Mid()) { MinHeight = height, Padding = new(10, 4, 48, 4), Label = $"{x.FullTitle}, {subtitle ?? x.ArtistLine}" };
        p.More = (e, at) => Menu(e, menu(), at);
        var g = Box(p, MoreButton(menu, 32).Right().Margin(right: 8));
        g.Margin = new(-10, 0, -10, 0);
        g.Bind(e => e.Opacity = lib.Status(x) == AudioStatus.Unavailable || !lib.Offline.Online && lib.Download(x.Id)?.State != "ready" && !lib.Offline.Synced ? 0.45 : 1);
        return g.Dragged(() => Drag.Of([x]));
    }
    /// <summary>Строки одного источника</summary>
    public static FrameworkElement TrackLines(Func<IReadOnlyList<Track>> tracks, PlayFrom from, bool numbered = false, Action? end = null, Func<Track, int, IReadOnlyList<Item>>? menu = null) =>
        Lazy.Rows(() => tracks().Select((x, i) => (x, i)), k => $"{k.x.Id}/{k.i}", k => TrackRow(k.x, () => PlayAt(Quiet(tracks), from, k.i), numbered ? (int?)(k.x.TrackPosition is { } n ? (int)n : k.i + 1) : null, menu: menu == null ? null : () => menu(k.x, k.i)), end: end).Side();
    public static void PlayAt(IReadOnlyList<Track> tracks, PlayFrom from, int at) => Model.Player.Play(tracks, from, at);

    // Кнопки

    /// <summary>Круглая «Слушать»</summary>
    public static Press PlayCircle(Func<bool> playing, Action run, double size = 64, Func<bool>? loading = null) {
        var sign = Sign(Ic.play, Math.Round(size * 0.4), Ink.OnText).Center().Mid();
        var ring = Spin(size * 0.4, Ink.OnText).Center().Mid();
        return new Press(run, Box(sign, ring)) { Fill = Ink.Text1, Lit = Lit.Ring, Radius = size / 2, Width = size, Height = size, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center }.Bind(p => {
            var (on, wait) = (playing(), loading?.Invoke() == true);
            (sign.Icon, p.Label) = (on ? Ic.pause : Ic.play, L(on ? "common.pause" : "common.play"));
            sign.Margin = new(on ? 0 : size * 0.05, 0, 0, 0);
            sign.Visibility = wait ? Visibility.Collapsed : Visibility.Visible; ring.Visibility = wait ? Visibility.Visible : Visibility.Collapsed; ring.IsActive = wait;
        });
    }
    /// <summary>«Скачать»: стрелка → кольцо с долей → галочка</summary>
    public static Press DownloadButton(MarkKind kind, string id, double side = 40) {
        var ring = new ProgressRing { IsIndeterminate = false, Width = side - 6, Height = side - 6, MinWidth = 0, MinHeight = 0, Foreground = Ink.Text1, Background = Ink.Line, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        var sign = Sign(Ic.download, 18).Center().Mid();
        var p = new Press(() => Model.Library.Pin(kind, id, Model.Library.PinOf(kind, id) == null), Box(ring, sign)) { Fill = Ink.Fill2, Lit = Lit.Ring, Radius = side / 2, Width = side, Height = side, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
        return p.Bind(b => {
            var pin = Model.Library.PinOf(kind, id);
            var part = pin == null ? 0 : (double)pin.TracksReady / Math.Max(1, pin.TracksTotal);
            ring.Visibility = pin != null && part < 1 ? Visibility.Visible : Visibility.Collapsed; ring.Value = Math.Max(3, part * 100);
            sign.Icon = pin == null ? Ic.arrowDown : part < 1 ? Ic.stop : Ic.check;
            b.Label = L(pin == null ? "offline.downloadAll" : "offline.remove"); b.Tip(b.Label);
            AutomationProperties.SetItemStatus(b, pin == null ? "" : $"{(int)(part * 100)}%");
        });
    }

    /// <summary>Вкладки словами: выбранная ярче, без подложек</summary>
    public static FrameworkElement TextTabs<V>(IReadOnlyList<(V value, string name)> items, Func<V> now, Action<V> set, double size = 16) => Wrapped(22, 0, items.Select(i => {
        var t = Txt(i.name, size, lines: 1);
        return new Press(() => set(i.value), t.Mid()) { Lit = Lit.None, Height = 40, Label = i.name, HorizontalAlignment = HorizontalAlignment.Left }.Bind(p => {
            var on = EqualityComparer<V>.Default.Equals(now(), i.value);
            t.Foreground = on ? Ink.Text1 : Ink.Text3; t.FontWeight = on ? Weight.Semi : Weight.Normal; t.FontFamily = Weight.Face(t.FontWeight);
            AutomationProperties.SetItemStatus(p, on ? "✓" : "");
        });
    }));

    /// <summary>
    /// Шапка альбома, плейлиста и любимых: обложка 232, название, «Слушать» и «Перемешать». `play` — собрано не всё (длинный список): играть умеет сам экран
    /// </summary>
    public static FrameworkElement CollectionHead(string title, string meta, FrameworkElement art, PlayFrom from, Func<IReadOnlyList<Track>> tracks, UIElement? line = null, string text = "", (MarkKind kind, string id)? pin = null, Func<IReadOnlyList<Item>>? menu = null, Action<bool>? play = null, IEnumerable<UIElement?>? more = null) {
        var player = Model.Player;
        bool Mine() => from.Id is { } id ? player.IsSource(from.Type, id) : player.Context is { Id: null } c && c.Type == from.Type && c.Title == from.Title;
        void Start(bool shuffle) { if (play != null) play(shuffle); else player.Play(tracks(), from, shuffle: shuffle); }
        var space = Here<Space>();
        var buttons = Wrapped(10, 10, [Live(() => { var on = Mine() && player.IsPlaying; return Solid(L(on ? "common.pause" : "common.play"), () => { if (Quiet(Mine)) player.Toggle(); else Start(false); }, on ? Ic.pause : Ic.play); }),
            Soft(L("common.shuffle"), () => Start(true), Ic.shuffle), pin is { } k ? DownloadButton(k.kind, k.id) : null, .. more ?? [], menu == null ? null : MoreButton(menu, 40, Ink.Text1, fill: Ink.Fill2)]);
        return Live(() => space.Compact, small => {
            // Те же части в другом порядке: их уже держит прежняя раскладка
            foreach (var e in (FrameworkElement?[])[art, line as FrameworkElement, buttons]) if (e?.Parent is Panel was) was.Children.Remove(e);
            var words = Column(8, Head(title, small ? 26 : 38, Weight.Bold, small ? 3 : 2), line, Txt(meta, 13, color: Ink.Text3), text.Length == 0 ? null : Txt(text, 14, color: Ink.Text2, lines: 3).Max(560), buttons.Margin(top: 12));
            return small ? Column(18, art, words) : new Aside(art, words, 32);
        }).Side(top: 4, bottom: 8);
    }
}

/// <summary>Слово и маленький знак сразу за ним: слово сжимается, знак остаётся</summary>
sealed partial class Hug : Panel {
    private readonly UIElement a, b; private readonly double gap;
    public Hug(UIElement a, UIElement b, double gap) { (this.a, this.b, this.gap) = (a, b, gap); Children.Add(a); Children.Add(b); }
    protected override Windows.Foundation.Size MeasureOverride(Windows.Foundation.Size r) { b.Measure(r); a.Measure(new(Math.Max(0, r.Width - b.DesiredSize.Width - gap), r.Height)); return new(a.DesiredSize.Width + gap + b.DesiredSize.Width, Math.Max(a.DesiredSize.Height, b.DesiredSize.Height)); }
    protected override Windows.Foundation.Size ArrangeOverride(Windows.Foundation.Size s) { a.Arrange(new(0, 0, a.DesiredSize.Width, s.Height)); b.Arrange(new(a.DesiredSize.Width + gap, 0, b.DesiredSize.Width, s.Height)); return s; }
}
/// <summary>Картинка слева, слова справа от неё, низ — вровень</summary>
sealed partial class Aside : Panel {
    private readonly UIElement a, b; private readonly double gap;
    public Aside(UIElement a, UIElement b, double gap) { (this.a, this.b, this.gap) = (a, b, gap); Children.Add(a); Children.Add(b); }
    protected override Windows.Foundation.Size MeasureOverride(Windows.Foundation.Size r) { a.Measure(r); b.Measure(new(Math.Max(0, r.Width - a.DesiredSize.Width - gap), r.Height)); return new(double.IsFinite(r.Width) ? r.Width : a.DesiredSize.Width + gap + b.DesiredSize.Width, Math.Max(a.DesiredSize.Height, b.DesiredSize.Height)); }
    protected override Windows.Foundation.Size ArrangeOverride(Windows.Foundation.Size s) { var x = a.DesiredSize.Width; a.Arrange(new(0, s.Height - a.DesiredSize.Height, x, a.DesiredSize.Height)); b.Arrange(new(x + gap, s.Height - b.DesiredSize.Height, Math.Max(0, s.Width - x - gap), b.DesiredSize.Height)); return s; }
}
