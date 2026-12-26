import SwiftUI

/// Режим вечеринки — сцена для телевизора и проектора: волна, обложка, крупно песня, текст, что дальше и QR для гостей.
/// Читается с дивана, поэтому все размеры — от высоты экрана. Кнопки прячутся сами.
struct PartyScreen: View {
    @Environment(AppModel.self) private var app
    @State private var lyrics = Remote<TrackLyrics>()
    @State private var awake = true
    @State private var stirred = Date.now

    var body: some View {
        GeometryReader { g in
            let wide = g.size.width > g.size.height, u = g.size.height / 100 * (wide ? 1 : 0.6)
            VStack(spacing: u * 4) {
                stage(u, wide, g.size)
                deck(u, wide)
            }
            .padding(.horizontal, wide ? u * 7 : 24).padding(.top, u * 9).padding(.bottom, u * 5)
            .frame(width: g.size.width, height: g.size.height)
        }
        .background { GeometryReader { g in ZStack { Color.black; WaveView(layout: g.size.width > g.size.height ? .stage : .stagePhone).opacity(0.75) } }.ignoresSafeArea() }
        .overlay(alignment: .top) { controls.opacity(awake ? 1 : 0).allowsHitTesting(awake).accessibilityHidden(!awake) }
        .overlay(alignment: .bottom) { Toasts().padding(.bottom, 24) }
        .foregroundStyle(.white).environment(\.colorScheme, .dark).preferredColorScheme(.dark)
        .contentShape(.rect).onTapGesture { stir() }
        #if os(macOS)
        .onContinuousHover { if case .active = $0 { stir() } }
        #else
        .statusBarHidden().persistentSystemOverlays(awake ? .automatic : .hidden)
        #endif
        .modifier(PartyDisplay())
        .animation(.easeInOut(duration: 0.3), value: awake).animation(.easeInOut(duration: 0.6), value: app.player.track?.id)
        .task { await app.party.open() }
        .task(id: app.player.track?.id) { if let id = app.player.track?.id { await lyrics.load("/api/tracks/\(id)/lyrics", app.core) } }
        .task(id: stirred) {
            try? await Task.sleep(for: .seconds(3.5))
            guard !Task.isCancelled else { return }
            awake = false
            #if os(macOS)
            NSCursor.setHiddenUntilMouseMoves(true)
            #endif
        }
    }

    private func stir() { awake = true; if Date.now.timeIntervalSince(stirred) > 0.3 { stirred = .now } }
    private var hasLyrics: Bool {
        guard let l = lyrics.value, l.trackId == app.player.track?.id else { return false }
        return l.kind == .synced && !l.lines.isEmpty || l.kind == .plain && l.plain?.isEmpty == false
    }

