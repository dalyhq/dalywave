using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace DalyWave;

/// <summary>Лента незнакомых треков: что показать, припев по кругу, отклики волне</summary>
sealed class Discoveries(AppModel app) : Model {
    public sealed record Card(Track Track) { public TrackClip? Clip { get; init; } public int Asked { get; init; } }
    public LiveList<Card> Cards { get; } = new();
    public bool Loading { get => Read(field); private set => Write(ref field, value); }
    public bool Failed { get => Read(field); private set => Write(ref field, value); }
    public string? Current { get => Read(field); private set => Write(ref field, value); }
    private readonly Dictionary<string, TrackHook?> hooks = [];
    private CancellationTokenSource sound = new(), videos = new();
    private WaveSettings settings = new();
    private string? session; private bool more; private long entered;

    public async Task Start() {
        if (Cards.Count > 0 || Loading) return;
        (Loading, Failed) = (true, false);
        try {
            // «Незнакомое» могло кончиться — тогда лента идёт из «Знакомого и нового»
            foreach (var c in (WaveCharacter[])[WaveCharacter.New, WaveCharacter.Mix]) {
                if (Cards.Count >= 5) break;
                settings = settings with { Character = c };
                var s = await app.Core.Api<WaveSession>("POST", "/api/wave/sessions", new JsonObject { ["settings"] = Json.Node(settings) });
                session = s.Id;
                Add(s.Queue);
                if (Cards.Count < 10) await Load();
            }
            Current = Cards.FirstOrDefault()?.Track.Id;
        } catch (CoreError) { Failed = Cards.Count == 0; }
        Loading = false;
        Moved(null);
    }
    private void Add(IEnumerable<WaveItem> items) { foreach (var i in items) if (Cards.All(c => c.Track.Id != i.Track.Id) && !app.Library.IsLiked(i.Track)) Cards.Add(new(i.Track)); }
    private async Task Load() { if (session != null && await app.Core.Maybe<WaveItems>($"/api/wave/sessions/{session}/next?count=12") is { } p) Add(p.Items); }
    public int Index => Cards.ToList().FindIndex(c => c.Track.Id == Current);

