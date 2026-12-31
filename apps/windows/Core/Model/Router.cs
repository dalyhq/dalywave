namespace DalyWave.Core;

public enum TabKind { Home, Library, Friends, Search, Playlist }
/// <summary>Раздел сбоку; плейлист из боковой панели — тоже раздел</summary>
public readonly record struct Tab(TabKind Kind, string? Id = null) {
    public static readonly Tab Home = new(TabKind.Home), Library = new(TabKind.Library), Friends = new(TabKind.Friends), Search = new(TabKind.Search);
    public static Tab Of(string playlist) => new(TabKind.Playlist, playlist);
}

public enum SettingsPage { SignIn, Privacy, Playback, Equalizer, Quality, Downloads, Wave, Look, Notify, Library, About, Computer }

public abstract record Route {
    public sealed record Album(string Id) : Route; public sealed record Artist(string Id) : Route; public sealed record Playlist(string Id) : Route; public sealed record Folder(string Id) : Route;
    public sealed record Friend(string Id) : Route; public sealed record Chart(string Id) : Route; public sealed record Describe(string Text) : Route; public sealed record Rewind(int? Year) : Route;
    public sealed record JoinPlaylist(string Code) : Route; public sealed record AddFriend(string Code) : Route; public sealed record Jam(string Code) : Route; public sealed record Page(SettingsPage Which) : Route;
    public sealed record Liked : Route; public sealed record Recent : Route; public sealed record History : Route; public sealed record Taste : Route; public sealed record Settings : Route;
    public sealed record Notifications : Route; public sealed record Imports : Route; public sealed record Import(string Id) : Route; public sealed record Discover : Route; public sealed record Reserve : Route; public sealed record Soon : Route;

    /// <summary>Во весь экран: без разделов и панели плеера</summary>
    public bool Immersive => this is Discover or Rewind;
    /// <summary>Вид экрана без номеров и названий: для сообщения о проблеме</summary>
    public string Kind => this is Page p ? "settings-" + Steps.Word($"{p.Which}") : Steps.Word(GetType().Name);
    /// <summary>Адрес страницы сайта — экран приложения</summary>
    public static Route? Of(string path) {
        var (p, q) = path.Split('?', 2) is [var a, var b] ? (a, b) : (path, "");
        return p.Split('/', StringSplitOptions.RemoveEmptyEntries) switch {
            ["album", var id, ..] => new Album(id), ["artist", var id, ..] => new Artist(id),
            ["playlist", "join", var code, ..] => new JoinPlaylist(code), ["friends", "add", var code, ..] => new AddFriend(code),
            ["playlist", var id, ..] => new Playlist(id), ["friends", var id, ..] => new Friend(id), ["folder", var id, ..] => new Folder(id), ["charts", var id, ..] => new Chart(id),
            ["liked", ..] => new Liked(), ["history", ..] => new History(), ["taste", ..] => new Taste(), ["settings", ..] => new Settings(), ["notifications", ..] => new Notifications(),
            ["import", ..] => new Imports(), ["describe", ..] => new Describe(""), ["discover", ..] => new Discover(),
            ["rewind", ..] => new Rewind(int.TryParse(q.Split('&').FirstOrDefault(x => x.StartsWith("year="))?[5..], out var y) ? y : null),
            ["jam", var code, ..] => new Jam(code), _ => null,
        };
    }
}

/// <summary>Что показывает полный плеер справа</summary>
public enum PlayerPane { Lyrics, Queue, About }

/// <summary>Окна поверх экранов</summary>
public abstract record Sheet {
    public sealed record Devices : Sheet; public sealed record WaveSettings : Sheet; public sealed record AddToPlaylist(Arr<Track> Tracks) : Sheet; public sealed record Sleep : Sheet; public sealed record Credits(Track Track) : Sheet;
    public sealed record NewPlaylist : Sheet; public sealed record NewFolder : Sheet; public sealed record People(PlaylistSummary Playlist) : Sheet; public sealed record BuildSet(PlaylistSummary Playlist) : Sheet; public sealed record Recognize : Sheet;
    public sealed record Invite : Sheet; public sealed record Jam : Sheet; public sealed record Why(Track Track) : Sheet; public sealed record Report(Track Track) : Sheet; public sealed record Problem : Sheet; public sealed record Story(Track Track) : Sheet; public sealed record Link(string Url) : Sheet;
    public sealed record Rename(PlaylistFolder Folder) : Sheet; public sealed record Equalizer : Sheet; public sealed record Tv(string Code) : Sheet;
}

/// <summary>Экран в стопке раздела. Пока он в ней, его не разбирают: вернулись назад — прокрутка и поля на месте</summary>
public sealed class Place(Route? route) : Model {
    /// <summary>null — корень раздела</summary>
    public Route? Route => route;
    /// <summary>Сейчас перед человеком</summary>
    public bool Shown { get => Read(field); set => Write(ref field, value); }
}

public sealed class Router : Model {
    private readonly Dictionary<Tab, Arr<Place>> paths = [];
    private readonly State<int> changed = new();

