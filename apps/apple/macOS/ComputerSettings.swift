import SwiftUI

/// Службы этого компьютера: их ведёт ядро, здесь — последние снимки (docs/native/desktop.md).
@MainActor @Observable
final class Computer {
    static let shared = Computer()
    var downloader = JSON.null
    var trainer = JSON.null
    var updates = JSON.null
    var discord = JSON.null
    var saver = JSON.null
    var home = JSON.null
    @ObservationIgnored private weak var app: AppModel?

    func start(_ app: AppModel) {
        self.app = app
        app.onHostEvent = { [weak self] name, data in
            #if DEBUG
            if name == "drive" { return AppDelegate.shared.drive(String(decoding: data, as: UTF8.self)) }
            #endif
            self?.event(name, (try? JSONDecoder().decode(JSON.self, from: data)) ?? .null)
        }
        Task { await load() }
    }
    func load() async {
        for (name, path) in [("downloader.state", \Computer.downloader), ("trainer.state", \.trainer), ("updates.state", \.updates), ("discord.state", \.discord), ("screensaver.state", \.saver), ("home.state", \.home)] as [(String, ReferenceWritableKeyPath<Computer, JSON>)] {
            // Службы нет в этой сборке — раздела тоже нет
            self[keyPath: path] = (try? await app?.core.call(name)) ?? .null
        }
    }
    private func event(_ name: String, _ value: JSON) {
        switch name {
        case "downloader.state": downloader = value
        case "trainer.state": trainer = value
        case "updates.state": updates = value
        case "home.state": home = value
        case "updates.restart": AppDelegate.shared.quit(relaunch: value["relaunch"].bool == true)
        default: break
        }
    }
    func call(_ name: String, _ args: JSON = .null, into path: ReferenceWritableKeyPath<Computer, JSON>? = nil, failed: String) {
        Task {
            do {
                let r: JSON = try await app?.core.call(name, args) ?? .null
                if let path, r != .null { self[keyPath: path] = r }
            } catch { app?.show(failed, error: true) }
        }
    }

    var updateReady: Bool { updates["status"].string == "ready" }
    func install() { call("updates.install", failed: "components.shell.AppUpdateRow.failed") }

    /// Загрузчик одной строкой: `components.shell.DownloaderSettings.state.*`.
    var downloaderLine: String {
        let key = "components.shell.DownloaderSettings.state.", s = downloader["summary"], kind = s["kind"].string ?? "disabled"
        switch kind {
        case "working":
            guard let track = s["track"].string else { return t(key + "workingUnknown") }
            if s["finishing"].bool == true { return t(key + "finishing") }
            return s["artist"].string.map { t(key + "working", ["track": track, "artist": $0]) } ?? t(key + "workingTrack", ["track": track])
        case "token-rejected": return t(key + "token")
        default: return t(key + kind)
        }
    }

    /// Домашний агент одной строкой: `components.shell.HomeAgent.*`.
    var homeLine: String {
        let key = "components.shell.HomeAgent.", hub = ["hub": "DalyHub"] // не имя дома: «Дом у озера не отвечает» — не о программе
        switch home["phase"].string {
        case "no-account": return t(key + "noAccount", hub)
        case "connecting": return t(key + "state.connecting")
        case "active": return home["through"].string.map { t(key + "state.through", ["app": $0]) } ?? t(key + "state.active")
        case "standby": return home["primary"].string.map { t(key + "state.standby", ["name": $0, "hub": "DalyHub"]) } ?? t(key + "state.standbyUnknown", hub)
        case "offline": return t(key + "state.offline", hub)
        case "refused":
            let why = ["unlinked": "unlinked", "broken": "unlinked", "replaced": "replaced", "old_agent": "oldAgent", "insecure": "insecure"][home["reason"].string ?? ""] ?? "other"
            return t(key + "state.\(why)", hub)
        default: return t(key + (home["foreign"].bool == true ? "foreign" : "about"), hub)
        }
    }
}

struct ComputerSettings: View {
    @Environment(AppModel.self) private var app
    @State private var computer = Computer.shared
    private let shell = "components.shell."

    var body: some View {
        Form {
            if computer.updates != .null { Section { update } }
            if computer.downloader != .null { Section(t(shell + "DownloaderSettings.titleMac")) { downloader } }
            if computer.home != .null, computer.home["phase"].string != "no-hub" { homeAgent }
            if computer.trainer != .null {
                Section(t(shell + "TrainerSettings.titleMac")) {
                    Toggle(isOn: Binding { computer.trainer["enabled"].bool ?? (computer.trainer["phase"].string != "off") } set: { computer.call("trainer.setEnabled", ["enabled": .bool($0)], into: \.trainer, failed: shell + "TrainerSettings.failed") }) {
                        Hinted(t(shell + "TrainerSettings.switch"), trainerLine ?? t(shell + "TrainerSettings.switchDesc"))
                    }
                }
            }
            if computer.discord["available"].bool == true {
                Section(t("components.settings.Discord.group")) {
                    Toggle(t("components.settings.Discord.title"), isOn: Binding { computer.discord["enabled"].bool == true } set: { computer.call("discord.setEnabled", ["enabled": .bool($0)], into: \.discord, failed: "components.settings.Discord.failed") })
                }
            }
            if computer.saver["available"].bool == true {
                Section(t("components.settings.Screensaver.group")) {
                    row(t("components.settings.Screensaver.title"), t("components.settings.Screensaver.hint"), t(computer.saver["installed"].bool == true ? "components.settings.Screensaver.open" : "components.settings.Screensaver.install")) {
                        computer.call("screensaver.install", into: \.saver, failed: "components.settings.Screensaver.failed")
                    }
                }
            }
        }
        .settingsForm(t("mac.computer")).task { await computer.load() }
    }

