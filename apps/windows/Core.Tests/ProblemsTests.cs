namespace DalyWave.Core.Tests;

public class ProblemsTests {
    [Fact] public void StepsKeepNoSearchWordsAndNoRepeats() {
        Steps.Screen("home");
        for (var i = 0; i < 3; i++) Steps.Api("GET", "/api/search?q=вымысел", 500);
        Assert.Equal(["home", "GET /api/search 500"], Steps.All.TakeLast(2).Select(s => s.What));
        Assert.Equal("home", Steps.Place);
        Parallel.For(0, 200, i => Steps.Screen($"s{i}"));
        Assert.Equal(30, Steps.All.Count);
    }
    [Fact] public void OnlyTheKindOfAScreenIsLeft() {
        Route[] all = [new Route.Album("42"), new Route.JoinPlaylist("код"), new Route.Describe("слова человека"), new Route.Liked(), new Route.Settings(), new Route.Page(SettingsPage.SignIn)];
        Assert.Equal(["album", "join-playlist", "describe", "liked", "settings", "settings-sign-in"], all.Select(r => r.Kind));
        var r = new Router();
        Assert.Equal("home", r.Here);
        r.Go(new Route.Album("42"));
        Assert.Equal("album", r.Here);
        r.Player = true;
        Assert.Equal("player", r.Here);
        r.ClosePlayer(); r.Tab = Tab.Of("42");
        Assert.Equal("playlist", r.Here);
    }

    [Fact] public void LetterSaysOnlyWhatIsKnown() {
        Assert.Equal("""{"text":"а","app":"1.2.0","system":"Windows 10.0","trail":[{"ago":2,"kind":"screen","what":"album"}]}""", Json.Node(new Letter("а", "1.2.0", "Windows 10.0", null, [new(2, "screen", "album")]))!.ToJsonString(Json.Options));
        Assert.Equal("AAA=", Json.Node(new Letter("а", "1", "w", "album", [], "AAA=")).Str("shot"));
    }

    private static void Break() => throw new InvalidOperationException("причина");
    private static async Task BreakLater() { await Task.Yield(); Break(); }
    [Fact] public async Task TheCauseIsThePlace() {
        var inner = await Assert.ThrowsAsync<InvalidOperationException>(BreakLater);
        var c = Crash.Of(new AggregateException(new TaskCanceledException(), new Exception("обёртка", inner)), "1.0.0", "Windows", false)!;
        Assert.Equal(("System.InvalidOperationException", "причина"), (c.Kind, c.Message));
        Assert.Equal((typeof(ProblemsTests).FullName, "Break"), (c.Frames[0].Module, c.Frames[0].Function));
        Assert.Contains(c.Frames, f => f.Function == "BreakLater" && f.Module == typeof(ProblemsTests).FullName);
        // Ни диска, ни имени того, кто собирал
        Assert.Equal("ProblemsTests.cs", c.Frames[0].File);
        Assert.True(c.Frames[0].Line > 0);
        var body = (JsonObject)Json.Node(c)!;
        Assert.False(body.Flag("crash"));
        Assert.Equal("Break", body["frames"]![0].Str("function"));
        Assert.False(body.ContainsKey("key") || body.ContainsKey("fatal"));
    }
    [Fact] public void TroublesOfOthersAreNotOurs() {
        foreach (var e in new Exception[] { new CoreError(502), new TaskCanceledException(), new HttpRequestException("x"), new IOException("x", new System.Net.Sockets.SocketException()), new AggregateException(new CoreError(401)) }) Assert.Null(Crash.Of(e, "1", "w", false));
        Assert.NotNull(Crash.Of(new IOException("x"), "1", "w", true));
    }
    [Fact] public void NamesAreAsInTheCode() {
        Assert.Equal(("A.Core", "Raw"), Crash.Plain("A.Core+<Raw>d__45", "MoveNext"));
        Assert.Equal(("A.Screen", "Send"), Crash.Plain("A.Screen+<>c__DisplayClass0_0", "<Make>g__Send|1"));
        Assert.Equal(("A.Screen", "Send"), Crash.Plain("A.Screen+<>c__DisplayClass0_0+<<Make>g__Send|1>d", "MoveNext"));
        Assert.Equal(("A.Screen", "Make"), Crash.Plain("A.Screen+<>c", "<Make>b__0_2"));
        Assert.Equal(("A.List`1+Row", ".ctor"), Crash.Plain("A.List`1+Row", ".ctor"));
    }
}
