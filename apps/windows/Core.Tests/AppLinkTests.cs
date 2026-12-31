namespace DalyWave.Core.Tests;

public class AppLinkTests {
    private const string id = "019b0000-0000-7000-8000-000000000001";

    [Fact] public void Paths() {
        Assert.Equal($"/album/{id}", AppLink.Of($"dalywave://album/{id}?server=https%3A%2F%2Fwave.example")!.Path);
        Assert.Equal("/rewind?year=2026", AppLink.Of("dalywave://rewind?year=2026&server=https://wave.example")!.Path);
        Assert.Equal("/notifications", AppLink.Of("dalywave://notifications")!.Path);
        Assert.Null(AppLink.Of($"https://album/{id}"));
    }
    [Fact] public void Play() {
        Assert.Equal(new AppLink.Listen("album", id, "t"), AppLink.Of($"dalywave://play?type=album&id={id}&track=t")!.Play);
        Assert.Equal(new AppLink.Listen("liked"), AppLink.Of("dalywave://play?type=liked")!.Play);
        Assert.Equal(new AppLink.Listen(), AppLink.Of("dalywave://play?server=https://wave.example")!.Play);
        foreach (var s in new[] { "play?type=album", "play?type=album&id=..%2Fme", "play?type=radio&id=a", $"album/{id}" }) Assert.Null(AppLink.Of("dalywave://" + s)!.Play);
    }
    [Fact] public void Wave() {
        Assert.Null(AppLink.Of("dalywave://wave?server=https://wave.example")!.Wave);
        Assert.Equal(new WaveSettings { Mood = WaveMood.Calm, Activity = WaveActivity.Any, Character = WaveCharacter.Mix, Language = WaveLanguage.Any }, AppLink.Of("dalywave://wave?mood=calm&activity=unknown")!.Wave);
    }
    [Fact] public void Server() {
        bool Elsewhere(string q) => AppLink.Of("dalywave://wave" + q)!.Elsewhere("https://wave.example");
        foreach (var s in new[] { "", "?server=https%3A%2F%2Fwave.example", "?server=https://WAVE.example/", "?server=http%3A%2F%2Fwave.example:80" }) Assert.False(Elsewhere(s), s);
        foreach (var s in new[] { "?server=https%3A%2F%2Fother.example", "?server=https%3A%2F%2Fwave.example%3A8400", "?server=", "?server=wave.example" }) Assert.True(Elsewhere(s), s);
        Assert.Equal($"/api/albums/{id}", AppLink.Of($"dalywave://play?type=album&id={id}")!.Probe);
        Assert.Equal($"/api/tracks/{id}", AppLink.Of($"dalywave://track/{id}")!.Probe);
        Assert.Null(AppLink.Of("dalywave://wave")!.Probe);
    }
}