    /// <summary>Карточка сменилась: звук новой, видео соседей, добавка в конец ленты</summary>
    private async void Moved(string? old) {
        if (old != null && Cards.FirstOrDefault(c => c.Track.Id == old) is { } was && Environment.TickCount64 - entered < 4000) Feedback("skip", was.Track);
        entered = Environment.TickCount64;
        if (Index is not (>= 0 and var i)) return;
        sound.Cancel(); sound = new(); _ = Play(Cards[i].Track, sound.Token);
        videos.Cancel(); videos = new(); _ = Videos(i, videos.Token);
        if (i > Cards.Count - 5 && !more) { more = true; await Load(); more = false; }
    }
    private async Task Videos(int i, CancellationToken stop) {
        while (app.Motion.Allowed && !stop.IsCancellationRequested) {
            var near = Cards.Skip(Math.Max(0, i - 1)).Take(9).Where(c => c.Clip is null or { State: VideoState.Pending } && c.Asked < 6).Select(c => c.Track.Id).ToList();
            if (near.Count == 0) return;
            ClipList? got = null;
            try { got = await app.Core.Api<ClipList>("POST", "/api/clips", new JsonObject { ["trackIds"] = Json.List(near) }); } catch (CoreError) { }
            for (var k = 0; k < Cards.Count; k++) if (near.Contains(Cards[k].Track.Id)) { var c = Cards[k]; Cards[k] = c with { Asked = c.Asked + 1, Clip = got?.Items.FirstOrDefault(x => x.TrackId == c.Track.Id) ?? c.Clip }; }
            try { await Task.Delay(7000, stop); } catch (OperationCanceledException) { return; }
        }
    }
    /// <summary>Припев по кругу: нарастает и затихает, очередь и история не трогаются</summary>
    private async Task Play(Track x, CancellationToken stop) {
        try {
            if (!hooks.TryGetValue(x.Id, out var h)) hooks[x.Id] = h = await app.Core.Maybe<TrackHook>($"/api/tracks/{x.Id}/hook");
            if (h == null) return;
            while (!stop.IsCancellationRequested) {
                if (!await app.Player.Preview(x, h.StartMs) || stop.IsCancellationRequested) return;
                await Fade(0, 1, 300, stop);
                await Task.Delay((int)Math.Max(2000, h.LengthMs - 1200), stop);
                await Fade(1, 0, 900, stop);
            }
        } catch (OperationCanceledException) { }
    }
    private async Task Fade(double from, double to, int ms, CancellationToken stop) { for (var k = 0; k <= 10; k++) { app.Core.Send("player.previewControl", new JsonObject { ["gain"] = from + (to - from) * k / 10 }); await Task.Delay(ms / 10, stop); } }
    public void Feedback(string kind, Track x) { if (session != null) app.Core.Send("api", new JsonObject { ["method"] = "POST", ["path"] = $"/api/wave/sessions/{session}/feedback", ["body"] = new JsonObject { ["trackId"] = x.Id, ["kind"] = kind, ["positionMs"] = hooks.GetValueOrDefault(x.Id)?.StartMs ?? 0 } }); }
    public void Step(int by) { var i = Index + by; if (Index < 0 || i < 0 || i >= Cards.Count) return; var old = Current; Current = Cards[i].Track.Id; Moved(old); }
    public void Hush() => sound.Cancel();
    /// <summary>Уходим: прежняя музыка продолжается с того же места</summary>
    public void Stop(bool? resume = null) { sound.Cancel(); videos.Cancel(); app.Player.StopPreview(resume); }
    public void Again() { if (Index >= 0) Moved(null); }
    /// <summary>Трек целиком — с места, где он сейчас звучит</summary>
    public void Whole(Track x) {
        Stop(false);
        app.Player.Play([x], PlayFrom.Of(ContextType.Library, null, x.Title));
        if (hooks.GetValueOrDefault(x.Id)?.StartMs is { } at) app.Player.Seek(at);
        app.Router.Pop(); app.Router.Player = true;
    }
}

/// <summary>«Открытия»: лента незнакомых треков во весь экран — пролистал, послушал припев, забрал в любимые</summary>
static class DiscoverScreen {
    public static UIElement Make() => With(Ink.Dark, () => {
        var (app, place, window) = (App.Now.Model, Here<Place>(), App.Now.Window);
        var feed = new Discoveries(app);
        Track? Now() => feed.Cards.FirstOrDefault(c => c.Track.Id == feed.Current)?.Track;
        void Like(Track x) { app.Player.Like(x); feed.Feedback("like", x); }
        bool Key(VirtualKey k) {
            if (Quiet(Now) is not { } x) return false;
            switch (k) { case VirtualKey.Down or VirtualKey.PageDown: feed.Step(1); return true; case VirtualKey.Up or VirtualKey.PageUp: feed.Step(-1); return true; case VirtualKey.L: Like(x); return true; default: return false; }
        }
        var first = true;
        Effect(() => place.Shown, on => {
            if (on) { window.Local = Key; if (!first) feed.Again(); first = false; }
            // Экран закрыт или под другим — отрывок не играет
            else { if (window.Local == Key) window.Local = null; feed.Stop(); }
        });
        OnGone(() => { if (window.Local == Key) window.Local = null; feed.Stop(); });
        // Нажали «играть» на клавиатуре или наушниках — своя музыка, а отрывки молчат
        Effect(() => app.Player.IsPlaying && app.Player.Now.Preview == null, on => { if (on) feed.Hush(); });
        _ = feed.Start();

        var cards = Live(() => feed.Current, id => id == null ? null : Card(app, feed, Quiet(() => feed.Cards.First(c => c.Track.Id == id).Track), Like).FadeIn(260, 40), fade: false);
        cards.Background = Ink.Clear;
        var turned = 0L;
        cards.PointerWheelChanged += (_, e) => { e.Handled = true; if (Environment.TickCount64 - turned < 420) return; turned = Environment.TickCount64; feed.Step(e.GetCurrentPoint(null).Properties.MouseWheelDelta < 0 ? 1 : -1); };
        cards.ManipulationMode = Microsoft.UI.Xaml.Input.ManipulationModes.TranslateY;
        cards.ManipulationCompleted += (_, e) => { if (Math.Abs(e.Cumulative.Translation.Y) > 60) feed.Step(e.Cumulative.Translation.Y < 0 ? 1 : -1); };
        var arrows = Column(6, SignButton(Ic.up, L("pages.discover.prev"), () => feed.Step(-1), 20, 44).Bind(b => b.IsEnabled = feed.Index > 0), SignButton(Ic.down, L("pages.discover.next"), () => feed.Step(1), 20, 44)).Right().Mid().Margin(right: 14).ShowIf(() => feed.Current != null);
        return Box(Plate(null, Ink.Hex(0)), Live(() => feed.Failed ? 1 : feed.Current != null ? 3 : feed.Loading ? 0 : 2, k => k switch {
            0 => LoadingView(), 1 => EmptyView(Ic.offline, L("pages.discover.failed"), L("pages.discover.failedText"), Soft(L("pages.discover.retry"), () => _ = feed.Start(), compact: true)), 2 => EmptyView(Ic.sparkle, L("pages.discover.empty"), L("pages.discover.emptyText")), _ => null }),
            cards, arrows, SignButton(Ic.close, L("pages.discover.close"), () => app.Router.Pop(), 20, 44).Right().Top().Margin(top: Metrics.Cap + 6, right: 14));
    });

