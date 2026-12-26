using System.Collections;
using System.Runtime.CompilerServices;

namespace DalyWave.Core;

/// <summary>
/// Состояние, за которым следит экран:
/// <code>public bool Busy { get => Read(field); set => Write(ref field, value); }</code>
/// </summary>
public abstract class Model {
    private Dictionary<string, Source>? sources;
    protected T Read<T>(T value, [CallerMemberName] string name = "") {
        if (Owner.Reader != null) { sources ??= []; if (!sources.TryGetValue(name, out var s)) sources[name] = s = new Source(); s.Track(); }
        return value;
    }
    protected void Write<T>(ref T field, T value, [CallerMemberName] string name = "") {
        if (EqualityComparer<T>.Default.Equals(field, value)) return;
        field = value;
        if (sources?.TryGetValue(name, out var s) == true) s.Changed();
    }
}

/// <summary>Одно значение: `var open = new State&lt;bool&gt;()`</summary>
public sealed class State<T>(T value = default!) {
    private readonly Source source = new();
    private T value = value;
    public T Value {
        get { source.Track(); return value; }
        set { if (EqualityComparer<T>.Default.Equals(this.value, value)) return; this.value = value; source.Changed(); }
    }
}

/// <summary>Список, за которым следят целиком</summary>
public sealed class LiveList<T> : IReadOnlyList<T> {
    private readonly Source source = new();
    private readonly List<T> all = [];
    public int Count { get { source.Track(); return all.Count; } }
    public T this[int i] { get { source.Track(); return all[i]; } set { all[i] = value; source.Changed(); } }
    public void Add(T x) { all.Add(x); source.Changed(); }
    public void AddRange(IEnumerable<T> x) { all.AddRange(x); source.Changed(); }
    public void Insert(int i, T x) { all.Insert(i, x); source.Changed(); }
    public void Move(int from, int to) { var x = all[from]; all.RemoveAt(from); all.Insert(to, x); source.Changed(); }
    public bool Remove(T x) { var was = all.Remove(x); if (was) source.Changed(); return was; }
    public int RemoveAll(Predicate<T> which) { var n = all.RemoveAll(which); if (n > 0) source.Changed(); return n; }
    public void Set(IEnumerable<T> x) { var next = x.ToList(); if (next.SequenceEqual(all)) return; all.Clear(); all.AddRange(next); source.Changed(); }
    public void Clear() { if (all.Count == 0) return; all.Clear(); source.Changed(); }
    public IEnumerator<T> GetEnumerator() { source.Track(); return all.ToList().GetEnumerator(); }
    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
}

/// <summary>Словарь, за которым следят целиком. Нет ключа — null или 0</summary>
public sealed class LiveMap<K, V> where K : notnull {
    private readonly Source source = new();
    private readonly Dictionary<K, V> all = [];
    public V? this[K key] {
        get { source.Track(); return all.TryGetValue(key, out var v) ? v : default; }
        set { if (value is null) { Remove(key); return; } if (all.TryGetValue(key, out var was) && EqualityComparer<V>.Default.Equals(was, value)) return; all[key] = value; source.Changed(); }
    }
    public bool TryGet(K key, out V value) { source.Track(); return all.TryGetValue(key, out value!); }
    public bool Has(K key) { source.Track(); return all.ContainsKey(key); }
    public int Count { get { source.Track(); return all.Count; } }
    public IReadOnlyDictionary<K, V> All { get { source.Track(); return all; } }
    public void Remove(K key) { if (all.Remove(key)) source.Changed(); }
    public void Clear() { if (all.Count == 0) return; all.Clear(); source.Changed(); }
}
