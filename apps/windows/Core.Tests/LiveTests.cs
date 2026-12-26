namespace DalyWave.Core.Tests;

public class LiveTests {
    [Fact] public void RunsAgainOnlyWhenReadChanges() {
        var (a, b, seen) = (new State<int>(1), new State<int>(10), new List<int>());
        var o = new Owner(null, () => seen.Add(a.Value > 1 ? b.Value : a.Value));
        b.Value = 11; Pulse.Flush();
        Assert.Equal([1], seen);
        a.Value = 2; Pulse.Flush();
        b.Value = 12; Pulse.Flush();
        Assert.Equal([1, 11, 12], seen);
        o.Dispose();
        b.Value = 13; Pulse.Flush();
        Assert.Equal(3, seen.Count);
    }
    [Fact] public void ChildGoesWithParent() {
        var (a, gone) = (new State<int>(), 0);
        var o = new Owner(null, () => { _ = a.Value; OnGone(() => gone++); });
        a.Value++; Pulse.Flush();
        Assert.Equal(1, gone);
        o.Dispose();
        Assert.Equal(2, gone);
    }
    [Fact] public void MemoHoldsBackSameAnswer() {
        var (a, runs) = (new State<int>(1), 0);
        _ = new Owner(null, () => { var even = Memo(() => a.Value % 2 == 0); Effect(() => { _ = even.Value; runs++; }); });
        a.Value = 3; Pulse.Flush();
        Assert.Equal(1, runs);
        a.Value = 4; Pulse.Flush();
        Assert.Equal(2, runs);
    }
}

public class RouterTests {
    [Fact] public void AddressesOfTheSite() {
        Assert.Equal(new Route.Album("1"), Route.Of("/album/1"));
        Assert.Equal(new Route.JoinPlaylist("k"), Route.Of("/playlist/join/k"));
        Assert.Equal(new Route.Jam("k"), Route.Of("/jam/k"));
        Assert.Equal(new Route.Rewind(2026), Route.Of("/rewind?year=2026"));
        Assert.Null(Route.Of("/nowhere"));
    }
    /// <summary>Ушли с «Открытий» на другой раздел — экран закрыт, и «назад» его не воскрешает</summary>
    [Fact] public void ImmersiveClosesWhenLeft() {
        var r = new Router();
        r.Go(new Route.Liked());
        r.Go(new Route.Discover());
        Assert.True(r.Immersive);
        r.Tab = Tab.Library;
        Assert.False(r.Immersive);
        Assert.Equal(2, r.Path(Tab.Home).Count);
        r.Back();
        Assert.Equal((Tab.Home, (Route?)new Route.Liked()), (r.Tab, r.Path(r.Tab)[^1].Route));
    }
    [Fact] public void BackAndForward() {
        var r = new Router();
        r.Go(new Route.Album("1")); r.Go(new Route.Album("1")); r.Go(new Route.Artist("2"));
        Assert.Equal(3, r.Path(Tab.Home).Count);
        var kept = r.Path(Tab.Home)[1];
        r.Back();
        Assert.Same(kept, r.Path(Tab.Home)[^1]);
        Assert.True(r.CanForward);
        r.Forward();
        Assert.Equal(new Route.Artist("2"), r.Path(Tab.Home)[^1].Route);
    }
}
