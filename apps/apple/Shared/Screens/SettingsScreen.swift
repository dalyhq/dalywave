import SwiftUI

/// Настройки: короткий список, подробности — на своих страницах.
enum SettingsPage: Hashable { case signIn, privacy, playback, equalizer, quality, downloads, wave, appearance, notifications, library, about, computer }

struct SettingsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var open
    @State private var asking = false
    var body: some View {
        Form {
            Section {
                HStack(spacing: 14) {
                    Avatar(name: app.user?.name ?? "", url: app.user?.avatarUrl, size: 56)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(app.user?.name ?? "").font(.onest(19, .semibold)).foregroundStyle(Ink.text1)
                        if let line = app.isDemo ? t("pages.settings.demo") : app.user?.email { Text(line).font(.caption2).foregroundStyle(Ink.text3) }
                    }
                }
                .padding(.vertical, 4)
            } footer: { if app.isDemo { Text(t("pages.settings.demoNote")) } }
            Section {
                link("pages.history.title", "clock", .history)
                link("pages.taste.title", "circle.hexagongrid", .taste)
                NavigationLink(value: Route.notifications) { row("notify.title", "bell").badge(app.unread) }
                RewindYearsRow()
            }
            Section {
                page("pages.settings.playback", "play.circle", .playback)
                page("pages.settings.quality", "waveform", .quality)
                page("components.settings.Downloads.title", "arrow.down.circle", .downloads)
                page("pages.settings.wave", "water.waves", .wave)
                page("pages.settings.appearance", "circle.lefthalf.filled", .appearance)
                if !app.isDemo { page("notify.kinds", "bell.badge", .notifications) }
            }
            #if os(macOS)
            Section { page("mac.computer", "laptopcomputer", .computer) }
            #endif
            Section {
                page("pages.settings.library", "square.stack", .library)
                page("pages.friends.index.privacy", "hand.raised", .privacy)
                if !app.isDemo { page("components.settings.SignIn.title", "key", .signIn) }
                page("pages.settings.about", "info.circle", .about)
            }
            if app.isAdmin { Section { Button { Task { if let url = await app.site("/admin") { open(url) } } } label: { row("nav.admin", "slider.horizontal.3", end: "arrow.up.right").contentShape(.rect) }.buttonStyle(.quiet) } }
            Section { Button(t("pages.settings.logout"), role: .destructive) { asking = true }.foregroundStyle(Ink.danger) }
        }
        .settingsForm(t("pages.settings.title"))
        .confirmationDialog(t("pages.settings.logout"), isPresented: $asking) { Button(t("pages.settings.logout"), role: .destructive) { Task { await app.signOut() } } }
    }
    private func page(_ key: String, _ symbol: String, _ p: SettingsPage) -> some View { link(key, symbol, .settingsPage(p)) }
    private func link(_ key: String, _ symbol: String, _ r: Route) -> some View { NavigationLink(value: r) { row(key, symbol) } }
    private func row(_ key: String, _ symbol: String, end: String? = nil) -> some View {
        HStack(spacing: 14) {
            Image(systemName: symbol).font(.system(size: 18)).foregroundStyle(Ink.text2).frame(width: 26)
            Text(t(key))
            if let end { Spacer(); Image(systemName: end).font(.system(size: 13, weight: .semibold)).foregroundStyle(Ink.text3) }
        }
    }
}

extension View {
    /// Системная форма в цветах приложения.
    func settingsForm(_ title: String) -> some View {
        formStyle(.grouped).scrollContentBackground(.hidden).scrollIndicators(.never).contentMargins(.top, 8, for: .scrollContent).font(.onest(16)).foregroundStyle(Ink.text1).screenBar(title)
    }
}

struct SettingsPageScreen: View {
    var page: SettingsPage
    var body: some View {
        switch page {
        case .signIn: SignInSettings()
        case .privacy: PrivacySettings()
        case .playback: PlaybackSettings()
        case .equalizer: EqualizerSettings()
        case .quality: QualitySettings()
        case .downloads: DownloadSettings()
        case .wave: WaveSettingsPage()
        case .appearance: AppearanceSettings()
        case .notifications: NotificationSettingsPage()
        case .library: LibrarySettings()
        case .about: AboutSettings()
        case .computer:
            #if os(macOS)
            ComputerSettings()
            #endif
        }
    }
}

