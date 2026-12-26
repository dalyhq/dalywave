using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

namespace DalyWave;

/// <summary>Диспетчер учётных данных Windows. Имена записей — прежнего приложения (keyring): вход подхватывается</summary>
static class Vault {
    private static string Target(string account) => $"{account}.{Places.Id}";
    /// <summary>null — записи нет</summary>
    public static string? Read(string account) {
        if (!CredRead(Target(account), 1, 0, out var p)) return Marshal.GetLastPInvokeError() is var e && e == 1168 ? null : throw new Win32Exception(e);
        try { var c = Marshal.PtrToStructure<Credential>(p); return c.Size == 0 ? "" : Marshal.PtrToStringUni(c.Blob, c.Size / 2); } finally { CredFree(p); }
    }
    public static void Write(string account, string secret) {
        var data = Encoding.Unicode.GetBytes(secret);
        var blob = Marshal.AllocHGlobal(data.Length);
        try {
            Marshal.Copy(data, 0, blob, data.Length);
            var c = new Credential { Type = 1, Target = Target(account), Comment = "", Size = data.Length, Blob = blob, Persist = 3, Alias = "", User = account };
            if (!CredWrite(ref c, 0)) throw new Win32Exception(Marshal.GetLastPInvokeError());
        } finally { Marshal.Copy(new byte[data.Length], 0, blob, data.Length); Marshal.FreeHGlobal(blob); }
    }
    public static void Delete(string account) { if (!CredDelete(Target(account), 1, 0) && Marshal.GetLastPInvokeError() is var e && e != 1168) throw new Win32Exception(e); }

    /// <summary>Приложение удаляют: все наши записи — вход и токен загрузчика</summary>
    public static void Wipe() {
        if (!CredEnumerate($"*.{Places.Id}", 0, out var n, out var all)) return;
        try { for (var i = 0; i < n; i++) if (Marshal.PtrToStructure<Credential>(Marshal.ReadIntPtr(all, i * nint.Size)) is { Type: 1 } c && c.Target.EndsWith($".{Places.Id}")) CredDelete(c.Target, 1, 0); } finally { CredFree(all); }
    }
    /// <summary>Ответ ядру: `{ok}` или `{error}`; null — вопрос не про вход</summary>
    public static JsonNode? Answer(string what, JsonNode? args) {
        var account = $"device-token {args.Str("server")}";
        try {
            switch (what) {
                case "secret.load":
                    // Только сборка для разработки: вход без окна браузера для проверок экранов
                    if (!Places.Shipped && Places.Env("DALYWAVE_DEV_TOKEN") is { } dev) return new JsonObject { ["ok"] = dev };
                    return new JsonObject { ["ok"] = Read(account) };
                case "secret.store": if (Places.Shipped || Places.Env("DALYWAVE_DEV_TOKEN") == null) Write(account, args.Str("token") ?? ""); return new JsonObject { ["ok"] = null };
                case "secret.delete": if (Places.Shipped || Places.Env("DALYWAVE_DEV_TOKEN") == null) Delete(account); return new JsonObject { ["ok"] = null };
                default: return null;
            }
        } catch (Win32Exception e) { return new JsonObject { ["error"] = e.Message }; }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Credential { public int Flags, Type; public string Target; public string? Comment; public long Written; public int Size; public nint Blob; public int Persist, Count; public nint More; public string? Alias; public string? User; }
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CredReadW")] private static extern bool CredRead(string target, int type, int flags, out nint credential);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CredWriteW")] private static extern bool CredWrite(ref Credential credential, int flags);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CredDeleteW")] private static extern bool CredDelete(string target, int type, int flags);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CredEnumerateW")] private static extern bool CredEnumerate(string? filter, int flags, out int count, out nint all);
    [DllImport("advapi32.dll")] private static extern void CredFree(nint p);
}
