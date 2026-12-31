import SwiftUI

// Окна про один трек: почему он, что с ним не так, таймер сна, чужая ссылка.

/// Общий вид небольшого окна.
struct SheetPage<Content: View>: View {
    var title: String
    var detents: Set<PresentationDetent> = [.medium, .large]
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) { Text(title).font(.section).foregroundStyle(Ink.text1).accessibilityAddTraits(.isHeader); content }
                .frame(maxWidth: .infinity, alignment: .leading).padding(20).padding(.top, 6)
        }
        .scrollBounceBehavior(.basedOnSize).presentationDetents(detents).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }
}

struct WhySheet: View {
    var track: Track
    @Environment(AppModel.self) private var app
    @State private var why: WhyTrack?
    @State private var failed = false
    private static let symbols: [String: String] = ["liked": "heart", "similar": "waveform", "artist": "person", "genre": "guitars", "new": "sparkles", "friends": "person.2", "history": "clock"]
    var body: some View {
        SheetPage(title: t("components.music.WhyTrack.title")) {
            HStack(spacing: 14) {
                Cover(image: track.album?.image, size: 56, radius: 10)
                VStack(alignment: .leading, spacing: 2) { Text(track.fullTitle).font(.rowTitle).foregroundStyle(Ink.text1); Text(track.artistLine).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1)
            }
            if let why {
                ForEach(Array(why.lines.enumerated()), id: \.offset) { _, l in
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Image(systemName: Self.symbols[l.kind.rawValue] ?? "circle.fill").font(.system(size: Self.symbols[l.kind.rawValue] == nil ? 5 : 15)).foregroundStyle(.tint).frame(width: 20)
                        Text(l.text).font(.onest(16)).foregroundStyle(Ink.text1)
                    }
                }
            } else if failed { Text(t("components.music.WhyTrack.failed")).font(.onest(15)).foregroundStyle(Ink.text2) }
            else { Spinner().frame(maxWidth: .infinity).padding(20) }
        }
        .task {
            do { why = try await app.core.get("/api/wave/why?trackId=\(track.id)" + (app.player.now.wave.session.map { "&sessionId=\($0.query)" } ?? "")) } catch { failed = true }
        }
    }
}

struct ReportSheet: View {
    var track: Track
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var reason: WrongRecordingReason?
    @State private var comment = ""
    @State private var busy = false
    private let key = "components.music.ReportRecording."
    var body: some View {
        SheetPage(title: t(key + "title")) {
            VStack(spacing: 0) {
                ForEach([WrongRecordingReason.wrongSong, .wrongVersion, .badQuality, .cut], id: \.self) { r in
                    Button { reason = r } label: {
                        HStack { Text(t(key + "reason.\(r.rawValue)")).font(.onest(17)); Spacer(); if reason == r { Image(systemName: "checkmark").fontWeight(.semibold) } }.foregroundStyle(Ink.text1).frame(minHeight: 48).contentShape(.rect)
                    }
                    .buttonStyle(.quiet).accessibilityAddTraits(reason == r ? .isSelected : [])
                }
            }
            TextField(t(key + "comment"), text: $comment, axis: .vertical).textFieldStyle(.plain).font(.onest(16)).lineLimit(1...4).padding(16).background(Ink.fill2, in: .rect(cornerRadius: 18))
            Button(t(key + "send"), action: send).buttonStyle(.solid).disabled(reason == nil || busy)
        }
    }
    private func send() {
        guard let reason else { return }
        busy = true
        Task {
            do {
                try await app.core.run("POST", "/api/tracks/\(track.id)/wrong-recording", ["reason": .string(reason.rawValue), "comment": comment.trimmed.isEmpty ? .null : .string(String(comment.trimmed.prefix(500)))])
                dismiss()
                app.show(key + "thanks", icon: "check")
            } catch { app.show(key + ((error as? CoreError)?.status == 409 ? "notReady" : "failed"), error: true); busy = false }
        }
    }
}

/// «Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет.
struct ProblemSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var busy = false
    private let key = "components.settings.Problem."
    var body: some View {
        SheetPage(title: t(key + "title")) {
            TextField(t(key + "hint"), text: $text, axis: .vertical).textFieldStyle(.plain).font(.onest(16)).lineLimit(5...10).padding(16).background(Ink.fill2, in: .rect(cornerRadius: 18)).accessibilityLabel(t(key + "what"))
            Text(t(key + (app.me?.problems == .developers && app.account?.shareProblems != false ? "toDevelopers" : "toAdmin"))).font(.caption2).foregroundStyle(Ink.text3)
            Button(t(key + "send"), action: send).buttonStyle(.solid).disabled(text.trimmed.isEmpty || busy)
        }
    }
    private func send() {
        busy = true
        let v = ProcessInfo.processInfo.operatingSystemVersion
        #if os(macOS)
        let system = "macOS \(v.majorVersion).\(v.minorVersion)"
        #else
        let system = "iOS \(v.majorVersion).\(v.minorVersion)"
        #endif
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
        Task {
            do {
                try await app.core.run("POST", "/api/problems", ["text": .string(String(text.trimmed.prefix(2000))), "app": .string(version), "system": .string(system)])
                dismiss()
                app.show(key + "sent", icon: "check")
            } catch { app.show(key + "failed", error: true); busy = false }
        }
    }
}

