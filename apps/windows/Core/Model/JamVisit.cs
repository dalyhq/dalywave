using System.Diagnostics;
using System.Net.Http.Headers;
using System.Net.WebSockets;
using System.Text;

namespace DalyWave.Core;

/// <summary>Звук чужого трека: проигрыватель системы</summary>
public interface IGuestSound { void Load(string? url); void Play(); void Pause(); void Seek(double seconds); double Seconds { get; } bool Ready { get; } bool Failed { get; } }

/// <summary>«Слушать вместе», сторона гостя: чужая очередь, свои треки, голос за пропуск и «Слушать у себя».
/// Токен гостя действует только на `/api/jam/guest/*` этой сессии, поэтому запросы идут мимо ядра</summary>
public sealed class JamVisit(string code, string server, Client core, IGuestSound sound) : Model {
    public enum Phases { Loading, Join, Inside, Ended, Removed }
    public enum Hearing { Off, Loading, On, Unavailable }
    public sealed record Heart(string Name, double X, long Id);

    public Phases Phase { get => Read(field); private set => Write(ref field, value); }
    public JamInvite? Invite { get => Read(field); private set => Write(ref field, value); }
    public JamGuestView? View { get => Read(field); private set => Write(ref field, value); }
    public JamNow? Now { get => Read(field); private set => Write(ref field, value); }
    public LiveList<Heart> Hearts { get; } = new();
    public Hearing Listening { get => Read(field); private set => Write(ref field, value); }
    public bool Busy { get => Read(field); private set => Write(ref field, value); }
    public Action<string> OnError { get; set; } = _ => { };
    public Action OnListen { get; set; } = () => { };

    private static readonly HttpClient http = new() { Timeout = TimeSpan.FromSeconds(20) };
    /// <summary>Вернулись на экран — тот же гость, а не ещё один с тем же именем</summary>
    private static readonly Dictionary<string, string> tokens = [];
    private string? Token { get => tokens.GetValueOrDefault(code); set { if (value == null) tokens.Remove(code); else tokens[code] = value; } }
    private long at;
    private CancellationTokenSource? stop;
    private string? loaded; private long hearts;

    // Вход и выход

    public async Task Start() {
        if (stop != null || Phase != Phases.Loading) return;
        try { Invite = await core.Get<JamInvite>($"/api/jam/join/{Client.Q(code)}"); } catch (CoreError) { Phase = Phases.Ended; return; }
        if (Token != null) Enter(); else Phase = Phases.Join;
    }
    public async Task Join(string name) {
        if (Busy) return;
        Busy = true;
        name = name.Trim();
        try { Token = (await core.Api<JamJoined>("POST", $"/api/jam/join/{Client.Q(code)}", new JsonObject { ["name"] = name == "" ? null : name[..Math.Min(32, name.Length)] })).Token; Enter(); }
        catch (CoreError e) { if (e.Code == "jam_ended") Phase = Phases.Ended; else OnError(e.Code == "too_many_requests" ? "slowDown" : "joinFailed"); }
        Busy = false;
    }
    public async Task Leave() {
        try { await Send("POST", "leave"); } catch (CoreError) { }
        Token = null;
        Close();
        (View, Now, Phase) = (null, null, Phases.Join);
    }
    /// <summary>Экран закрыли: гость остаётся в сессии, звук и связь — нет</summary>
    public void Close() { stop?.Cancel(); stop = null; Silence(); }
    private void Enter() { Phase = Phases.Inside; stop = new(); _ = Connect(stop.Token); _ = Follow(stop.Token); }
    private void Gone(Phases to) { Token = null; Close(); Phase = to; }

    // Связь

