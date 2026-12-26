import SwiftUI

/// Плеер во весь экран. На телефоне — одна колонка, шире — обложка слева, текст или очередь справа.
/// Полуоткрытый iPhone Duo на столе: выше сгиба — обложка или текст, ниже — кнопки.
struct FullPlayer: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var router = app.router
        GeometryReader { g in
            let wide = g.size.width > 700 && g.size.width > g.size.height * 0.85
            let i = g.safeAreaInsets
            Group {
                if wide { WidePlayer(side: $router.pane, size: g.size, inset: i.trailing, fold: Fold.across(g)) }
                else { PhonePlayer(pane: $router.pane, size: g.size, side: EdgeInsets(top: 0, leading: -i.leading, bottom: 0, trailing: -i.trailing), fold: Fold.down(g)) }
            }
                .frame(width: g.size.width, height: g.size.height).background { PlayerBackground(layout: wide ? .stage : .stagePhone) }
        }
        .environment(\.colorScheme, .dark).preferredColorScheme(.dark)
        .task(id: app.player.track?.id) { await app.motion.load([app.player.track, app.player.queue.manual.first?.track ?? app.player.queue.upcoming.first?.track].compactMap(\.self)) }
        .onChange(of: app.player.track == nil) { if $1 { app.router.player = false } }
    }
}

/// Размытая обложка и свет волны поверх.
struct PlayerBackground: View {
    var layout: WaveEngine.Layout
    @Environment(AppModel.self) private var app
    var body: some View {
        ZStack {
            Ink.ink1
            if let image = app.player.track?.album?.image {
                RemoteImage(url: app.url(image.small), backdrop: true).saturation(1.3).brightness(-0.12).overlay(.black.opacity(0.45)).id(image.small).transition(.opacity)
            }
            // Клип фоном: обложка остаётся, «Кино» — без неё
            if let clip = app.motion.clip(app.player.track), [.backdrop, .cinema].contains(Prefs.shared.clip) {
                Color.clear.overlay { LoopVideo(url: clip.url, playing: app.player.isPlaying) { [player = app.player] in clip.seconds(at: player.positionMs()) } }.clipped().overlay(.black.opacity(Prefs.shared.clip == .cinema ? 0.1 : 0.45))
            }
            WaveView(layout: layout, additive: true).opacity(0.4)
            LinearGradient(stops: [.init(color: .black.opacity(0.25), location: 0), .init(color: .clear, location: 0.3), .init(color: Ink.ink1.opacity(0.55), location: 0.66), .init(color: Ink.ink1.opacity(0.92), location: 1)], startPoint: .top, endPoint: .bottom)
        }
        .animation(.easeInOut(duration: 0.8), value: app.player.track?.album?.id).ignoresSafeArea()
    }
}

private struct PhonePlayer: View {
    @Binding var pane: PlayerPane
    var size: CGSize
    /// Полоса с часами нужна только верху: ниже неё плеер занимает всю ширину экрана.
    var side = EdgeInsets()
    /// Высота сгиба от верха: верхняя половина кончается на нём.
    var fold: CGFloat?
    @Environment(AppModel.self) private var app
    @Namespace private var space

    var body: some View {
        VStack(spacing: 0) {
            if let fold {
                top.frame(height: fold)
                Spacer(minLength: 0)
                if pane == .cover || pane == .about { PlayerTitle().padding(.horizontal, 28) }
            } else { top }
            PlayerScrubber().padding(.horizontal, fold == nil ? 20 : 28).padding(.top, 22).padding(side)
            PlayerControls().padding(.horizontal, 10).padding(.top, 14).frame(maxWidth: 520).padding(side)
            if fold != nil || pane == .cover || pane == .about { Spacer(minLength: 8) }
            HStack {
                toggle(.lyrics, "music.microphone", "player.lyrics")
                Spacer()
                DeviceButton()
                Spacer()
                toggle(.queue, "text.line.first.and.arrowtriangle.forward", "player.queue")
            }
            .padding(.horizontal, 10).padding(.top, 12).padding(.bottom, 6).padding(side)
        }
    }

