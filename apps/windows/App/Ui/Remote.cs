using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace DalyWave.Ui;

/// <summary>Последние ответы сервера: вернулись на экран — он уже нарисован</summary>
static class Kept {
    private static readonly Dictionary<string, object> items = [];
    private static readonly Queue<string> order = [];
    public static T? Get<T>(string path) where T : class => items.GetValueOrDefault(path) as T;
    public static void Put(string path, object v) { if (items.TryAdd(path, v)) order.Enqueue(path); else items[path] = v; while (order.Count > 80) items.Remove(order.Dequeue()); }
    public static void Clear() { items.Clear(); order.Clear(); }
}

/// <summary>Ответ сервера на экране: сперва то, что уже показывали, потом свежее</summary>
sealed class Remote<T> : Model where T : class {
    public T? Value { get => Read(field); private set => Write(ref field, value); }
    public CoreError? Error { get => Read(field); private set => Write(ref field, value); }
    private string path = "";
    public async Task Load(string path) {
        if (path != this.path) { this.path = path; Value = Kept.Get<T>(path); }
        try {
            var fresh = await App.Now.Model.Core.Get<T>(path);
            if (path != this.path) return;
            Kept.Put(path, fresh);
            (Value, Error) = (fresh, null);
        } catch (CoreError e) { if (path == this.path) Error = e; }
    }
    public Task Again() => Load(path);
    public void Edit(Func<T, T> change) { if (Value is { } v) { Value = change(v); Kept.Put(path, Value); } }
}

static partial class Kit {
    /// <summary>Загрузить сейчас и перечитать, когда сменится адрес или `again`</summary>
    public static Remote<T> Fetch<T>(Func<string?> path, Func<int>? again = null) where T : class {
        var r = new Remote<T>();
        Launch(() => (path(), again?.Invoke() ?? 0), async (k, _) => { if (k.Item1 is { } p) await r.Load(p); });
        return r;
    }
    /// <summary>Содержимое, ожидание или ошибка с повтором</summary>
    public static Grid Loadable<T>(Remote<T> data, Func<T, UIElement?> content) where T : class => Live(() => {
        if (data.Value is { } v) return content(v);
        return data.Error is { } e ? FailView(e, () => _ = data.Again()) : LoadingView();
    });

    /// <summary>То же, но свежий ответ экран не перестраивает: `now()` внутри читают строки, поля и прокрутка остаются на месте</summary>
    public static Grid Steady<T>(Remote<T> data, Func<Func<T>, UIElement?> content) where T : class {
        T? last = null;
        return Live(() => data.Value != null ? 2 : data.Error != null ? 1 : 0, k => k switch { 2 => content(() => last = data.Value ?? last!), 1 => FailView(Quiet(() => data.Error!), () => _ = data.Again()), _ => LoadingView() });
    }

    public static UIElement LoadingView(double height = 320) {
        // Быстрый ответ приходит раньше, чем кружок успеет мелькнуть
        var spin = Spin(24, Ink.Text3).Center().Mid().Fade(0);
        Launch(async ct => { await Task.Delay(350, ct); spin.Opacity = 1; });
        return Box(spin).Least(height: height);
    }
    /// <summary>Пусто: значок, слово и, если есть что сделать, одна кнопка</summary>
    public static FrameworkElement EmptyView(string icon, string title, string? text = null, UIElement? action = null, double height = 320) =>
        Box(Column(8, Sign(icon, 36, Ink.Text3).Center().Margin(bottom: 6), Txt(title, 18, Weight.Semi, middle: true), text == null ? null : Txt(text, 14, color: Ink.Text2, middle: true),
            action is FrameworkElement f ? f.Center().Margin(top: 12) : null).Max(380).Center().Mid()).Least(height: height);
    public static FrameworkElement FailView(CoreError e, Action retry) => EmptyView(e.IsNetwork ? Ic.offline : Ic.warning, L(e.Status == 404 ? "common.notFound" : e.IsNetwork ? "common.offline" : "common.loadFailed"),
        e.IsNetwork ? null : L(e.Status == 404 ? "common.notFoundText" : "common.loadFailedText"), e.Status == 404 ? null : Soft(L("common.retry"), retry, compact: true));
}
