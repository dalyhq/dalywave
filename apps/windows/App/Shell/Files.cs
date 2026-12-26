using Windows.Storage;
using Windows.Storage.Pickers;

namespace DalyWave;

/// <summary>Окна Windows «Открыть» и «Сохранить как»</summary>
static class Files {
    /// <summary>Проверке окно выбора не нужно: что выбрано, она говорит заранее</summary>
    internal static string[]? Chosen;
    private static T Owned<T>(T picker) { WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(App.Now.Window)); return picker; }
    public static async Task<string?> Save(string name) {
        if (Chosen is { Length: > 0 } c0) return c0[0];
        foreach (var c in Path.GetInvalidFileNameChars()) name = name.Replace(c, '-');
        var p = Owned(new FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(name), SuggestedStartLocation = PickerLocationId.MusicLibrary });
        var end = Path.GetExtension(name);
        p.FileTypeChoices.Add(end.TrimStart('.').ToUpperInvariant(), [end]);
        return (await p.PickSaveFileAsync())?.Path;
    }
    public static async Task<string?> One(params string[] ends) { if (Chosen is { Length: > 0 } c) return c[0]; var p = Owned(new FileOpenPicker()); foreach (var e in ends) p.FileTypeFilter.Add(e); return (await p.PickSingleFileAsync())?.Path; }
    public static async Task<IReadOnlyList<string>> Many(params string[] ends) { if (Chosen is { } c) return c; var p = Owned(new FileOpenPicker()); foreach (var e in ends) p.FileTypeFilter.Add(e); return [.. (await p.PickMultipleFilesAsync()).Select(f => f.Path)]; }
    public static async Task<IReadOnlyList<string>> Dropped(Windows.ApplicationModel.DataTransfer.DataPackageView v) => [.. (await v.GetStorageItemsAsync()).OfType<StorageFile>().Select(f => f.Path)];
    /// <summary>Изображения: обложка плейлиста и своя картинка человека</summary>
    public static readonly string[] Images = [".jpg", ".jpeg", ".png", ".webp"];
    public static string Mime(string file) => Path.GetExtension(file).ToLowerInvariant() switch { ".png" => "image/png", ".webp" => "image/webp", ".jpg" or ".jpeg" => "image/jpeg", ".csv" => "text/csv", ".json" => "application/json", ".flac" => "audio/flac", ".mp3" => "audio/mpeg", ".m4a" => "audio/mp4", ".ogg" or ".opus" => "audio/ogg", ".wav" => "audio/wav", _ => "application/octet-stream" };
}