    @ViewBuilder private var update: some View {
        let u = computer.updates, key = shell + "AppUpdateRow.", version = u["update"]["version"].string ?? ""
        let state = switch u["status"].string {
        case "checking": t(key + "checking")
        case "downloading": t(key + "downloading", ["version": version]) + (u["totalBytes"].number.map { " · \(Int((u["downloadedBytes"].number ?? 0) / max(1, $0) * 100)) %" } ?? "")
        case "ready": t(key + "ready", ["version": version])
        case "installing": t(key + "installing")
        case "failed": t(key + "failed")
        default: t(key + "upToDate")
        }
        let busy = ["checking", "downloading", "installing"].contains(u["status"].string ?? "")
        row("\(t(key + "version")) \(u["currentVersion"].string ?? "")", computer.updateReady ? "\(state). \(t(key + "onQuit"))" : state, busy ? nil : t(key + (computer.updateReady ? "restart" : "check"))) {
            if computer.updateReady { computer.install() } else { computer.call("updates.check", failed: key + "failed") }
        }
    }

    @ViewBuilder private var downloader: some View {
        let d = computer.downloader, key = shell + "DownloaderSettings.", on = d["enabled"].bool == true
        Toggle(isOn: Binding { on } set: { computer.call("downloader.setEnabled", ["enabled": .bool($0)], into: \.downloader, failed: key + "failed") }) {
            Hinted(t(key + "switchMac"), d["phase"].string == "forbidden" ? t(key + "forbidden") : computer.downloaderLine)
        }
        .disabled(d["phase"].string == "forbidden")
        if on, let p = d["summary"]["percent"].number { ProgressView(value: p, total: 100).tint(Accent.of(app.player.now.wave.settings.mood)).accessibilityLabel(t(key + "progress")) }
        if on, d["canPause"].bool == true || d["phase"].string == "token-rejected" || d["logFile"].string != nil {
            HStack(spacing: 10) {
                if d["canPause"].bool == true { Button(t(key + (d["paused"].bool == true ? "resume" : "pause"))) { computer.call("downloader.setPaused", ["paused": .bool(d["paused"].bool != true)], into: \.downloader, failed: key + "failed") } }
                if d["phase"].string == "token-rejected" { Button(t(key + "recreate")) { computer.call("downloader.recreateToken", into: \.downloader, failed: key + "failed") } }
                Button(t(key + "log")) { computer.call("downloader.openLog", failed: key + "failed") }
            }
            .buttonStyle(.soft)
        }
    }

    /// Один на компьютер и общий с DalyCinema: включили там — включён и здесь.
    @ViewBuilder private var homeAgent: some View {
        let h = computer.home, key = shell + "HomeAgent.", on = h["enabled"].bool == true, account = h["phase"].string != "no-account"
        Section {
            Toggle(isOn: Binding { on } set: { computer.call("home.setEnabled", ["enabled": .bool($0)], into: \.home, failed: key + "failed") }) {
                Hinted(t(key + "switchMac"), computer.homeLine)
            }
            .disabled(!account)
            if on {
                Toggle(t(key + "homeNetwork"), isOn: Binding { h["homeNetwork"].bool == true } set: { computer.call("home.allow", ["homeNetwork": .bool($0)], into: \.home, failed: key + "failed") })
                Toggle(t(key + "thisComputer"), isOn: Binding { h["thisComputer"].bool == true } set: { computer.call("home.allow", ["thisComputer": .bool($0)], into: \.home, failed: key + "failed") })
            }
        } header: { Text(t(key + "title")) } footer: { if on { Text(t(key + "accessNote")).font(.caption2).foregroundStyle(Ink.text3) } }
    }

    private var trainerLine: String? {
        let key = shell + "TrainerSettings.", s = computer.trainer
        switch s["phase"].string {
        case "fetching", "training", "sending": return t(key + "state.training")
        case "on-battery": return t(key + "state.battery")
        case "busy": return t(key + "state.busy")
        case "signed-out": return t(key + "state.signedOut")
        case "idle":
            guard let ms = s["last"]["atMs"].number, let outcome = s["last"]["outcome"].string else { return t(key + "state.waiting") }
            let at = Date(timeIntervalSince1970: ms / 1000), locale = Locale(identifier: Words.shared.code), time = at.formatted(.dateTime.hour().minute().locale(locale))
            let when = Calendar.current.isDateInToday(at) ? t(key + "today", ["time": time]) : t(key + "onDate", ["date": at.formatted(.dateTime.day().month(.wide).locale(locale)), "time": time])
            return t(key + "last.\(outcome)", ["when": when])
        default: return nil
        }
    }

    private func row(_ title: String, _ text: String, _ button: String?, _ act: @escaping () -> Void) -> some View {
        HStack {
            Hinted(title, text)
            Spacer()
            if let button { Button(button, action: act).buttonStyle(.soft) }
        }
    }
}
