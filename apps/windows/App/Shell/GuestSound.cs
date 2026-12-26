using Windows.Media.Core;
using Windows.Media.Playback;

namespace DalyWave;

/// <summary>Чужая музыка у гостя «Слушать вместе»: идёт мимо ядра, проигрывателем Windows</summary>
sealed class GuestSound : IGuestSound, IDisposable {
    private readonly MediaPlayer it = new() { AudioCategory = MediaPlayerAudioCategory.Media, Volume = Volume };
    private static double Volume => !Places.Shipped && double.TryParse(Places.Env("DW_VOLUME"), System.Globalization.CultureInfo.InvariantCulture, out var v) ? v : 1;
    private volatile bool failed, ready;
    public GuestSound() { it.CommandManager.IsEnabled = false; it.MediaFailed += (_, _) => failed = true; it.MediaOpened += (_, _) => ready = true; }
    public void Load(string? url) { (failed, ready) = (false, false); it.Source = url == null ? null : MediaSource.CreateFromUri(new Uri(url)); }
    public void Play() { if (it.PlaybackSession.PlaybackState != MediaPlaybackState.Playing) it.Play(); }
    public void Pause() => it.Pause();
    public void Seek(double s) => it.PlaybackSession.Position = TimeSpan.FromSeconds(Math.Max(0, s));
    public double Seconds => it.PlaybackSession.Position.TotalSeconds;
    public bool Ready => ready;
    public bool Failed => failed;
    public void Dispose() => it.Dispose();
}
