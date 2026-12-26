using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace DalyWave.Ui;

/// <summary>
/// Полоса, которую ведут мышью, стрелками и чтением с экрана: громкость, перемотка, эквалайзер. Доля — от 0 до 1.
/// `live` — действует на ходу, иначе — когда отпустили. Как она выглядит, решает `Paint`
/// </summary>
sealed partial class Slide : UserControl {
    private readonly Func<double> value; private readonly Action<double> set; private readonly bool live, up; private readonly Func<double, string> say;
    private readonly State<double?> drag = new();
    /// <summary>Держат мышью</summary>
    public bool Held => drag.Value != null;
    /// <summary>Доля, которую показывать: пока ведут — та, что под курсором</summary>
    public double At => drag.Value ?? value();
    public double Step { get; init; } = 0.05;
    private readonly Owner? owner = Owner.Now;

    public Slide(string label, Func<double> value, Action<double> set, Func<double, string> say, bool live = true, bool up = false) {
        (this.value, this.set, this.say, this.live, this.up) = (value, set, say, live, up);
        AutomationProperties.SetName(this, label);
        (IsTabStop, UseSystemFocusVisuals, FocusVisualPrimaryBrush, FocusVisualSecondaryBrush, HorizontalContentAlignment, VerticalContentAlignment) = (true, true, Ink.Text1, Ink.Clear, HorizontalAlignment.Stretch, VerticalAlignment.Stretch);
        PointerPressed += (_, e) => { if (!IsEnabled || !e.GetCurrentPoint(this).Properties.IsLeftButtonPressed && e.Pointer.PointerDeviceType == Microsoft.UI.Input.PointerDeviceType.Mouse) return; CapturePointer(e.Pointer); e.Handled = true; Follow(e); };
        PointerMoved += (_, e) => { if (drag.Value != null) Follow(e); };
        PointerReleased += (_, e) => { if (drag.Value is not { } v) return; e.Handled = true; if (!live) Set(v); drag.Value = null; ReleasePointerCapture(e.Pointer); };
        PointerCaptureLost += (_, _) => drag.Value = null;
        KeyDown += (_, e) => {
            var way = e.Key switch { VirtualKey.Right or VirtualKey.Up => 1, VirtualKey.Left or VirtualKey.Down => -1, _ => 0 };
            if (way == 0 || Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down)) return;
            e.Handled = true; Set(Math.Clamp(value() + way * Step, 0, 1));
        };
        // Колесо над полосой громкости — громкость
        if (live) PointerWheelChanged += (_, e) => { e.Handled = true; Set(Math.Clamp(value() + Math.Sign(e.GetCurrentPoint(this).Properties.MouseWheelDelta) * Step, 0, 1)); };
    }
    private void Set(double v) { if (owner != null) owner.Do(() => set(v)); else set(v); }
    private void Follow(PointerRoutedEventArgs e) {
        var p = e.GetCurrentPoint(this).Position;
        var v = Math.Clamp(up ? 1 - p.Y / Math.Max(1, ActualHeight) : p.X / Math.Max(1, ActualWidth), 0, 1);
        drag.Value = v;
        if (live) Set(v);
    }
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);
    private sealed partial class Peer(Slide s) : FrameworkElementAutomationPeer(s), IRangeValueProvider, IValueProvider {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Slider;
        protected override object GetPatternCore(PatternInterface p) => p is PatternInterface.RangeValue or PatternInterface.Value ? this : base.GetPatternCore(p);
        public bool IsReadOnly => !s.IsEnabled;
        public double LargeChange => 0.1; public double SmallChange => s.Step; public double Maximum => 1; public double Minimum => 0;
        double IRangeValueProvider.Value => s.At;
        string IValueProvider.Value => s.say(s.At);
        void IRangeValueProvider.SetValue(double v) => s.Set(Math.Clamp(v, 0, 1));
        void IValueProvider.SetValue(string v) { }
    }
}

