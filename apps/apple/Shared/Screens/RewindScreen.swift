import SwiftUI

/// «Итоги года»: истории во весь экран — волна цвета обложек, музыка года, картинка для друзей.
private enum Slide: String { case intro, minutes, days, first, tracks, toy, artists, albums, sound, discoveries, personality, summary, wave, more, empty }
private struct YearStory: Identifiable { var kind: Slide; var ms: Int; var image: ImageSet?; var id: String { kind.rawValue } }

private func w(_ key: String, _ args: [String: String] = [:]) -> String { t("lib.rewind." + key, args) }
private func stories(_ r: Rewind) -> [YearStory] {
    if r.plays == 0 { return [YearStory(kind: .empty, ms: 8000)] }
    let al = r.topAlbums.map(\.album.image), top = r.topTracks.first?.track.album?.image
    func a(_ i: Int) -> ImageSet? { (al.indices.contains(i) ? al[i] : al.first ?? nil) ?? top }
    var s = [YearStory(kind: .intro, ms: 6000, image: a(0)), YearStory(kind: .minutes, ms: 8000, image: a(1)), YearStory(kind: .days, ms: 8000, image: r.topDay?.track?.album?.image ?? a(2))]
    if let f = r.firstTrack { s.append(YearStory(kind: .first, ms: 7000, image: f.track.album?.image)) }
    if !r.topTracks.isEmpty { s.append(YearStory(kind: .tracks, ms: 9000, image: top)) }
    if let x = r.trackOfYear { s.append(YearStory(kind: .toy, ms: 8000, image: x.track.album?.image)) }
    if let x = r.topArtists.first { s.append(YearStory(kind: .artists, ms: 9000, image: x.artist.image)) }
    if !al.isEmpty { s.append(YearStory(kind: .albums, ms: 8000, image: a(0))) }
    s += [
        YearStory(kind: .sound, ms: 8000, image: a(3)), YearStory(kind: .discoveries, ms: 8000, image: r.discoveries.first?.artist.image ?? a(4)),
        YearStory(kind: .personality, ms: 8000, image: r.topArtists.dropFirst().first?.artist.image ?? a(1)), YearStory(kind: .summary, ms: 12_000, image: r.topArtists.first?.artist.image ?? a(0)),
        YearStory(kind: .wave, ms: 8000, image: a(2)), YearStory(kind: .more, ms: 12_000, image: a(4)),
    ]
    return s
}

