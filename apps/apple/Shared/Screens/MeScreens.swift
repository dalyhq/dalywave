import SwiftUI

// Мои экраны: история, вкус, уведомления.

// MARK: история

struct HistoryScreen: View {
    @Environment(AppModel.self) private var app
    @State private var items: [HistoryItem] = []
    @State private var cursor: String?
    @State private var loaded = false
    @State private var asking = false
    @State private var picking = false
    @State private var error: CoreError?
    @State private var query = ""
    @State private var before: Date?
    @State private var days: [HistoryDay] = []

    private struct Key: Hashable { var q: String; var before: Date? }
    private var grouped: [(Date, [HistoryItem])] {
        let c = Calendar.current
        return Dictionary(grouping: items) { c.startOfDay(for: Format.date($0.startedAt) ?? .now) }.sorted { $0.key > $1.key }
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if loaded, items.isEmpty, query.isEmpty, before == nil {
                    EmptyState(symbol: "clock", title: t("pages.history.empty"), text: t("pages.history.emptyText")) { Button(t("wave.title")) { app.player.startWave() }.buttonStyle(.soft) }
                } else {
                    SearchLine(text: $query, prompt: t("pages.history.search")).screenPadding().padding(.bottom, 6)
                    if let before {
                        Button { self.before = nil } label: { Label(t("pages.history.until", ["day": Format.day(before)]), systemImage: "xmark").labelStyle(.titleAndIcon) }.buttonStyle(.soft).screenPadding().padding(.top, 8).accessibilityHint(t("pages.history.resetDay"))
                    }
                    if loaded, items.isEmpty { EmptyState(symbol: "magnifyingglass", title: t("pages.history.nothing"), text: query.isEmpty ? nil : t("pages.history.nothingFor", ["q": query])) { EmptyView() } }
                    ForEach(grouped, id: \.0) { day, list in
                        SectionTitle(title(day)).screenPadding().padding(.top, 24).padding(.bottom, 8)
                        ForEach(Array(list.enumerated()), id: \.element.id) { i, item in
                            TrackLine(tracks: list.map(\.track), index: i, source: PlayFrom(type: .library, id: "history", title: t("pages.history.title")))
                                .contextMenu { TrackMenu(track: item.track); Section { Button(t("pages.history.hide"), systemImage: "eye.slash", role: .destructive) { hide(item) } } }
                        }
                    }
                    if cursor != nil { Spinner().frame(maxWidth: .infinity).padding(24).onAppear { Task { await more() } } }
                }
                if let error, items.isEmpty { ErrorView(error: error) { await load() } }
                else if !loaded { Spinner().frame(maxWidth: .infinity).padding(40) }
            }
            .padding(.bottom, 24)
        }
        .screenBar(t("pages.history.title")) {
            if !items.isEmpty {
                Menu {
                    Button(t("pages.history.jump"), systemImage: "calendar") { picking = true }
                    Button(t("pages.history.clear"), systemImage: "trash", role: .destructive) { asking = true }
                } label: { Image(systemName: "ellipsis").foregroundStyle(Ink.text1) }.accessibilityLabel(t("common.more")).tint(Ink.text1)
            }
        }
        .task(id: Key(q: query, before: before)) {
            if loaded { try? await Task.sleep(for: .milliseconds(250)) }
            if !Task.isCancelled { await load() }
        }
        .task { days = (try? await app.core.get("/api/me/history/days?offsetMin=\(TimeZone.current.secondsFromGMT() / 60)", as: HistoryDays.self))?.days ?? [] }
        .sheet(isPresented: $picking) { DayPicker(days: days) { before = $0 } }
        .alert(t("pages.history.clearTitle"), isPresented: $asking) {
            Button(t("pages.history.clear"), role: .destructive) { clear() }
            Button(t("common.cancel"), role: .cancel) {}
        } message: { Text(t("pages.history.clearText")) }
    }

    private func title(_ d: Date) -> String {
        Calendar.current.isDateInToday(d) ? t("pages.history.today") : Calendar.current.isDateInYesterday(d) ? t("pages.history.yesterday") : Format.day(d)
    }
    private func path(_ c: String?) -> String {
        var p = "/api/me/history?limit=50"
        if !query.isEmpty { p += "&q=" + query.query }
        // «По день» включает и сам день
        if let before, let next = Calendar.current.date(byAdding: .day, value: 1, to: Calendar.current.startOfDay(for: before)) { p += "&before=" + next.formatted(.iso8601).query }
        if let c { p += "&cursor=" + c.query }
        return p
    }
    private func load() async {
        do {
            let p: HistoryPage = try await app.core.get(path(nil))
            guard !Task.isCancelled else { return }
            (items, cursor, error, loaded) = (p.items, p.nextCursor, nil, true)
        } catch { if !Task.isCancelled { (self.error, loaded) = (error as? CoreError, true) } }
    }
    private func more() async {
        guard let c = cursor, let p: HistoryPage = try? await app.core.get(path(c)), c == cursor else { return }
        items += p.items
        cursor = p.nextCursor
    }
    private func hide(_ i: HistoryItem) {
        let before = items
        items.removeAll { $0.id == i.id }
        Task { do { try await app.core.run("DELETE", "/api/me/history/\(i.id)"); app.show("pages.history.hidden", icon: "check") } catch { items = before; app.show("pages.history.hideFailed", error: true) } }
    }
    private func clear() {
        Task { do { try await app.core.run("DELETE", "/api/me/history"); (items, cursor) = ([], nil); app.show("pages.history.cleared", icon: "check") } catch { app.show("pages.history.clearFailed", error: true) } }
    }
}

