using System.Collections;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.Json.Serialization.Metadata;

namespace DalyWave.Core;

/// <summary>Разбор и сборка JSON. Сервер постарше может не прислать поле, поновее — прислать незнакомое: ни то, ни другое не ошибка</summary>
public static class Json {
    public static readonly JsonSerializerOptions Options = new() {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        // Незаданное не пишем вовсе: null в перечислении сервер не разбирает
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        Converters = { new LongReader(), new DoubleReader(), new BoolReader(), new IntReader() },
        TypeInfoResolver = new DefaultJsonTypeInfoResolver { Modifiers = { Soft } },
        Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    };
    /// <summary>`null` вместо обязательного значения оставляет то, что было</summary>
    private static void Soft(JsonTypeInfo t) {
        foreach (var p in t.Properties) {
            if (p.Set is not { } set || p.PropertyType.IsValueType) continue;
            if (p.AttributeProvider is PropertyInfo i && new NullabilityInfoContext().Create(i).WriteState == NullabilityState.Nullable) continue;
            p.Set = (o, v) => { if (v != null) set(o, v); };
        }
    }
    public static T Read<T>(ReadOnlySpan<byte> json) => JsonSerializer.Deserialize<T>(json, Options)!;
    public static T Read<T>(string json) => JsonSerializer.Deserialize<T>(json, Options)!;
    /// <summary>Не вышло — null: на экране останется прежнее</summary>
    public static T? Try<T>(ReadOnlySpan<byte> json) { try { return JsonSerializer.Deserialize<T>(json, Options); } catch (JsonException) { return default; } }
    public static JsonNode? Node(ReadOnlySpan<byte> json) { try { return JsonNode.Parse(json); } catch (JsonException) { return null; } }
    // Без этого вида массив байт уходит в общий и становится строкой base64
    public static JsonNode? Node(byte[] json) => Node(json.AsSpan());
    public static JsonNode? Node<T>(T value) => JsonSerializer.SerializeToNode(value, Options);
    public static JsonArray List<T>(IEnumerable<T> all) => [.. all.Select(x => Node(x))];
    public static T? To<T>(this JsonNode? n) { try { return n == null ? default : n.Deserialize<T>(Options); } catch (JsonException) { return default; } }

    // Чтение без модели: чего нет или что другого вида — null

    public static JsonNode? At(this JsonNode? n, string key) => n is JsonObject o ? o[key] : null;
    public static string? Str(this JsonNode? n, string? key = null) => (key == null ? n : n.At(key)) is JsonValue v && v.TryGetValue(out string? s) ? s : null;
    public static double? Num(this JsonNode? n, string? key = null) => (key == null ? n : n.At(key)) is JsonValue v && v.GetValueKind() == JsonValueKind.Number ? v.TryGetValue(out double d) ? d : v.TryGetValue(out long l) ? l : v.TryGetValue(out int i) ? i : null : null;
    public static long? Long(this JsonNode? n, string? key = null) => n.Num(key) is { } d ? (long)d : null;
    public static bool? Flag(this JsonNode? n, string? key = null) => (key == null ? n : n.At(key)) is JsonValue v && v.TryGetValue(out bool b) ? b : null;

    private sealed class LongReader : JsonConverter<long> {
        public override bool HandleNull => true;
        public override long Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => r.TokenType == JsonTokenType.Null ? 0 : r.TryGetInt64(out var v) ? v : (long)r.GetDouble();
        public override void Write(Utf8JsonWriter w, long v, JsonSerializerOptions o) => w.WriteNumberValue(v);
    }
    private sealed class IntReader : JsonConverter<int> {
        public override bool HandleNull => true;
        public override int Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => r.TokenType == JsonTokenType.Null ? 0 : r.TryGetInt32(out var v) ? v : (int)r.GetDouble();
        public override void Write(Utf8JsonWriter w, int v, JsonSerializerOptions o) => w.WriteNumberValue(v);
    }
    private sealed class DoubleReader : JsonConverter<double> {
        public override bool HandleNull => true;
        public override double Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => r.TokenType == JsonTokenType.Null ? 0 : r.GetDouble();
        public override void Write(Utf8JsonWriter w, double v, JsonSerializerOptions o) => w.WriteNumberValue(v);
    }
    private sealed class BoolReader : JsonConverter<bool> {
        public override bool HandleNull => true;
        public override bool Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => r.TokenType != JsonTokenType.Null && r.GetBoolean();
        public override void Write(Utf8JsonWriter w, bool v, JsonSerializerOptions o) => w.WriteBooleanValue(v);
    }
}

