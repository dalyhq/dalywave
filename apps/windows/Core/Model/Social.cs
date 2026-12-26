namespace DalyWave.Core;

/// <summary>«Слушать вместе», сторона хозяина: гости заходят по ссылке без аккаунта и добавляют треки</summary>
public sealed class JamHost(Client core) : Model {
    public Jam? Jam { get => Read(field); private set => Write(ref field, value); }
    public bool Busy { get => Read(field); private set => Write(ref field, value); }
    public Action<string> OnReaction { get; set; } = _ => { };
    public Action<string> OnError { get; set; } = _ => { };

    public async Task Load() { if (await core.Maybe<JamOverview>("/api/jam") is { } o) Jam = o.Jam; }
    public void Reset() => Jam = null;
    internal void Apply(ServerEvent e) {
        switch (e) {
            case ServerEvent.JamChangedCase { Value: var c }: if (c.Ended == true && Jam?.Id == c.JamId) Jam = null; else _ = Load(); break;
            case ServerEvent.JamReactionCase { Value: var r }: if (r.JamId == Jam?.Id) OnReaction(r.GuestName); break;
        }
    }
    /// <summary>Строка под «Слушать вместе»: зачем это или сколько гостей</summary>
    public string Hint => Jam is not { } j ? L("jam.hint") : j.Guests.Count == 0 ? L("jam.running") : L("jam.withGuests", ("n", $"{j.Guests.Count}"));
    /// <summary>Кто из гостей добавил трек — подпись в очереди</summary>
    public string? AddedBy(string trackId) => Jam?.Requests.FirstOrDefault(r => r.Status == JamRequestStatus.Added && r.Track.Id == trackId)?.GuestName;

    public void Start() => Go(async () => Jam = await core.Api<Jam>("POST", "/api/jam"), "jam.startFailed");
    public void Update(JsonObject patch) => Go(async () => Jam = await core.Api<Jam>("PATCH", "/api/jam", patch));
    public void Answer(JamRequest r, bool yes) => Go(async () => Jam = await core.Api<Jam>("POST", $"/api/jam/requests/{r.Id}/{(yes ? "approve" : "decline")}"));
    public void Remove(JamGuest g) => Go(async () => { await core.Run("DELETE", $"/api/jam/guests/{g.Id}"); await Load(); });
    public void End() => Go(async () => { await core.Run("DELETE", "/api/jam"); Jam = null; });
    private async void Go(Func<Task> act, string failed = "jam.failed") {
        if (Busy) return;
        Busy = true;
        try { await act(); } catch (CoreError e) { OnError(e.Code == "nothing_playing" ? "jam.nothingPlaying" : failed); }
        Busy = false;
    }
}

/// <summary>Режим вечеринки: сцена, гости с QR и настройки, которые меняют волну хозяина</summary>
public sealed class PartyHost(Client core, JamHost jam) : Model {
    public Party? Party { get => Read(field); private set => Write(ref field, value); }
    public bool Busy { get => Read(field); private set => Write(ref field, value); }
    public Action OnError { get; set; } = () => { };
    /// <summary>«Диджей» включается там, где играет звук, если устройство это умеет</summary>
    public Action OnDj { get; set; } = () => { };
    public bool Active => Party?.Active == true;
    public async Task Load() { if (await core.Maybe<Party>("/api/party") is { } p) Party = p; }
    public void Reset() => Party = null;
    internal void Apply(ServerEvent e) { if (e is ServerEvent.PartyChangedCase { Value: var p }) Party = p; }
    /// <summary>Сцена открыта — вечеринка идёт, и «Слушать вместе» для QR открыто</summary>
    public async Task Open() { await Load(); if (Active) await jam.Load(); else await Update(new() { ["active"] = true }); }
    public async Task Update(JsonObject patch) {
        if (Busy) return;
        Busy = true;
        var (start, dj) = (patch.Flag("active") == true, patch.Flag("dj") == true);
        try {
            Party = await core.Api<Party>("PATCH", "/api/party", patch);
            if (start) await jam.Load();
            if (Party.Settings.Dj && (start || dj)) OnDj();
        } catch (CoreError) { OnError(); }
        Busy = false;
    }
}