    /// <summary>Ушли клавишами с экрана во весь экран — он закрывается, а не остаётся за спиной без разделов и со звуком</summary>
    public Tab Tab { get => Read(field); set { if (field == value) return; Leave(field); Write(ref field, value); Moved(); } } = Tab.Home;
    /// <summary>Полный плеер поверх всего</summary>
    public bool Player { get => Read(field); set => Write(ref field, value); }
    public PlayerPane Pane { get => Read(field); set => Write(ref field, value); } = PlayerPane.Lyrics;
    /// <summary>Сцена вечеринки поверх всего</summary>
    public bool Party { get => Read(field); set => Write(ref field, value); }
    public Sheet? Sheet { get => Read(field); set => Write(ref field, value); }
    /// <summary>Что ищут: поле живёт в заголовке окна, результаты — на экране</summary>
    public string Query { get => Read(field); set => Write(ref field, value); } = "";
    /// <summary>Меняется — поставить курсор в поле поиска</summary>
    public int FocusSearch { get => Read(field); set => Write(ref field, value); }

    /// <summary>Стопка раздела; внизу — корень</summary>
    public Arr<Place> Path(Tab tab) { _ = changed.Value; if (!paths.TryGetValue(tab, out var p)) paths[tab] = p = [new Place(null)]; return p; }
    public IEnumerable<Tab> Opened { get { _ = changed.Value; return [.. paths.Keys]; } }
    private Place Top => Path(Tab)[^1];
    /// <summary>Экран занимает всё: разделы и панель плеера прячутся. Решает только то, что сейчас открыто</summary>
    public bool Immersive => Top.Route?.Immersive == true;
    /// <summary>Что на экране сейчас — только вид</summary>
    public string Here => Party ? "party" : Player ? "player" : Top.Route?.Kind ?? Steps.Word($"{Tab.Kind}");
    private void Set(Tab tab, Arr<Place> p) { paths[tab] = p; changed.Value++; }
    private void Leave(Tab tab) { if (paths.TryGetValue(tab, out var p) && p[^1].Route?.Immersive == true) Set(tab, p.Take(p.Count - 1).ToArr()); }

    /// <summary>Открыть экран: плеер и окна сворачиваются</summary>
    public void Go(Route route) {
        ClosePlayer();
        // Нажали дважды: второй такой же экран не нужен
        if (route.Equals(Top.Route)) return;
        Set(Tab, Path(Tab).Append(new Place(route)).ToArr());
        Moved();
    }
    public void ClosePlayer() => (Sheet, Player, Party) = (null, false, false);
    public bool Pop() { var p = Path(Tab); if (p.Count < 2) return false; Set(Tab, p.Take(p.Count - 1).ToArr()); return true; }
    /// <summary>Нажали на раздел, в котором уже стоят, — к его началу</summary>
    public void Home() { if (Path(Tab).Count > 1) { Set(Tab, Path(Tab).Take(1).ToArr()); Moved(); } }
    public void Open(string path) {
        switch (path.Split('?')[0]) {
            case "" or "/" or "/home": ClosePlayer(); Tab = Tab.Home; break;
            case "/search": ClosePlayer(); Tab = Tab.Search; break;
            case "/library": ClosePlayer(); Tab = Tab.Library; break;
            case "/friends": ClosePlayer(); Tab = Tab.Friends; break;
            case "/party": Sheet = null; Party = true; break;
            // Код с экрана телевизора: QR ведёт сюда уже с ним
            case "/tv": Sheet = new Sheet.Tv(path.Split("code=", 2) is [_, var code] ? Uri.UnescapeDataString(code.Split('&')[0]) : ""); break;
            default: if (Route.Of(path) is { } r) Go(r); break;
        }
    }
    public void Reset() { paths.Clear(); trail.Clear(); at = -1; ClosePlayer(); Tab = Tab.Home; Query = ""; changed.Value++; Moved(); }

    // Назад и вперёд между разделами и экранами

    private readonly record struct Step(Tab Tab, Arr<Route> Path);
    private readonly List<Step> trail = [];
    private int at = -1;
    private bool walking;
    public Router() => Moved();
    private Step Now => new(Tab, Path(Tab).Skip(1).Select(p => p.Route!).ToArr());
    private void Moved() {
        if (walking) return;
        var now = Now;
        if (at >= 0 && trail[at] == now) return;
        trail.RemoveRange(at + 1, trail.Count - at - 1);
        // Экран во весь экран по стрелке «назад» не открывается заново
        if (at >= 0 && trail[at].Path is [.., { Immersive: true }]) trail.RemoveAt(at--);
        trail.Add(now);
        if (trail.Count > 60) trail.RemoveAt(0);
        at = trail.Count - 1;
        changed.Value++;
    }
    public bool CanBack { get { _ = changed.Value; return at > 0; } }
    public bool CanForward { get { _ = changed.Value; return at < trail.Count - 1; } }
    public bool Back() => Walk(at - 1);
    public bool Forward() => Walk(at + 1);
    private bool Walk(int to) {
        if (to < 0 || to >= trail.Count) return false;
        ClosePlayer();
        walking = true;
        at = to;
        var s = trail[to];
        Tab = s.Tab;
        // Экраны, которые уже стоят в стопке, остаются собой
        var was = Path(s.Tab);
        var same = 0;
        while (same < s.Path.Count && same + 1 < was.Count && s.Path[same].Equals(was[same + 1].Route)) same++;
        if (same < s.Path.Count || was.Count > same + 1) Set(s.Tab, was.Take(same + 1).Concat(s.Path.Skip(same).Select(r => new Place(r))).ToArr());
        walking = false;
        changed.Value++;
        return true;
    }
}