/// <summary>Неизменный список, который сравнивается по содержимому: экран не строится заново, если пришло то же самое</summary>
[CollectionBuilder(typeof(Arr), nameof(Arr.Of)), JsonConverter(typeof(ArrReader))]
public sealed class Arr<T>(T[] all) : IReadOnlyList<T>, IEquatable<Arr<T>> {
    private readonly T[] all = all;
    public int Count => all.Length;
    public T this[int i] => all[i];
    public IEnumerator<T> GetEnumerator() => ((IEnumerable<T>)all).GetEnumerator();
    IEnumerator IEnumerable.GetEnumerator() => all.GetEnumerator();
    public bool Equals(Arr<T>? o) => o != null && (ReferenceEquals(all, o.all) || all.AsSpan().SequenceEqual(o.all));
    public override bool Equals(object? o) => Equals(o as Arr<T>);
    public override int GetHashCode() { var h = new HashCode(); h.Add(all.Length); foreach (var x in all.Take(4)) h.Add(x); return h.ToHashCode(); }
}
public static class Arr {
    public static Arr<T> Of<T>(ReadOnlySpan<T> all) => new(all.ToArray());
    public static Arr<T> ToArr<T>(this IEnumerable<T> all) => all as Arr<T> ?? new([.. all]);
}
file sealed class ArrReader : JsonConverterFactory {
    public override bool CanConvert(Type t) => t.IsGenericType && t.GetGenericTypeDefinition() == typeof(Arr<>);
    public override JsonConverter CreateConverter(Type t, JsonSerializerOptions o) => (JsonConverter)Activator.CreateInstance(typeof(One<>).MakeGenericType(t.GetGenericArguments()))!;
    private sealed class One<T> : JsonConverter<Arr<T>> {
        public override Arr<T> Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => new(JsonSerializer.Deserialize<T[]>(ref r, o) ?? []);
        public override void Write(Utf8JsonWriter w, Arr<T> v, JsonSerializerOptions o) { w.WriteStartArray(); foreach (var x in v) JsonSerializer.Serialize(w, x, o); w.WriteEndArray(); }
    }
}

/// <summary>Слово, которым значение зовётся в JSON</summary>
[AttributeUsage(AttributeTargets.Field)] public sealed class WordAttribute(string word) : Attribute { public string Word => word; }
[AttributeUsage(AttributeTargets.Class)] public sealed class TagAttribute(string name) : Attribute { public string Name => name; }
[AttributeUsage(AttributeTargets.Class)] public sealed class CaseAttribute(string value) : Attribute { public string Value => value; }

/// <summary>Перечисления сервера: незнакомое слово — первое значение, `Unknown`</summary>
public sealed class Wire<T> : JsonConverter<T> where T : struct, Enum {
    internal static readonly Dictionary<T, string> Words = Enum.GetValues<T>().ToDictionary(v => v, v => typeof(T).GetField(v.ToString())!.GetCustomAttribute<WordAttribute>()?.Word ?? JsonNamingPolicy.CamelCase.ConvertName(v.ToString()));
    internal static readonly Dictionary<string, T> Values = Words.GroupBy(x => x.Value).ToDictionary(g => g.Key, g => g.First().Key);
    public override bool HandleNull => true;
    public override T Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => r.TokenType == JsonTokenType.String && Values.TryGetValue(r.GetString()!, out var v) ? v : default;
    public override void Write(Utf8JsonWriter w, T v, JsonSerializerOptions o) => w.WriteStringValue(Words[v]);
}
public static class Wire {
    public static string Word<T>(this T v) where T : struct, Enum => Wire<T>.Words[v];
    public static T? Parse<T>(string? word) where T : struct, Enum => word != null && Wire<T>.Values.TryGetValue(word, out var v) ? v : null;
}

/// <summary>Объединения сервера: вид — в поле с именем из `Tag`, варианты — вложенные записи `…Case`</summary>
public sealed class Tagged<T> : JsonConverter<T> where T : class {
    private static readonly string tag = typeof(T).GetCustomAttribute<TagAttribute>()!.Name;
    private static readonly Dictionary<string, (Type type, ConstructorInfo? whole)> cases = typeof(T).GetNestedTypes().Where(c => c.GetCustomAttribute<CaseAttribute>() != null)
        .ToDictionary(c => c.GetCustomAttribute<CaseAttribute>()!.Value, c => (c, c.GetConstructors().FirstOrDefault(x => x.GetParameters() is [{ Name: "Value" }])));
    private static readonly T unknown = (T)Activator.CreateInstance(typeof(T).GetNestedType("UnknownCase")!)!;
    public override T Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) {
        using var d = JsonDocument.ParseValue(ref r);
        if (d.RootElement.ValueKind != JsonValueKind.Object || !d.RootElement.TryGetProperty(tag, out var k) || k.ValueKind != JsonValueKind.String || !cases.TryGetValue(k.GetString()!, out var c)) return unknown;
        return c.whole == null ? (T)d.RootElement.Deserialize(c.type, o)! : (T)c.whole.Invoke([d.RootElement.Deserialize(c.whole.GetParameters()[0].ParameterType, o)]);
    }
    public override void Write(Utf8JsonWriter w, T v, JsonSerializerOptions o) {
        var (name, c) = cases.FirstOrDefault(x => x.Value.type == v.GetType());
        var body = name == null ? new JsonObject() : (JsonObject)(c.whole == null ? JsonSerializer.SerializeToNode(v, c.type, o) : JsonSerializer.SerializeToNode(c.type.GetProperty("Value")!.GetValue(v), o))!;
        if (name != null) body.Insert(0, tag, name);
        body.WriteTo(w, o);
    }
}
