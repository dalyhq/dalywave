using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Text;

namespace DalyWave.Core;

/// <summary>Ошибка ядра: по `Code` экран выбирает слова</summary>
public sealed class CoreError(int status = 0, string code = "internal", string message = "") : Exception(message) {
    public int Status => status;
    public string Code => code;
    public bool IsNetwork => status == 0;
    internal static CoreError Of(byte[] json) { var n = Json.Node(json); return new((int)(n.Long("status") ?? 0), n.Str("code") ?? "internal", n.Str("message") ?? ""); }
    public static CoreError From(Exception e) => e as CoreError ?? new(message: e.Message);
}

/// <summary>То, что ядро спрашивает у системы. Ответ нужен сразу, из любого потока; null — ответа нет</summary>
public interface ICoreHost { JsonNode? Ask(string what, JsonNode? args); }

/// <summary>Ядро приложения (crates/client, C ABI из crates/client/ffi/include/dalywave.h): вызвать, сообщить, слушать события</summary>
public sealed unsafe partial class Client {
    [StructLayout(LayoutKind.Sequential)]
    private struct Host {
        public nint Context;
        public delegate* unmanaged[Cdecl]<nint, byte*, byte*, nuint, void> Event;
        public delegate* unmanaged[Cdecl]<nint, ulong, int, byte*, nuint, void> Reply;
        public delegate* unmanaged[Cdecl]<nint, byte*, byte*, nuint, nint, void> Ask;
    }
    private const string Lib = "dalywave-core";
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern nint dw_start(byte* config, nuint len, Host host);
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern void dw_call(nint client, ulong id, byte* name, byte* json, nuint len);
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern void dw_signal(nint client, byte* name, byte* json, nuint len);
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern void dw_close(nint client);
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern void dw_stop(nint client);
    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)] private static extern void dw_answer(nint slot, byte* json, nuint len);

    private readonly ConcurrentDictionary<ulong, TaskCompletionSource<byte[]>> waiting = new();
    private readonly ICoreHost host;
    private readonly Action<string, byte[]> listener;
    private readonly nint client;
    private long next;
    private int stopped;
    /// <summary>Строки журнала ядра и свои ошибки: приложение пишет их в отладчик</summary>
    public static Action<string> Log { get; set; } = line => System.Diagnostics.Debug.WriteLine(line);

    /// <summary>`listener` зовут из потоков ядра</summary>
    public Client(JsonObject config, ICoreHost host, Action<string, byte[]> listener) {
        (this.host, this.listener) = (host, listener);
        // Ядро живёт до конца процесса, поэтому и мост не освобождается
        var me = GCHandle.ToIntPtr(GCHandle.Alloc(this));
        var body = Bytes(config);
        fixed (byte* p = body) client = dw_start(p, (nuint)body.Length, new Host { Context = me, Event = &OnEvent, Reply = &OnReply, Ask = &OnAsk });
        if (client == 0) throw new CoreError(500, "internal", fatal ?? "ядро не запустилось");
    }
    private string? fatal;

    private static Client Me(nint context) => (Client)GCHandle.FromIntPtr(context).Target!;
    private static byte[] Copy(byte* p, nuint len) => new ReadOnlySpan<byte>(p, (int)len).ToArray();
    // Ошибка, вышедшая отсюда в ядро, закрыла бы приложение
    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    private static void OnEvent(nint context, byte* name, byte* json, nuint len) {
        try {
            var (me, what, data) = (Me(context), Marshal.PtrToStringUTF8((nint)name)!, Copy(json, len));
            if (what == "log") { var n = Json.Node(data); Log($"{n.Str("level")} {n.Str("target")}: {n.Str("message")}"); return; }
            if (what == "fatal") me.fatal = Json.Node(data).Str("message");
            me.listener(what, data);
        } catch (Exception e) { Log(e.ToString()); }
    }
    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    private static void OnReply(nint context, ulong id, int ok, byte* json, nuint len) {
        try {
            if (!Me(context).waiting.TryRemove(id, out var t)) return;
            var data = Copy(json, len);
            if (ok == 1) t.TrySetResult(data); else t.TrySetException(CoreError.Of(data));
        } catch (Exception e) { Log(e.ToString()); }
    }
    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    private static void OnAsk(nint context, byte* what, byte* json, nuint len, nint slot) {
        try {
            if (Me(context).host.Ask(Marshal.PtrToStringUTF8((nint)what)!, Json.Node(new ReadOnlySpan<byte>(json, (int)len))) is not { } answer) return;
            var data = Bytes(answer);
            fixed (byte* p = data) dw_answer(slot, p, (nuint)data.Length);
        } catch (Exception e) { Log(e.ToString()); }
    }
    internal static byte[] Bytes(JsonNode? n) => n == null ? "null"u8.ToArray() : Encoding.UTF8.GetBytes(n.ToJsonString(Json.Options));
    private static byte[] Name(string s) => Encoding.UTF8.GetBytes(s + '\0');

    private Task<byte[]> Raw(string name, JsonNode? body) {
        if (stopped != 0) return Task.FromException<byte[]>(new CoreError());
        var (id, t) = ((ulong)Interlocked.Increment(ref next), new TaskCompletionSource<byte[]>(TaskCreationOptions.RunContinuationsAsynchronously));
        waiting[id] = t;
        var (what, json) = (Name(name), Bytes(body));
        fixed (byte* w = what, j = json) dw_call(client, id, w, j, (nuint)json.Length);
        return t.Task;
    }
    public void Signal(string name, JsonNode? body = null) {
        if (stopped != 0) return;
        var (what, json) = (Name(name), Bytes(body));
        fixed (byte* w = what, j = json) dw_signal(client, w, j, (nuint)json.Length);
    }
    /// <summary>Досчитать и отправить прослушивания, дождаться загрузчика и поставить обновление. Звать не из потока окна</summary>
    public void Close() => dw_close(client);
    public void Stop() { if (Interlocked.Exchange(ref stopped, 1) == 0) dw_stop(client); }
}

