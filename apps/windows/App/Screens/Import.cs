using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace DalyWave;

/// <summary>Перенос музыки: откуда → ход → что не нашлось</summary>
static class ImportScreen {
    private const string K = "pages.import.", S = "components.import.Status.";
    private enum Mode { Spotify, Yandex, Youtube, List, Files }
    private sealed record Sent(string Id, string Name, string State, bool Failed = false, bool Waits = false);
    private static readonly string[] music = [".flac", ".m4a", ".alac", ".mp3", ".opus", ".ogg", ".wav", ".aiff", ".aif", ".aac"], lists = [".txt", ".csv", ".m3u", ".m3u8"];
    private const string Archive = "import", YandexLogin = "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";

    public static UIElement Make(string? id) {
        var app = App.Now.Model;
        var (mode, current, past, busy, problem) = (new State<Mode>(), new State<ImportSummary?>(null), new State<Arr<ImportSummary>>([]), new State<bool>(), new State<string?>(null));
        var (link, token, login, list, title, likes) = (new State<string>(""), new State<string>(""), new State<bool>(), new State<string>(""), new State<string>(""), new State<bool>());
        var files = new LiveList<Sent>();
        CancellationTokenSource? sending = null;

        async Task Past() { if (await app.Core.Maybe<ImportList>("/api/imports") is { } l) past.Value = l.Items; }
        Launch(async stop => { await Past(); current.Value ??= past.Value.FirstOrDefault(s => id != null ? s.Id == id : s.Status == ImportStatus.Running); });
        // Ход переноса: спрашиваем, пока идёт
        Launch(() => (current.Value?.Id, Runs: current.Value?.Status == ImportStatus.Running), async (k, stop) => {
            while (k.Runs) {
                await Task.Delay(1500, stop);
                if (await app.Core.Maybe<ImportSummary>($"/api/imports/{k.Id}") is not { } fresh || stop.IsCancellationRequested) continue;
                current.Value = fresh;
                if (fresh.Status != ImportStatus.Running) { await Past(); await app.Library.Load(); }
            }
        });
        async void Start(string path, JsonObject body) {
            (busy.Value, problem.Value) = (true, null);
            try { current.Value = await app.Core.Api<ImportSummary>("POST", path, body); (link.Value, token.Value, login.Value, list.Value, title.Value) = ("", "", false, "", ""); }
            catch (CoreError e) {
                if (e.Code == "yandex_login_required") login.Value = true;
                problem.Value = e.Code switch { "yandex_login_required" => "yandex.needLogin", "yandex_token" or "yandex_token_rejected" => "yandex.badKey", "yandex_link" => "yandex.badLink", "yandex_not_found" => "yandex.notFound", "yandex_region" => "yandex.region", "youtube_link" => "youtube.badLink", "youtube_not_found" => "youtube.notFound", _ => null };
                if (problem.Value == null) app.Show(K + "uploadFailed", error: true);
            }
            busy.Value = false;
        }
        async void Remove(ImportSummary c, string done) {
            try { await app.Core.Run("DELETE", $"/api/imports/{c.Id}"); current.Value = done == "stopped" ? await app.Core.Maybe<ImportSummary>($"/api/imports/{c.Id}") : null; app.Show(K + done, icon: "check"); await Past(); } catch (CoreError) { app.Show(K + "uploadFailed", error: true); }
        }
        async Task Send(IReadOnlyList<string> paths, CancellationToken stop) {
            try {
                if (current.Value is not { Status: ImportStatus.Running, Kind: ImportKind.Files } c) current.Value = c = await app.Core.Api<ImportSummary>("POST", "/api/imports/files", new JsonObject { ["title"] = null });
                var batch = paths.Select(p => (p, id: Guid.NewGuid().ToString())).ToList();
                foreach (var (p, n) in batch) files.Add(new(n, Path.GetFileName(p), L(K + "files.waiting")));
                foreach (var (p, n) in batch) {
                    if (stop.IsCancellationRequested) break;
                    var (state, failed, waits) = (L(K + "files.kept"), false, false);
                    try {
                        var item = await app.Upload<ImportItem>("PUT", $"/api/imports/{c.Id}/files?name={Client.Q(Path.GetFileName(p))}", p, Files.Mime(p), n);
                        state = item.Track is { } x ? $"{x.ArtistLine} — {x.Title}" : L(K + (item.Status switch { ImportItemStatus.Pending => "files.processing", ImportItemStatus.Skipped => "files.skipped", _ => "files.unmatched" }));
                        waits = item is { Track: null, Status: ImportItemStatus.Pending };
                    } catch (CoreError) { (state, failed) = (L(K + "uploadFailed"), true); }
                    var i = files.ToList().FindIndex(f => f.Id == n); if (i >= 0) files[i] = files[i] with { State = state, Failed = failed, Waits = waits };
                }
                current.Value = await app.Core.Api<ImportSummary>("POST", $"/api/imports/{c.Id}/finish");
                await Past();
            } catch (CoreError) { app.Show(K + "uploadFailed", error: true); }
        }
        async void Picked(IReadOnlyList<string> paths) {
            if (paths.Count == 0) return;
            var first = paths[0];
            var size = new FileInfo(first).Length;
            sending = new();
            switch (mode.Value) {
                case Mode.List:
                    if (size > 4 << 20) { app.Show(K + "list.tooBig", error: true); return; }
                    list.Value = (await File.ReadAllTextAsync(first)).Replace("\r\n", "\n").Replace('\n', '\r');
                    if (title.Value == "") title.Value = Path.GetFileNameWithoutExtension(first);
                    break;
                case Mode.Files: await Send(paths, sending.Token); break;
                default:
                    var word = mode.Value.ToString().ToLowerInvariant();
                    if (size > 500L << 20) { app.Show($"{K}{word}.tooBig", error: true); return; }
                    var stop = sending.Token;
                    try { current.Value = await app.Upload<ImportSummary>("POST", $"/api/imports/{(mode.Value == Mode.Spotify ? "spotify" : "youtube/takeout")}?name={Client.Q(Path.GetFileName(first))}", first, "application/zip", Archive); } catch (CoreError) { if (!stop.IsCancellationRequested) app.Show(K + "uploadFailed", error: true); }
                    break;
            }
        }
        async void Choose() { if (mode.Value == Mode.Files) Picked(await Files.Many(music)); else if (await Files.One(mode.Value switch { Mode.List => lists, Mode.Spotify => [".zip", ".json"], _ => [".zip"] }) is { } f) Picked([f]); }

        // Откуда

        TextBlock Hint(string key) => Txt(L(K + key), 15, color: Ink.Text2);
        FrameworkElement Line(State<string> v, string key, Action? done = null) => Field(v, L(K + key), limit: 2000, plain: true, done: done);
        UIElement Problem() => Live(() => problem.Value, p => p == null ? null : Txt(L(K + p), 14, color: Ink.Danger));
        Press Go(string key, Func<bool> can, Action run) => Solid(L(K + key), run).Left().Bind(b => b.On = can() && !busy.Value);
        string? Said(State<string> v) => v.Value.Trim() is { Length: > 0 } s ? s : null;
        UIElement Step(int n, string key, UIElement? end = null) => Row(12, Txt($"{n}", 15, Weight.Semi, Ink.Text3).Least(width: 14), Txt(L(K + key), 15).Grow(), end).Least(height: 40);
        UIElement Form(Mode m) {
            void Yandex() => Start("/api/imports/yandex", new() { ["url"] = Said(link), ["token"] = Said(token) });
            void Youtube() => Start("/api/imports/youtube", new() { ["url"] = Said(link) });
            return m switch {
                Mode.Spotify => Column(16, Hint("spotify.where"), Solid(L(K + "spotify.pick"), Choose).Left()),
                Mode.Yandex => Column(14, Line(link, "yandex.placeholder", Yandex), Live(() => login.Value, on => on ? Column(10, Step(1, "yandex.step1", Soft(L(K + "yandex.open"), () => app.Browse(YandexLogin), compact: true)), Step(2, "yandex.step2"), Line(token, "yandex.keyPlaceholder", Yandex), Txt(L(K + "yandex.keyNote"), 13, color: Ink.Text3)) : TextButton(L(K + "yandex.all"), () => login.Value = true, quiet: true).Left()), Problem(), Go("go", () => Said(link) != null || Said(token) != null, Yandex)),
                Mode.Youtube => Column(14, Line(link, "youtube.placeholder", Youtube), Problem(), Go("go", () => Said(link) != null, Youtube), Hint("youtube.where").Margin(top: 8), Soft(L(K + "youtube.pick"), Choose).Left()),
                Mode.List => Column(14, Field(list, L(K + "list.label"), L(K + "list.placeholder"), 4 << 20, 10, plain: true), Row(10, Txt(L(K + "list.formats"), 14, color: Ink.Text3).Grow(), Soft(L(K + "list.file"), Choose, compact: true)), ChoiceGroup(L(K + "list.where"), Choice(L(K + "list.toPlaylist"), () => !likes.Value, () => likes.Value = false), Choice(L(K + "list.toLikes"), () => likes.Value, () => likes.Value = true)),
                    Line(title, "list.titlePlaceholder").ShowIf(() => !likes.Value), Go("list.go", () => Said(list) != null, () => Start("/api/imports/list", new() { ["text"] = list.Value.Replace('\r', '\n'), ["target"] = likes.Value ? "likes" : "playlist", ["playlistTitle"] = likes.Value ? null : Said(title) }))),
                _ => Column(16, Hint("files.dropHint"), Solid(L(K + "files.pick"), Choose).Left()),
            };
        }
        string Outcome(ImportSummary s) => s.Status switch { ImportStatus.Running => L(K + "history.running"), ImportStatus.Failed => L(K + "history.failed"), ImportStatus.Cancelled => L(K + "history.cancelled"), _ => L(K + "history.found", ("found", $"{s.Matched}")) };
        UIElement Choosing() => Column(24, TextTabs([.. Enum.GetValues<Mode>().Where(m => m != Mode.Youtube || app.Config?.Downloader == true).Select(m => (m, L($"{K}mode.{m.ToString().ToLowerInvariant()}")))], () => mode.Value, m => (mode.Value, problem.Value, link.Value) = (m, null, "")), Live(() => mode.Value, Form),
            Live(() => past.Value, all => all.Count == 0 ? null : Column(0, [FormHead(L(K + "history.title")), .. all.Select(s => FormRow(s.Title, () => current.Value = s, sub: $"{Format.Ago(s.CreatedAt)} · {Outcome(s)}"))])));

        // Ход и итог

        UIElement Progress(string name, Func<string> text, Func<double?> share, Action stop) => Column(14, Head(name, 26, Weight.Bold), new ProgressBar { Maximum = 1, Foreground = Ink.Text1 }.Bind(b => { var x = share(); b.IsIndeterminate = x == null; b.Value = x ?? 0; }), Txt(text, 15, color: Ink.Text2, digits: true), Soft(L(K + "stop"), stop, compact: true).Left());
        string Result(ImportSummary c) {
            if (c.Status == ImportStatus.Failed) return L(S + "detail.failed");
            if (c.Status == ImportStatus.Cancelled) return L(S + "detail.cancelled");
            var x = c.Stats;
            var parts = ((long?, string)[])[(x.Files, "files"), (x.Likes, "likes"), (x.Playlists, "playlists"), (x.Albums, "albums"), (x.Artists, "artists"), (x.Plays, "plays")];
            var got = parts.Where(p => p.Item1 > 0).Select(p => L(S + "count." + p.Item2, p.Item1 ?? 0)).ToList();
            return got.Count == 0 ? L(S + (c.Matched == 0 ? "result.nothing" : "result.nothingNew")) : L(S + "result.added", ("what", string.Join(", ", got)));
        }
        UIElement Job(string jobId) {
            ImportSummary last = null!;
            ImportSummary Now() => last = current.Value ?? last;
            return Column(26, Live(() => { var c = Now(); return (c.Status, Runs: c.Status == ImportStatus.Running && c.Kind != ImportKind.Files, Apply: c.Phase == ImportPhase.Applying, Stats: c.Status == ImportStatus.Running ? null : c.Stats, c.PlaylistId); }, k => {
                var c = Quiet(Now);
                if (k.Runs) return Progress(L(S + (k.Apply ? "title.apply" : "title.match")), () => { var n = Now(); return k.Apply ? L(S + "detail.apply") : n.Total == 0 ? L(S + "detail.matchStart") : L(S + "detail.match", ("done", $"{n.Processed}"), ("total", $"{n.Total}")); }, () => Now() is { Total: > 0 } n ? (double)n.Processed / n.Total : null, () => Remove(c, "stopped"));
                return Column(12, Head(L(S + (k.Status switch { ImportStatus.Failed => "title.failed", ImportStatus.Cancelled => "title.cancelled", ImportStatus.Running => "title.match", _ => "title.done" })), 26, Weight.Bold), Txt(() => Result(Now()), 16, color: Ink.Text2),
                    k.Status == ImportStatus.Running ? Soft(L(K + "files.more"), () => { mode.Value = Mode.Files; Choose(); }, compact: true).Left()
                        : Row(10, Soft(L(K + (c.PlaylistId == null ? "openLibrary" : "openPlaylist")), () => app.Router.Open(c.PlaylistId is { } p ? $"/playlist/{p}" : "/library"), compact: true), Soft(L(K + "again"), () => { current.Value = null; files.Clear(); }, compact: true), MoreButton(() => [new(L(K + "forget"), () => Remove(c, "forgotten"), Ic.trash) { Danger = true }], 40, Ink.Text2)));
            // Разбор закончился — «узнаём трек» больше не правда: найденное уже в медиатеке, остальное — в списке ниже
            }), Each(() => files.Where(f => !f.Waits || Now().Status == ImportStatus.Running), f => f.Id, f => Row(16, Txt(f.Name, 15, lines: 1).Grow(), Txt(() => app.Uploads.TryGet(f.Id, out var p) && p is double x ? L(K + "files.uploading", ("pct", $"{(int)(x * 100)}")) : f.State, 13, color: f.Failed ? Ink.Danger : Ink.Text3, lines: 1, digits: true)).Least(height: 36)),
                Live(() => Now().Unmatched, n => n == 0 ? null : Review(app, jobId, n)));
        }

        var screen = Screen(() => L(K + "title"), () => Live(() => app.Uploads.Has(Archive) && current.Value == null ? "sending" : current.Value?.Id, k => k switch {
            "sending" => Progress(L(S + "title.upload"), () => L(S + "detail.upload", ("pct", $"{(int)((app.Uploads.TryGet(Archive, out var p) ? p as double? ?? 0 : 0) * 100)}")), () => app.Uploads.TryGet(Archive, out var p) ? p as double? : null, () => sending?.Cancel()),
            null => Choosing(), _ => Job(k) }), column: Metrics.Column);
        // Музыка — своими файлами, список и архив — туда, где их ждут
        screen.AllowDrop = true;
        screen.DragOver += (_, a) => { if (a.DataView.Contains(StandardDataFormats.StorageItems)) { a.AcceptedOperation = DataPackageOperation.Copy; if (a.DragUIOverride is { } ui) { ui.Caption = L(K + "go"); ui.IsGlyphVisible = false; } } };
        screen.Drop += async (_, a) => {
            var all = await Files.Dropped(a.DataView);
            if (all.Count == 0) return;
            var end = Path.GetExtension(all[0]).ToLowerInvariant();
            if (lists.Contains(end)) mode.Value = Mode.List; else if (end is not (".zip" or ".json")) mode.Value = Mode.Files; else if (mode.Value is not (Mode.Spotify or Mode.Youtube)) mode.Value = Mode.Spotify;
            Picked(all);
        };
        return screen;
    }

