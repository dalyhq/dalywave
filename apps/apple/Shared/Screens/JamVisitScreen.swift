import SwiftUI

/// «Слушать вместе» у друга: что играет у него, общая очередь, свои треки и тот же звук у себя.
struct JamVisitScreen: View {
    var code: String
    @Environment(AppModel.self) private var app
    @State private var visit: JamVisit?
    private let key = "pages.jam._code."

    var body: some View {
        ZStack {
            if let visit {
                switch visit.phase {
                case .loading: Spinner()
                case .ended, .removed:
                    let removed = visit.phase == .removed
                    EmptyState(symbol: "person.2.wave.2", title: t(key + (removed ? "removedTitle" : "endedTitle")), text: t(key + (removed ? "removedText" : "endedText")))
                case .join: JamJoinView(visit: visit)
                case .inside: JamRoom(visit: visit)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity).background(Ink.ink1)
        .task { [app] in
            guard visit == nil else { return }
            let v = JamVisit(code: code, server: app.server.url, core: app.core)
            v.onError = { [weak app] in app?.show("pages.jam._code." + $0, error: true) }
            v.onListen = { [weak app] in app?.player.pause() }
            visit = v
            await v.start()
        }
        .onDisappear { visit?.close(); visit = nil }
        // Включили свою музыку — чужая замолкает
        .onChange(of: app.player.isPlaying) { if $1, let visit, visit.listening != .off { Task { await visit.toggleListen() } } }
    }
}

private struct JamJoinView: View {
    var visit: JamVisit
    @Environment(AppModel.self) private var app
    @State private var name = ""
    private let key = "pages.jam._code."
    var body: some View {
        let i = visit.invite
        ScrollView {
            VStack(spacing: 14) {
                Avatar(name: i?.hostName ?? "?", url: i?.hostAvatar, size: 96)
                Text(t(key + "invite", ["name": i?.hostName ?? ""])).font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1).padding(.top, 6)
                Text(t(key + "inviteText")).font(.onest(16)).foregroundStyle(Ink.text2)
                if let x = i?.current { JamLine(track: x) { PlayingBars(playing: true, color: Accent.of(app.player.now.wave.settings.mood)) }.padding(.vertical, 6) }
                TextField(t(key + "namePlaceholder"), text: $name).textFieldStyle(.plain).font(.onest(17)).padding(.horizontal, 18).frame(height: 52).background(Ink.fill1, in: .capsule).onSubmit(join).accessibilityLabel(t(key + "nameLabel"))
                Button(t(key + "join"), action: join).buttonStyle(.solid).disabled(visit.busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .multilineTextAlignment(.center).frame(maxWidth: 400).padding(.horizontal, 24).padding(.vertical, 90).frame(maxWidth: .infinity)
        }
        .onAppear { name = i?.memberName ?? app.user?.name ?? "" }
    }
    private func join() { Task { await visit.join(name) } }
}

private struct JamRoom: View {
    var visit: JamVisit
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var q = ""
    @State private var found: [JamTrack]?
    @State private var beat = 0
    private let key = "pages.jam._code."

    var body: some View {
        let wide = width == .regular, row = wide ? AnyLayout(HStackLayout(alignment: .top, spacing: 48)) : AnyLayout(VStackLayout(spacing: 30))
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(visit.view?.hostName ?? visit.invite?.hostName ?? "").font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
                        Text("\(t(key + "title")) · \(t("jam.guests", n: visit.view?.guests.count ?? 0, ["n": "\(visit.view?.guests.count ?? 0)"]))").font(.caption2).foregroundStyle(Ink.text3)
                    }
                    .lineLimit(1)
                    Spacer(minLength: 0)
                    Button(t(key + "leave")) { Task { await visit.leave(); app.router.back() } }.buttonStyle(.soft)
                }
                row {
                    now.frame(width: wide ? 320 : nil)
                    VStack(alignment: .leading, spacing: 26) { add; waiting; next }.frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .screenPadding().padding(.top, Sidebar.mac ? 72 : 60).padding(.bottom, 24)
        }
        .task(id: q) {
            let text = q.trimmingCharacters(in: .whitespaces)
            guard text.count > 1 else { found = nil; return }
            try? await Task.sleep(for: .milliseconds(350))
            guard !Task.isCancelled else { return }
            if let items = try? await visit.search(text), !Task.isCancelled { found = items }
        }
    }

    private var now: some View {
        let n = visit.now, current = n?.current, skip = visit.view?.skip
        return VStack(spacing: 6) {
            Cover(image: current?.track.image, radius: 18).aspectRatio(1, contentMode: .fit).frame(maxWidth: 320)
                .overlay { GeometryReader { g in ForEach(visit.hearts) { FlyingHeart(heart: $0).position(x: g.size.width * $0.x, y: g.size.height * 0.8) } } }.padding(.bottom, 12)
            Text(current?.track.fullTitle ?? t(key + "silence")).font(.onest(22, .bold, relativeTo: .title2)).foregroundStyle(Ink.text1).lineLimit(2)
            Text(current?.track.artistLine ?? t(key + "silenceText", ["name": visit.view?.hostName ?? ""])).font(.onest(16)).foregroundStyle(Ink.text2).lineLimit(2)
            if let by = current?.addedBy { Text(t(key + "addedBy", ["name": by])).font(.caption2).foregroundStyle(Ink.text3) }
            if let n, current != nil {
                TimelineView(.periodic(from: .now, by: 0.5)) { c in
                    let ms = visit.positionMs(at: c.date)
                    VStack(spacing: 6) {
                        GeometryReader { g in ZStack(alignment: .leading) { Capsule().fill(Ink.fill3); Capsule().fill(Ink.text1).frame(width: g.size.width * CGFloat(ms) / CGFloat(max(1, n.durationMs))) } }.frame(height: 4)
                        HStack { Text(Format.clock(ms)); Spacer(); Text(!n.live ? t(key + "hostAway") : !n.playing ? t(key + "paused") : ""); Spacer(); Text(Format.clock(n.durationMs)) }.font(.onest(12)).monospacedDigit().foregroundStyle(Ink.text3)
                    }
                }
                .padding(.top, 10).accessibilityElement(children: .combine).accessibilityLabel(t(key + "position"))
            }
            HStack(alignment: .top, spacing: 0) {
                action("heart", t(key + "like"), on: false) { beat += 1; Task { await visit.react() } }.symbolEffect(.bounce, value: beat)
                action("forward.end", (skip?.votes ?? 0) > 0 ? t(key + "skipVotes", ["n": "\(skip!.votes)", "of": "\(skip!.needed)"]) : t(key + "skip"), on: skip?.voted == true) { Task { await visit.skip() } }.disabled(skip?.voted == true)
                if visit.view?.settings.guestsCanListen == true { action("headphones", t(key + listening), on: visit.listening != .off) { Task { await visit.toggleListen() } } }
            }
            .disabled(current == nil).padding(.top, 14)
        }
        .multilineTextAlignment(.center)
    }
    private var listening: String { switch visit.listening { case .off: "listenHere"; case .loading: "connecting"; case .on: "listeningHere"; case .unavailable: "notReady" } }
    private func action(_ symbol: String, _ title: String, on: Bool, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            VStack(spacing: 8) { Image(systemName: symbol).font(.system(size: 22)).frame(height: 26); Text(title).font(.caption2).lineLimit(2) }
                .foregroundStyle(on ? Accent.of(app.player.now.wave.settings.mood) : Ink.text1).frame(maxWidth: .infinity, minHeight: 60).contentShape(.rect)
        }
        .buttonStyle(.quiet)
    }