/// Подпись под строкой — только там, где без неё непонятно.
struct Hinted: View {
    var title: String
    var hint: String?
    init(_ title: String, _ hint: String? = nil) { (self.title, self.hint) = (title, hint) }
    var body: some View {
        VStack(alignment: .leading, spacing: 2) { Text(title); if let hint { Text(hint).font(.caption2).foregroundStyle(Ink.text3) } }
    }
}

// MARK: воспроизведение

private struct PlaybackSettings: View {
    @Environment(AppModel.self) private var app
    @State private var bold = 0.5
    var body: some View {
        let prefs = Prefs.shared, player = app.player
        Form {
            Section {
                NavigationLink(value: Route.settingsPage(.equalizer)) { LabeledContent(t("sound.eq")) { Text(t("sound.preset.\(app.eq.preset)")) } }
                Toggle(t("pages.settings.normalize"), isOn: Binding { player.now.normalize } set: { player.normalize($0) })
                Picker(t("pages.settings.scrubber"), selection: Binding { prefs.scrubber } set: { prefs.scrubber = $0 }) {
                    ForEach(Prefs.ScrubberKind.allCases, id: \.self) { Text(t("components.music.ScrubberStylePicker.\($0.rawValue)")).tag($0) }
                }
                Toggle(isOn: Binding { app.account?.hideExplicit == true } set: { app.setAccount(["hideExplicit": .bool($0)]) }) { Hinted(t("pages.settings.explicit"), t("pages.settings.explicitDesc")) }
            }
            Section(t("transition.title")) {
                ForEach(["gapless", "smooth", "smart", "dj"], id: \.self) { mode in
                    Button { player.transition(mode) } label: {
                        HStack { Hinted(t("transition.\(mode)"), t("transition.\(mode)Desc")); Spacer(); if player.now.transition == mode { Image(systemName: "checkmark").fontWeight(.semibold) } }.contentShape(.rect)
                    }
                    .buttonStyle(.quiet).accessibilityAddTraits(player.now.transition == mode ? .isSelected : [])
                }
                if player.now.transition == "dj" || player.now.transition == "smart" {
                    VStack(alignment: .leading, spacing: 8) {
                        LabeledContent(t("transition.expressiveness")) { Text(t(bold < 0.34 ? "transition.subtle" : bold < 0.67 ? "transition.set" : "transition.bold")) }
                        Slider(value: $bold) { if !$0 { player.expressiveness(bold) } }.accessibilityLabel(t("transition.expressiveness"))
                    }
                }
            }
            Section(t("components.settings.Handoff.group")) {
                Picker(selection: Binding { app.account?.handoff ?? .suggest } set: { app.setAccount(["handoff": .string($0.rawValue)]) }) {
                    Text(t("sound.preset.off")).tag(HandoffMode.off)
                    Text(t("components.settings.Handoff.ask")).tag(HandoffMode.suggest)
                    Text(t("devices.choiceAuto")).tag(HandoffMode.auto)
                } label: { Hinted(t("components.settings.Handoff.title"), t("components.settings.Handoff.desc")) }
            }
        }
        .settingsForm(t("pages.settings.playback")).onAppear { bold = player.now.expressiveness }
    }
}