private struct DayPicker: View {
    var days: [HistoryDay]
    var pick: (Date) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var day = Date.now
    var body: some View {
        VStack(spacing: 8) {
            DatePicker(t("pages.history.jump"), selection: $day, in: (days.map(\.day).min().flatMap(Self.date) ?? .distantPast)...Date.now, displayedComponents: .date).datePickerStyle(.graphical).labelsHidden()
            Button(t("pages.history.jump")) { pick(day); dismiss() }.buttonStyle(.solid)
        }
        .padding(20).presentationDetents([.height(480)]).presentationDragIndicator(.visible).presentationBackground(Ink.sheetSolid)
    }
    private static func date(_ s: String) -> Date? { try? Date(s, strategy: .iso8601.year().month().day()) }
}

// MARK: вкус

struct TasteScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var width
    @State private var version = 0
    @State private var blocked: [BlockedItem] = []
    @State private var asking = false
    private static let tones = ["#8b7bff", "#ff6f9c", "#ffb057", "#4fc3b0", "#5aa7ff", "#c98bff"].map { Color(hex: $0)! }

    var body: some View {
        RemoteView(path: "/api/taste", version: version) { (o: TasteOverview, _) in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 34) {
                    if o.facets.isEmpty { EmptyState(symbol: "circle.hexagongrid", title: t("pages.taste.emptyTitle"), text: t("pages.taste.emptyText")) { EmptyView() } }
                    else { facets(o) }
                    month(o.stats)
                    refused
                    Button(t("pages.taste.reset"), role: .destructive) { asking = true }.buttonStyle(.quiet).foregroundStyle(Ink.danger).font(.onest(16, .medium)).frame(minHeight: 44).screenPadding()
                }
                .padding(.top, 6).padding(.bottom, 24)
            }
        }
        .screenBar(t("pages.taste.title"))
        .task { blocked = (try? await app.core.get("/api/library/blocked", as: BlockedList.self))?.items ?? [] }
        .alert(t("pages.taste.resetSure"), isPresented: $asking) {
            Button(t("pages.taste.resetBtn"), role: .destructive) { run("POST", "/api/taste/reset", ["confirm": true], done: "pages.taste.resetDone") }
            Button(t("common.cancel"), role: .cancel) {}
        } message: { Text(t("pages.taste.resetDesc")) }
    }

    @ViewBuilder private func facets(_ o: TasteOverview) -> some View {
        VStack(alignment: .leading, spacing: 18) {
            GeometryReader { g in
                HStack(spacing: 3) {
                    ForEach(Array(o.facets.enumerated()), id: \.element.id) { i, f in
                        RoundedRectangle(cornerRadius: 3).fill(Self.tones[i % Self.tones.count].opacity(1 - f.damped * 0.7)).frame(width: max(4, (g.size.width - Double(o.facets.count - 1) * 3) * f.share))
                    }
                }
            }
            .frame(height: 12).accessibilityHidden(true)
            ForEach(Array(o.facets.enumerated()), id: \.element.id) { i, f in
                HStack(spacing: 14) {
                    ZStack(alignment: .bottomTrailing) {
                        Cover(image: f.examples.first?.album?.image, size: 60, radius: 12)
                        Circle().fill(Self.tones[i % Self.tones.count]).frame(width: 12, height: 12).overlay(Circle().stroke(Ink.ink1, lineWidth: 2.5)).offset(x: 3, y: 3)
                    }
                    VStack(alignment: .leading, spacing: 3) {
                        Text(f.label).font(.rowTitle).foregroundStyle(Ink.text1)
                        Text(f.artists.prefix(3).map(\.name).joined(separator: ", ")).font(.caption2).foregroundStyle(Ink.text3)
                    }
                    .lineLimit(1)
                    Spacer(minLength: 0)
                    Text("\(Int((f.share * 100).rounded()))%").font(.onest(15, .medium)).monospacedDigit().foregroundStyle(Ink.text2)
                    Menu {
                        if let x = f.examples.first { Button(t("components.taste.FacetCard.listen"), systemImage: "play") { app.player.startWave(seed: ["type": "track", "id": .string(x.id)], title: f.label) } }
                        if let d = f.damperId { Button(t("components.taste.FacetCard.undo"), systemImage: "arrow.uturn.backward") { run("DELETE", "/api/taste/dampers/\(d)", done: "pages.taste.undoDone") } }
                        else { Button(t("components.taste.FacetCard.lessBtn"), systemImage: "minus.circle") { run("POST", "/api/taste/facets/\(f.id)/less", done: "pages.taste.lessDone", ["label": f.label]) } }
                    } label: { Image(systemName: "ellipsis").foregroundStyle(Ink.text3).frame(width: 36, height: 44) }.accessibilityLabel(t("common.more"))
                }
                .opacity(f.damperId == nil ? 1 : 0.55)
            }
        }
        .screenPadding()
    }

    @ViewBuilder private func month(_ s: ListeningStats) -> some View {
        if s.plays == 0 { Text(t("pages.taste.noPlays")).font(.onest(15)).foregroundStyle(Ink.text3).screenPadding() }
        else {
            VStack(alignment: .leading, spacing: 4) {
                let start = Format.date(s.since)?.addingTimeInterval(2 * 86_400) ?? .now
                Text(start.formatted(.dateTime.month(.wide).locale(Words.shared.locale)).capitalized(with: Words.shared.locale)).font(.section).foregroundStyle(Ink.text1)
                Text("\(s.minutes / 60) \(t("pages.taste.h")) \(s.minutes % 60) \(t("pages.taste.min"))").font(.onest(40, .bold, relativeTo: .largeTitle)).foregroundStyle(Ink.text1)
                Text([Format.count(s.tracks, "track"), Format.count(s.artists, "artist")].joined(separator: " · ")).font(.caption2).foregroundStyle(Ink.text3)
            }
            .screenPadding()
            if !s.topArtists.isEmpty { ShelfRow(title: t("pages.taste.topArtists")) { ForEach(s.topArtists, id: \.artist.id) { ArtistCard(artist: $0.artist, size: width == .compact ? 120 : 148) } } }
            if !s.topGenres.isEmpty {
                VStack(alignment: .leading, spacing: 12) {
                    SectionTitle(t("pages.taste.topGenres"))
                    ForEach(s.topGenres, id: \.id) { g in
                        HStack { Text(genre(g.id) == g.id ? g.name : genre(g.id)).font(.onest(16)).foregroundStyle(Ink.text1); Spacer(); Text("\(Int((g.share * 100).rounded()))%").font(.onest(15)).monospacedDigit().foregroundStyle(Ink.text3) }
                    }
                }
                .screenPadding()
            }
        }
    }

    @ViewBuilder private var refused: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionTitle(t("pages.taste.blocked"))
            if blocked.isEmpty { Text(t("pages.taste.blockedEmpty")).font(.onest(15)).foregroundStyle(Ink.text3) }
            ForEach(blocked, id: \.id) { b in
                HStack(spacing: 12) {
                    Cover(image: b.track?.album?.image ?? b.artist?.image, size: 44, radius: b.kind == .artist ? 22 : 8)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(b.track?.title ?? b.artist?.name ?? "").font(.rowTitle).foregroundStyle(Ink.text1)
                        Text(b.track?.artistLine ?? t("pages.taste.artist")).font(.caption2).foregroundStyle(Ink.text3)
                    }
                    .lineLimit(1)
                    Spacer(minLength: 0)
                    Button { unblock(b) } label: { Image(systemName: "xmark").foregroundStyle(Ink.text3).frame(width: 40, height: 44) }.buttonStyle(.quiet).accessibilityLabel(t("pages.taste.unblock"))
                }
            }
        }
        .screenPadding()
    }

    private func unblock(_ b: BlockedItem) {
        blocked.removeAll { $0.id == b.id && $0.kind == b.kind }
        run("DELETE", "/api/library/blocked/\(b.kind.rawValue)/\(b.id)", done: "pages.taste.unblocked", ["name": b.track?.title ?? b.artist?.name ?? ""])
    }
    private func run(_ method: String, _ path: String, _ body: JSON = .null, done: String, _ args: [String: String] = [:]) {
        Task { do { try await app.core.run(method, path, body); version += 1; app.show(done, args, icon: "check") } catch { app.show("pages.taste.failed", error: true) } }
    }
}

