namespace DalyWave.Core;

/// <summary>«Послушать припев»: ~15 секунд с припева. Очередь и история не трогаются: играющее ждёт на паузе и потом
/// продолжается с того же места. Любое обычное включение заканчивает отрывок</summary>
public sealed class Hook(AppModel app) : Model {
    public Track? Track { get => Read(field); private set => Write(ref field, value); }
    /// <summary>Ищем место и звук</summary>
    public bool Loading { get => Read(field); private set => Write(ref field, value); }
    public double Length { get; private set; } = 15;
    /// <summary>Какая часть отрывка уже прозвучала</summary>
    public double Done => Loading ? 0 : Math.Min(1, (Environment.TickCount64 - from) / 1000.0 / Length);
    private long from;
    private CancellationTokenSource? run;

    public async void Start(Track x) {
        if (Track?.Id == x.Id) return;
        run?.Cancel();
        var stop = (run = new()).Token;
        (Track, Loading) = (x, true);
        try {
            var hook = await app.Core.Get<TrackHook>($"/api/tracks/{x.Id}/hook");
            if (stop.IsCancellationRequested) return;
            var on = hook.Ready && await app.Player.Preview(x, hook.StartMs);
            if (stop.IsCancellationRequested) return;
            if (!on) { Stop(); app.Show("hook.unavailable"); return; }
            (Length, from, Loading) = (hook.LengthMs / 1000.0, Environment.TickCount64, false);
            await Fade(0, 1, 250, stop);
            await Task.Delay((int)Math.Max(1000, hook.LengthMs - 1450), stop);
            await Fade(1, 0, 1200, stop);
            Stop();
        } catch (OperationCanceledException) { } catch (CoreError) { if (!stop.IsCancellationRequested) { Stop(); app.Show("hook.failed", error: true); } }
    }
    /// <summary>Отрывок кончился или закрыт: играющее до него продолжается</summary>
    public void Stop(bool? resume = null) {
        if (Track == null) return;
        Close();
        app.Player.StopPreview(resume);
    }
    /// <summary>Плеер уже занялся другим — остаётся убрать плашку</summary>
    public void Close() { run?.Cancel(); (Track, Loading) = (null, false); }
    public void Listen() {
        if (Track is not { } x) return;
        Stop(resume: false);
        app.Player.Play([x], PlayFrom.Of(ContextType.Library, null, x.Title));
    }
    private async Task Fade(double a, double b, int ms, CancellationToken stop) {
        for (var k = 0; k <= 10; k++) { app.Core.Send("player.previewControl", new JsonObject { ["gain"] = a + (b - a) * k / 10 }); await Task.Delay(ms / 10, stop); }
    }
}