private struct EqualizerSettings: View {
    @Environment(AppModel.self) private var app
    private static let bands = ["31", "62", "125", "250", "500", "1", "2", "4", "8", "16"]
    var body: some View {
        let eq = app.eq
        let gains = eq.shown
        Form {
            Section {
                HStack(spacing: 0) {
                    ForEach(Array(Self.bands.enumerated()), id: \.offset) { i, name in
                        VStack(spacing: 8) {
                            BandSlider(value: Binding { gains[i] } set: { v in
                                var g = gains
                                g[i] = v
                                app.setEq(EqState(preset: "custom", gains: g))
                            })
                            .accessibilityLabel(i < 5 ? "\(name) \(t("sound.hz"))" : t("sound.khz", ["n": name]))
                            Text(i < 5 ? name : t("sound.khz", ["n": name])).font(.onest(11)).foregroundStyle(Ink.text3)
                        }
                        .frame(maxWidth: .infinity)
                    }
                }
                .frame(height: 210).padding(.vertical, 8)
            }
            Section {
                ForEach(EqState.presets.map(\.0) + (eq.preset == "custom" ? ["custom"] : []), id: \.self) { p in
                    Button { app.setEq(EqState(preset: p, gains: p == "custom" ? gains : [])) } label: {
                        HStack { Text(t("sound.preset.\(p)")); Spacer(); if eq.preset == p { Image(systemName: "checkmark").fontWeight(.semibold) } }.contentShape(.rect)
                    }
                    .buttonStyle(.quiet).accessibilityAddTraits(eq.preset == p ? .isSelected : [])
                }
            }
        }
        .settingsForm(t("sound.eq"))
    }
}

/// Вертикальный ползунок полосы: ±12 дБ.
private struct BandSlider: View {
    @Binding var value: Double
    var body: some View {
        GeometryReader { g in
            let mid = g.size.height / 2, y = mid - value / 12 * (mid - 8)
            ZStack(alignment: .top) {
                Capsule().fill(Ink.fill2).frame(width: 4)
                Capsule().fill(Ink.text1).frame(width: 4, height: abs(y - mid)).offset(y: min(y, mid))
                Circle().fill(Ink.text1).frame(width: 16, height: 16).offset(y: y - 8)
            }
            .frame(maxWidth: .infinity).contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0).onChanged { d in
                let v = Double((mid - d.location.y) / (mid - 8)) * 12
                value = abs(v) < 0.7 ? 0 : (min(12, max(-12, v)) * 2).rounded() / 2
            })
        }
        .accessibilityElement().accessibilityValue("\(value.formatted()) \(t("sound.db"))")
        .accessibilityAdjustableAction { value = min(12, max(-12, value + ($0 == .increment ? 1 : -1))) }
    }
}

struct EqState: Codable, Hashable, Sendable {
    var preset = "off"
    var gains: [Double] = []
    /// Те же усиления, что в ядре (crates/client/audio/src/eq.rs).
    static let presets: [(String, [Double])] = [
        ("off", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ("bass-boost", [6, 5.5, 4.5, 2.5, 0.5, 0, 0, 0, 0, 0]),
        ("bass-cut", [-6, -5.5, -4.5, -2.5, -0.5, 0, 0, 0, 0, 0]),
        ("vocal", [-2, -2, -1.5, 0, 2, 3.5, 3.5, 2, 0, -1]),
        ("acoustic", [3, 3, 2.5, 1, 1, 0.5, 1.5, 2.5, 2.5, 2]),
        ("electronic", [4.5, 4, 1.5, 0, -1.5, 1, 0.5, 1.5, 4, 4.5]),
        ("loudness", [5, 4, 2, 0, -1, -1, 0, 1, 3, 4]),
    ]
    var shown: [Double] { preset == "custom" && gains.count == 10 ? gains : Self.presets.first { $0.0 == preset }?.1 ?? Array(repeating: 0, count: 10) }
}

// MARK: качество и загрузки

private struct QualitySettings: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let a = app.account
        Form {
            Picker(t("pages.settings.qualityWifi"), selection: Binding { a?.qualityWifi ?? .high } set: { app.setAccount(["qualityWifi": .string($0.rawValue)]) }) {
                Text(t("pages.settings.q.high")).tag(WifiQuality.high); Text(t("pages.settings.q.normal")).tag(WifiQuality.normal)
            }
            Picker(t("pages.settings.qualityCellular"), selection: Binding { a?.qualityCellular ?? .normal } set: { app.setAccount(["qualityCellular": .string($0.rawValue)]) }) {
                Text(t("pages.settings.q.normal")).tag(CellularQuality.normal); Text(t("pages.settings.q.saver")).tag(CellularQuality.saver)
            }
            Picker(t("pages.settings.qualityDownload"), selection: Binding { a?.qualityDownload ?? .high } set: { app.setAccount(["qualityDownload": .string($0.rawValue)]) }) {
                Text(t("pages.settings.q.high")).tag(DownloadQuality.high); Text(t("pages.settings.q.normal")).tag(DownloadQuality.normal)
            }
        }
        .settingsForm(t("pages.settings.quality"))
    }
}