// MARK: уведомления

struct NotificationsScreen: View {
    @Environment(AppModel.self) private var app
    @State private var items: [AppNotification] = []
    @State private var next: String?
    @State private var loaded = false
    @State private var unread = 0
    @State private var error: CoreError?
    @State private var open: Set<String> = []

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if let error, items.isEmpty { ErrorView(error: error) { await load() } }
                else if !loaded { Spinner().frame(maxWidth: .infinity).padding(40) }
                else if items.isEmpty { EmptyState(symbol: "bell", title: t("notify.empty"), text: t("notify.emptyText")) { EmptyView() } }
                ForEach(items) { n in
                    row(n)
                    if open.contains(n.id) { ForEach(Array(n.items.enumerated()), id: \.offset) { _, i in part(i) } }
                }
                if let next { Spinner().frame(maxWidth: .infinity).padding(24).onAppear { Task { await more(next) } } }
            }
            .padding(.bottom, 24)
        }
        .screenBar(t("notify.title")) {
            Menu {
                if unread > 0 { Button(t("notify.readAll"), systemImage: "checkmark") { read(nil) } }
                if !app.isDemo { Button(t("notify.kinds"), systemImage: "slider.horizontal.3") { app.router.go(.settingsPage(.notifications)) } }
            } label: { Image(systemName: "ellipsis").foregroundStyle(Ink.text1) }.accessibilityLabel(t("common.more")).tint(Ink.text1)
        }
        .refreshable { await load() }
        .task {
            await load()
            for await e in app.live.events { if case .notificationNew = e { await load() } }
        }
    }

    private func row(_ n: AppNotification) -> some View {
        Button {
            if n.readAt == nil { read([n.id]) }
            if n.items.count > 1 { withAnimation(.snappy) { _ = open.remove(n.id) ?? open.insert(n.id).memberAfterInsert } }
            else if let l = n.link, l.hasPrefix("/") { app.visit(l) }
        } label: {
            HStack(alignment: .top, spacing: 14) {
                ZStack {
                    Ink.fill2
                    if let i = n.image { RemoteImage(url: app.url(i)) } else { Image(systemName: Self.symbols[n.kind] ?? "bell").font(.system(size: 18)).foregroundStyle(Ink.text2) }
                }
                .frame(width: 48, height: 48).clipShape(.rect(cornerRadius: 10))
                VStack(alignment: .leading, spacing: 3) {
                    Text(n.title).font(.rowTitle).foregroundStyle(Ink.text1)
                    if !n.body.isEmpty { Text(n.body).font(.onest(14)).foregroundStyle(Ink.text2).lineLimit(2) }
                    Text(Format.ago(n.createdAt)).font(.caption2).foregroundStyle(Ink.text3)
                }
                Spacer(minLength: 0)
                if n.readAt == nil { Circle().fill(.tint).frame(width: 8, height: 8).padding(.top, 6).accessibilityLabel(t("notify.unread", ["n": "1"])) }
            }
            .multilineTextAlignment(.leading).padding(.vertical, 10).contentShape(.rect)
        }
        .buttonStyle(.quiet).screenPadding()
    }
    private func part(_ i: NotificationItem) -> some View {
        Button { if let l = i.link { app.visit(l) } } label: {
            HStack(spacing: 12) {
                ZStack { Ink.fill2; if let u = i.image { RemoteImage(url: app.url(u)) } }.frame(width: 40, height: 40).clipShape(.rect(cornerRadius: 8))
                VStack(alignment: .leading, spacing: 2) { Text(i.title).font(.onest(15)).foregroundStyle(Ink.text1); if let s = i.subtitle { Text(s).font(.caption2).foregroundStyle(Ink.text3) } }.lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.leading, 62).padding(.vertical, 5).contentShape(.rect)
        }
        .buttonStyle(.quiet).screenPadding()
    }
    private static let symbols: [NotificationKind: String] = [.release: "sparkles", .import: "tray.and.arrow.down", .rewind: "gift", .friends: "person.2", .sharedPlaylist: "music.note.list", .review: "exclamationmark.bubble", .sources: "antenna.radiowaves.left.and.right"]

    private func load() async {
        do {
            let p: NotificationPage = try await app.core.get("/api/notifications?limit=30")
            (items, next, unread, loaded, error) = (p.items, p.next, p.unread, true, nil)
            app.unread = p.unread
        } catch { (self.error, loaded) = (error as? CoreError, true) }
    }
    private func more(_ cursor: String) async {
        guard let p: NotificationPage = try? await app.core.get("/api/notifications?limit=30&before=\(cursor.query)"), cursor == next else { return }
        items += p.items
        next = p.next
    }
    private func read(_ ids: [String]?) {
        let now = Date.now.formatted(.iso8601)
        for i in items.indices where ids?.contains(items[i].id) != false { items[i].readAt = items[i].readAt ?? now }
        Task {
            do { let r: NotificationsRead = try await app.core.api("POST", "/api/notifications/read", ["ids": ids.map { .array($0.map(JSON.string)) } ?? .null]); (unread, app.unread) = (r.unread, r.unread) }
            catch { app.show("notify.readFailed", error: true); await load() }
        }
    }
}

