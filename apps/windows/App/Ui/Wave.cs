using System.Diagnostics;
using System.Numerics;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.UI.Composition;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;

namespace DalyWave.Ui;

/// <summary>Наклон, сдвиг, размах, частота — и насколько рисунок гаснет слева и справа</summary>
readonly record struct WaveLayout(Vector4 Shape, Vector2 Fade) {
    public static readonly WaveLayout Hero = new(new(0.09f, -0.06f, 1, 1), new(0.42f, 0)), Stage = new(new(-0.06f, 0, 0.85f, 1), default), Card = new(new(-0.2f, 0, 0.9f, 1.6f), default);
}

/// <summary>Что волна делает прямо сейчас. Одна на приложение: переход с главной в плеер её не сбивает (apps/apple/Shared/UI/WaveEngine.swift)</summary>
sealed class WaveEngine {
    private static readonly Dictionary<string, (uint[] dark, uint[] light, float energy, float spectrum)> looks = new() {
        ["any"] = ([0x07050f, 0x1d1048, 0xb01cf0, 0xffd8ea], [0xfbfafc, 0xe6d6f4, 0xb01cf0, 0x5a14b8], 0.5f, 1), ["energetic"] = ([0x0e0602, 0x7a2208, 0xff6a1a, 0xffd27a], [0xfffaf6, 0xffd8b8, 0xff7a2a, 0xb83c0a], 0.78f, 0),
        ["happy"] = ([0x0c0410, 0x5c0f5e, 0xff4fa8, 0xffe9a8], [0xfff8fb, 0xffd3ea, 0xff4fa8, 0xa8166a], 0.66f, 0), ["calm"] = ([0x020509, 0x0a2a52, 0x1d8cbc, 0xaef0ff], [0xf6fafd, 0xcfe8f5, 0x2a9ccc, 0x0a5486], 0.42f, 0),
        ["sad"] = ([0x05040b, 0x1c1946, 0x5b50c4, 0xd3ccff], [0xf9f8ff, 0xdcd8fb, 0x7a6ee0, 0x372c94], 0.3f, 0),
    };
    private static readonly Vector3[] spectrum = [.. new uint[] { 0x4b21ff, 0xb01cf0, 0xff3d7a, 0xff9a3c }.Select(Linear)];
    private static Vector3 Linear(uint hex) => new(MathF.Pow((hex >> 16 & 255) / 255f, 2.2f), MathF.Pow((hex >> 8 & 255) / 255f, 2.2f), MathF.Pow((hex & 255) / 255f, 2.2f));
    /// <summary>Краска на бумаге: сколько света она поглощает</summary>
    private static Vector3 Absorb(Vector3 c) { static float A(float v) => MathF.Min(4, -MathF.Log(MathF.Max(v, 0.018f))); return new(A(c.X), A(c.Y), A(c.Z)); }
    private static Vector3[] Palette(string mood, bool light) { var l = looks.GetValueOrDefault(mood, looks["any"]); return light ? [.. l.light.Select(Linear).Select((c, i) => i == 0 ? c : Absorb(c))] : [.. l.dark.Select(Linear)]; }

    public LevelMeter? Levels { get; set; }
    /// <summary>Сетка долей играющего трека: темп и первая доля</summary>
    public (double Bpm, double PhaseMs)? Grid { get; set; }
    private bool playing;
    private float time = 17.3f, beat, energy = 0.3f, expand = 1, flash, mix = 1;
    private Vector3 bands, ripple = new(0, 9, 0), prev;
    private string mood = "any";
    private (Vector3[] dark, Vector3[] light, float spectrum) from, to;
    private double last, expandAt = -1, lastOnset;
    private float peak = 0.05f, onset, mean, dev; private int seen = -1;
    // После палитр: порядок статических полей — порядок их создания
    public static readonly WaveEngine Shared = new();
    private WaveEngine() => from = to = (Palette("any", false), Palette("any", true), 1);
    private static double Now => Stopwatch.GetElapsedTime(0).TotalSeconds;