struct RewindScreen: View {
    var year: Int?
    @Environment(AppModel.self) private var app
    @State private var data: Rewind?
    @State private var list: [YearStory] = []
    @State private var cues: [String: RewindCue] = [:]
    @State private var more: RewindMore?
    @State private var failed = false
    @State private var index = 0
    @State private var elapsed = 0.0
    @State private var held = false
    @State private var quiet = false
    @State private var pull = 0.0
    @State private var picture: URL?

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if let r = data, list.indices.contains(index) {
                StoryBackground(image: list[index].image, wave: list[index].kind == .summary ? 0.25 : 0.7).id(index).transition(.opacity)
                VStack(alignment: .leading, spacing: 0) {
                    bars
                    StoryPage(kind: list[index].kind, r: r, more: more, act: act).frame(maxWidth: 560, maxHeight: .infinity, alignment: .leading).id(index)
                        .transition(.asymmetric(insertion: .opacity.combined(with: .offset(y: 24)), removal: .opacity))
                }
                .padding(.horizontal, 24).padding(.bottom, 28).frame(maxWidth: .infinity)
            } else if failed { EmptyState(symbol: "wifi.slash", title: t("pages.rewind.failed")) { Button(t("pages.rewind.retry")) { Task { await load() } }.buttonStyle(.soft) } }
            else { Spinner() }
        }
        .foregroundStyle(.white).environment(\.colorScheme, .dark).hiddenBar(whole: true)
        .onGeometryChange(for: Double.self) { $0.size.width } action: { screenWidth = $0 }
        .offset(y: pull).scaleEffect(1 - pull / 3000)
        .contentShape(.rect).gesture(touch).accessibilityAction(.default) { step(1) }.accessibilityAction(.escape) { close() }
        .onDisappear { app.player.stopPreview() }
        #if DEBUG
        .onReceive(NotificationCenter.default.publisher(for: .init("dw.slide"))) { if let i = $0.object as? Int, list.indices.contains(i) { index = i } }
        #endif
        .task { await load() }
        .task(id: index) { await run() }
        .sheet(item: Binding { picture.map(Shared.init) } set: { picture = $0?.url }) { ShareSheet(url: $0.url) }
    }
    private struct Shared: Identifiable { var url: URL; var id: URL { url } }

    private var bars: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 4) {
                ForEach(list.indices, id: \.self) { i in
                    GeometryReader { g in Capsule().fill(.white.opacity(0.28)).overlay(alignment: .leading) { Capsule().fill(.white).frame(width: g.size.width * (i < index ? 1 : i == index ? min(1, elapsed / Double(list[i].ms)) : 0)) } }.frame(height: 3)
                }
            }
            .accessibilityElement().accessibilityLabel(t("pages.rewind.progress", ["n": "\(index + 1)", "of": "\(list.count)"]))
            HStack {
                Spacer()
                if !cues.isEmpty { Button { quiet.toggle(); app.core.send("player.previewControl", ["gain": .number(quiet ? 0 : 1)]) } label: { Image(systemName: quiet ? "speaker.slash.fill" : "speaker.wave.2.fill").frame(width: 44, height: 44) }.accessibilityLabel(t(quiet ? "pages.rewind.soundOn" : "pages.rewind.soundOff")) }
                Button(action: close) { Image(systemName: "xmark").frame(width: 44, height: 44) }.accessibilityLabel(t("pages.rewind.close")).keyboardShortcut(.cancelAction)
            }
            .font(.system(size: 18, weight: .medium)).buttonStyle(.quiet)
        }
        .padding(.top, 8)
    }

    /// Правая сторона — дальше, левая треть — назад, держать — пауза, вниз — закрыть.
    private var touch: some Gesture {
        DragGesture(minimumDistance: 0, coordinateSpace: .global)
            .onChanged { g in
                if !held { held = true; pressed = .now; app.core.send("player.previewControl", ["gain": .number(quiet ? 0 : 0.35)]) }
                pull = max(0, g.translation.height)
            }
            .onEnded { g in
                held = false
                app.core.send("player.previewControl", ["gain": .number(quiet ? 0 : 1)])
                if pull > 110 { close(); return }
                withAnimation(.snappy) { pull = 0 }
                let quick = Date.now.timeIntervalSince(pressed ?? .now) < 0.25
                if abs(g.translation.width) < 12, g.translation.height < 12, quick { step(g.location.x < (screenWidth * 0.32) ? -1 : 1) }
                pressed = nil
            }
    }
    @State private var pressed: Date?
    @State private var screenWidth = 400.0

    private func step(_ d: Int) {
        guard list.indices.contains(index + d) else { if d > 0 { close() }; return }
        withAnimation(.easeInOut(duration: 0.45)) { index += d }
    }
    private func close() { app.router.back() }

    private func load() async {
        failed = false
        do {
            let y: RewindYears = try await app.core.get("/api/rewind")
            guard y.open else { close(); return }
            let n = year ?? y.current
            let r: Rewind = try await app.core.get("/api/rewind/\(n)")
            (list, data) = (stories(r), r)
            app.core.send("api", ["method": "POST", "path": .string("/api/rewind/\(n)/seen")])
            if let s: RewindSoundtrack = try? await app.core.get("/api/rewind/\(n)/soundtrack") { cues = Dictionary(s.cues.map { ($0.slide, $0) }) { a, _ in a } }
            await run()
        } catch { failed = data == nil }
    }

    /// Ход слайда: полоска, музыка, следующий.
    private func run() async {
        guard list.indices.contains(index) else { return }
        elapsed = 0
        let s = list[index]
        if let c = cues[s.kind.rawValue] {
            Task { if await app.player.preview(c.track, startMs: c.startMs) { app.core.send("player.previewControl", ["gain": .number(quiet ? 0 : 1)]) } }
        }
        if s.kind == .more, more == nil, let y = data?.year { Task { more = try? await app.core.get("/api/rewind/\(y)/more") } }
        while !Task.isCancelled {
            try? await Task.sleep(for: .milliseconds(33))
            if !held, picture == nil { elapsed += 33 }
            if elapsed >= Double(s.ms) {
                if index < list.count - 1 { step(1) }
                return
            }
        }
    }

    private func act(_ a: StoryAction) {
        guard let r = data else { return }
        switch a {
        case .share: Task { picture = await StoryPicture.make(r, name: app.user?.name ?? "", app: app); if picture == nil { app.show("pages.rewind.shareFailed", error: true) } }
        case .playlist: save(r.playlistId, "/api/rewind/\(r.year)/playlist", .null, "pages.rewind.playlistSaved", r.year) { data?.playlistId = $0 }
        case .saveMore: save(more?.playlistId, "/api/rewind/\(r.year)/more", ["trackIds": .array(more?.items.map { .string($0.id) } ?? [])], "pages.rewind.moreSaved", r.year) { more?.playlistId = $0 }
        case .wave:
            app.player.stopPreview(resume: false)
            if let x = r.topTracks.first?.track { app.player.startWave(seed: ["type": "track", "id": .string(x.id)], title: t("pages.rewind.waveTitle", ["year": "\(r.year)"])) }
            close()
        case .playMore:
            guard let items = more?.items, !items.isEmpty else { return }
            app.player.stopPreview(resume: false)
            app.player.play(items, from: PlayFrom(type: .playlist, title: t("pages.rewind.moreTitle", ["year": "\(r.year)"])))
            close()
        }
    }
    private func save(_ known: String?, _ path: String, _ body: JSON, _ done: String, _ year: Int, _ set: @escaping (String) -> Void) {
        if let known { close(); app.router.go(.playlist(known)); return }
        Task {
            do { let p: PlaylistSummary = try await app.core.api("POST", path, body); set(p.id); app.show(done, ["year": "\(year)"], icon: "check"); await app.library.load() }
            catch { app.show("pages.rewind.playlistFailed", error: true) }
        }
    }
}