struct NotificationSettingsPage: View {
    @Environment(AppModel.self) private var app
    @State private var settings: NotificationSettings?
    var body: some View {
        Form {
            #if os(iOS)
            PushSection()
            #endif
            if let s = settings {
                Section(t("notify.kinds")) {
                    ForEach(s.kinds.filter { $0.kind != .unknown && $0.kind != .test }, id: \.kind) { k in
                        Toggle(t("notify.kind.\(k.kind.rawValue)"), isOn: Binding { k.enabled } set: { on in
                            var one = k
                            one.enabled = on
                            patch(["kinds": .array([JSON(model: one)])])
                        })
                    }
                }
                Section {
                    Toggle(isOn: Binding { s.quiet.enabled } set: { quiet(s, on: $0) }) { VStack(alignment: .leading, spacing: 2) { Text(t("notify.quiet")); Text(t("notify.quietDesc")).font(.caption2).foregroundStyle(Ink.text3) } }
                    if s.quiet.enabled {
                        DatePicker(t("notify.from"), selection: time(s.quiet.from) { quiet(s, from: $0) }, displayedComponents: .hourAndMinute)
                        DatePicker(t("notify.to"), selection: time(s.quiet.to) { quiet(s, to: $0) }, displayedComponents: .hourAndMinute)
                    }
                }
            }
        }
        .settingsForm(t("notify.title")).task { settings = try? await app.core.get("/api/notifications/settings") }
    }
    private func time(_ minutes: Int, _ set: @escaping (Int) -> Void) -> Binding<Date> {
        let c = Calendar.current
        return Binding { c.startOfDay(for: .now).addingTimeInterval(Double(minutes) * 60) } set: { set(c.component(.hour, from: $0) * 60 + c.component(.minute, from: $0)) }
    }
    private func quiet(_ s: NotificationSettings, on: Bool? = nil, from: Int? = nil, to: Int? = nil) {
        patch(["quiet": ["enabled": .bool(on ?? s.quiet.enabled), "from": .number(Double(from ?? s.quiet.from)), "to": .number(Double(to ?? s.quiet.to))], "utcOffsetMin": .number(Double(TimeZone.current.secondsFromGMT() / 60))])
    }
    private func patch(_ p: JSON) {
        Task { do { settings = try await app.core.api("PATCH", "/api/notifications/settings", p) } catch { app.show("settingsSync.failed", error: true); settings = try? await app.core.get("/api/notifications/settings") } }
    }
}