    public void SetMood(string next) {
        if (next == mood) return;
        from = (Blend(from.dark, to.dark), Blend(from.light, to.light), from.spectrum + (to.spectrum - from.spectrum) * Eased);
        to = (Palette(next, false), Palette(next, true), looks.GetValueOrDefault(next, looks["any"]).spectrum);
        (mood, mix) = (next, 0);
    }
    public void SetPlaying(bool on) => playing = on;
    /// <summary>Волну запустили: лента разворачивается из линии</summary>
    public void Start() => (expand, expandAt, flash) = (0, Now, 0.55f);
    public void Skip() { ripple = new(Random.Shared.NextSingle() * 0.6f - 0.3f, 0, 1); energy *= 0.7f; }
    public void Like() => flash = 1;
    private float Eased => mix < 0.5f ? 4 * mix * mix * mix : 1 - MathF.Pow(-2 * mix + 2, 3) / 2;
    private Vector3[] Blend(Vector3[] a, Vector3[] b) => [.. a.Zip(b, (x, y) => Vector3.Lerp(x, y, Eased))];

    public void Step() {
        var now = Now;
        var dt = (float)Math.Min(0.25, now - last);
        // Волну рисуют два экрана сразу (плеер поверх главной) — время идёт один раз
        if (dt <= 0.004f) return;
        last = now;
        mix = MathF.Min(1, mix + dt / 1.2f);
        if (expandAt >= 0) { var k = (float)Math.Min(1, (now - expandAt) / 1.6); expand = k >= 1 ? 1 : 1 - MathF.Pow(2, -10 * k); if (k >= 1) expandAt = -1; }
        flash *= MathF.Exp(-dt * 2.6f);
        ripple.Y += dt;
        var (level, count) = Levels?.Read() ?? (null, 0);
        if (playing && level != null && count > 0) Listen(level, count, dt, now);
        else {
            bands *= MathF.Exp(-dt * 3);
            beat = playing ? Pulse() * 0.8f : 0.12f * (0.5f + 0.5f * (float)Math.Sin(now * 0.9));
            energy += ((playing ? looks.GetValueOrDefault(mood, looks["any"]).energy : 0.16f) - energy) * (1 - MathF.Exp(-dt * 2.2f));
        }
        time += dt * (0.16f + 0.62f * energy);
    }
    private float Pulse() {
        if (Grid is not { Bpm: > 0 } g) return 0;
        var pos = (App.Now.Model.Player.PositionMs - g.PhaseMs) / 1000 * (g.Bpm / 60);
        if (pos < 0) return 0;
        var phase = (float)(pos - Math.Floor(pos));
        return MathF.Min(1, phase / 0.035f) * MathF.Exp(-phase * 5.2f) * ((long)pos % 4 == 0 ? 1 : 0.62f);
    }
    private void Listen(SoundLevel l, int count, float dt, double now) {
        float Raw(int i) => Math.Clamp((20 * MathF.Log10(MathF.Max(l.Bands.Count > i ? (float)l.Bands[i] : 0, 1e-6f)) + 66) / 60, 0, 1);
        var raw = new Vector3(Raw(0), Raw(1), Raw(2));
        bands += (raw - bands) * (1 - MathF.Exp(-dt * 14));
        if (count != seen) {
            seen = count;
            var up = Vector3.Max(Vector3.Zero, raw - prev);
            var flux = (up.X + up.Y + up.Z) / 3;
            prev = raw;
            mean += (flux - mean) * 0.06f; dev += (MathF.Abs(flux - mean) - dev) * 0.06f;
            if (flux > mean + 1.7f * dev + 0.01f && now - lastOnset > 0.17) (lastOnset, onset) = (now, 1);
        }
        onset *= MathF.Exp(-dt * 7);
        beat = MathF.Max(Pulse() * 0.8f, onset * 0.95f);
        var rms = (float)l.Rms;
        peak = MathF.Max(MathF.Max(peak * MathF.Exp(-dt * 0.15f), rms), 0.02f);
        energy += (MathF.Min(1, MathF.Pow(rms / peak, 1.4f) * 0.95f + raw.X * 0.25f) - energy) * (1 - MathF.Exp(-dt * 4));
    }

    /// <summary>То, что получает шейдер; раскладка — как в Wave.hlsl</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct Uniforms { public Vector4 C0, C1, C2, C3, S0, S1, S2, S3, Layout, Bands, Ripple; public Vector2 Res, Fade; public float Time, Beat, Energy, Expand, Flash, Spectrum, Light, Additive; }
    public Uniforms Fill(WaveLayout l, Vector2 size, bool light, bool additive, bool still) {
        static Vector4 F(Vector3 v) => new(v, 0);
        var c = light ? Blend(from.light, to.light) : Blend(from.dark, to.dark);
        var s = light ? [.. spectrum.Select(Absorb)] : spectrum;
        return new() {
            C0 = F(c[0]), C1 = F(c[1]), C2 = F(c[2]), C3 = F(c[3]), S0 = F(s[0]), S1 = F(s[1]), S2 = F(s[2]), S3 = F(s[3]), Layout = l.Shape, Bands = F(bands), Ripple = F(still ? new(0, 9, 0) : ripple), Res = size, Fade = l.Fade,
            Time = time, Beat = still ? 0 : beat, Energy = still ? MathF.Max(energy, 0.42f) : energy, Expand = still ? 1 : expand, Flash = still ? 0 : flash, Spectrum = from.spectrum + (to.spectrum - from.spectrum) * Eased, Light = light ? 1 : 0, Additive = additive ? 1 : 0,
        };
    }
}

