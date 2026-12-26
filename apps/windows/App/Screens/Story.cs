using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Media.Core;
using Windows.Media.Editing;
using Windows.Media.MediaProperties;
using Windows.Media.Playback;
using Windows.Media.Transcoding;
using Windows.Storage;

namespace DalyWave;

/// <summary>«История»: выбрать момент песни и собрать вертикальное видео 1080×1920 — собирает сама Windows</summary>
static class StoryDialog {
    private const string K = "components.music.StoryShare.", M = "components.music.StoryMoment.";
    private static readonly int[] lengths = [15_000, 30_000, 60_000];
    private enum Step { Pick, Work, Ready, Failed }

    public static Layer Open(AppModel app, Track x) => Panel(L(K + "title"), layer => {
        var p = app.Player;
        var (step, share, why, file) = (new State<Step>(), new State<double?>(null), new State<string>("failed"), new State<string>(""));
        var (hook, lyrics, bars) = (new State<TrackHook?>(null), new State<Arr<LyricsLine>>([]), new State<Arr<double>>([]));
        var (start, length, listening) = (new State<long>(), new State<int>(15_000), new State<bool>());
        CancellationTokenSource? hearing = null, work = null;
        // Без звука на сервере выбирать можно только внутри 30-секундного отрывка
        long Total() => hook.Value?.Ready == true ? x.DurationMs : 30_000;
        void Move(long ms) => start.Value = Math.Max(0, Math.Min(ms, Total() - length.Value));
        void Fail(string key) => (why.Value, step.Value) = (key, Step.Failed);

        async void Load() {
            try {
                var h = await app.Core.Get<TrackHook>($"/api/tracks/{x.Id}/hook");
                if (!h.Ready && h.PreviewUrl == null) { Fail("noAudio"); return; }
                hook.Value = h; Move(h.Ready ? h.StartMs : 0);
                if (p.Track?.Id == x.Id && p.Peaks.Count > 0) bars.Value = p.Peaks;
                else if (await app.Core.Maybe<TrackAnalysis>($"/api/tracks/{x.Id}/analysis") is { EnergyCurve.Count: > 0 } a && a.EnergyCurve.Max() is > 0 and var top) bars.Value = a.EnergyCurve.Select(v => (double)v / top).ToArr();
                if (await app.Core.Maybe<TrackLyrics>($"/api/tracks/{x.Id}/lyrics") is { Kind: LyricsKind.Synced } l) lyrics.Value = l.Lines;
            } catch (CoreError) { Fail("failed"); }
        }
        void Stop() { hearing?.Cancel(); if (listening.Value) { p.StopPreview(); listening.Value = false; } }
        async void Listen() {
            listening.Value = true; var stop = (hearing = new()).Token;
            if (!await p.Preview(x, start.Value)) { listening.Value = false; p.StopPreview(); app.Show(K + "listenFailed", error: true); return; }
            try { await Task.Delay(length.Value, stop); Stop(); } catch (OperationCanceledException) { }
        }
        // Строки выбранного куска: та, что звучит в начале, — с нуля
        List<(long at, string text)> Lines() {
            var res = new List<(long, string)>();
            if (hook.Value?.Ready != true) return res;
            foreach (var l in lyrics.Value) { var at = l.TMs - start.Value; if (at < 0) { res.Clear(); res.Add((0, l.Text)); } else if (at < length.Value) res.Add((at, l.Text)); }
            return res;
        }
        async void Build() {
            Stop();
            (share.Value, step.Value) = (null, Step.Work);
            var stop = (work = new()).Token;
            try { file.Value = await Render(app, x, start.Value, length.Value, Quiet(Lines), v => { if (!stop.IsCancellationRequested) share.Value = v; }, stop); if (!stop.IsCancellationRequested) step.Value = Step.Ready; }
            catch (OperationCanceledException) { } catch (Exception e) { App.Log(e); if (!stop.IsCancellationRequested) Fail((e as CoreError)?.Code == "no_audio" ? "noAudio" : "failed"); }
        }
        layer.Closed += () => { work?.Cancel(); Stop(); };
        Load();

        FrameworkElement Moment() {
            var s = new Slide(L(M + "moment"), () => (double)start.Value / Total(), _ => { }, _ => Format.Clock(start.Value)) { Height = 72 };
            double? grab = null;
            var drawn = new State<int>();
            var (frame, row, width) = (Plate(null, Ink.Fill2, 8, line: Ink.Text1).Also(b => b.BorderThickness = new(2)).Left(), new Grid { ColumnSpacing = 2 }, new State<double>());
            var box = new Grid { Height = 72, Background = Ink.Clear, Children = { frame, row } };
            box.SizeChanged += (_, e) => width.Value = e.NewSize.Width;
            frame.Bind(f => { f.Width = Math.Max(28, width.Value * length.Value / Total()); f.Margin = new(width.Value * start.Value / Total(), 0, 0, 0); });
            Effect(() => (n: Math.Max(1, (int)(width.Value / 5)), bars.Value), k => {
                row.Children.Clear(); row.ColumnDefinitions.Clear();
                foreach (var (v, i) in Peaks.Bars(k.Value, x.Id, k.n).Select((v, i) => (v, i))) {
                    row.ColumnDefinitions.Add(new() { Width = new(1, GridUnitType.Star) });
                    var at = (i + 0.5) / k.n; var bar = Plate(null, null, 1.5).Size(height: Math.Max(3, v * 50)).Mid();
                    Grid.SetColumn(bar, i); row.Children.Add(bar);
                }
                drawn.Value++;
            });
            Effect(() => { _ = drawn.Value; var n = Math.Max(1, row.Children.Count); var (a, b) = ((double)start.Value / Total(), (double)(start.Value + length.Value) / Total()); foreach (var (bar, i) in row.Children.OfType<Border>().Select((c, i) => (c, i))) { var at = (i + 0.5) / n; bar.Background = at >= a && at <= b ? Ink.Text1 : Ink.Fill3; } });
            void Follow(double px) => Move((long)((px / Math.Max(1, width.Value) - (grab ?? 0.5) * length.Value / Total()) * Total()) / 500 * 500);
            box.PointerPressed += (_, e) => { box.CapturePointer(e.Pointer); Stop(); var at = e.GetCurrentPoint(box).Position.X; var inside = (at / Math.Max(1, width.Value) - (double)start.Value / Total()) / ((double)length.Value / Total()); grab = inside is >= 0 and <= 1 ? inside : 0.5; Follow(at); };
            box.PointerMoved += (_, e) => { if (grab != null) Follow(e.GetCurrentPoint(box).Position.X); };
            box.PointerReleased += (_, e) => { grab = null; box.ReleasePointerCapture(e.Pointer); }; box.PointerCaptureLost += (_, _) => grab = null;
            // Тот же выбор — стрелками
            var keys = new Press(() => { }, box) { Lit = Lit.None, HorizontalContentAlignment = HorizontalAlignment.Stretch }.Bind(b => b.Label = $"{L(M + "moment")}: {Format.Clock(start.Value)}");
            keys.KeyDown += (_, e) => { var way = e.Key switch { Windows.System.VirtualKey.Right => 1, Windows.System.VirtualKey.Left => -1, _ => 0 }; if (way == 0) return; e.Handled = true; Stop(); Move(start.Value + way * 1000); };
            return keys;
        }
        UIElement Picking() => Column(18, Row(14, Cover(x.Album?.Image, 64), Column(2, Txt(x.Title, 18, Weight.Semi, lines: 1), Txt(x.ArtistLine, 14, color: Ink.Text3, lines: 1)).Grow()),
            Wrapped(8, 8, lengths.Select(n => Choice(L(M + "sec", ("n", $"{n / 1000}")), () => length.Value == n, () => { Stop(); length.Value = n; Move(start.Value); }))), Moment(),
            Row(10, Txt(() => $"{Format.Clock(start.Value)} – {Format.Clock(Math.Min(Total(), start.Value + length.Value))}", 14, color: Ink.Text2, digits: true).Grow(),
                Soft(L(M + "chorus"), () => { Stop(); if (hook.Value is { } h) Move(h.StartMs); }, compact: true).ShowIf(() => hook.Value is { Ready: true } h && Math.Abs(h.StartMs - start.Value) > 400),
                SignButton(() => listening.Value ? Ic.stop : Ic.play, () => L(M + (listening.Value ? "stop" : "play")), () => { if (listening.Value) Stop(); else Listen(); }, size: 18, side: 40, fill: Ink.Fill2)),
            Live(() => Lines().FirstOrDefault().text, t => string.IsNullOrEmpty(t) ? null : Txt(t, 17, Weight.Medium, lines: 2)), Solid(L(K + "make"), Build).Wide().Bind(b => b.On = hook.Value != null));
        UIElement Ready() {
            var player = new MediaPlayer { Source = MediaSource.CreateFromUri(new(file.Value)), IsLoopingEnabled = true, AutoPlay = false };
            if (!Places.Shipped && Places.Env("DW_VOLUME") != null) player.Volume = 0;
            player.CommandManager.IsEnabled = false;
            var view = new MediaPlayerElement { AreTransportControlsEnabled = false }; view.SetMediaPlayer(player);
            var on = new State<bool>();
            OnGone(() => { view.SetMediaPlayer(null); player.Dispose(); });
            async void Save() { if (await Files.Save($"{x.ArtistLine} — {x.Title}.mp4") is { } to) { File.Copy(file.Value, to, true); app.Show(K + "saved", icon: "check"); } }
            return Column(16, Box(Plate(view, Ink.Hex(0), 8), SignButton(() => on.Value ? Ic.pause : Ic.play, () => L(on.Value ? "common.pause" : "common.play"), () => { on.Value = !on.Value; if (on.Value) { p.Pause(); player.Play(); } else player.Pause(); }, size: 22, side: 52, fill: Ink.Of(Ink.Black(0.45)), color: Ink.Snow).Center().Bottom().Margin(bottom: 12)).Size(250, 444).Center(),
                Row(10, Solid(L(K + "save"), Save, Ic.save).Wide().Grow(), Soft(L("mac.copy"), () => RewindScreen.Copy(file.Value), Ic.copy).Wide().Grow()), TextButton(L(K + "repick"), () => step.Value = Step.Pick, quiet: true).Center());
        }
        return Live(() => step.Value, s => s switch {
            Step.Pick => Picking(), Step.Ready => Ready(), Step.Failed => Column(16, Txt(L(K + why.Value), 16, color: Ink.Text2), Soft(L(K + "retry"), () => { step.Value = Step.Pick; Load(); }).Left()),
            _ => Column(18, Cover(x.Album?.Image, 180, 8).Center(), new ProgressBar { Maximum = 1, Width = 240, Foreground = Ink.Text1 }.Bind(b => { b.IsIndeterminate = share.Value == null; b.Value = share.Value ?? 0; }).Center(), Txt(() => share.Value is { } v ? L(K + "render", ("n", $"{(int)(v * 100)}")) : L(K + "prepare"), 15, color: Ink.Text2, digits: true).Center()).Margin(top: 40, bottom: 40),
        });
    }, 480);

