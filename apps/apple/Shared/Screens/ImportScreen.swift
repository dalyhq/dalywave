import SwiftUI
import UniformTypeIdentifiers

/// Перенос музыки: откуда → ход → что не нашлось.
struct ImportScreen: View {
    private enum Mode: String, CaseIterable { case spotify, yandex, youtube, list, files }
    private struct FileRow: Identifiable { var id: String; var name: String; var state: String; var failed = false; var waits = false }
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var open
    @State private var mode = Mode.spotify
    @State private var past: [ImportSummary] = []
    @State private var current: ImportSummary?
    @State private var picking = false
    @State private var busy = false
    @State private var asking = false
    @State private var sending: Task<Void, Never>?
    @State private var problem: String?
    @State private var link = ""
    @State private var token = ""
    @State private var needLogin = false
    @State private var list = ""
    @State private var listTitle = ""
    @State private var toLikes = false
    @State private var files: [FileRow] = []
    private let key = "pages.import."
    private static let upload = "import"
    private static let yandexLogin = URL(string: "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d")!

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 22) {
                if let share = app.uploads[Self.upload], current == nil { progress(t("components.import.Status.title.upload"), t("components.import.Status.detail.upload", ["pct": "\(Int(share * 100))"]), share) { sending?.cancel() } }
                else if let c = current { job(c) }
                else {
                    TextTabs(items: modes.map { ($0, t(key + "mode.\($0.rawValue)")) }, selection: $mode)
                    form.screenPadding()
                    if !past.isEmpty { history }
                }
            }
            .padding(.top, 8).padding(.bottom, 24)
        }
        .screenBar(t(key + "title")).scrollDismissesKeyboard(.immediately)
        .fileImporter(isPresented: $picking, allowedContentTypes: types, allowsMultipleSelection: mode == .files) { r in if let urls = try? r.get() { picked(urls) } }
        .onChange(of: mode) { problem = nil; link = "" }
        .dropDestination(for: URL.self) { urls, _ in
            let files = urls.filter(\.isFileURL)
            guard !files.isEmpty else { return false }
            // Музыка — своими файлами, список и архив — туда, где их ждут
            let kind = files[0].pathExtension.lowercased()
            if ["txt", "csv", "m3u", "m3u8"].contains(kind) { mode = .list } else if kind != "zip", kind != "json" { mode = .files } else if mode != .spotify, mode != .youtube { mode = .spotify }
            picked(files)
            return true
        }
        .task { await loadPast(); if current == nil { current = past.first { $0.status == .running } } }
        .task(id: current?.id) {
            while !Task.isCancelled, let c = current, c.status == .running {
                try? await Task.sleep(for: .milliseconds(1500))
                if let fresh: ImportSummary = try? await app.core.get("/api/imports/\(c.id)"), current?.id == c.id {
                    current = fresh
                    if fresh.status != .running { await loadPast(); await app.library.load() }
                }
            }
        }
    }

    /// YouTube по ссылке ищет загрузчик: без него этого способа нет.
    private var modes: [Mode] { Mode.allCases.filter { $0 != .youtube || app.config?.downloader == true } }
    private var types: [UTType] { mode == .files ? [.audio] : mode == .list ? [.plainText, .commaSeparatedText, .m3uPlaylist, .text] : mode == .spotify ? [.zip, .json] : [.zip] }

    // MARK: выбор

    @ViewBuilder private var form: some View {
        VStack(alignment: .leading, spacing: 14) {
            switch mode {
            case .spotify: hint(t(key + "spotify.where")); Button(t(key + "spotify.pick")) { picking = true }.buttonStyle(.solid)
            case .yandex:
                field(t(key + "yandex.placeholder"), $link)
                if needLogin {
                    step(1, t(key + "yandex.step1")) { Button(t(key + "yandex.open")) { open(Self.yandexLogin) }.buttonStyle(.soft) }
                    step(2, t(key + "yandex.step2")) { EmptyView() }
                    field(t(key + "yandex.keyPlaceholder"), $token)
                    hint(t(key + "yandex.keyNote"))
                } else { Button(t(key + "yandex.all")) { needLogin = true }.buttonStyle(.quiet).font(.onest(15, .medium)).foregroundStyle(Ink.text2) }
                errorLine
                go(link.trimmed.isEmpty && token.trimmed.isEmpty) { start("/api/imports/yandex", ["url": JSON(link.trimmed.isEmpty ? nil : link.trimmed), "token": JSON(token.trimmed.isEmpty ? nil : token.trimmed)]) }
            case .youtube:
                field(t(key + "youtube.placeholder"), $link)
                errorLine
                go(link.trimmed.isEmpty) { start("/api/imports/youtube", ["url": .string(link.trimmed)]) }
                hint(t(key + "youtube.where"))
                Button(t(key + "youtube.pick")) { picking = true }.buttonStyle(.soft)
            case .list:
                TextField(t(key + "list.placeholder"), text: $list, axis: .vertical).textFieldStyle(.plain).font(.onest(16)).lineLimit(6...14).autocorrectionDisabled().padding(16).background(Ink.fill2, in: .rect(cornerRadius: 18))
                HStack { hint(t(key + "list.formats")); Spacer(); Button(t(key + "list.file")) { picking = true }.buttonStyle(.soft) }
                Picker(t(key + "list.where"), selection: $toLikes) { Text(t(key + "list.toPlaylist")).tag(false); Text(t(key + "list.toLikes")).tag(true) }.pickerStyle(.segmented)
                if !toLikes { field(t(key + "list.titlePlaceholder"), $listTitle) }
                go(list.trimmed.isEmpty, t(key + "list.go")) { start("/api/imports/list", ["text": .string(list), "target": .string(toLikes ? "likes" : "playlist"), "playlistTitle": toLikes || listTitle.trimmed.isEmpty ? .null : .string(listTitle.trimmed)]) }
            case .files: hint(t(key + "files.dropHint")); Button(t(key + "files.pick")) { picking = true }.buttonStyle(.solid)
            }
        }
    }
    private func hint(_ s: String) -> some View { Text(s).font(.onest(15)).foregroundStyle(Ink.text2).fixedSize(horizontal: false, vertical: true) }
    private func field(_ prompt: String, _ text: Binding<String>) -> some View {
        TextField(prompt, text: text).textFieldStyle(.plain).font(.onest(16)).autocorrectionDisabled().plainWords().padding(.horizontal, 18).frame(height: 52).background(Ink.fill2, in: .capsule).onChange(of: text.wrappedValue) { problem = nil }
    }
    private func step<V: View>(_ n: Int, _ s: String, @ViewBuilder _ end: () -> V) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) { Text("\(n)").font(.onest(15, .semibold)).foregroundStyle(Ink.text3); Text(s).font(.onest(15)).foregroundStyle(Ink.text1); Spacer(minLength: 8); end() }
    }
    @ViewBuilder private var errorLine: some View { if let problem { Text(problem).font(.onest(14)).foregroundStyle(Ink.danger) } }
    private func go(_ off: Bool, _ title: String? = nil, _ act: @escaping () -> Void) -> some View { Button(title ?? t(key + "go"), action: act).buttonStyle(.solid).disabled(off || busy) }

    private var history: some View {
        VStack(alignment: .leading, spacing: 4) {
            SectionTitle(t(key + "history.title")).padding(.bottom, 6)
            ForEach(past) { s in
                Button { current = s } label: {
                    HStack(spacing: 12) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(s.title).font(.rowTitle).foregroundStyle(Ink.text1)
                            Text("\(Format.ago(s.createdAt)) · \(outcome(s))").font(.caption2).foregroundStyle(Ink.text3)
                        }
                        .lineLimit(1)
                        Spacer()
                        Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Ink.text3)
                    }
                    .frame(minHeight: 54).contentShape(.rect)
                }
                .buttonStyle(.quiet)
            }
        }
        .screenPadding().padding(.top, 12)
    }
    private func outcome(_ s: ImportSummary) -> String {
        switch s.status { case .running: t(key + "history.running"); case .failed: t(key + "history.failed"); case .cancelled: t(key + "history.cancelled"); default: t(key + "history.found", ["found": "\(s.matched)"]) }
    }

    // MARK: ход и итог

    private func progress(_ title: String, _ detail: String, _ share: Double?, stop: @escaping () -> Void) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
            ProgressView(value: share).tint(Ink.text1)
            Text(detail).font(.onest(15)).monospacedDigit().foregroundStyle(Ink.text2)
            Button(t(key + "stop"), action: stop).buttonStyle(.soft)
        }
        .screenPadding()
    }
    @ViewBuilder private func job(_ c: ImportSummary) -> some View {
        let s = "components.import.Status."
        if c.status == .running, c.kind != .files {
            let applying = c.phase == .applying
            progress(t(s + (applying ? "title.apply" : "title.match")), applying ? t(s + "detail.apply") : c.total == 0 ? t(s + "detail.matchStart") : t(s + "detail.match", ["done": "\(c.processed)", "total": "\(c.total)"]), c.total > 0 ? Double(c.processed) / Double(c.total) : nil) { remove(c, done: "stopped") }
        } else {
            VStack(alignment: .leading, spacing: 12) {
                Text(t(s + (c.status == .failed ? "title.failed" : c.status == .cancelled ? "title.cancelled" : c.status == .running ? "title.match" : "title.done"))).font(.onest(26, .bold, relativeTo: .title)).foregroundStyle(Ink.text1)
                Text(result(c)).font(.onest(16)).foregroundStyle(Ink.text2)
                HStack(spacing: 10) {
                    if c.status == .running { Button(t(key + "files.more")) { mode = .files; picking = true }.buttonStyle(.soft) }
                    else {
                        Button(t(key + (c.playlistId == nil ? "openLibrary" : "openPlaylist"))) { app.router.open(path: c.playlistId.map { "/playlist/\($0)" } ?? "/library") }.buttonStyle(.soft)
                        Button(t(key + "again")) { current = nil; files = [] }.buttonStyle(.soft)
                    }
                    if c.status != .running { Menu { Button(t(key + "forget"), systemImage: "trash", role: .destructive) { remove(c, done: "forgotten") } } label: { Image(systemName: "ellipsis").foregroundStyle(Ink.text2).frame(width: 40, height: 40) }.accessibilityLabel(t("common.more")) }
                }
            }
            .screenPadding()
            // Разбор закончился — «узнаём трек» больше не правда: найденное в медиатеке, остальное в списке ниже
            ForEach(files.filter { !$0.waits || c.status == .running }) { f in
                HStack { Text(f.name).font(.onest(15)).foregroundStyle(Ink.text1).lineLimit(1).truncationMode(.middle); Spacer(); Text(app.uploads[f.id].map { t(key + "files.uploading", ["pct": "\(Int($0 * 100))"]) } ?? f.state).font(.caption2).monospacedDigit().foregroundStyle(f.failed ? Ink.danger : Ink.text3) }.frame(minHeight: 36).screenPadding()
            }
            if c.unmatched > 0 { ImportReview(job: c) }
        }
    }
    private func result(_ c: ImportSummary) -> String {
        let s = "components.import.Status."
        if c.status == .failed { return t(s + "detail.failed") }
        if c.status == .cancelled { return t(s + "detail.cancelled") }
        func n(_ v: Int?, _ k: String) -> String? { v.flatMap { $0 > 0 ? t(s + "count." + k, n: $0) : nil } }
        let x = c.stats, parts = [n(x.files, "files"), n(x.likes, "likes"), n(x.playlists, "playlists"), n(x.albums, "albums"), n(x.artists, "artists"), n(x.plays, "plays")].compactMap { $0 }
        if parts.isEmpty { return t(s + (c.matched == 0 ? "result.nothing" : "result.nothingNew")) }
        return t(s + "result.added", ["what": parts.joined(separator: ", ")])
    }

    // MARK: действия

    private func loadPast() async { if let l: ImportList = try? await app.core.get("/api/imports") { past = l.items } }
    private func start(_ path: String, _ body: JSON) {
        (busy, problem) = (true, nil)
        Task {
            do {
                current = try await app.core.api("POST", path, body)
                (link, token, needLogin, list, listTitle) = ("", "", false, "", "")
            } catch {
                switch (error as? CoreError)?.code {
                case "yandex_login_required": (needLogin, problem) = (true, t(key + "yandex.needLogin"))
                case "yandex_token", "yandex_token_rejected": problem = t(key + "yandex.badKey")
                case "yandex_link": problem = t(key + "yandex.badLink")
                case "yandex_not_found": problem = t(key + "yandex.notFound")
                case "yandex_region": problem = t(key + "yandex.region")
                case "youtube_link": problem = t(key + "youtube.badLink")
                case "youtube_not_found": problem = t(key + "youtube.notFound")
                default: app.show(key + "uploadFailed", error: true)
                }
            }
            busy = false
        }
    }
    private func remove(_ c: ImportSummary, done: String) {
        Task {
            do {
                try await app.core.run("DELETE", "/api/imports/\(c.id)")
                current = done == "stopped" ? try? await app.core.get("/api/imports/\(c.id)") : nil
                app.show(key + done, icon: "check")
                await loadPast()
            } catch { app.show(key + "uploadFailed", error: true) }
        }
    }
    /// Файл из «Файлов» доступен только сейчас — копируем к себе и отправляем копию.
    private func own(_ url: URL) -> URL? {
        let open = url.startAccessingSecurityScopedResource()
        defer { if open { url.stopAccessingSecurityScopedResource() } }
        let to = URL.temporaryDirectory.appending(path: UUID().uuidString + "." + url.pathExtension)
        return (try? FileManager.default.copyItem(at: url, to: to)) == nil ? nil : to
    }
    private func picked(_ urls: [URL]) {
        guard let first = urls.first else { return }
        if mode == .list {
            guard let file = own(first), let size = try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize else { return }
            if size > 4 * 1024 * 1024 { app.show(key + "list.tooBig", error: true); return }
            list = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
            if listTitle.isEmpty { listTitle = first.deletingPathExtension().lastPathComponent }
        } else if mode == .files { sending = Task { await send(urls) } }
        else {
            guard let file = own(first) else { return }
            if ((try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0) > 500 * 1024 * 1024 { app.show(key + mode.rawValue + ".tooBig", error: true); return }
            let path = (mode == .spotify ? "/api/imports/spotify" : "/api/imports/youtube/takeout") + "?name=" + first.lastPathComponent.query
            sending = Task {
                do { current = try await app.upload("POST", path, file: file, mime: "application/zip", id: Self.upload) }
                catch { if !Task.isCancelled { app.show(key + "uploadFailed", error: true) } }
                try? FileManager.default.removeItem(at: file)
            }
        }
    }
    private func send(_ urls: [URL]) async {
        do {
            let c: ImportSummary = if let current, current.status == .running, current.kind == .files { current } else { try await app.core.api("POST", "/api/imports/files", ["title": .null]) }
            current = c
            let batch = urls.map { ($0, UUID().uuidString) }
            files += batch.map { FileRow(id: $1, name: $0.lastPathComponent, state: t(key + "files.waiting")) }
            for (url, id) in batch where !Task.isCancelled {
                guard let file = own(url) else { continue }
                var (state, failed, waits) = (t(key + "files.kept"), false, false)
                do {
                    let item: ImportItem = try await app.upload("PUT", "/api/imports/\(c.id)/files?name=\(url.lastPathComponent.query)", file: file, mime: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType ?? "application/octet-stream", id: id)
                    state = item.track.map { "\($0.artistLine) — \($0.title)" } ?? t(key + (item.status == .pending ? "files.processing" : item.status == .skipped ? "files.skipped" : "files.unmatched"))
                    waits = item.track == nil && item.status == .pending
                } catch { (state, failed) = (t(key + "uploadFailed"), true) }
                try? FileManager.default.removeItem(at: file)
                if let i = files.firstIndex(where: { $0.id == id }) { (files[i].state, files[i].failed, files[i].waits) = (state, failed, waits) }
            }
            current = try await app.core.api("POST", "/api/imports/\(c.id)/finish")
            await loadPast()
        } catch { app.show(key + "uploadFailed", error: true) }
    }
}