enum StoryAction { case share, playlist, wave, playMore, saveMore }

private struct StoryBackground: View {
    var image: ImageSet?
    var wave: Double
    @Environment(AppModel.self) private var app
    var body: some View {
        ZStack {
            Color.black
            if let image { Color.clear.overlay { RemoteImage(url: app.url(image.small), backdrop: true).saturation(1.5) }.clipped().overlay(.black.opacity(0.42)) }
            WaveView(layout: .stagePhone, additive: true).opacity(wave)
            LinearGradient(colors: [.black.opacity(0.35), .clear, .black.opacity(0.55)], startPoint: .top, endPoint: .bottom)
        }
        .ignoresSafeArea().accessibilityHidden(true)
    }
}

// MARK: слайды

private struct StoryPage: View {
    var kind: Slide
    var r: Rewind
    var more: RewindMore?
    var act: (StoryAction) -> Void
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            switch kind {
            case .intro:
                Spacer()
                kicker(w(r.complete ? "rewind" : "soFar"))
                Text(verbatim: "\(r.year)").font(.onest(112, .bold, relativeTo: .largeTitle)).tracking(-5).minimumScaleFactor(0.6)
                sub(!r.complete ? w("introSoFar") : name.isEmpty ? w("introAnon") : w("intro", ["name": name]))
            case .minutes:
                kicker(w("minutesKicker"))
                big(r.minutes)
                sub(w("nonstop", ["time": nonstop]))
                Spacer()
                months
            case .days:
                kicker(w("rhythm"))
                big(r.days)
                sub("\(word("daysWithMusic", r.days)) \(w("ofDays", ["n": num(r.daysInRange)]))")
                Spacer()
                if let s = r.streak { fact(num(s.days), w("wave.streak")) }
                if let d = r.topDay {
                    fact(day(d.date), w("wave.topDay"), w("topDayStats", ["min": num(d.minutes), "plays": Format.count(d.plays, "track")]))
                    if let x = d.track { track(x, count("times", d.trackPlays)) }
                }
            case .first:
                kicker(w("firstKicker", ["year": "\(r.year)"]))
                Spacer()
                if let f = r.firstTrack { poster(f.track, meta: w("firstAt", ["day": day(f.at), "time": time(f.at)])) }
            case .tracks:
                kicker(w("topTracks"))
                Spacer()
                ForEach(Array(r.topTracks.prefix(5).enumerated()), id: \.offset) { i, x in line(i + 1, x.track.album?.image, x.track.title, x.track.artistLine, count("times", x.plays)) }
            case .toy:
                kicker(w("toyKicker"))
                Spacer()
                if let x = r.trackOfYear {
                    poster(x.track, meta: nil)
                    HStack(alignment: .top, spacing: 28) { stat(num(x.plays), w("timesAYear")); stat(short(x.firstPlayed), w("firstTime")); stat(w("monthIn.\(x.peakMonth)"), w("mostOften")) }
                }
            case .artists:
                kicker(w("topArtist"))
                Spacer()
                if let a = r.topArtists.first {
                    Cover(image: a.artist.image, size: 190, radius: 95)
                    title(a.artist.name)
                    sub("\(count("minutes", a.minutes)) · \(count("plays", a.plays))")
                }
                ForEach(Array(r.topArtists.dropFirst().prefix(4).enumerated()), id: \.offset) { i, a in
                    HStack { Text(verbatim: "\(i + 2)").monospacedDigit().opacity(0.6).frame(width: 24, alignment: .leading); Text(a.artist.name).fontWeight(.medium).lineLimit(1); Spacer(); Text("\(num(a.minutes)) \(w("minShort"))").monospacedDigit().opacity(0.7) }.font(.onest(17))
                }
            case .albums:
                kicker(w("topAlbums"))
                Spacer()
                if let a = r.topAlbums.first {
                    Cover(image: a.album.image, size: 230, radius: 18)
                    title(a.album.title)
                    sub("\(a.album.artist.name) · \(count("times", a.plays))")
                }
                HStack(spacing: 12) { ForEach(r.topAlbums.dropFirst().prefix(4), id: \.album.id) { Cover(image: $0.album.image, size: 68, radius: 10) } }
            case .sound:
                kicker(w("soundKicker"))
                if r.genres.isEmpty { Spacer(); title(w("soundEmpty")); sub(w("soundEmptyText")) }
                else {
                    title(genreName(r.genres[0]))
                    Spacer()
                    ForEach(r.genres.prefix(5), id: \.id) { g in meter(genreName(g), g.share, r.genres[0].share) }
                    if !r.moods.isEmpty { kicker(w("moodLabel")).padding(.top, 12); Text(r.moods.sorted { $0.score > $1.score }.prefix(3).map { w("mood.\($0.id)") }.joined(separator: " · ")).font(.onest(19, .medium)) }
                }
            case .discoveries:
                kicker(w("discKicker"))
                if r.newArtists == 0 { Spacer(); title(w("discEmpty")); sub(w("discEmptyText")) }
                else {
                    big(r.newArtists)
                    sub(word("newArtists", r.newArtists))
                    Spacer()
                    if r.discoveries.isEmpty { sub(w("discNoFav")) }
                    ForEach(r.discoveries.prefix(4), id: \.artist.id) { d in line(nil, d.artist.image, d.artist.name, w("discSince", ["day": short(d.firstHeard)]), count("times", d.plays), round: true) }
                }
            case .personality:
                kicker(w("personaKicker"))
                title(w("persona.\(r.personality.id).title"))
                sub("\(w("persona.\(r.personality.id).text", ["share": percent(share)])). \(w("peakHour", ["time": String(format: "%02d:00", r.personality.peakHour)]))")
                Spacer()
                hours
                HStack(spacing: 20) { stat(percent(r.personality.nightShare), w("trait.night")); stat(percent(r.personality.noveltyShare), w("trait.novelty")); stat(percent(r.personality.repeatShare), w("trait.repeat")); stat(percent(r.personality.waveShare), w("trait.wave")) }
            case .summary:
                StorySummary(r: r)
                Spacer(minLength: 12)
                HStack(spacing: 10) { action(w("share"), "square.and.arrow.up", true) { act(.share) }; action(w(r.playlistId == nil ? "savePlaylist" : "openPlaylist"), r.playlistId == nil ? "plus" : "music.note.list") { act(.playlist) } }
            case .wave:
                kicker(w("nextKicker"))
                Spacer()
                title(w("waveTitle", ["year": "\(r.year)"]))
                sub(w("waveText", ["year": "\(r.year)"]))
                action(w("waveStart"), "play.fill", true) { act(.wave) }.padding(.top, 10)
            case .more:
                kicker(w("moreKicker"))
                title(w("moreTitle"))
                Spacer()
                if let items = more?.items, !items.isEmpty {
                    ForEach(items.prefix(5)) { track($0, nil) }
                    HStack(spacing: 10) { action(w("morePlay"), "play.fill", true) { act(.playMore) }; action(w(more?.playlistId == nil ? "savePlaylist" : "openPlaylist"), more?.playlistId == nil ? "plus" : "music.note.list") { act(.saveMore) } }.padding(.top, 10)
                } else { sub(w(more == nil ? "moreLoading" : "moreEmpty")) }
            case .empty:
                kicker(w("rewind"))
                Spacer()
                title(w("emptyTitle"))
                sub(w("emptyText", ["year": "\(r.year)"]))
            }
        }
        .padding(.top, 10)
    }

    private var name: String { app.user?.name.split(separator: " ").first.map(String.init) ?? "" }
    private var share: Double { let p = r.personality; return ["night_owl": p.nightShare, "early_bird": p.morningShare, "explorer": p.noveltyShare, "loyal": p.repeatShare, "wave_rider": p.waveShare][p.id] ?? 0 }
    private var nonstop: String {
        let d = r.minutes / 1440, h = r.minutes % 1440 / 60
        if d >= 1 { return h > 0 ? w("and", ["a": count("days", d), "b": count("hours", h)]) : count("days", d) }
        return count("hours", max(1, Int((Double(r.minutes) / 60).rounded())))
    }
    private var months: some View {
        let peak = r.months.map(\.minutes).max() ?? 1
        return HStack(alignment: .bottom, spacing: 7) {
            ForEach(r.months, id: \.month) { m in
                VStack(spacing: 8) { Capsule().fill(.white.opacity(m.minutes == peak ? 1 : 0.45)).frame(height: max(6, 170 * Double(m.minutes) / Double(max(1, peak)))); Text(Self.letter(m.month)).font(.onest(12)).opacity(0.7) }.frame(maxWidth: .infinity)
            }
        }
        .frame(height: 200, alignment: .bottom).accessibilityElement().accessibilityLabel(w("monthsLabel"))
    }
    private var hours: some View {
        let peak = r.personality.hours.max() ?? 1
        return HStack(alignment: .center, spacing: 4) { ForEach(Array(r.personality.hours.enumerated()), id: \.offset) { i, v in Capsule().fill(.white.opacity(i == r.personality.peakHour ? 1 : 0.5)).frame(maxWidth: .infinity).frame(height: max(4, 130 * v / max(0.0001, peak))) } }.frame(height: 140).accessibilityHidden(true)
    }
    private static func letter(_ m: Int) -> String {
        let f = DateFormatter()
        f.locale = Words.shared.locale
        return f.veryShortStandaloneMonthSymbols[max(0, min(11, m - 1))]
    }

    // Куски слайдов
    private func kicker(_ s: String) -> some View { Text(s).font(.onest(16, .medium)).opacity(0.75) }
    private func big(_ n: Int) -> some View { Text(num(n)).font(.onest(92, .bold, relativeTo: .largeTitle)).tracking(-4).monospacedDigit().lineLimit(1).minimumScaleFactor(0.5) }
    private func title(_ s: String) -> some View { Text(s).font(.onest(38, .bold, relativeTo: .largeTitle)).tracking(-1).lineLimit(3).minimumScaleFactor(0.7).fixedSize(horizontal: false, vertical: true) }
    private func sub(_ s: String) -> some View { Text(s).font(.onest(19)).opacity(0.85).fixedSize(horizontal: false, vertical: true) }
    private func fact(_ v: String, _ label: String, _ more: String? = nil) -> some View {
        VStack(alignment: .leading, spacing: 2) { Text(v).font(.onest(28, .bold, relativeTo: .title)); Text(label).font(.onest(15)).opacity(0.75); if let more { Text(more).font(.onest(15)).opacity(0.75) } }.padding(.bottom, 6)
    }
    private func stat(_ v: String, _ label: String) -> some View { VStack(alignment: .leading, spacing: 2) { Text(v).font(.onest(21, .semibold)).monospacedDigit(); Text(label).font(.onest(13)).opacity(0.7) } }
    private func meter(_ name: String, _ v: Double, _ peak: Double) -> some View {
        VStack(alignment: .leading, spacing: 6) { HStack { Text(name).fontWeight(.medium); Spacer(); Text(percent(v)).monospacedDigit().opacity(0.75) }.font(.onest(17)); GeometryReader { g in Capsule().fill(.white).frame(width: g.size.width * v / max(0.001, peak)) }.frame(height: 5) }.padding(.bottom, 4)
    }
    private func line(_ n: Int?, _ image: ImageSet?, _ a: String, _ b: String, _ end: String, round: Bool = false) -> some View {
        HStack(spacing: 14) {
            if let n { Text(verbatim: "\(n)").font(.onest(20, .bold)).monospacedDigit().frame(width: 24) }
            Cover(image: image, size: n == 1 ? 76 : 54, radius: round ? 27 : 9)
            VStack(alignment: .leading, spacing: 2) { Text(a).font(.onest(n == 1 ? 21 : 17, .semibold)); Text(b).font(.onest(14)).opacity(0.75) }.lineLimit(1)
            Spacer(minLength: 0)
            Text(end).font(.onest(14)).monospacedDigit().opacity(0.75)
        }
    }
    private func track(_ x: Track, _ end: String?) -> some View { line(nil, x.album?.image, x.title, x.artistLine, end ?? "") }
    @ViewBuilder private func poster(_ x: Track, meta: String?) -> some View {
        Cover(image: x.album?.image, size: 260, radius: 20).shadow(color: .black.opacity(0.4), radius: 30, y: 16)
        title(x.title)
        sub(x.artistLine)
        if let meta { Text(meta).font(.onest(16)).opacity(0.75) }
    }
    private func action(_ s: String, _ symbol: String, _ solid: Bool = false, _ run: @escaping () -> Void) -> some View { Button(action: run) { Label(s, systemImage: symbol) }.buttonStyle(CapsuleButtonStyle(solid: solid)) }

    private func num(_ n: Int) -> String { n.formatted(.number.locale(Words.shared.locale)) }
    private func percent(_ v: Double) -> String { "\(Int((v * 100).rounded()))%" }
    private func word(_ k: String, _ n: Int) -> String { t("lib.rewind.word.\(k)", n: n) }
    private func count(_ k: String, _ n: Int) -> String { "\(num(n))\u{00a0}\(word(k, n))" }
    private func date(_ iso: String) -> Date { Format.date(iso) ?? (try? Date(String(iso.prefix(10)), strategy: .iso8601.year().month().day())) ?? .now }
    private func day(_ iso: String) -> String { date(iso).formatted(.dateTime.day().month(.wide).locale(Words.shared.locale)) }
    private func short(_ iso: String) -> String { date(iso).formatted(.dateTime.day().month(.abbreviated).locale(Words.shared.locale)) }
    private func time(_ iso: String) -> String { date(iso).formatted(.dateTime.hour().minute().locale(Words.shared.locale)) }
}
private func genreName(_ g: RewindGenre) -> String { genre(g.id) == g.id ? g.name : genre(g.id) }