struct DownloadSettings: View {
    @Environment(AppModel.self) private var app
    @State private var limit = 0.0
    @State private var asking = false
    private static let gb = 1_073_741_824.0
    /// 1–64 ГБ; ползунок идёт по ступеням — мелкие значения важнее крупных.
    private static let steps: [Double] = [1, 2, 4, 8, 12, 16, 20, 24, 32, 48, 64]
    var body: some View {
        let key = "components.settings.Downloads."
        let o = app.library.offline, u = o.usage
        Form {
            Section {
                VStack(alignment: .leading, spacing: 12) {
                    Text(t(key + "used", ["used": Format.bytes(u.totalBytes), "limit": Format.bytes(o.settings.limitBytes)])).font(.onest(17, .semibold))
                    GeometryReader { g in
                        let k = g.size.width / Double(max(o.settings.limitBytes, u.totalBytes, 1))
                        HStack(spacing: 2) {
                            Rectangle().fill(Ink.text1).frame(width: Double(u.pinnedBytes) * k)
                            Rectangle().fill(Ink.text2).frame(width: Double(u.reserveBytes) * k)
                            Rectangle().fill(Ink.text3).frame(width: Double(u.cacheBytes) * k)
                            Spacer(minLength: 0)
                        }
                    }
                    .frame(height: 8).background(Ink.fill2).clipShape(.capsule).accessibilityHidden(true)
                    Text(state(o)).font(.caption2).foregroundStyle(Ink.text3)
                }
                .padding(.vertical, 6)
                VStack(alignment: .leading, spacing: 6) {
                    LabeledContent(t(key + "limit")) { Text(Format.bytes(Int(Self.steps[Int(limit)] * Self.gb))) }
                    Slider(value: $limit, in: 0...Double(Self.steps.count - 1), step: 1) { if !$0 { app.library.setOffline(["limitBytes": .number(Self.steps[Int(limit)] * Self.gb)]) } }.accessibilityLabel(t(key + "limit"))
                }
            }
            Section {
                #if os(iOS)
                Toggle(isOn: bind(\.wifiOnly, "wifiOnly")) { Hinted(t(key + "wifi"), t(key + "wifiDesc")) }
                #endif
                Toggle(isOn: bind(\.reserveEnabled, "reserveEnabled")) { Hinted(t(key + "reserve"), t(key + "reserveDesc")) }
                if o.settings.reserveEnabled { NavigationLink(value: Route.reserve) { Text(t(key + "reserveCount", ["ready": "\(o.reserve.ready)", "total": "\(o.reserve.tracks)"])) } }
                Toggle(isOn: bind(\.forceOffline, "forceOffline")) { Hinted(t(key + "forceOffline"), t(key + "forceOfflineDesc")) }
            }
            if u.files > 0 { Section { Button(t(key + "remove"), role: .destructive) { asking = true }.foregroundStyle(Ink.danger) } }
        }
        .settingsForm(t(key + "title"))
        .onAppear { limit = Double(Self.steps.firstIndex { $0 * Self.gb >= Double(o.settings.limitBytes) - 1 } ?? Self.steps.count - 1) }
        .confirmationDialog(t(key + "remove"), isPresented: $asking) { Button(t(key + "remove"), role: .destructive) { Task { do { _ = try await app.core.data("offline.clear"); app.show("offline.cleared", icon: "check") } catch { app.show("offline.failed", error: true) } } } }
    }
    private func bind(_ path: KeyPath<OfflineStatus.Settings, Bool>, _ name: String) -> Binding<Bool> {
        Binding { app.library.offline.settings[keyPath: path] } set: { app.library.setOffline([name: .bool($0)]) }
    }
    private func state(_ o: OfflineStatus) -> String {
        let key = "components.settings.Downloads.state.", d = o.downloads, left = d.active + d.queued
        if o.settings.forceOffline { return t(key + "forced") }
        if left > 0, !o.online { return t(key + "offline") }
        if d.waitingForWifi { return t(key + "wifi") }
        if left > 0 { return t(key + "downloading", ["n": Format.count(left, "track")]) }
        if d.overLimit > 0 { return t(key + "overLimit", ["n": Format.count(d.overLimit, "track")]) }
        if d.failed > 0 { return t(key + "failed", ["n": Format.count(d.failed, "track")]) }
        return t(key + "done")
    }
}