    @ViewBuilder private var top: some View {
        // Низкому экрану достаётся обложка поменьше, чтобы кнопки остались на месте
        let art = min(size.width - 40, fold.map { $0 - 80 } ?? max(180, size.height - 390))
        VStack(spacing: 0) {
            PlayerHeader()
            if pane == .cover || pane == .about {
                PlayerArt().matchedGeometryEffect(id: "art", in: space).frame(width: art, height: art).frame(maxWidth: .infinity).padding(.top, 8).padding(side)
                if fold == nil { PlayerTitle().padding(.horizontal, 20).padding(.top, 26).padding(side) } else { Spacer(minLength: 0) }
            } else {
                HStack(spacing: 14) {
                    PlayerArt(radius: 10).matchedGeometryEffect(id: "art", in: space).frame(width: 56, height: 56).onTapGesture { show(.cover) }
                    PlayerTitle(small: true)
                }
                .padding(.horizontal, 24).padding(.vertical, 8)
                Group { if pane == .lyrics { LyricsView() } else { QueueView() } }.transition(.opacity)
            }
        }
    }

    private func show(_ p: PlayerPane) { withAnimation(.smooth(duration: 0.35)) { pane = p } }
    private func toggle(_ p: PlayerPane, _ symbol: String, _ label: String) -> some View {
        Button { show(pane == p ? .cover : p) } label: {
            Image(systemName: symbol).font(.system(size: 20)).foregroundStyle(pane == p ? Ink.text1 : Ink.text2)
                .frame(width: 44, height: 44).background(pane == p ? Ink.fill3 : .clear, in: .circle)
        }
        .buttonStyle(.quiet).accessibilityLabel(t(label)).accessibilityAddTraits(pane == p ? .isSelected : [])
    }
}

private struct WidePlayer: View {
    @Binding var side: PlayerPane
    var size: CGSize
    var inset: CGFloat = 0
    /// iPhone Duo: где сгиб — колонки встают по разные стороны от него.
    var fold: CGFloat?
    @Environment(AppModel.self) private var app

    var body: some View {
        let art = min(440, size.width * 0.36, size.height - 330)
        HStack(spacing: fold == nil ? size.width * 0.06 : 0) {
            VStack(spacing: 0) {
                PlayerArt().frame(width: art, height: art)
                PlayerTitle().padding(.top, 26)
                PlayerScrubber().padding(.top, 20)
                PlayerControls().padding(.top, 10)
            }
            .frame(width: art)
            #if os(macOS)
            // Меню трека на Mac — правым щелчком, как везде в системе
            .contentShape(.rect).contextMenu { PlayerMenu() }
            #endif
            .frame(width: fold).frame(maxWidth: fold ?? .infinity)
            VStack(alignment: .leading, spacing: 12) {
                TextTabs(items: [(.lyrics, t("player.lyrics")), (.queue, t("player.queue")), (.about, t("player.about"))], selection: Binding { side == .cover ? .lyrics : side } set: { side = $0 }, edge: 0)
                Group { if side == .queue { QueueView() } else if side == .about, let x = app.player.track { TrackAbout(track: x) } else { LyricsView().padding(.horizontal, -24) } }.frame(maxHeight: .infinity)
            }
            .padding(.horizontal, fold == nil ? 0 : 28).frame(maxWidth: fold == nil ? 520 : .infinity, maxHeight: min(680, size.height * 0.78))
        }
        .padding(.horizontal, fold == nil ? size.width * 0.05 : 0).frame(maxHeight: .infinity)
        .overlay(alignment: .bottom) {
            HStack(spacing: 6) {
                PlayerClose()
                Spacer()
                DeviceButton()
                #if os(macOS)
                VolumeSlider().padding(.leading, 12).padding(.trailing, 4)
                #endif
                PlayerMore()
            }
            .foregroundStyle(Ink.text2).padding(.horizontal, 16).padding(.bottom, Sidebar.mac ? 10 : 6).padding(.trailing, -inset)
        }
    }
}