/// Главное за год — и слайд, и картинка для друзей.
private struct StorySummary: View {
    var r: Rewind
    /// Картинке нужны уже загруженные обложки.
    var covers: [CGImage]?
    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text(r.complete ? w("rewindYear", ["year": "\(r.year)"]) : w("soFar")).font(.onest(16, .medium)).opacity(0.75)
            HStack(spacing: 10) {
                ForEach(Array(r.topAlbums.prefix(3).enumerated()), id: \.offset) { i, a in
                    if let covers { if covers.indices.contains(i) { Image(decorative: covers[i], scale: 1).resizable().aspectRatio(1, contentMode: .fit).clipShape(.rect(cornerRadius: 12)) } }
                    else { Cover(image: a.album.image, size: 96, radius: 12) }
                }
            }
            HStack(alignment: .top, spacing: 24) { top(w("sumArtists"), r.topArtists.prefix(5).map(\.artist.name)); top(w("sumTracks"), r.topTracks.prefix(5).map(\.track.title)) }
            HStack(alignment: .top, spacing: 24) {
                pair(r.minutes.formatted(.number.locale(Words.shared.locale)), w("sumMinutes"))
                if let g = r.genres.first { pair(genreName(g), w("sumGenre")) }
            }
            pair(w("persona.\(r.personality.id).title"), w("sumPersona"))
        }
    }
    private func top(_ s: String, _ items: [String]) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(s).font(.onest(14)).opacity(0.7)
            ForEach(Array(items.enumerated()), id: \.offset) { i, x in Text("\(i + 1)  \(x)").font(.onest(16, .semibold)).lineLimit(1) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
    private func pair(_ v: String, _ s: String) -> some View { VStack(alignment: .leading, spacing: 2) { Text(s).font(.onest(14)).opacity(0.7); Text(v).font(.onest(24, .bold)).lineLimit(1).minimumScaleFactor(0.7) }.frame(maxWidth: .infinity, alignment: .leading) }
}