/// Что не нашлось: одно нажатие на похожее, поиск или «пропустить».
private struct ImportReview: View {
    var job: ImportSummary
    @Environment(AppModel.self) private var app
    @State private var items: [ImportItem] = []
    @State private var cursor: String?
    @State private var searching: ImportItem?
    private let key = "components.import.Review."
    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) { SectionTitle(t("pages.import.review.title", ["n": "\(job.unmatched)"])); Text(t("pages.import.review.sub")).font(.caption2).foregroundStyle(Ink.text3) }
            ForEach(items) { i in
                VStack(alignment: .leading, spacing: 8) {
                    Text(i.artist.isEmpty ? i.title : "\(i.artist) — \(i.title)").font(.rowTitle).foregroundStyle(Ink.text1)
                    if let c = i.candidates.first { Text("\(t(key + "guess")) \(c.artist) — \(c.title)").font(.onest(14)).foregroundStyle(Ink.text2) }
                    HStack(spacing: 8) {
                        if let c = i.candidates.first { Button(t(key + "yes")) { fix(i, ["deezerId": .number(Double(c.deezerId))]) }.buttonStyle(.soft) }
                        Button(t(key + "find")) { searching = i }.buttonStyle(.soft)
                        Button(t(key + "skip")) { fix(i, ["skip": true]) }.buttonStyle(.quiet).font(.onest(15, .medium)).foregroundStyle(Ink.text3).padding(.horizontal, 8)
                    }
                }
            }
            if let cursor { Button(t(key + "more")) { Task { await load(cursor) } }.buttonStyle(.soft) }
        }
        .screenPadding().task(id: job.unmatched) { if items.isEmpty { await load(nil) } }
        .sheet(item: $searching) { i in ImportSearch(item: i) { fix(i, ["trackId": .string($0.id)]) } }
    }
    private func load(_ c: String?) async {
        guard let p: ImportItemPage = try? await app.core.get("/api/imports/\(job.id)/items?status=unmatched&limit=50" + (c.map { "&cursor=\($0.query)" } ?? "")) else { return }
        items = c == nil ? p.items : items + p.items
        cursor = p.nextCursor
    }
    private func fix(_ i: ImportItem, _ body: JSON) {
        let before = items
        withAnimation(.snappy) { items.removeAll { $0.id == i.id } }
        Task { do { try await app.core.run("PUT", "/api/imports/\(job.id)/items/\(i.id)", body); app.show(key + (body["skip"].bool == true ? "skipped" : "added"), icon: "check") } catch { items = before; app.show(key + "fixFailed", error: true) } }
    }
}