private struct PlayerHeader: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        HStack {
            PlayerClose()
            Spacer(minLength: 0)
            Button { if let r = source { app.router.go(r) } } label: { Text(title).font(.onest(15, .medium)).lineLimit(1) }.buttonStyle(.quiet).disabled(source == nil)
            Spacer(minLength: 0)
            PlayerMore()
        }
        .foregroundStyle(Ink.text1).padding(.horizontal, 10)
    }
    private var title: String {
        let now = app.player.now
        return now.wave.active ? t("wave.title") : now.context.map { MixTitle.translate($0.title) } ?? ""
    }
    private var source: Route? {
        guard let c = app.player.now.context, let id = c.id else { return nil }
        return switch c.type { case .album: .album(id); case .artist: .artist(id); case .playlist, .mix: .playlist(id); default: nil }
    }
}

private struct PlayerClose: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        Button { app.router.player = false } label: { Image(systemName: "chevron.down").font(.system(size: 18, weight: .semibold)).frame(width: 48, height: 48).contentShape(.rect) }
            .buttonStyle(.quiet).accessibilityLabel(t("player.collapse")).keyboardShortcut(.cancelAction)
    }
}

struct PlayerMenu: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let now = app.player.now
        if let x = now.track { TrackMenu(track: x, inPlayer: true) }
        Section {
            PlaybackMenu()
            if now.wave.active {
                Button(t("player.notNowLabel"), systemImage: "clock.arrow.circlepath") { app.player.notNow() }
                Button(t("player.moreLike"), systemImage: "plus.magnifyingglass") { app.player.more() }
            }
        }
    }
}

/// «⋯» плеера; идёт таймер сна — вместо точек луна: видно, что музыка сама остановится.
struct PlayerMore: View {
    var size: CGFloat = 20
    @Environment(AppModel.self) private var app
    var body: some View {
        let sleeping = app.player.sleep.timer != nil
        Menu { PlayerMenu() } label: { Image(systemName: sleeping ? "moon.fill" : "ellipsis").font(.system(size: size, weight: .semibold)).frame(width: size + 28, height: 48).contentShape(.rect) }
            .menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden).accessibilityLabel(t(sleeping ? "sound.sleep" : "common.more"))
    }
}

/// Переходы, сон и версия записи.
struct PlaybackMenu: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let now = app.player.now
        Menu(t("transition.title"), systemImage: "point.topleft.down.to.point.bottomright.curvepath") {
            Picker("", selection: Binding { now.transition } set: { app.player.transition($0) }) {
                ForEach(now.device.dj ? ["gapless", "smooth", "smart", "dj"] : ["gapless", "smooth", "smart"], id: \.self) { Text(t("transition.\($0)")).tag($0) }
            }
        }
        Menu(t("sound.sleep"), systemImage: app.player.sleep.timer == nil ? "moon" : "moon.fill") {
            ForEach([5, 10, 15, 30, 45, 60], id: \.self) { m in
                Button(t("format.duration.minutes", ["m": "\(m)"])) { app.player.sleep(["mode": "minutes", "ms": .number(Double(m * 60_000))]) }
            }
            Button(t("sound.endOfTrack")) { app.player.sleep(["mode": "track"]) }
            if app.player.sleep.timer != nil { Button(t("sound.sleepOff"), role: .destructive) { app.player.sleep(.null) } }
        }
        if let v = now.versions {
            Menu(t("versions.label"), systemImage: "speedometer") {
                Picker("", selection: Binding { v.kind } set: { app.player.version($0) }) {
                    ForEach(v.options, id: \.self) { Text(t("versions.\($0.rawValue)")).tag($0) }
                }
            }
        }
    }
}

