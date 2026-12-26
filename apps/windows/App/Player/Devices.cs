using DalyWave.Ui;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;

namespace DalyWave;

/// <summary>«Где играть»: свои устройства, вывод звука этого компьютера, «Слушать вместе» и вечеринка. Открывается над панелью плеера, у своей кнопки</summary>
static class DevicesSheet {
    public static Layer Open(AppModel app) => App.Now.Sheets.Open(s => {
        var p = app.Player;
        p.RefreshOutputs();
        FrameworkElement Line(string icon, Func<string> title, Func<string?> sub, Func<bool> on, Action run) {
            var (sign, name, note) = (Sign(icon, 20), Txt("", 15, Weight.Medium, lines: 1), Txt("", 13, lines: 1));
            return new Press(run, Row(14, sign, Column(1, name, note).Grow(), Sign(Ic.check, 16, Ink.Accent).ShowIf(() => on() && sub() == null)).Mid()) { MinHeight = 46, Padding = Pads(12, 5) }.Bind(b => {
                var (x, u) = (on(), sub());
                (name.Text, note.Text, b.Label) = (title(), u ?? "", $"{title()}{(u == null ? "" : ", " + u)}");
                note.Visibility = u == null ? Visibility.Collapsed : Visibility.Visible;
                sign.Color = name.Foreground = x ? Ink.Accent : Ink.Text1; note.Foreground = x ? Ink.Accent : Ink.Text3;
                AutomationProperties.SetItemStatus(b, x ? "✓" : "");
            });
        }
        FrameworkElement Device(PlayDevice d) {
            Item Choice(PlayChoice c, string key) => new(L(key), () => p.Update(d, new() { ["choice"] = c.Word() })) { On = d.Choice == c };
            return Box(Line(Dock.Device(d.Kind), () => d.Current ? $"{d.Name} · {L("devices.thisDevice")}" : d.Name, () => L(d.Active ? d.Online ? "connect.playingNow" : "connect.activeOffline" : d.Online ? "devices.onlineOne" : "devices.offline"), () => d.Active, () => { p.Select(d); s.Close(); }).Also(x => ((Press)x).Padding = new(12, 5, 48, 5)),
                MoreButton(() => [new(L("devices.mediaPlayer"), () => p.Update(d, new() { ["mediaPlayer"] = !d.MediaPlayer })) { On = d.MediaPlayer }, Item.Line, new(L(d.Current ? "devices.choiceHere" : "devices.choiceThere")) { Head = true },
                    Choice(PlayChoice.Auto, "devices.choiceAuto"), Choice(PlayChoice.Here, d.Current ? "devices.choiceSelf" : "devices.choiceOn"), Choice(PlayChoice.There, "devices.choiceActive")], 34, label: L("devices.settings")).Right().Mid().Margin(right: 6));
        }
        var body = Column(2, Head(L("devices.title"), 17).Margin(12, 4, 0, 8), Each(() => p.Devices.Where(d => !d.Remote), d => d.Id, Device),
            FieldLabel(L("devices.outputs")).Margin(12, 14, 0, 4).ShowIf(() => p.Outputs.Count > 0),
            Live(() => p.Outputs.Count > 0, any => !any ? null : Line(Ic.computer, () => L("devices.system"), () => null, () => false, () => p.SetOutput(null))),
            Each(() => p.Outputs, o => o.Id, o => Line(Icon(o.Kind), () => o.Name, () => null, () => o.Current, () => p.SetOutput(o))),
            FieldLabel(L("friends.listenTogether")).Margin(12, 14, 0, 4),
            Line(Ic.people, () => L("jam.title"), () => app.Jam.Hint, () => app.Jam.Jam != null, () => app.Router.Sheet = new Sheet.Jam()),
            Line(Ic.party, () => L("party.title"), () => L(app.Party.Active ? "party.running" : "party.hint"), () => app.Party.Active, () => { app.Router.Sheet = null; app.Router.Party = true; }));
        var plate = Plate(Scroll(body.Margin(8, 10, 8, 10)), Ink.Pop, 8, line: Ink.Line).Max(height: 520).Size(width: 340).Right().Bottom().Margin(right: 16, bottom: Quiet(() => app.Router.Player) ? 64 : Metrics.Dock + 10);
        AutomationProperties.SetName(plate, L("devices.title")); AutomationProperties.SetIsDialog(plate, true);
        plate.PointerPressed += (_, e) => e.Handled = true;
        return plate;
    }, dim: false);
    public static string Icon(string? kind) => kind switch { "headphones" => Ic.headphones, "bluetooth" => Ic.bluetooth, "hdmi" => Ic.tv, _ => Ic.speaker };
}