    private async Task<byte[]> Send(string method, string path, JsonNode? body = null) {
        if (Token is not { } token) throw new CoreError();
        using var r = new HttpRequestMessage(new(method), $"{server.TrimEnd('/')}/api/jam/guest{(path == "" ? "" : "/" + path)}");
        r.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        if (body != null) r.Content = new StringContent(body.ToJsonString(Json.Options), Encoding.UTF8, "application/json");
        byte[] data; int status;
        try { using var reply = await http.SendAsync(r); (data, status) = (await reply.Content.ReadAsByteArrayAsync(), (int)reply.StatusCode); } catch (Exception e) when (e is HttpRequestException or TaskCanceledException) { throw new CoreError(message: e.Message); }
        if (status is >= 200 and < 300) return data;
        var j = Json.Node(data);
        var why = j.Str("code") ?? j.At("error").Str("code") ?? "internal";
        if (why is "jam_ended" or "unauthorized") Gone(Phases.Ended); else if (why == "jam_removed") Gone(Phases.Removed);
        throw new CoreError(status, why);
    }
    private async Task<T> Ask<T>(string method, string path, JsonNode? body = null) => Json.Try<T>(await Send(method, path, body)) ?? throw new CoreError(500, "bad_answer");
    private async Task Refresh() { try { View = await Ask<JamGuestView>("GET", ""); Set(View.Now); } catch (CoreError) { } }
    private void Set(JamNow? n) {
        if (n != null) at = Stopwatch.GetTimestamp();
        Now = n;
    }
    /// <summary>События сессии; пропала связь — подключаемся снова и перечитываем</summary>
    private async Task Connect(CancellationToken stop) {
        var wait = 1;
        while (!stop.IsCancellationRequested && Phase == Phases.Inside && Token is { } token) {
            await Refresh();
            if (Phase != Phases.Inside) return;
            using var ws = new ClientWebSocket();
            try {
                await ws.ConnectAsync(new Uri($"{(server.StartsWith("http://") ? "ws" : "wss")}{server.TrimEnd('/')[server.IndexOf("://")..]}/api/jam/guest/ws?token={Client.Q(token)}"), stop);
                var part = new byte[16384];
                using var text = new MemoryStream();
                while (true) {
                    var r = await ws.ReceiveAsync(part.AsMemory(), stop);
                    if (r.MessageType == WebSocketMessageType.Close) break;
                    text.Write(part, 0, r.Count);
                    if (!r.EndOfMessage) continue;
                    wait = 1;
                    if (Json.Try<ServerEvent>(text.ToArray()) is { } e) Apply(e);
                    text.SetLength(0);
                }
            } catch (Exception e) when (e is WebSocketException or OperationCanceledException) { }
            if (stop.IsCancellationRequested || Phase != Phases.Inside) return;
            await Task.Delay(wait * 1000, CancellationToken.None);
            wait = Math.Min(20, wait * 2);
        }
    }
    private async void Apply(ServerEvent e) {
        switch (e) {
            case ServerEvent.JamNowCase { Value: var n }: Set(n.Now); await Step(); break;
            case ServerEvent.JamChangedCase { Value: var c }:
                if (c.Ended == true) Gone(Phases.Ended); else if (c.Removed is { } r && r == View?.Me.Id) Gone(Phases.Removed); else await Refresh();
                break;
            case ServerEvent.JamReactionCase { Value: var x }:
                var h = new Heart(x.GuestName, 0.2 + Random.Shared.NextDouble() * 0.6, ++hearts);
                Hearts.Set(Hearts.Append(h));
                await Task.Delay(2200);
                Hearts.Remove(h);
                break;
        }
    }
    /// <summary>Позиция у хозяина: между событиями идёт сама</summary>
    public double PositionMs() {
        if (Now is not { } n) return 0;
        if (!n.Playing) return n.PositionMs;
        var ms = n.PositionMs + Stopwatch.GetElapsedTime(at).TotalMilliseconds;
        return n.DurationMs > 0 ? Math.Min(n.DurationMs, ms) : ms;
    }

    // Что может гость

    public enum Marks { None, Queued, Pending }
    public Marks Mark(string id) {
        var mine = View?.Mine.Where(r => r.Track.Id == id).ToList() ?? [];
        if (mine.Any(r => r.Status == JamRequestStatus.Pending)) return Marks.Pending;
        return Now?.Current?.Track.Id == id || Now?.Queue.Any(q => q.Track.Id == id) == true || mine.Any(r => r.Status == JamRequestStatus.Added) ? Marks.Queued : Marks.None;
    }
    private sealed record Found { public Arr<JamTrack> Items { get; init; } = []; }
    public async Task<Arr<JamTrack>?> Search(string q) {
        try { return (await Ask<Found>("GET", $"search?q={Client.Q(q)}")).Items; } catch (CoreError e) { if (Phase == Phases.Inside) OnError(e.Code == "too_many_requests" ? "slowDown" : "searchFailed"); return null; }
    }
    /// <summary>true — уже в очереди, false — ждёт хозяина, null — не вышло</summary>
    public async Task<bool?> Add(JamTrack x) {
        if (Busy) return null;
        Busy = true;
        try {
            var r = await Ask<JamRequest>("POST", "queue", new JsonObject { ["trackId"] = x.Id });
            if (View is { } v) View = v with { Mine = v.Mine.Prepend(r).ToArr() };
            return r.Status != JamRequestStatus.Pending;
        } catch (CoreError e) {
            if (Phase == Phases.Inside) OnError(e.Code switch { "already_queued" => "alreadyQueued", "nothing_playing" => "nothingPlaying", "too_many_pending" => "tooManyPending", "forbidden" => "addingOff", "explicit_off" => "explicitOff", "too_many_requests" => "slowDown", _ => "addFailed" });
            return null;
        } finally { Busy = false; }
    }
    public async void React() { try { await Send("POST", "react", new JsonObject { ["kind"] = "heart" }); } catch (CoreError e) { if (e.Code == "too_many_requests") OnError("slowDown"); } }
    public async void Skip() { try { var s = await Ask<JamSkip>("POST", "skip"); if (View is { } v) View = v with { Skip = s }; } catch (CoreError e) { if (Phase == Phases.Inside) OnError(e.Code == "nothing_playing" ? "nothingPlaying" : "skipFailed"); } }

    // «Слушать у себя»

    public async void ToggleListen() {
        if (Listening != Hearing.Off) { Silence(); return; }
        // Своя музыка и чужая вместе не играют
        OnListen();
        Listening = Hearing.Loading;
        await Step();
    }
    private void Silence() { sound.Pause(); sound.Load(null); (loaded, Listening) = (null, Hearing.Off); }
    private async Task Follow(CancellationToken stop) { while (!stop.IsCancellationRequested) { await Task.Delay(500, CancellationToken.None); if (!stop.IsCancellationRequested) await Step(); } }
    /// <summary>Тот же трек с той же позиции: разошлись больше чем на 1,2 секунды — догоняем</summary>
    private async Task Step() {
        if (Listening == Hearing.Off || Now is not { } n) return;
        if (!n.Live || n.Current?.Track.Id is not { } id) { sound.Pause(); return; }
        if (loaded != id) {
            (loaded, Listening) = (id, Hearing.Loading);
            sound.Pause();
            try {
                var s = await Ask<JamStream>("GET", $"stream/{id}");
                if (loaded != id || Listening == Hearing.Off) return;
                sound.Load(s.Url.Contains("://") ? s.Url : new Uri(new Uri(server), s.Url).AbsoluteUri);
            } catch (CoreError e) {
                if (loaded != id || Listening == Hearing.Off) return;
                if (e.Code == "forbidden") Silence(); else Listening = Hearing.Unavailable;
                return;
            }
        }
        if (Listening == Hearing.Unavailable) return;
        if (sound.Failed) { Listening = Hearing.Unavailable; return; }
        if (!sound.Ready) return;
        var want = PositionMs() / 1000;
        if (Math.Abs(sound.Seconds - want) > (n.Playing ? 1.2 : 1)) sound.Seek(want);
        if (n.Playing) sound.Play(); else sound.Pause();
        if (Listening == Hearing.Loading) Listening = Hearing.On;
    }
}