/// Что лежит в умном запасе.
struct ReserveScreen: View {
    @Environment(AppModel.self) private var app
    @State private var tracks: [Track]?
    var body: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                if let tracks {
                    if tracks.isEmpty { EmptyState(symbol: "tray", title: t("pages.downloads.reserve.empty"), text: t("pages.downloads.reserve.emptyText")) { EmptyView() } }
                    TrackLines(tracks: tracks, source: PlayFrom(id: "reserve", title: t("pages.downloads.reserve.title")))
                } else { Spinner().padding(40) }
            }
        }
        .screenBar(t("pages.downloads.reserve.title"))
        .task {
            struct Item: Codable, Sendable { var trackId: String }
            let ids: [Item] = (try? await app.core.call("offline.reserve")) ?? []
            var all: [Track] = []
            for i in stride(from: 0, to: ids.count, by: 500) {
                let part = ids[i..<min(ids.count, i + 500)].map { JSON.string($0.trackId) }
                if let l: TrackList = try? await app.core.api("POST", "/api/tracks/lookup", ["ids": .array(part)]) { all += l.items }
            }
            tracks = all
        }
    }
}

// MARK: волна, вид, медиатека

private struct WaveSettingsPage: View {
    @Environment(AppModel.self) private var app
    @Environment(\.waveExtras) private var extras
    var body: some View {
        Form {
            Section {
                NavigationLink(value: Route.taste) { Hinted(t("pages.settings.taste"), t("pages.settings.tasteDesc")) }
                Button { app.router.sheet = .waveSettings } label: { LabeledContent(t("pages.settings.waveRow")) { Text(WaveWords.line(app.player.now.wave.settings)) }.contentShape(.rect) }.buttonStyle(.quiet)
            }
            if let extras { Section { extras } }
            Section { Button(t("pages.settings.waveResetBtn")) { app.player.setWave(WaveSettings()); app.show("pages.settings.waveReset", icon: "check") } }
        }
        .settingsForm(t("pages.settings.wave"))
    }
}

private struct AppearanceSettings: View {
    var body: some View {
        @Bindable var prefs = Prefs.shared
        Form {
            Section {
                Picker(t("pages.settings.theme"), selection: $prefs.theme) {
                    Text(t("pages.settings.themeDark")).tag(Prefs.Theme.dark); Text(t("pages.settings.themeLight")).tag(Prefs.Theme.light); Text(t("pages.settings.themeSystem")).tag(Prefs.Theme.system)
                }
                Picker(t("pages.settings.language"), selection: Binding { Words.shared.choice } set: { Words.shared.choice = $0 }) {
                    Text(t("pages.settings.themeSystem")).tag(String?.none)
                    ForEach(Words.available, id: \.code) { Text($0.name).tag(Optional($0.code)) }
                }
            }
            Section {
                Toggle(isOn: $prefs.motion) { Hinted(t("pages.settings.motion"), t("pages.settings.motionDesc")) }
                if prefs.motion {
                    Picker(t("pages.settings.clipStyle"), selection: $prefs.clip) { ForEach(Prefs.ClipStyle.allCases, id: \.self) { Text(t("components.music.ClipStylePicker.\($0.rawValue)")).tag($0) } }
                    Toggle(t("pages.settings.motionWifi"), isOn: $prefs.motionWifi)
                }
            }
        }
        .settingsForm(t("pages.settings.appearance"))
    }
}