public sealed partial class Client {
    public async Task<byte[]> Data(string name, JsonNode? body = null) {
        try { return await Raw(name, body).ConfigureAwait(false); } catch (CoreError e) {
            // Отказ сервера — шаг для сообщения о проблеме
            if (body.Str("method") is { } method && body.Str("path") is { } path) Steps.Api(method, path, e.Status);
            throw;
        }
    }
    public async Task<T> Call<T>(string name, JsonNode? body = null) {
        var data = await Data(name, body).ConfigureAwait(false);
        try { return Json.Read<T>(data); } catch (System.Text.Json.JsonException e) { Log($"error {name}: ответ не разобран: {e.Message}"); throw new CoreError(500, "bad_answer", e.Message); }
    }
    /// <summary>Команда, ответ которой не нужен; ошибка попадёт в журнал</summary>
    public async void Send(string name, JsonNode? body = null) { try { await Data(name, body).ConfigureAwait(false); } catch (Exception e) { Log($"error {name}: {e.Message}"); } }

    // API сервера

    public Task<T> Api<T>(string method, string path, JsonNode? body = null) => Call<T>("api", new JsonObject { ["method"] = method, ["path"] = path, ["body"] = body });
    public Task<T> Get<T>(string path) => Api<T>("GET", path);
    /// <summary>Не вышло — null</summary>
    public async Task<T?> Maybe<T>(string path) where T : class { try { return await Get<T>(path).ConfigureAwait(false); } catch (CoreError) { return null; } }
    /// <summary>Запрос без полезного ответа</summary>
    public async Task Run(string method, string path, JsonNode? body = null) => await Data("api", new JsonObject { ["method"] = method, ["path"] = path, ["body"] = body }).ConfigureAwait(false);
    /// <summary>Все страницы списка подряд</summary>
    public async Task<List<T>> Pages<P, T>(string path, Func<P, (IEnumerable<T> items, string? next)> take) {
        var all = new List<T>();
        string? cursor = null;
        do {
            var (items, next) = take(await Get<P>($"{path}?limit=200{(cursor == null ? "" : $"&cursor={Q(cursor)}")}").ConfigureAwait(false));
            all.AddRange(items);
            cursor = next;
        } while (cursor != null);
        return all;
    }
    /// <summary>Значение для адреса запроса</summary>
    public static string Q(string s) => Uri.EscapeDataString(s);
}