/// <summary>Живая волна на экране. `additive` — только свет, поверх обложки; `active` — пока её видно: спрятанная не рисуется</summary>
sealed partial class WaveView : Grid {
    private readonly WaveLayout layout; private readonly bool additive; private readonly Func<bool> active;
    private readonly DispatcherQueueTimer timer = DispatcherQueue.GetForCurrentThread().CreateTimer();
    private WaveCanvas? canvas;
    private bool broken, wanted;
    private readonly Tint tint = Ink.Now;

    public WaveView(WaveLayout layout, Func<bool> active, bool additive = false) {
        (this.layout, this.active, this.additive) = (layout, active, additive);
        IsHitTestVisible = false;
        this.Mute();
        // Волне хватает половинной чёткости и тридцати кадров: рисунок мягкий, а видеокарта почти не греется
        timer.Interval = TimeSpan.FromMilliseconds(33);
        timer.Tick += (_, _) => Draw();
        Loaded += (_, _) => { Turn(); Draw(); };
        Unloaded += (_, _) => { timer.Stop(); canvas?.Dispose(); canvas = null; };
        SizeChanged += (_, _) => Draw();
        this.Bind(_ => { wanted = active(); Turn(); });
        // Движение выключено — кадр один, но тему и настроение он знает
        Effect(() => (App.Now.Model.Prefs.Theme, App.Now.Model.Player.Wave.Settings.Mood), _ => App.Later(Draw), first: false);
        OnGone(timer.Stop);
    }
    private void Turn() { if (wanted && IsLoaded && !Kit.Calm && canvas?.Slow != true) timer.Start(); else timer.Stop(); }
    private void Draw() {
        if (broken || !IsLoaded || ActualWidth < 2 || ActualHeight < 2) return;
        try {
            var scale = Math.Min(1.5, Math.Sqrt(1_000_000 / (ActualWidth * ActualHeight)));
            canvas ??= new WaveCanvas(this);
            if (canvas.Slow) timer.Stop();
            var still = Kit.Calm || canvas.Slow;
            if (!still) WaveEngine.Shared.Step();
            canvas.Draw(Math.Max(8, (int)Math.Round(ActualWidth * scale)), Math.Max(8, (int)Math.Round(ActualHeight * scale)), size => WaveEngine.Shared.Fill(layout, size, !tint.Dark && !additive, additive, still));
        } catch (GpuLost) { canvas?.Dispose(); canvas = null; } catch (Exception e) { broken = true; timer.Stop(); App.Log(e); }
    }
}

/// <summary>Чужой объект COM. Методы зовём по номеру в его таблице — столько Direct3D, сколько нам нужно, обёртки не требует</summary>
unsafe sealed class Com(void* p) : IDisposable {
    private void* p = p;
    public void* It => p != null ? p : throw new ObjectDisposedException(nameof(Com));
    public static implicit operator void*(Com? c) => c == null ? null : c.p;
    public void* this[int method] => (*(void***)It)[method];
    public Com As(string id) { var g = new Guid(id); void* o; Check(((delegate* unmanaged<void*, Guid*, void**, int>)this[0])(p, &g, &o)); return new(o); }
    public void Dispose() { if (p == null) return; ((delegate* unmanaged<void*, uint>)this[2])(p); p = null; }
    /// <summary>Ошибки Direct3D — исключениями; пропавшее видеоядро — отдельным</summary>
    public static void Check(int code) {
        if (code is unchecked((int)0x887A0005) or unchecked((int)0x887A0006) or unchecked((int)0x887A0007) or unchecked((int)0x887A0020)) throw new GpuLost(code);
        if (code < 0) throw Marshal.GetExceptionForHR(code) ?? new COMException(null, code);
    }
}
/// <summary>Видеоядро пропало: обновился драйвер, компьютер уснул. Всё, что на нём было, надо заводить заново</summary>
sealed class GpuLost(int code) : Exception($"видеоядро пропало 0x{code:X8}");

