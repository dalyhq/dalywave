namespace DalyWave.Core;

/// <summary>Слова, которыми пишут экраны: `using static DalyWave.Core.Flow`</summary>
public static class Flow {
    /// <summary>Выполнить сейчас и каждый раз, когда изменится прочитанное внутри</summary>
    public static void Effect(Action work) => _ = new Owner(Owner.Now, work);
    /// <summary>Выполнить `work`, когда сменится ключ. Сама работа ни за чем не следит. `first = false` — первый раз пропустить</summary>
    public static void Effect<K>(Func<K> key, Action<K> work, bool first = true) {
        var outer = Owner.Now;
        Owner? inner = null;
        var known = false; K was = default!;
        Effect(() => {
            var k = key();
            if (known && EqualityComparer<K>.Default.Equals(was, k)) return;
            var skip = !known && !first;
            (known, was) = (true, k);
            // Заведённое работой живёт до следующего ключа, а не до следующей проверки
            inner?.Dispose();
            inner = new Owner(outer);
            if (!skip) inner.Do(() => work(k));
        });
    }
    /// <summary>Значение, которое считается из других и сообщает, только когда получилось другое</summary>
    public static State<T> Memo<T>(Func<T> work) {
        State<T>? s = null;
        Effect(() => { var v = work(); if (s == null) s = new State<T>(v); else s.Value = v; });
        return s!;
    }
    /// <summary>Прочитать и не следить</summary>
    public static T Quiet<T>(Func<T> work) => Owner.Now is { } o ? o.Do(work) : work();
    public static void Quiet(Action work) { if (Owner.Now is { } o) o.Do(work); else work(); }
    /// <summary>Когда эта часть экрана уйдёт или построится заново</summary>
    public static void OnGone(Action work) => Owner.Now?.OnGone(work);

    /// <summary>Работа, пока эта часть экрана есть. Отмена — тихая, ошибку показывает приложение</summary>
    public static void Launch(Func<CancellationToken, Task> work) {
        var stop = new CancellationTokenSource();
        OnGone(stop.Cancel);
        Quiet(() => { _ = Guard(work, stop.Token); });
    }
    /// <summary>То же, но сменился ключ — прежняя работа бросается и начинается новая</summary>
    public static void Launch<K>(Func<K> key, Func<K, CancellationToken, Task> work) {
        Effect(key, k => Launch(ct => work(k, ct)));
    }
    private static async Task Guard(Func<CancellationToken, Task> work, CancellationToken ct) {
        try { await work(ct); } catch (OperationCanceledException) { } catch (Exception e) { if (!ct.IsCancellationRequested) Owner.Failed(e); }
    }

    /// <summary>То, что дал кто-то снаружи: `Here&lt;Place&gt;()`. Нажатия на кнопки тоже находят своё</summary>
    public static T Here<T>() where T : class => Owner.Now?.Find<T>() ?? throw new InvalidOperationException($"снаружи не дали {typeof(T).Name}");
    public static T? Maybe<T>() where T : class => Owner.Now?.Find<T>();
    /// <summary>Построить `work` так, чтобы внутри нашлось `value`</summary>
    public static R With<T, R>(T value, Func<R> work) where T : class {
        var o = new Owner(Owner.Now);
        o.Give(value);
        return o.Do(work);
    }
}