/// Картинка 1080×1920.
@MainActor private enum StoryPicture {
    static func make(_ r: Rewind, name: String, app: AppModel) async -> URL? {
        var covers: [CGImage] = []
        for a in r.topAlbums.prefix(3) { if let u = a.album.image.flatMap({ app.url($0.large) }), let i = await Images.shared.load(u) { covers.append(i) } }
        let back: CGImage? = if let u = r.topAlbums.first?.album.image.flatMap({ app.url($0.small) }) { await Images.shared.backdrop(u) } else { nil }
        let view = ZStack {
            Color.black
            if let back { Image(decorative: back, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: 360, height: 640).clipped().saturation(1.5).overlay(.black.opacity(0.5)) }
            VStack(alignment: .leading) {
                Mark().fill(.white).frame(width: 34, height: 34)
                Spacer()
                StorySummary(r: r, covers: covers)
                Spacer()
                Text("DalyWave").font(.onest(15, .semibold)).opacity(0.8)
            }
            .padding(28)
        }
        .foregroundStyle(.white).frame(width: 360, height: 640)
        let render = ImageRenderer(content: view)
        render.scale = 3
        guard let image = render.cgImage, let data = Images.png(image) else { return nil }
        let file = URL.temporaryDirectory.appending(path: "DalyWave \(r.year).png")
        return (try? data.write(to: file)) == nil ? nil : file
    }
}