static partial class Kit {
    /// <summary>Линия с долей</summary>
    public static Slide LineSlide(string label, Func<double> value, Action<double> set, Func<double, string> say, bool live = true, double thick = 3, double step = 0.05) {
        var s = new Slide(label, value, set, say, live) { Step = step, Height = 24 };
        var (over, move) = (new State<bool>(), new ScaleTransform());
        var fill = new Border { Background = Ink.Text1, RenderTransform = move, CornerRadius = new(thick / 2) };
        var dot = Plate(null, Ink.Text1, 5.5).Size(11, 11).Left().Mid(); var shift = new TranslateTransform(); dot.RenderTransform = shift;
        s.Content = new Grid { Background = Ink.Clear, Children = { Box(Plate(null, Ink.Fill3, thick / 2), fill).Size(height: thick).Mid(), dot } };
        s.PointerEntered += (_, _) => over.Value = true; s.PointerExited += (_, _) => over.Value = false;
        void Put() { var v = Math.Clamp(Quiet(() => s.At), 0, 1); move.ScaleX = v; shift.X = v * s.ActualWidth - 5.5; }
        s.SizeChanged += (_, _) => Put();
        return s.Bind(x => { _ = x.At; Put(); dot.Visibility = (over.Value || x.Held) && x.IsEnabled ? Visibility.Visible : Visibility.Collapsed; });
    }

    /// <summary>Часы плеера: пока музыка идёт и окно перед человеком — обновляются сами</summary>
    public static State<double> Clock(int ms = 250) {
        var p = App.Now.Model.Player;
        var now = new State<double>(Quiet(() => p.PositionMs));
        Launch(() => (p.Position, App.Now.Window.Front || App.Now.Mini.Shown), async (k, ct) => {
            now.Value = Quiet(() => p.PositionMs);
            while (k.Position.Moving && k.Item2) { await Task.Delay(ms, ct); now.Value = Quiet(() => p.PositionMs); }
        });
        return now;
    }
    private static string PositionWords(double ms, double total) => L("components.music.Scrubber.valueText", ("pos", Format.Clock(ms)), ("dur", Format.Clock(total)));

    /// <summary>Полоса перемотки линией — для узких мест</summary>
    public static FrameworkElement LineScrubber(double size = 12) {
        var p = App.Now.Model.Player;
        var now = Clock();
        double Total() => Math.Max(1, p.Duration);
        var s = LineSlide(L("player.seek"), () => now.Value / Total(), v => p.Seek(v * Total()), v => PositionWords(v * Total(), Total()), live: false);
        s.Bind(x => { var t = Total(); x.IsEnabled = p.Track != null; });
        TextBlock Time(Func<double> ms) => Txt(() => Format.Clock(ms()), size, color: Ink.Text3, lines: 1, digits: true).Least(width: 34);
        return Row(10, Time(() => s.At * Total()).Also(t => t.TextAlignment = TextAlignment.Right), s.Grow(), Time(Total));
    }

    /// <summary>Громкость: значок выключает звук, полосу ведут мышью и колесом</summary>
    public static FrameworkElement VolumeLine(double width = 84) {
        var p = App.Now.Model.Player;
        var line = LineSlide(L("player.volume"), () => p.Now.Muted ? 0 : p.Now.Volume, v => { if (p.Now.Muted) p.Mute(false); p.Volume(v); }, v => $"{(int)Math.Round(v * 100)}%").Size(width, 24);
        return Row(6, SignButton(() => p.Now.Muted || p.Now.Volume == 0 ? Ic.muted : p.Now.Volume < 0.5 ? Ic.speakerLow : Ic.speaker, () => L(p.Now.Muted ? "player.unmute" : "player.mute"), () => p.Mute(!p.Now.Muted), size: 19, side: 34, color: Ink.Text2), line)
            .Bind(r => { var on = p.Now.Device.Volume; line.IsEnabled = on; r.Opacity = on ? 1 : 0.4; });
    }