private struct LibrarySettings: View {
    @Environment(AppModel.self) private var app
    @State private var history = false
    var body: some View {
        let key = "components.settings.Export."
        Form {
            Section { NavigationLink(value: Route.imports) { Hinted(t("pages.settings.import"), t("pages.settings.importDesc")) } }
            Section(t(key + "title")) {
                Button { save("zip") } label: { Hinted(t(key + "zip"), t(key + "zipDesc")).contentShape(.rect) }.buttonStyle(.quiet)
                Button { save("json") } label: { Hinted(t(key + "json"), t(key + "jsonDesc")).contentShape(.rect) }.buttonStyle(.quiet)
                Toggle(t(key + "history"), isOn: $history)
            }
        }
        .settingsForm(t("pages.settings.library"))
    }
    private func save(_ format: String) {
        let file = URL.temporaryDirectory.appending(path: "DalyWave.\(format)")
        Task {
            do {
                _ = try await app.core.data("download", ["path": .string("/api/export/library?format=\(format)&history=\(history)"), "to": .string(file.path(percentEncoded: false))])
                app.router.sheet = .share(file)
            } catch { app.show((error as? CoreError)?.status == 429 ? "export.busy" : "export.failed", error: true) }
        }
    }
}

// MARK: я

private struct PrivacySettings: View {
    @Environment(AppModel.self) private var app
    private var privacy: Privacy? { app.privacy }
    var body: some View {
        Form {
            if let p = privacy {
                Section { Toggle(isOn: Binding { p.shareListening } set: { set(["shareListening": .bool($0)]) }) { Hinted(t("friends.share"), privacy?.shareListening == true ? nil : t("components.settings.Friends.shareOff")) } }
                Section {
                    if p.privateSession {
                        LabeledContent(t("friends.private")) { if let d = p.privateUntil.flatMap(Format.date) { Text(t("friends.privateUntil", ["time": d.formatted(date: .omitted, time: .shortened)])) } }
                        Button(t("friends.privateStop")) { set(["privateSession": "off"]) }
                    } else {
                        Menu { Button(t("friends.private6h")) { set(["privateSession": "hours6"]) }; Button(t("friends.privateUntilOff")) { set(["privateSession": "until_off"]) } } label: { Hinted(t("friends.private"), t("friends.privateHint")).frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect) }
                    }
                }
            }
        }
        .settingsForm(t("pages.friends.index.privacy")).task { app.privacy = (try? await app.core.get("/api/friends/privacy")) ?? app.privacy }
    }
    private func set(_ patch: JSON) {
        Task { do { app.privacy = try await app.core.api("PATCH", "/api/friends/privacy", patch) } catch { app.show("settingsSync.failed", error: true) } }
    }
}