    private static FrameworkElement Card(AppModel app, Discoveries feed, Track x, Action<Track> like) {
        string? Video() {
            if (feed.Cards.FirstOrDefault(c => c.Track.Id == x.Id)?.Clip is not { } c) return null;
            return c is { State: VideoState.Ready, Url: { } u } ? u : c.Motion is { State: VideoState.Ready } m ? m.Tall ?? m.Square : null;
        }
        var burst = Sign(Ic.heartFill, 110, Ink.Loved).Center().Mid().Fade(0);
        burst.OpacityTransition = Calm ? null : new ScalarTransition { Duration = TimeSpan.FromMilliseconds(260) };
        var picture = new Grid { Background = Ink.Clear, Children = { Backdrop(() => x.Album?.Image?.Small, 0.7), Cover(x.Album?.Image, 300, 8).Center().Mid().Margin(bottom: 80), Live(Video, v => v == null ? null : Loop(v, () => true, stretch: Stretch.Uniform)), burst } };
        var last = 0L;
        // Два щелчка — в любимые; один — трек целиком
        picture.Tapped += async (_, _) => {
            var now = Environment.TickCount64;
            if (now - last < 320) { last = 0; if (!app.Library.IsLiked(x)) like(x); burst.Opacity = 0.9; await Task.Delay(500); burst.Opacity = 0; return; }
            last = now;
            await Task.Delay(330);
            if (last == now && feed.Current == x.Id) feed.Whole(x);
        };
        var liked = () => app.Library.IsLiked(x);
        return Box(picture, Shade(Ink.Hex(0), true, (0.55, 0), (1, 0.8)), Row(16,
            Column(4, Head(x.FullTitle, 26, Weight.Bold, 2), new Press(() => { if (x.Artists.Count == 0) return; feed.Stop(); app.Router.Pop(); app.Router.Go(new Route.Artist(x.Artists[0].Id)); }, Txt(x.ArtistLine, 17, color: Ink.Text2, lines: 1)) { Lit = Lit.None, Label = x.ArtistLine, HorizontalAlignment = HorizontalAlignment.Left }).Grow(),
            SignButton(() => liked() ? Ic.heartFill : Ic.heart, () => L(liked() ? "pages.discover.unlike" : "pages.discover.like"), () => like(x), liked, 24, 52), SignButton(Ic.plus, L("pages.discover.add"), () => app.Router.Sheet = new Sheet.AddToPlaylist([x]), 24, 52), SignButton(Ic.play, L("pages.discover.listen"), () => feed.Whole(x), 24, 52))
            .Bottom().Margin(40, 0, 84, 40));
    }
}