    @ViewBuilder private func stage(_ u: CGFloat, _ wide: Bool, _ size: CGSize) -> some View {
        if let x = app.player.track {
            // Стоя тексту нет места: песня и QR важнее
            let beside = wide && hasLyrics
            let art = wide ? u * (beside ? 40 : 46) : min(size.width - 48, u * 62)
            let row = wide && !beside ? AnyLayout(HStackLayout(spacing: u * 5)) : AnyLayout(VStackLayout(alignment: wide ? .leading : .center, spacing: u * 3))
            HStack(spacing: u * 7) {
                row {
                    Cover(image: x.album?.image, radius: u * 1.6).frame(width: art, height: art).shadow(color: .black.opacity(0.5), radius: u * 4, y: u * 3)
                    VStack(alignment: wide ? .leading : .center, spacing: u * 1.4) {
                        Text(x.fullTitle).font(.custom("Onest-Bold", fixedSize: u * (beside ? 5 : 7.4))).tracking(-u * 0.1).lineLimit(3).minimumScaleFactor(0.6)
                        Text(x.artistLine).font(.custom("Onest-Medium", fixedSize: u * (beside ? 3 : 3.6))).opacity(0.7).lineLimit(2)
                        if let name = app.jam.addedBy(x.id) { Label(t("pages.party.addedBy", ["name": name]), systemImage: "person.crop.circle.badge.plus").font(.custom("Onest-Regular", fixedSize: u * 2.4)).opacity(0.7) }
                    }
                    .multilineTextAlignment(wide ? .leading : .center)
                }
                .frame(width: beside ? u * 52 : nil, alignment: .leading)
                if beside { LyricsView(size: u * 4.6).frame(maxWidth: .infinity) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity).transition(.opacity)
        } else {
            VStack(spacing: u * 2) {
                Text(t("pages.party.silenceTitle")).font(.custom("Onest-Bold", fixedSize: u * 7.4))
                Text(t("pages.party.silenceHint")).font(.custom("Onest-Regular", fixedSize: u * 3.6)).opacity(0.7).multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    /// Внизу: что дальше, кто в гостях и QR «Добавить трек».
    private func deck(_ u: CGFloat, _ wide: Bool) -> some View {
        let next = (app.player.queue.manual.first ?? app.player.queue.upcoming.first)?.track
        let row = wide ? AnyLayout(HStackLayout(alignment: .bottom, spacing: u * 4)) : AnyLayout(VStackLayout(alignment: .leading, spacing: u * 4))
        return row {
            if let next {
                VStack(alignment: .leading, spacing: u * 1.2) {
                    Text(t("pages.party.next")).font(.custom("Onest-Medium", fixedSize: u * 2)).opacity(0.5)
                    HStack(spacing: u * 1.8) {
                        Cover(image: next.album?.image, radius: u * 0.8).frame(width: u * 7.5, height: u * 7.5)
                        VStack(alignment: .leading, spacing: u * 0.4) {
                            Text(next.fullTitle).font(.custom("Onest-SemiBold", fixedSize: u * 2.7))
                            Text(app.jam.addedBy(next.id).map { "\(next.artistLine) · \(t("pages.party.addedBy", ["name": $0]))" } ?? next.artistLine).font(.custom("Onest-Regular", fixedSize: u * 2.1)).opacity(0.7)
                        }
                        .lineLimit(1)
                    }
                }
            }
            if wide { Spacer(minLength: 0) }
            if let jam = app.jam.jam {
                HStack(spacing: u * 2) {
                    if !wide { QRCode(text: jam.url).frame(width: u * 20, height: u * 20) }
                    VStack(alignment: wide ? .trailing : .leading, spacing: u * 0.4) {
                        Text(t("pages.party.addTrack")).font(.custom("Onest-Bold", fixedSize: u * 2.7))
                        Text(jam.url.replacing(/^https?:\/\//, with: "")).font(.custom("Onest-Regular", fixedSize: u * 1.8)).opacity(0.5).lineLimit(1).minimumScaleFactor(0.7)
                        if !jam.guests.isEmpty { guests(jam.guests).font(.custom("Onest-SemiBold", fixedSize: u * 2.1)).lineLimit(2).padding(.top, u * 0.8).accessibilityLabel(t("pages.party.guests")) }
                    }
                    .multilineTextAlignment(wide ? .trailing : .leading).frame(maxWidth: u * 60, alignment: wide ? .trailing : .leading)
                    if wide { QRCode(text: jam.url).frame(width: u * 17, height: u * 17) }
                }
            }
        }
    }

    /// Сначала те, кто сейчас со своим телефоном, — ярче.
    private func guests(_ all: [JamGuest]) -> Text {
        let shown = all.sorted { $0.online && !$1.online }.prefix(8)
        let names = shown.enumerated().reduce(Text("")) { $0 + Text($1.offset == 0 ? "" : " · ").foregroundStyle(.white.opacity(0.45)) + Text($1.element.name).foregroundStyle(.white.opacity($1.element.online ? 1 : 0.45)) }
        return all.count > shown.count ? names + Text(" +\(all.count - shown.count)").foregroundStyle(.white.opacity(0.45)) : names
    }

    private var controls: some View {
        let now = app.player.now, party = app.party
        return HStack(spacing: 10) {
            #if os(macOS)
            // Слева — кнопки окна
            Spacer()
            #else
            round("xmark", t("pages.party.back")) { app.router.party = false }.keyboardShortcut(.cancelAction)
            Spacer()
            #endif
            // На узком экране подпись не помещается — остаётся знак
            if now.device.mirrored {
                ViewThatFits(in: .horizontal) {
                    Button { app.player.playHere() } label: { Label(t("pages.party.playHere"), systemImage: "speaker.wave.2").fixedSize() }.buttonStyle(.soft)
                    round("speaker.wave.2", t("pages.party.playHere")) { app.player.playHere() }
                }
            }
            round(now.playing ? "pause.fill" : "play.fill", t(now.playing ? "common.pause" : "common.play")) { app.playPause() }
            round("forward.end.fill", t("player.next")) { app.player.next() }
            Menu {
                toggle("energetic", "energetic", party.party?.settings.energetic ?? false)
                toggle("noRepeat", "noArtistRepeat", party.party?.settings.noArtistRepeat ?? true)
                toggle("dj", "dj", party.party?.settings.dj ?? true).disabled(!now.device.dj)
                Divider()
                Button(t("pages.party.finish"), systemImage: "stop.circle", role: .destructive) { Task { await party.update(["active": false]); app.router.party = false } }
            } label: { icon("slider.horizontal.3") }
            .menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden).accessibilityLabel(t("pages.party.settings"))
            #if os(macOS)
            let full = WindowState.shared.fullScreen
            round(full ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right", t(full ? "pages.party.exitFull" : "pages.party.full")) { NSApp.mainWindow?.toggleFullScreen(nil) }
            round("xmark", t("pages.party.back")) { app.router.party = false }.keyboardShortcut(.cancelAction)
            #endif
        }
        .padding(.horizontal, 24).padding(.top, 14)
    }
    private func toggle(_ word: String, _ field: String, _ on: Bool) -> some View {
        Toggle(t("pages.party.\(word)"), isOn: Binding { on } set: { v in Task { await app.party.update(.object([field: .bool(v)])) } })
    }
    private func round(_ symbol: String, _ label: String, _ act: @escaping () -> Void) -> some View {
        Button { act(); stir() } label: { icon(symbol) }.buttonStyle(.quiet).accessibilityLabel(label)
    }
    private func icon(_ symbol: String) -> some View {
        Image(systemName: symbol).font(.system(size: 18, weight: .medium)).foregroundStyle(.white).frame(width: 48, height: 48).background(.white.opacity(0.12), in: .circle).contentShape(.circle)
    }
}

/// Пока идёт сцена, экран не гаснет; телефон можно положить набок, окно Mac раскрывается на весь экран.
private struct PartyDisplay: ViewModifier {
    #if os(macOS)
    @State private var awake: NSObjectProtocol?
    @State private var opened = false
    func body(content: Content) -> some View {
        content.onAppear {
            awake = ProcessInfo.processInfo.beginActivity(options: [.idleDisplaySleepDisabled, .userInitiated], reason: "DalyWave party")
            if !WindowState.shared.fullScreen { opened = true; NSApp.mainWindow?.toggleFullScreen(nil) }
        }
        .onDisappear {
            if let awake { ProcessInfo.processInfo.endActivity(awake) }
            // Возвращаем окно, как было до вечеринки
            if opened, WindowState.shared.fullScreen { NSApp.mainWindow?.toggleFullScreen(nil) }
        }
    }
    #else
    func body(content: Content) -> some View {
        content.onAppear { UIApplication.shared.isIdleTimerDisabled = true; Self.turn() }
            .onDisappear { UIApplication.shared.isIdleTimerDisabled = false; Self.turn() }
    }
    private static func turn() {
        for case let s as UIWindowScene in UIApplication.shared.connectedScenes { s.keyWindow?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations(); s.keyWindow?.rootViewController?.presentedViewController?.setNeedsUpdateOfSupportedInterfaceOrientations() }
    }
    #endif
}
