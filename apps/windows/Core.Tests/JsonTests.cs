namespace DalyWave.Core.Tests;

public class JsonTests {
    [Fact] public void ErrorKeepsStatus() {
        var e = CoreError.Of("""{"status":503,"code":"unavailable","message":"нет"}"""u8.ToArray());
        Assert.Equal((503, "unavailable", "нет", false), (e.Status, e.Code, e.Message, e.IsNetwork));
    }
    [Fact] public void NumbersOfAnyKind() {
        var n = Json.Node("""{"a":7,"b":7.5,"c":"7","d":null}"""u8);
        Assert.Equal((7L, 7.5, null, null), (n.Long("a"), n.Num("b"), n.Num("c"), n.Num("d")));
        Assert.Equal(3, new JsonObject { ["x"] = 3 }.Num("x"));
        Assert.Equal(3, new JsonObject { ["x"] = 3L }.Num("x"));
    }
}

public class ModelTests {
    /// <summary>Незаданное на сервер не уходит: null в перечислении он не разбирает</summary>
    [Fact] public void SettingsToJson() {
        var body = new JsonObject { ["settings"] = Json.Node(new WaveSettings { Character = WaveCharacter.New }) };
        var text = System.Text.Encoding.UTF8.GetString(Client.Bytes(body));
        Assert.Equal("""{"settings":{"character":"new"}}""", text);
        var back = JsonNode.Parse(text)!["settings"].To<WaveSettings>()!;
        Assert.Equal((WaveCharacter.New, null), (back.Character, back.Activity));
    }
}