private struct PlayerArt: View {
    var radius: CGFloat = 18
    @Environment(AppModel.self) private var app
    var body: some View {
        let big = radius > 12, clip = app.motion.clip(app.player.track), style = Prefs.shared.clip
        ZStack {
            if big, clip != nil, style == .cinema { Color.clear }
            else if big, let clip, style == .wide { LoopVideo(url: clip.url, playing: app.player.isPlaying, position: follow(clip)).aspectRatio(16 / 9, contentMode: .fit).clipShape(.rect(cornerRadius: radius)) }
            else {
                Cover(image: app.player.track?.album?.image, radius: radius)
                if big, let clip, style == .square { LoopVideo(url: clip.url, playing: app.player.isPlaying, position: follow(clip)).clipShape(.rect(cornerRadius: radius)) }
                else if big, let url = app.motion.cover(app.player.track) { LoopVideo(url: url, playing: app.player.isPlaying).clipShape(.rect(cornerRadius: radius)) }
            }
        }
        .shadow(color: .black.opacity(big ? 0.45 : 0), radius: 34, y: 22)
        .scaleEffect(app.player.isPlaying || !big ? 1 : 0.92).animation(.spring(duration: 0.45, bounce: 0.25), value: app.player.isPlaying)
    }
    private func follow(_ c: Motion.Clip) -> () -> Double? { { [player = app.player] in c.seconds(at: player.positionMs()) } }
}

private struct PlayerTitle: View {
    var small = false
    @Environment(AppModel.self) private var app
    var body: some View {
        if let x = app.player.track {
            let liked = app.library.isLiked(x)
            HStack(spacing: small ? 14 : 20) {
                VStack(alignment: .leading, spacing: small ? 1 : 3) {
                    Text(x.fullTitle).font(.onest(small ? 17 : 26, small ? .semibold : .bold, relativeTo: .title)).tracking(small ? 0 : -0.5).lineLimit(small ? 1 : 2).minimumScaleFactor(0.8)
                    if let state { Text(state).font(.onest(small ? 14 : 16)).foregroundStyle(Accent.of(app.player.now.wave.settings.mood)).lineLimit(2) }
                    else {
                        Button { if let a = x.artists.first { app.router.go(.artist(a.id)) } } label: { Text(x.artistLine).font(.onest(small ? 14 : 17)).foregroundStyle(Ink.text2).lineLimit(1) }.buttonStyle(.quiet)
                            .contextMenu { ForEach(x.artists, id: \.id) { a in Button(a.name) { app.router.go(.artist(a.id)) } } }
                        // Почему волна поставила этот трек
                        if !small, app.player.now.wave.active, let why = Why.text(app.player.now.current?.reason) { Text(why).font(.onest(13)).foregroundStyle(Ink.text3).lineLimit(1).padding(.top, 2) }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if app.player.now.wave.active {
                    Button { app.player.dislike() } label: { Image(systemName: "hand.thumbsdown").frame(width: 34, height: 44) }.accessibilityLabel(t("player.dislike"))
                }
                Button { WaveEngine.shared.like(); app.player.like() } label: {
                    Image(systemName: liked ? "heart.fill" : "heart").foregroundStyle(liked ? Accent.of(app.player.now.wave.settings.mood) : Ink.text1)
                        .contentTransition(.symbolEffect(.replace)).frame(width: 34, height: 44)
                }
                .accessibilityLabel(t(liked ? "player.liked" : "player.like")).sensoryFeedback(.success, trigger: liked) { !$0 && $1 }
            }
            .buttonStyle(.quiet).font(.system(size: 23)).foregroundStyle(Ink.text1)
        }
    }

    private var state: String? { app.player.status() }
}

struct PlayerControls: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        let now = app.player.now
        let accent = Accent.of(now.wave.settings.mood)
        HStack(spacing: 0) {
            Button { app.player.shuffle() } label: { Image(systemName: now.shuffle == .smart ? "wand.and.rays" : "shuffle").foregroundStyle(now.shuffle == .off ? Ink.text3 : accent).frame(width: 48, height: 48) }
                .font(.system(size: 19, weight: .medium)).disabled(now.wave.active).opacity(now.wave.active ? 0.35 : 1)
                .accessibilityLabel(t(now.shuffle == .smart ? "player.shuffleSmart" : now.shuffle == .on ? "player.shuffleOff" : "player.shuffleOn"))
            Spacer(minLength: 0)
            Button { app.player.previous() } label: { Image(systemName: "backward.end.fill").font(.system(size: 26)).frame(width: 60, height: 60) }.accessibilityLabel(t("player.prev"))
            Spacer(minLength: 0)
            PlayButton(playing: now.playing, loading: now.playing && (now.buffering || now.pending != nil), size: 76) { app.player.toggle() }
            Spacer(minLength: 0)
            Button { WaveEngine.shared.skip(); app.player.next() } label: { Image(systemName: "forward.end.fill").font(.system(size: 26)).frame(width: 60, height: 60) }.accessibilityLabel(t("player.next"))
            Spacer(minLength: 0)
            Button { app.player.loop() } label: { Image(systemName: now.repeat == .one ? "repeat.1" : "repeat").foregroundStyle(now.repeat == .off ? Ink.text3 : accent).frame(width: 48, height: 48) }
                .font(.system(size: 19, weight: .medium)).accessibilityLabel(t(now.repeat == .off ? "player.repeatAll" : now.repeat == .all ? "player.repeatOne" : "player.repeatOff"))
        }
        .buttonStyle(.quiet).foregroundStyle(Ink.text1)
    }
}

