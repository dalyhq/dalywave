import SwiftUI

/// «Где играть»: свои устройства и вывод звука этого.
struct DevicesSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.routePicker) private var picker
    @Environment(\.outputName) private var output

    var body: some View {
        let devices = app.player.devices.filter { !$0.remote }
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                Text(t("devices.title")).font(.section).foregroundStyle(Ink.text1).padding(.bottom, 8)
                ForEach(devices) { row($0) }
                if !app.player.outputs.isEmpty {
                    Text(t("devices.outputs")).font(.onest(13, .medium)).foregroundStyle(Ink.text3).padding(.top, 14)
                    Button { app.player.output(nil) } label: { line("macbook", t("devices.system"), nil, on: false) }.buttonStyle(.quiet)
                    ForEach(app.player.outputs) { o in
                        Button { app.player.output(o) } label: { line(o.symbol, o.name, nil, on: o.current) }.buttonStyle(.quiet).accessibilityAddTraits(o.current ? .isSelected : [])
                    }
                }
                if let picker {
                    picker.overlay(alignment: .leading) {
                        line("airplayaudio", t("devices.routes"), output ?? t("devices.routesHint"), on: false).allowsHitTesting(false)
                    }
                    .frame(minHeight: 60).padding(.top, 6)
                }
                Text(t("friends.listenTogether")).font(.onest(13, .medium)).foregroundStyle(Ink.text3).padding(.top, 14)
                Button { app.router.sheet = .jam } label: { line("person.2.wave.2", t("jam.title"), app.jam.hint, on: app.jam.jam != nil) }.buttonStyle(.quiet)
                Button { app.router.openParty() } label: { line("tv", t("party.title"), t(app.party.active ? "party.running" : "party.hint"), on: app.party.active) }.buttonStyle(.quiet)
            }
            .padding(20)
        }
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }

    private func row(_ d: PlayDevice) -> some View {
        HStack(spacing: 0) {
            Button { app.player.select(d); app.router.sheet = nil } label: {
                line(DeviceIcon.of(d.kind), d.current ? "\(d.name) · \(t("devices.thisDevice"))" : d.name,
                     d.active ? t(d.online ? "connect.playingNow" : "connect.activeOffline") : t(d.online ? "devices.onlineOne" : "devices.offline"), on: d.active)
            }
            .buttonStyle(.quiet).accessibilityAddTraits(d.active ? .isSelected : [])
            Group {
                Menu {
                    Toggle(isOn: Binding { d.mediaPlayer } set: { app.player.update(d, ["mediaPlayer": .bool($0)]) }) { Text(t("devices.mediaPlayer")); Text(t("devices.mediaPlayerHint")) }
                    Picker(t(d.current ? "devices.choiceHere" : "devices.choiceThere"), selection: Binding { d.choice } set: { app.player.update(d, ["choice": .string($0.rawValue)]) }) {
                        Text(t("devices.choiceAuto")).tag(PlayChoice.auto)
                        Text(t(d.current ? "devices.choiceSelf" : "devices.choiceOn")).tag(PlayChoice.here)
                        Text(t("devices.choiceActive")).tag(PlayChoice.there)
                    }
                    .pickerStyle(.inline)
                } label: { Image(systemName: "ellipsis").foregroundStyle(Ink.text3).frame(width: 44, height: 44) }.menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden).accessibilityLabel(t("devices.settings"))
            }
        }
    }

    private func line(_ symbol: String, _ title: String, _ subtitle: String?, on: Bool) -> some View {
        let tint = on ? Accent.of(app.player.now.wave.settings.mood) : Ink.text1
        return HStack(spacing: 14) {
            Image(systemName: symbol).font(.system(size: 20)).frame(width: 34)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.onest(16, .medium))
                if let subtitle { Text(subtitle).font(.caption2).foregroundStyle(on ? tint : Ink.text3) }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            if on, subtitle == nil { Image(systemName: "checkmark").font(.system(size: 14, weight: .semibold)) }
        }
        .foregroundStyle(tint).frame(minHeight: subtitle == nil ? 44 : 60).contentShape(.rect)
    }
}
extension AudioOutput {
    var symbol: String {
        switch kind {
        case "headphones": "headphones"
        case "bluetooth": "headphones"
        case "airplay": "airplayaudio"
        case "hdmi": "display"
        case "usb": "hifispeaker"
        case "builtin": "speaker.wave.2"
        default: "speaker.wave.2"
        }
    }
}
extension EnvironmentValues {
    /// Системное окно AirPlay: своё у iPhone и у Mac.
    @Entry var routePicker: AnyView? = nil
    /// Что ещё умеет это устройство: пункты меню плеера и строки настроек «Волна».
    @Entry var playerExtras: AnyView? = nil
    @Entry var waveExtras: AnyView? = nil
}