    @ViewBuilder private var add: some View {
        if visit.view?.settings.guestsCanAdd == true {
            VStack(alignment: .leading, spacing: 8) {
                Text(t(key + "addTitle")).font(.section).foregroundStyle(Ink.text1)
                HStack(spacing: 10) {
                    Image(systemName: "magnifyingglass").foregroundStyle(Ink.text3)
                    TextField(t(key + "searchPlaceholder"), text: $q).textFieldStyle(.plain).foregroundStyle(Ink.text1)
                    if !q.isEmpty { Button { q = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Ink.text3) }.buttonStyle(.quiet).accessibilityLabel(t("pages.describe.clear")) }
                }
                .font(.onest(16)).padding(.horizontal, 16).frame(height: 46).background(Ink.fill1, in: .capsule)
                if let found {
                    if found.isEmpty { Text(t(key + "nothingFound")).font(.onest(15)).foregroundStyle(Ink.text3).padding(.vertical, 8) }
                    ForEach(found, id: \.id) { x in
                        JamLine(track: x) {
                            switch visit.mark(x.id) {
                            case .queued: Label(t(key + "inQueue"), systemImage: "checkmark").font(.caption2).foregroundStyle(Ink.text3)
                            case .pending: Label(t(key + "waiting"), systemImage: "hourglass").font(.caption2).foregroundStyle(Ink.text3)
                            case nil: Button { put(x) } label: { Image(systemName: "plus").font(.system(size: 18, weight: .medium)).foregroundStyle(Ink.text1).frame(width: 44, height: 44) }.buttonStyle(.quiet).disabled(visit.busy).accessibilityLabel(t(key + "add"))
                            }
                        }
                    }
                }
            }
        } else if visit.view != nil { Text(t(key + "addingOff")).font(.onest(15)).foregroundStyle(Ink.text3) }
    }
    private func put(_ x: JamTrack) {
        Task { if let queued = await visit.add(x) { app.show(key + (queued ? "added" : "sentForApproval"), ["title": x.title], icon: "check") } }
    }

    @ViewBuilder private var waiting: some View {
        let mine = visit.view?.mine.filter { $0.status == .pending } ?? []
        if !mine.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Text(t(key + "yourWaiting")).font(.section).foregroundStyle(Ink.text1)
                ForEach(mine, id: \.id) { JamLine(track: $0.track, text: t(key + "waitingHost")) { EmptyView() } }
            }
        }
    }
    private var next: some View {
        let queue = visit.now?.queue ?? []
        return VStack(alignment: .leading, spacing: 4) {
            Text(t(key + "next")).font(.section).foregroundStyle(Ink.text1)
            if queue.isEmpty { Text(t(key + "queueEmpty")).font(.onest(15)).foregroundStyle(Ink.text3).padding(.vertical, 8) }
            ForEach(Array(queue.enumerated()), id: \.offset) { _, item in
                JamLine(track: item.track, text: item.addedBy.map { "\(item.track.artistLine) · \(t(key + "addedBy", ["name": $0]))" }) { EmptyView() }
            }
        }
    }
}

private struct JamLine<Tail: View>: View {
    var track: JamTrack
    var text: String?
    @ViewBuilder var tail: Tail
    var body: some View {
        HStack(spacing: 12) {
            Cover(image: track.image, size: 48, radius: 8)
            VStack(alignment: .leading, spacing: 2) {
                Text(track.fullTitle).font(.rowTitle).foregroundStyle(Ink.text1)
                Text(text ?? track.artistLine).font(.caption2).foregroundStyle(Ink.text3)
            }
            .lineLimit(1).multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            tail
        }
        .frame(minHeight: 60)
    }
}

/// Сердце с именем всплывает над обложкой.
private struct FlyingHeart: View {
    var heart: JamVisit.Heart
    @State private var up = false
    var body: some View {
        VStack(spacing: 2) { Image(systemName: "heart.fill").font(.system(size: 30)); Text(heart.name).font(.onest(12, .semibold)) }
            .foregroundStyle(.white).shadow(color: .black.opacity(0.5), radius: 6).offset(y: up ? -150 : 0).opacity(up ? 0 : 1)
            .onAppear { withAnimation(.easeOut(duration: 2.1)) { up = true } }.accessibilityHidden(true)
    }
}