private struct ImportSearch: View {
    var item: ImportItem
    var pick: (Track) -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var found: [Track]?
    var body: some View {
        SheetPage(title: item.title, detents: [.large]) {
            SearchLine(text: $query, prompt: t("components.import.Review.searchPlaceholder"))
            if let found, found.isEmpty { Text(t("components.import.Review.nothing")).font(.onest(15)).foregroundStyle(Ink.text3) }
            ForEach(found ?? []) { x in
                Button { pick(x); dismiss() } label: {
                    HStack(spacing: 12) { Cover(image: x.album?.image, size: 48, radius: 8); VStack(alignment: .leading, spacing: 2) { Text(x.fullTitle).font(.rowTitle).foregroundStyle(Ink.text1); Text(x.artistLine).font(.caption2).foregroundStyle(Ink.text3) }.lineLimit(1); Spacer(minLength: 0) }.contentShape(.rect)
                }
                .buttonStyle(.quiet)
            }
        }
        .onAppear { query = [item.artist, item.title].filter { !$0.isEmpty }.joined(separator: " ") }
        .task(id: query) {
            try? await Task.sleep(for: .milliseconds(220))
            guard !Task.isCancelled, !query.trimmed.isEmpty, let r: SearchResults = try? await app.core.get("/api/search?limit=24&q=\(query.query)") else { return }
            found = r.tracks
        }
    }
}