/// Карточка на главной, пока итоги не посмотрели.
struct RewindCard: View {
    @Environment(AppModel.self) private var app
    @State private var years: RewindYears?
    var body: some View {
        Group {
            if let y = years, y.open, y.season, !y.seen {
                NavigationLink(value: Route.rewind(y.current)) {
                    HStack(spacing: 14) {
                        VStack(alignment: .leading, spacing: 4) { Text(t("components.rewind.Card.kicker")).font(.caption2).opacity(0.75); Text(t("components.rewind.Card.ready", ["year": "\(y.current)"])).font(.onest(19, .semibold)).multilineTextAlignment(.leading) }
                        Spacer(minLength: 0)
                        Image(systemName: "play.fill").font(.system(size: 17)).foregroundStyle(.black).frame(width: 46, height: 46).background(.white, in: .circle)
                    }
                    .foregroundStyle(.white).padding(18).frame(minHeight: 96).background { WaveView(layout: .card) }.clipShape(.rect(cornerRadius: 22)).contentShape(.rect)
                }
                .buttonStyle(.quiet).screenPadding().environment(\.colorScheme, .dark)
            }
        }
        .task(id: app.router.immersive) { years = try? await app.core.get("/api/rewind") }
    }
}

/// Итоги прошлых лет — и нынешнего, когда его карточку уже посмотрели.
struct RewindYearsRow: View {
    @Environment(AppModel.self) private var app
    @State private var years: [Int] = []
    var body: some View {
        Group {
            if !years.isEmpty {
                Menu { ForEach(years, id: \.self) { y in Button(String(y)) { app.router.go(.rewind(y)) } } } label: {
                    HStack(spacing: 14) { Image(systemName: "sparkles.rectangle.stack").font(.system(size: 18)).foregroundStyle(Ink.text2).frame(width: 26); Text(t("components.rewind.Card.kicker")).foregroundStyle(Ink.text1); Spacer(minLength: 0) }.contentShape(.rect)
                }
                .menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden)
            }
        }
        .task { if let y: RewindYears = try? await app.core.get("/api/rewind") { years = y.years.filter { $0.minutes > 0 && ($0.year != y.current || y.open) }.map(\.year).sorted(by: >) } }
    }
}