struct SleepSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        let s = app.player.sleep
        SheetPage(title: t("sound.sleep"), detents: [.height(s.timer == nil ? 486 : 546)]) {
            VStack(spacing: 0) {
                if let ends = s.endsAtMs {
                    TimelineView(.periodic(from: .now, by: 1)) { c in line(t("sound.sleepLeft", ["time": Format.clock(max(0, Int(ends - c.date.timeIntervalSince1970 * 1000)))]), dim: true) }
                }
                ForEach([5, 10, 15, 30, 45], id: \.self) { m in pick(t("sound.minutes", ["n": "\(m)"]), ["mode": "minutes", "ms": .number(Double(m * 60_000))]) }
                pick(t("sound.hour"), ["mode": "minutes", "ms": 3_600_000])
                pick(t("sound.endOfTrack"), ["mode": "track"])
                if s.timer != nil { pick(t("sound.sleepOff"), .null) }
            }
        }
    }
    private func pick(_ name: String, _ timer: JSON) -> some View { Button { app.player.sleep(timer); dismiss() } label: { line(name) }.buttonStyle(.quiet) }
    private func line(_ s: String, dim: Bool = false) -> some View { Text(s).font(.onest(17)).monospacedDigit().foregroundStyle(dim ? Ink.text3 : Ink.text1).frame(maxWidth: .infinity, minHeight: 50, alignment: .leading).contentShape(.rect) }
}

/// Ссылка из Spotify, Apple Music, YouTube и других: нашли у себя — слушаем.
struct LinkSheet: View {
    var url: String
    @Environment(AppModel.self) private var app
    @State private var found: ResolvedLink?
    @State private var problem: String?
    private let key = "components.music.SharedLink."
    var body: some View {
        SheetPage(title: t(key + "title"), detents: [.medium]) {
            if let x = found?.track {
                head(x.album?.image, x.fullTitle, x.artistLine)
                Button { app.player.play([x], from: PlayFrom(type: .library, title: x.title)); app.router.sheet = nil } label: { Label(t(key + "play"), systemImage: "play.fill") }.buttonStyle(.solid)
                HStack(spacing: 10) {
                    let liked = app.library.isLiked(x)
                    Button { app.player.like(x) } label: { Label(t(key + (liked ? "liked" : "like")), systemImage: liked ? "heart.fill" : "heart") }.buttonStyle(CapsuleButtonStyle(solid: false))
                    Button { app.router.sheet = .addToPlaylist([x]) } label: { Label(t(key + "toPlaylist"), systemImage: "text.badge.plus") }.buttonStyle(CapsuleButtonStyle(solid: false))
                }
            } else if let a = found?.album {
                head(a.image, a.title, a.artist.name)
                Button(t(key + "openAlbum")) { app.router.go(.album(a.id)) }.buttonStyle(.solid)
            } else if let problem { EmptyState(symbol: "link", title: t(key + "error." + problem), text: t(key + "errorText." + problem)) { EmptyView() } }
            else { HStack(spacing: 14) { Spinner(); Text(t(key + "looking")).font(.onest(16)).foregroundStyle(Ink.text2) }.frame(maxWidth: .infinity).padding(32) }
        }
        .task {
            do {
                let l: ResolvedLink = try await app.core.api("POST", "/api/resolve-link", ["url": .string(url)])
                // Артист и плейлист открываются сразу: в окне им показывать нечего
                if let a = l.artist, l.track == nil, l.album == nil { app.router.go(.artist(a.id)) }
                else if let p = l.playlistId { app.router.go(.playlist(p)) }
                else if l.track == nil, l.album == nil { problem = "not_found" }
                else { found = l }
            } catch { let e = error as? CoreError; problem = ["unsupported_link", "not_found"].contains(e?.code) ? e?.code : e?.status == 404 ? "not_found" : "network" }
        }
    }
    private func head(_ image: ImageSet?, _ title: String, _ sub: String) -> some View {
        HStack(spacing: 16) {
            Cover(image: image, size: 88, radius: 12)
            VStack(alignment: .leading, spacing: 4) { Text(title).font(.onest(20, .semibold)).foregroundStyle(Ink.text1).lineLimit(2); Text(sub).font(.onest(15)).foregroundStyle(Ink.text2).lineLimit(1) }
        }
    }
}
