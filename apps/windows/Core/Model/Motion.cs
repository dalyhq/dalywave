namespace DalyWave.Core;

/// <summary>Клип под музыку: какая его секунда идёт сейчас</summary>
public sealed record ClipNow(string Url, ClipSync Sync) {
    /// <summary>null — здесь кадров клипа нет</summary>
    public double? Seconds(double ms) {
        if (Sync.Segments is { Count: > 0 } parts) {
            foreach (var s in parts) { var x = (ms - s.OffsetMs) / s.Rate; if (x >= s.VideoStartMs && x < s.VideoEndMs) return x / 1000; }
            return null;
        }
        var v = (ms - Sync.OffsetMs) / Sync.Rate / 1000;
        return v >= 0 ? v : null;
    }
}

/// <summary>Живые обложки и клипы: что есть у трека и где клип должен быть под музыку</summary>
public sealed class Motion(Client core, Library library, Prefs prefs) {
    private readonly LiveMap<string, TrackClip> known = new();
    public bool Allowed => prefs.Motion && library.Offline.Online;
    public void Reset() => known.Clear();
    public async Task Load(IEnumerable<Track> tracks, CancellationToken stop) {
        var ids = tracks.Select(x => x.Id).ToList();
        // Клип на сервере ещё ищется — спросим ещё пару раз
        for (var i = 0; i < 4 && !stop.IsCancellationRequested && Allowed; i++) {
            var ask = ids.Where(id => known[id] is not { } c || c.State == VideoState.Pending || c.Motion?.State == VideoState.Pending).ToList();
            if (ask.Count == 0) return;
            try { foreach (var c in (await core.Api<ClipList>("POST", "/api/clips", new JsonObject { ["trackIds"] = Json.List(ask) })).Items) known[c.TrackId] = c; } catch (CoreError) { return; }
            await Task.Delay(7000, stop);
        }
    }
    public bool HasClip(Track x) => known[x.Id]?.State == VideoState.Ready;
    /// <summary>«Скрыть клип» — у себя; отмена возвращает</summary>
    public async void Hide(Track x, AppModel app) {
        if (known[x.Id] is not { } was) return;
        var path = $"/api/tracks/{x.Id}/clip/hide";
        known[x.Id] = was with { State = VideoState.None };
        try { await core.Run("POST", path); app.Show("track.clipHidden", icon: "check", undo: () => { core.Send("api", new JsonObject { ["method"] = "DELETE", ["path"] = path }); known[x.Id] = was; }); }
        catch (CoreError) { known[x.Id] = was; app.Show("track.clipFailed", error: true); }
    }
    public ClipNow? Clip(Track? x) => Allowed && prefs.Clip != ClipStyle.Off && x != null && known[x.Id] is { State: VideoState.Ready, Sync: { } s, Url: { } url } ? new(url, s) : null;
    public string? Cover(Track? x) => Allowed && x != null && known[x.Id]?.Motion is { State: VideoState.Ready } m ? m.Square ?? m.Tall : null;
}