/// <summary>Один шейдер во всю панель — Direct3D 11</summary>
unsafe sealed class WaveCanvas : IDisposable {
    [DllImport("d3d11.dll")] private static extern int D3D11CreateDevice(void* adapter, int driver, void* software, uint flags, int* levels, uint count, uint sdk, void** device, int* level, void** context);
    [DllImport("d3dcompiler_47.dll")] private static extern int D3DCompile(byte* text, nuint length, byte* name, void* defines, void* include, byte* entry, byte* target, uint flags, uint more, void** code, void** errors);
    private struct PictureWanted { public int Width, Height, Mips, Layers, Format, Samples, Quality, Usage, Bind, Cpu, Misc; }
    private struct BufferWanted { public int Bytes, Usage, Bind, Cpu, Misc, Stride; }
    private struct Viewport { public float X, Y, Width, Height, Near, Far; }

    // Видеоядро и шейдеры — одни на все волны
    private static Com? device, context, vertex, pixel, buffer;
    private static CompositionGraphicsDevice? painter;
    /// <summary>Видеокарты нет, рисует процессор: волна стоит</summary>
    private static bool slow;
    public bool Slow => slow;
    private Com? paper, picture, target;
    private readonly CompositionDrawingSurface surface;
    private readonly SpriteVisual layer;
    private readonly FrameworkElement place;
    private (int w, int h) size;

    private static void Begin() {
        if (device != null) { try { Com.Check(((delegate* unmanaged<void*, int>)device[39])(device)); return; } catch (GpuLost) { End(); } }
        void* d; void* c; var level = 0xB000;
        slow = false;
        if (D3D11CreateDevice(null, 1, null, 0x20, &level, 1, 7, &d, null, &c) < 0) { slow = true; Com.Check(D3D11CreateDevice(null, 5, null, 0x20, &level, 1, 7, &d, null, &c)); }
        (device, context) = (new(d), new(c));
        // Один треугольник на весь экран; вершины — по часовой стрелке, иначе Direct3D отбросит его как изнанку
        vertex = Shader("float4 main(uint id : SV_VertexID) : SV_Position { return float4(id == 2 ? 3.0 : -1.0, id == 1 ? 3.0 : -1.0, 0.0, 1.0); }", "vs_5_0", 12);
        pixel = Shader(File.ReadAllText(Places.Asset("Wave.hlsl")), "ps_5_0", 15);
        var b = new BufferWanted { Bytes = sizeof(WaveEngine.Uniforms), Bind = 4 };
        void* made; Com.Check(((delegate* unmanaged<void*, BufferWanted*, void*, void**, int>)device[3])(device, &b, null, &made));
        buffer = new(made);
    }
    private static void End() { painter?.Dispose(); painter = null; foreach (var c in (Com?[])[buffer, pixel, vertex, context, device]) c?.Dispose(); device = context = vertex = pixel = buffer = null; }
    private static Com Shader(string text, string target, int method) {
        var (t, name, main) = (Encoding.UTF8.GetBytes(text), Encoding.ASCII.GetBytes(target + '\0'), "main\0"u8.ToArray());
        void* code = null; void* errors = null; int result;
        fixed (byte* a = t, b = name, c = main) result = D3DCompile(a, (nuint)t.Length, null, null, null, c, b, 0x8000, 0, &code, &errors);
        static void* At(Com blob) => ((delegate* unmanaged<void*, void*>)blob[3])(blob);
        static nuint Long(Com blob) => ((delegate* unmanaged<void*, nuint>)blob[4])(blob);
        using Com? made = code == null ? null : new(code), wrong = errors == null ? null : new(errors);
        if (result < 0 || made == null) throw new InvalidOperationException($"шейдер {target}: {(wrong == null ? $"0x{result:X8}" : Marshal.PtrToStringUTF8((nint)At(wrong), (int)Long(wrong)))}");
        void* s; Com.Check(((delegate* unmanaged<void*, void*, nuint, void*, void**, int>)device![method])(device, At(made), Long(made), null, &s));
        return new(s);
    }