    /// <summary>Форма волны трека: вести мышью, отпустить — перемотать. Ромб — где начнётся переход</summary>
    public static FrameworkElement WaveScrubber(double height = 38) {
        var p = App.Now.Model.Player;
        var now = Clock(100);
        double Total() => Math.Max(1, p.Duration);
        var line = App.Now.Model.Prefs.Scrubber == ScrubberKind.Line;
        var s = new Slide(L("player.seek"), () => now.Value / Total(), v => p.Seek(v * Total()), v => PositionWords(v * Total(), Total()), live: false) { Height = height, Step = 0.02 };
        // Форма рисуется один раз; сыгранное — та же форма, обрезанная по месту
        var (dim, bright, clip) = (new Microsoft.UI.Xaml.Shapes.Path { Fill = Ink.Of(Ink.White(0.24)) }, new Microsoft.UI.Xaml.Shapes.Path { Fill = Ink.Text1 }, new RectangleGeometry());
        var played = Box(bright); played.Clip = clip;
        var mark = new Border { Width = 7, Height = 7, Background = Ink.Accent, CornerRadius = new(1.5), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, RenderTransformOrigin = new(0.5, 0.5), RenderTransform = new RotateTransform { Angle = 45 } };
        s.Content = new Grid { Background = Ink.Clear, Children = { dim, played, mark } };
        var width = new State<double>();
        s.SizeChanged += (_, e) => width.Value = e.NewSize.Width;
        Effect(() => (p.Peaks, p.Track?.Id, width.Value), k => {
            Geometry Make() {
                if (line) return new RectangleGeometry { Rect = new(0, height / 2 - 3, Math.Max(1, k.Value), 6) };
                var bars = Peaks.Bars(k.Peaks, k.Id ?? "", Math.Max(1, (int)(k.Value / 4)));
                var (g, step) = (new System.Text.StringBuilder("F1 "), k.Value / Math.Max(1, bars.Length));
                for (var i = 0; i < bars.Length; i++) {
                    var (h, x) = (Math.Max(4, bars[i] * height), (i + 0.5) * step);
                    g.Append(System.Globalization.CultureInfo.InvariantCulture, $"M{x - 1.2:0.##} {(height - h) / 2 + 1.2:0.##}a1.2 1.2 0 0 1 2.4 0v{h - 2.4:0.##}a1.2 1.2 0 0 1 -2.4 0z");
                }
                return Shape(g.ToString());
            }
            if (k.Value > 0) (dim.Data, bright.Data) = (Make(), Make());
        });
        s.Bind(x => { clip.Rect = new(0, -10, Math.Max(0, Math.Clamp(x.At, 0, 1) * width.Value), height + 20); });
        mark.Bind(m => {
            var (n, total) = (p.Now, p.Duration);
            var on = n.HasNext && n.Pending == null && n.Transition != "gapless" && n.Repeat != LoopMode.One && total > 30_000 && width.Value > 0;
            m.Visibility = on ? Visibility.Visible : Visibility.Collapsed;
            if (on) m.Margin = new((total - (n.Transition == "smooth" ? 6400 : 4400)) / total * width.Value - 3.5, -9, 0, 0);
        });
        TextBlock Time(Func<string> t) => Txt(t, 13, color: Ink.Text2, lines: 1, digits: true);
        return Column(6, s, Row(0, Time(() => Format.Clock(s.At * Total())), Spring(), Time(() => "−" + Format.Clock(Math.Max(0, (1 - s.At) * Total())))));
    }
}

/// <summary>Форма волны: настоящая с сервера, а пока её нет — похожая на песню и всегда одна и та же для этого трека</summary>
static class Peaks {
    public static double[] Bars(IReadOnlyList<double> peaks, string seed, int count) {
        if (peaks.Count == 0) return Synthetic(seed, count);
        var all = new double[count];
        for (var i = 0; i < count; i++) {
            var a = Math.Min(peaks.Count - 1, (int)((long)i * peaks.Count / count)); var b = Math.Clamp((int)((long)(i + 1) * peaks.Count / count), a + 1, peaks.Count);
            var top = 0.0; for (var k = a; k < b; k++) top = Math.Max(top, peaks[k]);
            all[i] = Math.Clamp(top, 0.08, 1);
        }
        return all;
    }
    private static readonly (double at, double level)[] sections = [(0, 0.3), (0.08, 0.56), (0.24, 0.88), (0.37, 0.6), (0.5, 0.92), (0.64, 0.46), (0.74, 0.96), (0.9, 0.34), (0.97, 0.16)];
    private static double[] Synthetic(string seed, int count) {
        var state = System.Text.Encoding.UTF8.GetBytes(seed).Aggregate(2_166_136_261u, (a, b) => unchecked((a ^ b) * 16_777_619));
        double Next() { unchecked { state += 0x6d2b79f5; var x = (state ^ (state >> 15)) * (1 | state); x = (x + ((x ^ (x >> 7)) * (61 | x))) ^ x; return (x ^ (x >> 14)) / 4_294_967_296.0; } }
        var raw = new double[count];
        for (var i = 0; i < count; i++) { var level = sections.Last(s => (double)i / Math.Max(1, count - 1) >= s.at).level; var a = Next(); raw[i] = Math.Clamp(level * (0.7 + 0.3 * a) + (Next() - 0.5) * 0.1, 0.08, 1); }
        return [.. raw.Select((v, i) => (v * 2 + raw[Math.Max(0, i - 1)] + raw[Math.Min(count - 1, i + 1)]) / 4)];
    }
}