    /// <summary>Кадр на каждую строку текста, под ними — звук выбранного куска</summary>
    private static async Task<string> Render(AppModel app, Track x, long start, int length, List<(long at, string text)> lines, Action<double> progress, CancellationToken stop) {
        var dir = Path.Combine(Places.Cache, "story"); Directory.CreateDirectory(dir);
        foreach (var old in Directory.EnumerateFiles(dir)) try { File.Delete(old); } catch (IOException) { }
        var name = Guid.NewGuid().ToString("N");
        var wav = Path.Combine(dir, name + ".wav");
        await app.Core.Data("download", new JsonObject { ["path"] = $"/api/tracks/{x.Id}/story/audio?startMs={start}&lengthMs={length}", ["to"] = wav });
        stop.ThrowIfCancellationRequested();
        if (x.Album?.Image is { } i) { await Pictures.Get(app.Url(i.Large), stop); await Pictures.Data(app.Url(i.Small)); }
        var film = new MediaComposition();
        if (lines.Count == 0 || lines[0].at > 0) lines.Insert(0, (0, ""));
        for (var n = 0; n < lines.Count; n++) {
            var ms = (n + 1 < lines.Count ? lines[n + 1].at : length) - lines[n].at;
            if (ms < 40) continue;
            var png = Path.Combine(dir, $"{name}-{n}.png");
            await File.WriteAllBytesAsync(png, await Frame(app, x, lines[n].text, stop), stop);
            film.Clips.Add(await MediaClip.CreateFromImageFileAsync(await StorageFile.GetFileFromPathAsync(png), TimeSpan.FromMilliseconds(ms)));
            stop.ThrowIfCancellationRequested();
        }
        film.BackgroundAudioTracks.Add(await BackgroundAudioTrack.CreateFromFileAsync(await StorageFile.GetFileFromPathAsync(wav)));
        var how = MediaEncodingProfile.CreateMp4(VideoEncodingQuality.HD1080p);
        (how.Video.Width, how.Video.Height, how.Video.Bitrate) = (1080, 1920, 6_000_000);
        (how.Video.FrameRate.Numerator, how.Video.FrameRate.Denominator) = (30, 1);
        var to = await (await StorageFolder.GetFolderFromPathAsync(dir)).CreateFileAsync("DalyWave.mp4", CreationCollisionOption.GenerateUniqueName);
        var going = film.RenderToFileAsync(to, MediaTrimmingPreference.Precise, how);
        going.Progress = (_, v) => App.Later(() => progress(v / 100));
        using var off = stop.Register(going.Cancel);
        var res = await going;
        return res == TranscodeFailureReason.None ? to.Path : throw new InvalidOperationException($"видео не собралось: {res}");
    }
    private static async Task<byte[]> Frame(AppModel app, Track x, string line, CancellationToken stop) {
        var url = x.Album?.Image is { } i ? app.Url(i.Large) : null;
        var owner = new Owner(null);
        try {
            var view = owner.Do(() => {
                var words = Column(6, Txt(x.Title, 21, Weight.Bold, Ink.Snow, 1, true), Txt(x.ArtistLine, 14.5, Weight.Medium, Ink.Of(Ink.White(0.7)), 1, true)).Size(width: 300);
                var brand = Row(6, Glyph(13, Ink.Of(Ink.White(0.6))), Txt("DalyWave", 10.5, Weight.Semi, Ink.Of(Ink.White(0.6)), 1));
                return new Grid { Background = Ink.Hex(0), Children = { Backdrop(() => x.Album?.Image?.Small, 0.5), Plate(null, url != null && Pictures.Ready(url) is { } b ? new ImageBrush { ImageSource = b, Stretch = Stretch.UniformToFill } : Ink.Hex(0x1a1a1a), 12).Size(240, 240).Center().Top().Margin(top: 83), words.Center().Top().Margin(top: 350), line == "" ? new Grid() : Txt(line, 18, Weight.Semi, Ink.Snow, 3, true).Size(width: 300).Center().Top().Margin(top: 436), brand.Center().Bottom().Margin(bottom: 24) } };
            });
            await Task.Delay(60, stop);
            return await Snap.Png(view, stop);
        } finally { owner.Dispose(); }
    }
}