    /// <summary>Рисуем в поверхность композиции: `SwapChainPanel` прозрачным не бывает — сквозь него видна не картинка под ним, а подложка окна</summary>
    public WaveCanvas(FrameworkElement place) {
        Begin();
        var layers = ElementCompositionPreview.GetElementVisual(place).Compositor;
        if (painter == null) {
            var native = new Guid("fab19398-6d19-4d8a-b752-8f096c396069");
            Com.Check(Marshal.QueryInterface(((WinRT.IWinRTObject)layers).NativeObject.ThisPtr, in native, out var p));
            using var maker = new Com((void*)p);
            void* made; Com.Check(((delegate* unmanaged<void*, void*, void**, int>)maker[3])(maker, device, &made));
            using var kept = new Com(made);
            painter = CompositionGraphicsDevice.FromAbi((nint)made);
        }
        surface = painter.CreateDrawingSurface(new(8, 8), Microsoft.Graphics.DirectX.DirectXPixelFormat.B8G8R8A8UIntNormalized, Microsoft.Graphics.DirectX.DirectXAlphaMode.Premultiplied);
        var id = new Guid("2d6355c2-ad57-4eae-92e4-4c3eff65d578");
        Com.Check(Marshal.QueryInterface(((WinRT.IWinRTObject)surface).NativeObject.ThisPtr, in id, out var q));
        paper = new((void*)q);
        // Картинка мельче места: растягивает её сама Windows
        layer = layers.CreateSpriteVisual();
        var brush = layers.CreateSurfaceBrush(surface);
        brush.Stretch = CompositionStretch.Fill;
        layer.Brush = brush;
        layer.RelativeSizeAdjustment = Vector2.One;
        ElementCompositionPreview.SetElementChildVisual(place, layer);
        this.place = place;
    }
    public void Draw(int w, int h, Func<Vector2, WaveEngine.Uniforms> fill) {
        if (size.w != w || size.h != h || target == null) {
            target?.Dispose(); picture?.Dispose(); target = picture = null;
            Com.Check(((delegate* unmanaged<void*, long, int>)paper![5])(paper, (uint)w | (long)h << 32));
            var want = new PictureWanted { Width = w, Height = h, Mips = 1, Layers = 1, Format = 87, Samples = 1, Bind = 0x20 };
            void* t; Com.Check(((delegate* unmanaged<void*, PictureWanted*, void*, void**, int>)device![5])(device, &want, null, &t));
            picture = new(t);
            void* v; Com.Check(((delegate* unmanaged<void*, void*, void*, void**, int>)device[9])(device, picture, null, &v));
            target = new(v);
            size = (w, h);
        }
        var u = fill(new(w, h));
        ((delegate* unmanaged<void*, void*, uint, void*, void*, uint, uint, void>)context![48])(context, buffer, 0, null, &u, 0, 0);
        var view = new Viewport { Width = w, Height = h, Far = 1 };
        void* one = target; void* con = buffer;
        ((delegate* unmanaged<void*, uint, void**, void*, void>)context[33])(context, 1, &one, null);
        ((delegate* unmanaged<void*, uint, Viewport*, void>)context[44])(context, 1, &view);
        ((delegate* unmanaged<void*, int, void>)context[24])(context, 4);
        ((delegate* unmanaged<void*, void*, void**, uint, void>)context[11])(context, vertex, null, 0);
        ((delegate* unmanaged<void*, void*, void**, uint, void>)context[9])(context, pixel, null, 0);
        ((delegate* unmanaged<void*, uint, uint, void**, void>)context[16])(context, 0, 1, &con);
        ((delegate* unmanaged<void*, uint, uint, void>)context[13])(context, 3, 0);
        ((delegate* unmanaged<void*, uint, void*, void*, void>)context[33])(context, 0, null, null);
        // Поверхность живёт в общем листе Windows: место на нём каждый раз своё
        var id = new Guid("6f15aaf2-d208-4e89-9ab4-489535d34f9c");
        void* sheet; (int x, int y) at;
        Com.Check(((delegate* unmanaged<void*, void*, Guid*, void**, (int, int)*, int>)paper![3])(paper, null, &id, &sheet, &at));
        using (var s = new Com(sheet)) ((delegate* unmanaged<void*, void*, uint, uint, uint, uint, void*, uint, void*, void>)context[46])(context, s, 0, (uint)at.x, (uint)at.y, 0, picture, 0, null);
        Com.Check(((delegate* unmanaged<void*, int>)paper[4])(paper));
    }
    public void Dispose() { ElementCompositionPreview.SetElementChildVisual(place, null); layer.Brush?.Dispose(); layer.Dispose(); target?.Dispose(); picture?.Dispose(); paper?.Dispose(); surface.Dispose(); target = picture = paper = null; }
}
