using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Web.Script.Serialization;

namespace DalyWave.Setup;

/// <summary>Слова установщика — раздел `win.setup` общего словаря, на языке Windows</summary>
static class Words {
    private static readonly object? all = Load(CultureInfo.CurrentUICulture.TwoLetterISOLanguageName) ?? Load("en");
    private static object? Load(string code) {
        using var s = Assembly.GetExecutingAssembly().GetManifestResourceStream($"words/{code}.json");
        if (s == null) return null;
        using var r = new StreamReader(s);
        return new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(r.ReadToEnd());
    }
    public static string L(string key) {
        var at = all;
        foreach (var k in key.Split('.')) at = at is Dictionary<string, object> d && d.TryGetValue(k, out var v) ? v : null;
        return at as string ?? key;
    }
}
