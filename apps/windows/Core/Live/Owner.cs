namespace DalyWave.Core;

/// <summary>
/// Часть экрана или работы со своим сроком жизни. Помнит, что прочитала, и выполняется заново, когда прочитанное изменилось.
/// Всё, что заведено внутри, — части, загрузки, подписки — уходит вместе с ней. Живёт только в потоке экрана.
/// </summary>
public sealed class Owner : IDisposable {
    /// <summary>Чьё сейчас выполняется: сюда записывается всё новое</summary>
    [ThreadStatic] private static Owner? now;
    /// <summary>Кто сейчас читает: у чтения по нажатию кнопки читателя нет</summary>
    [ThreadStatic] private static Owner? reader;
    public static Owner? Now => now;
    internal static Owner? Reader => reader;
    /// <summary>Ошибка работы, запущенной через Launch: её показывает приложение</summary>
    public static Action<Exception> Failed { get; set; } = e => System.Diagnostics.Debug.WriteLine(e);

    private readonly Owner? parent;
    private readonly Action? run;
    private readonly List<Action> last = [];
    private Dictionary<Type, object>? given;
    internal readonly HashSet<Source> Sources = [];
    internal readonly int Depth;
    public bool Gone { get; private set; }

    /// <summary>`run == null` — просто срок жизни: ни за чем не следит</summary>
    public Owner(Owner? parent = null, Action? run = null) {
        (this.parent, this.run) = (parent, run);
        Depth = parent == null ? 0 : parent.Depth + 1;
        parent?.last.Add(Dispose);
        if (run != null) Run();
    }

    internal void Run() {
        if (Gone) return;
        Clear();
        Within(this, run!);
    }
    private void Within(Owner? listener, Action work) {
        var (was, read) = (now, reader);
        (now, reader) = (this, listener);
        try { work(); } finally { (now, reader) = (was, read); }
    }
    /// <summary>Выполнить от имени этой части: нажатия и ответы сервера приходят, когда ничьё ничего не выполняется</summary>
    public void Do(Action work) { if (!Gone) Within(null, work); }
    public T Do<T>(Func<T> work) { T r = default!; Within(null, () => r = work()); return r; }

    public void OnGone(Action work) { if (Gone) work(); else last.Add(work); }
    private void Clear() {
        foreach (var s in Sources) s.Drop(this);
        Sources.Clear();
        // Уходящее может завести новое: разбираем копию
        while (last.Count > 0) { var all = last.ToArray(); last.Clear(); for (var i = all.Length - 1; i >= 0; i--) all[i](); }
    }
    public void Dispose() {
        if (Gone) return;
        Gone = true;
        Clear();
        parent?.last.Remove(Dispose);
    }

    /// <summary>Дать вложенным частям то, что они найдут через Here</summary>
    public void Give<T>(T value) where T : class => (given ??= [])[typeof(T)] = value;
    public T? Find<T>() where T : class {
        for (var o = this; o != null; o = o.parent) if (o.given?.TryGetValue(typeof(T), out var v) == true) return (T)v;
        return null;
    }
}

/// <summary>То, за чем следят</summary>
public sealed class Source {
    private readonly HashSet<Owner> followers = [];
    public void Track() { if (Owner.Reader is { } o && followers.Add(o)) o.Sources.Add(this); }
    public void Changed() { if (followers.Count > 0) foreach (var o in followers.ToArray()) Pulse.Mark(o); }
    internal void Drop(Owner o) => followers.Remove(o);
}

/// <summary>Перемены копятся и применяются разом: сколько бы полей ни сменилось, часть экрана строится один раз</summary>
public static class Pulse {
    private static readonly HashSet<Owner> waiting = [];
    private static bool asked;
    /// <summary>Как попросить поток экрана выполнить работу чуть позже. Приложение ставит свою очередь; в проверках зовут Flush сами</summary>
    public static Action<Action> Later { get; set; } = _ => {};
    internal static void Mark(Owner o) { waiting.Add(o); if (!asked) { asked = true; Later(Flush); } }
    public static void Flush() {
        // Внешние части раньше вложенных: перестроившись, внешняя убирает вложенную, и той уже незачем
        for (var guard = 0; waiting.Count > 0; guard++) {
            if (guard > 100) { waiting.Clear(); asked = false; throw new InvalidOperationException("перемены вызывают сами себя"); }
            var all = waiting.OrderBy(o => o.Depth).ToArray();
            waiting.Clear();
            // Одна часть не построилась — остаётся прежней, а соседние живут дальше: наружу из очереди окна ошибка закрыла бы приложение
            foreach (var o in all) if (!o.Gone) try { o.Run(); } catch (Exception e) { Owner.Failed(e); }
        }
        asked = false;
    }
}