    /// <summary>Что не нашлось: одно нажатие на похожее, поиск или «пропустить»</summary>
    private static UIElement Review(AppModel app, string job, long count) {
        const string R = "components.import.Review.";
        var (items, cursor) = (new State<Arr<ImportItem>>([]), new State<string?>(null));
        async void Load(string? c) { if (await app.Core.Maybe<ImportItemPage>($"/api/imports/{job}/items?status=unmatched&limit=50{(c == null ? "" : $"&cursor={Client.Q(c)}")}") is { } p) { items.Value = c == null ? p.Items : items.Value.Concat(p.Items).ToArr(); cursor.Value = p.NextCursor; } }
        async void Fix(ImportItem i, JsonObject body) {
            var was = items.Value;
            items.Value = was.Where(x => x.Id != i.Id).ToArr();
            var skip = body.Flag("skip") == true;
            try { await app.Core.Run("PUT", $"/api/imports/{job}/items/{i.Id}", body); app.Show(R + (skip ? "skipped" : "added"), icon: "check"); } catch (CoreError) { items.Value = was; app.Show(R + "fixFailed", error: true); }
        }
        void Find(ImportItem i) => Panel(i.Title, s => {
            var (q, found) = (new State<string>(string.Join(' ', ((string[])[i.Artist, i.Title]).Where(x => x != ""))), new State<Arr<Track>?>(null));
            Launch(() => q.Value.Trim(), async (text, stop) => { await Task.Delay(220, stop); if (text != "" && await app.Core.Maybe<SearchResults>($"/api/search?limit=24&q={Client.Q(text)}") is { } r && !stop.IsCancellationRequested) found.Value = r.Tracks; });
            return Column(14, SearchLine(q, L(R + "searchPlaceholder")), Live(() => found.Value, all => all == null ? LoadingView(200) : all.Count == 0 ? Txt(L(R + "nothing"), 15, color: Ink.Text3) : Column(0, all.Select(x => CoverRow(x.FullTitle, x.ArtistLine, Cover(x.Album?.Image, 44), () => { Fix(i, new() { ["trackId"] = x.Id }); s.Close(); })))));
        }, 560);
        Load(null);
        return Column(22, Column(4, SectionTitle(L(K + "review.title", ("n", $"{count}"))), Txt(L(K + "review.sub"), 13, color: Ink.Text3)), Each(() => items.Value, i => i.Id, i => {
            var c = i.Candidates.FirstOrDefault();
            return Column(8, Txt(i.Artist == "" ? i.Title : $"{i.Artist} — {i.Title}", 15, Weight.Medium), c == null ? null : Txt($"{L(R + "guess")} {c.Artist} — {c.Title}", 14, color: Ink.Text2),
                Row(8, c == null ? null : Soft(L(R + "yes"), () => Fix(i, new() { ["deezerId"] = c.DeezerId }), compact: true), Soft(L(R + "find"), () => Find(i), compact: true), TextButton(L(R + "skip"), () => Fix(i, new() { ["skip"] = true }), quiet: true)));
        }, 20), Soft(L(R + "more"), () => Load(cursor.Value), compact: true).Left().ShowIf(() => cursor.Value != null));
    }
}