/// Где играет: имя устройства или вывода.
struct DeviceButton: View {
    var compact = false
    @Environment(AppModel.self) private var app
    @Environment(\.outputName) private var output
    @State private var open = false
    var body: some View {
        let d = app.player.now.device
        Button {
            #if os(macOS)
            app.player.refreshOutputs()
            open = true
            #else
            app.router.sheet = .devices
            #endif
        } label: {
            HStack(spacing: 8) {
                Image(systemName: symbol(d)).font(.system(size: 18))
                if !compact, let name = d.mirrored ? d.name : output { Text(name).font(.onest(14, .medium)).lineLimit(1) }
            }
            .foregroundStyle(d.mirrored ? Accent.of(app.player.now.wave.settings.mood) : Ink.text2).frame(minWidth: 44, minHeight: 44).contentShape(.rect)
        }
        .buttonStyle(.quiet).accessibilityLabel(t("player.devices")).accessibilityValue(d.mirrored ? d.name : output ?? "")
        #if os(macOS)
        .popover(isPresented: $open, arrowEdge: .top) { DevicesSheet().frame(width: 340, height: 420) }
        #endif
    }
    private func symbol(_ d: NowPlaying.DeviceNow) -> String {
        if d.mirrored { return DeviceIcon.of(d.kind) }
        #if os(macOS)
        return compact ? "laptopcomputer.and.iphone" : app.player.output?.symbol ?? "speaker.wave.2"
        #else
        return output == nil ? "airplayaudio" : "headphones"
        #endif
    }
}
extension EnvironmentValues {
    /// Наушники или колонка, куда идёт звук; `nil` — динамик самого устройства.
    @Entry var outputName: String? = nil
}

/// Сгиб iPhone Duo, как его сообщает сама раскладка.
@MainActor private enum Fold {
    /// Сгиб сверху вниз: колонки стоят по его сторонам и на раскрытом экране, и на полуоткрытом.
    static func across(_ g: GeometryProxy) -> CGFloat? {
        #if os(iOS)
        if #available(iOS 27.1, *) { return g.reservedRegions(kind: .division, options: .includeInactive).first { $0.frame.height > $0.frame.width }?.frame.midX }
        #endif
        return nil
    }
    /// Сгиб поперёк: экран делится, только пока телефон согнут.
    static func down(_ g: GeometryProxy) -> CGFloat? {
        #if os(iOS)
        if #available(iOS 27.1, *) { return g.reservedRegions(kind: .division).first { $0.isActive && $0.frame.width > $0.frame.height }?.frame.midY }
        #endif
        return nil
    }
}

enum DeviceIcon {
    static func of(_ kind: ConnectKind?) -> String {
        switch kind {
        case .phone: "iphone"
        case .tablet: "ipad"
        case .laptop: "laptopcomputer"
        case .desktop: "desktopcomputer"
        case .tv: "appletv"
        case .watch: "applewatch"
        default: "globe"
        }
    }
}