private struct SignInSettings: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openSignIn) private var signIn
    @State private var account: Account?
    @State private var username = ""
    @State private var current = ""
    @State private var password = ""
    @State private var failure: String?
    @State private var busy = false
    var body: some View {
        let key = "components.settings.SignIn."
        Form {
            if let a = account {
                if !a.identities.isEmpty || !a.linkable.isEmpty {
                    Section {
                        ForEach(a.identities) { i in
                            HStack { Hinted(i.title, i.email); Spacer(); Button(t(key + "unlink")) { unlink(i) }.buttonStyle(.soft) }
                        }
                        ForEach(a.linkable) { p in
                            HStack { Text(p.title); Spacer(); Button(t(key + "link")) { Task { await app.connect(provider: p.id, purpose: "link") { try await signIn.run($0) }; await load() } }.buttonStyle(.soft) }
                        }
                    }
                }
                if a.local {
                    Section(t(key + (a.hasPassword ? "changeTitle" : "setTitle"))) {
                        if let name = a.username { LabeledContent(t(key + "username"), value: name) }
                        else { TextField(t(key + "username"), text: $username).autocorrectionDisabled().plainWords() }
                        if a.hasPassword { SecureField(t(key + "current"), text: $current).textContentType(.password) }
                        SecureField(t(key + "new"), text: $password).textContentType(.newPassword)
                        if let failure { Text(t(key + failure)).font(.caption2).foregroundStyle(Ink.danger) }
                        Button(t(key + "save")) { save(a) }.disabled(busy || password.isEmpty || a.hasPassword && current.isEmpty || a.username == nil && username.isEmpty)
                    }
                }
                Section { DeleteAccount() }
            }
        }
        .settingsForm(t(key + "title")).task { await load() }
    }
    private func load() async { account = (try? await app.core.get("/api/auth/account")) ?? account }
    private func unlink(_ i: LinkedIdentity) {
        Task {
            do { try await app.core.run("DELETE", "/api/auth/account/identities/\(i.id)"); await load() }
            catch { app.show("components.settings.SignIn." + ((error as? CoreError)?.code == "last_sign_in_method" ? "lastMethod" : "failed"), error: true) }
        }
    }
    private func save(_ a: Account) {
        (busy, failure) = (true, nil)
        Task {
            do {
                try await app.core.run("POST", "/api/auth/account/password", ["current": a.hasPassword ? .string(current) : .null, "password": .string(password), "username": a.username == nil ? .string(username) : .null])
                (current, password) = ("", "")
                app.show("components.settings.SignIn.saved", icon: "check")
                await load()
            } catch {
                let e = error as? CoreError
                failure = e?.status == 401 ? "wrong" : e?.code == "weak_password" ? "weak" : e?.code == "bad_username" ? "badUsername" : e?.code == "username_taken" ? "taken" : e?.status == 429 ? "rateLimited" : "failed"
            }
            busy = false
        }
    }
}

private struct DeleteAccount: View {
    @Environment(AppModel.self) private var app
    @State private var asking = false
    var body: some View {
        Button(t("pages.settings.deleteAccount"), role: .destructive) { asking = true }.foregroundStyle(Ink.danger)
            .alert(t("pages.settings.deleteTitle"), isPresented: $asking) {
                Button(t("pages.settings.deleteConfirm"), role: .destructive) {
                    Task {
                        do { try await app.core.run("DELETE", "/api/auth/me"); await app.signOut() }
                        catch { app.show("pages.settings." + ((error as? CoreError)?.code == "last_admin" ? "deleteLastAdmin" : "deleteFailed"), error: true) }
                    }
                }
                Button(t("common.cancel"), role: .cancel) {}
            } message: { Text(t("pages.settings.deleteText")) }
    }
}

private struct AboutSettings: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        Form {
            Section {
                LabeledContent(t("pages.settings.version"), value: Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
                LabeledContent(t("pages.settings.server"), value: app.server.host)
                if let v = app.config?.version { LabeledContent("\(app.config?.name ?? "") · \(t("pages.settings.version").lowercased())", value: v) }
                Button(t("pages.server.change")) { app.leaveServer() }
            }
            Section {
                // Что нажимали и что играло: без ссылок и ключей, сам никуда не уходит
                #if os(macOS)
                Button(t("pages.settings.journal")) { NSWorkspace.shared.activateFileViewerSelecting([Core.journal]) }
                #else
                ShareLink(item: Core.journal) { Text(t("pages.settings.journal")) }.foregroundStyle(Ink.text1)
                #endif
            }
            if app.me?.problems != nil {
                Section {
                    Button(t("components.settings.Problem.title")) { app.router.sheet = .problem }.foregroundStyle(Ink.text1)
                    if app.me?.problems == .developers {
                        Toggle(isOn: Binding { app.account?.shareProblems ?? true } set: { app.setAccount(["shareProblems": .bool($0)]) }) { Hinted(t("components.settings.Problem.share"), t("components.settings.Problem." + (app.me?.errors == true ? "shareErrors" : "shareNote"))) }
                    }
                }
            }
            if let url = app.url("/privacy") { Section { Link(t("pages.settings.privacy"), destination: url).foregroundStyle(Ink.text1) } }
        }
        .settingsForm(t("pages.settings.about"))
    }
}

extension View {
    /// Логины и адреса: без заглавных букв.
    @ViewBuilder func plainWords() -> some View {
        #if os(iOS)
        textInputAutocapitalization(.never)
        #else
        self
        #endif
    }
}
