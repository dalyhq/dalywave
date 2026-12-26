using System.Runtime.InteropServices;
using DalyWave.Ui;
using Windows.Media;
using Windows.Storage.Streams;

namespace DalyWave;

/// <summary>Карточка Windows над громкостью и мультимедийные клавиши. События приходят не в потоке окна</summary>
sealed class MediaKeys : IDisposable {
    private readonly AppModel app;
    private readonly SystemMediaTransportControls keys;
    private readonly Owner owner;
    private string? shown;
    private (double ms, long at, bool playing) told;
    private bool gone;

    public MediaKeys(AppModel app, MainWindow window) {
        this.app = app;
        keys = SystemMediaTransportControlsInterop.GetForWindow(WinRT.Interop.WindowNative.GetWindowHandle(window));
        keys.IsPlayEnabled = keys.IsPauseEnabled = keys.IsPreviousEnabled = true;
        keys.ButtonPressed += Pressed;
        keys.PlaybackPositionChangeRequested += Asked;
        keys.ShuffleEnabledChangeRequested += (_, e) => { var on = e.RequestedShuffleEnabled; Do(() => app.Player.Shuffle(on)); };
        keys.AutoRepeatModeChangeRequested += (_, e) => { var m = e.RequestedAutoRepeatMode; Do(() => app.Player.Loop(m switch { MediaPlaybackAutoRepeatMode.Track => LoopMode.One, MediaPlaybackAutoRepeatMode.List => LoopMode.All, _ => LoopMode.Off })); };
        owner = new Owner(null, () => {
            Effect(() => (app.Player.Track, app.Player.Now.Device.Mirrored, app.Player.IsPlaying, app.Player.Now.HasNext, app.Player.Now.Shuffle, app.Player.Now.Repeat), _ => Update());
            Effect(() => app.Player.Position, _ => Place(false));
        });
    }
    private void Do(Action work) => App.Later(() => { if (!gone) work(); });
    private void Pressed(SystemMediaTransportControls s, SystemMediaTransportControlsButtonPressedEventArgs e) {
        var b = e.Button;
        Do(() => {
            switch (b) {
                case SystemMediaTransportControlsButton.Play: app.Player.Play(); break;
                case SystemMediaTransportControlsButton.Pause or SystemMediaTransportControlsButton.Stop: app.Player.Pause(); break;
                case SystemMediaTransportControlsButton.Next: app.Player.Next(); break;
                case SystemMediaTransportControlsButton.Previous: app.Player.Previous(); break;
            }
        });
    }
    private void Asked(SystemMediaTransportControls s, PlaybackPositionChangeRequestedEventArgs e) { var ms = e.RequestedPlaybackPosition.TotalMilliseconds; Do(() => app.Player.Seek(ms)); }

    private void Update() {
        var p = app.Player;
        // Играет на другом устройстве — клавиши этого компьютера не наши
        if (p.Track is not { } x || p.Now.Device.Mirrored) { if (shown != null || keys.IsEnabled) { shown = null; keys.DisplayUpdater.ClearAll(); keys.DisplayUpdater.Update(); keys.PlaybackStatus = MediaPlaybackStatus.Closed; keys.IsEnabled = false; } return; }
        keys.IsEnabled = true;
        keys.PlaybackStatus = p.IsPlaying ? MediaPlaybackStatus.Playing : MediaPlaybackStatus.Paused;
        keys.IsNextEnabled = p.Now.HasNext || p.Wave.Active;
        keys.ShuffleEnabled = p.Now.Shuffle != ShuffleMode.Off;
        keys.AutoRepeatMode = p.Now.Repeat switch { LoopMode.One => MediaPlaybackAutoRepeatMode.Track, LoopMode.All => MediaPlaybackAutoRepeatMode.List, _ => MediaPlaybackAutoRepeatMode.None };
        Place(shown != x.Id);
        if (shown == x.Id) return;
        shown = x.Id;
        var card = keys.DisplayUpdater;
        card.ClearAll();
        card.Type = MediaPlaybackType.Music;
        (card.MusicProperties.Title, card.MusicProperties.Artist, card.MusicProperties.AlbumTitle) = (x.FullTitle, x.ArtistLine, x.Album?.Title ?? "");
        card.Update();
        _ = Picture(x);
    }
    /// <summary>Идущее время система считает сама — поправляем скачок и раз в пять секунд</summary>
    private void Place(bool moved) {
        var p = app.Player;
        if (gone || p.Track == null || p.Now.Device.Mirrored) return;
        var (ms, now) = (p.PositionMs, Environment.TickCount64);
        var expected = told.ms + (told.playing ? now - told.at : 0);
        if (!moved && told.playing == p.IsPlaying && now - told.at < 5000 && Math.Abs(expected - ms) < 1500) return;
        told = (ms, now, p.IsPlaying);
        var end = TimeSpan.FromMilliseconds(Math.Max(1, p.Duration));
        keys.UpdateTimelineProperties(new() { StartTime = default, MinSeekTime = default, EndTime = end, MaxSeekTime = end, Position = TimeSpan.FromMilliseconds(Math.Clamp(ms, 0, end.TotalMilliseconds)) });
    }
    private async Task Picture(Track x) {
        if (x.Album?.Image is not { } i) return;
        try {
            // Сразу после запуска сервера под рукой ещё нет, да и сеть могла моргнуть
            byte[]? data = null;
            for (var n = 0; data == null && n < 5 && !gone && shown == x.Id; n++) { if (n > 0) await Task.Delay(2000); data = await Pictures.Data(app.Url(i.Medium)); }
            if (data == null || gone || shown != x.Id) return;
            var stream = new InMemoryRandomAccessStream();
            using (var w = new DataWriter(stream.GetOutputStreamAt(0))) { w.WriteBytes(data); await w.StoreAsync(); }
            if (gone || shown != x.Id) return;
            keys.DisplayUpdater.Thumbnail = RandomAccessStreamReference.CreateFromStream(stream);
            keys.DisplayUpdater.Update();
        } catch (COMException e) { App.Log(e); }
    }
    public void Dispose() {
        if (gone) return;
        gone = true;
        owner.Dispose();
        keys.ButtonPressed -= Pressed; keys.PlaybackPositionChangeRequested -= Asked;
        keys.DisplayUpdater.ClearAll(); keys.IsEnabled = false;
    }
}

/// <summary>Экран не гаснет, пока открыта сцена вечеринки</summary>
static class Awake {
    [DllImport("kernel32.dll")] private static extern uint SetThreadExecutionState(uint state);
    private const uint keep = 0x80000000, system = 1, display = 2;
    private static bool on;
    public static bool On { set { if (on == value) return; on = value; SetThreadExecutionState(value ? keep | system | display : keep); } }
}
