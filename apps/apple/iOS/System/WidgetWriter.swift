import ImageIO
import UIKit
import WidgetKit

/// Виджеты в сеть не ходят: приложение пишет им снимок в общую папку — что играет, недавнее,
/// сочетания волны — и просит перерисоваться.
actor WidgetWriter {
    static let shared = WidgetWriter()
    private static let side = 300

    func now(title: String, artist: String, playing: Bool, art: URL?) async {
        let before = WidgetStore.nowPlaying, link = art?.absoluteString
        var now = WidgetNowPlaying(title: title, artist: artist, playing: playing, artworkURL: link, updatedAt: .now)
        if let before, before.artworkURL == link, let file = before.artwork, exists(file) { (now.artwork, now.color) = (file, before.color) }
        else if let link, let image = await picture(link) {
            let file = "now-\(Self.hash(link)).jpg"
            if save(image, file) { (now.artwork, now.color) = (file, WidgetColor.dominant(image)) }
        }
        // Пока качалась обложка, могли включить следующий трек — он придёт своим вызовом
        guard !Task.isCancelled else { return }
        if let before, before.title == now.title, before.artist == now.artist, before.playing == now.playing, before.artwork == now.artwork { return }
        WidgetStore.write(now, WidgetStore.nowFile)
        clean("now-", keep: [now.artwork].compactMap(\.self))
        WidgetCenter.shared.reloadTimelines(ofKind: WidgetKind.nowPlaying)
    }
    /// Пауза с виджета: видна сразу, не дожидаясь плеера.
    func paused() {
        guard var now = WidgetStore.nowPlaying, now.playing else { return }
        (now.playing, now.updatedAt) = (false, .now)
        WidgetStore.write(now, WidgetStore.nowFile)
    }

    struct Recent: Sendable { var item: WidgetRecentItem; var images: [String] }
    func library(_ recent: [Recent], _ presets: [WidgetPreset]) async {
        let before = WidgetStore.library
        var items: [WidgetRecentItem] = []
        for r in recent {
            var x = r.item
            let file = "recent-\(Self.hash(x.kind + x.id + r.images.joined(separator: " "))).jpg"
            if exists(file) { x.artwork = file; x.color = x.color ?? before?.recent.first { $0.artwork == file }?.color }
            else if let image = await mosaic(r.images), save(image, file) { x.artwork = file; x.color = x.color ?? WidgetColor.dominant(image) }
            items.append(x)
        }
        if let before, before.recent == items, before.presets == presets { return }
        WidgetStore.write(WidgetLibrary(recent: items, presets: presets, updatedAt: .now), WidgetStore.libraryFile)
        clean("recent-", keep: items.compactMap(\.artwork))
        for kind in [WidgetKind.recent, WidgetKind.wave] { WidgetCenter.shared.reloadTimelines(ofKind: kind) }
    }
    /// Вышли из аккаунта — виджеты пустые.
    func clear() {
        for f in [WidgetStore.nowFile, WidgetStore.libraryFile] { WidgetStore.remove(f) }
        clean("now-", keep: []); clean("recent-", keep: [])
        WidgetCenter.shared.reloadAllTimelines()
    }

    // MARK: картинки

    private func picture(_ link: String, side: Int = side) async -> CGImage? {
        guard let url = URL(string: link), let (data, r) = try? await URLSession.shared.data(for: URLRequest(url: url, timeoutInterval: 15)),
              (r as? HTTPURLResponse)?.statusCode == 200, let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true, kCGImageSourceThumbnailMaxPixelSize: side,
        ] as CFDictionary)
    }
    /// Одна обложка или четыре мозаикой, как в приложении.
    private func mosaic(_ links: [String]) async -> CGImage? {
        guard links.count >= 4 else { return if let l = links.first { await picture(l) } else { nil } }
        let half = Self.side / 2
        guard let c = CGContext(data: nil, width: Self.side, height: Self.side, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        c.interpolationQuality = .high
        for (link, (x, y)) in zip(links, [(0, half), (half, half), (0, 0), (half, 0)]) {
            guard let i = await picture(link, side: half) else { return nil }
            c.draw(i, in: CGRect(x: x, y: y, width: half, height: half))
        }
        return c.makeImage()
    }
    private func exists(_ file: String) -> Bool { WidgetStore.url(file).map { FileManager.default.fileExists(atPath: $0.path()) } ?? false }
    private func save(_ image: CGImage, _ file: String) -> Bool {
        guard let url = WidgetStore.url(file), let data = UIImage(cgImage: image).jpegData(compressionQuality: 0.86) else { return false }
        return (try? data.write(to: url, options: .atomic)) != nil
    }
    private func clean(_ prefix: String, keep: [String]) {
        guard let dir = WidgetStore.folder, let names = try? FileManager.default.contentsOfDirectory(atPath: dir.path()) else { return }
        for n in names where n.hasPrefix(prefix) && !keep.contains(n) { try? FileManager.default.removeItem(at: dir.appending(path: n)) }
    }
    /// Имя файла от ссылки, одинаковое между запусками (FNV-1a).
    private static func hash(_ s: String) -> String { String(s.utf8.reduce(UInt64(0xcbf2_9ce4_8422_2325)) { ($0 ^ UInt64($1)) &* 0x100_0000_01b3 }, radix: 36) }
}

/// Когда и что писать виджетам.
@MainActor
final class WidgetSync {
    private let app: AppModel
    private struct Now: Equatable { var title: String; var artist: String; var playing: Bool; var art: URL? }
    private var shown: Now?
    private var writing: Task<Void, Never>?
    private var updated: Date?

    init(_ app: AppModel) {
        self.app = app
        app.player.watch { [weak self] in self?.changed() }
    }
    private func changed() {
        var now = app.player.track.map { x in Now(title: x.title, artist: x.artistLine, playing: app.player.isPlaying, art: x.album?.image.flatMap { app.url($0.medium) }) }
        // Остановка: на виджете остаётся последний трек
        if now == nil, var last = shown { last.playing = false; now = last }
        guard let now, now != shown else { return }
        shown = now
        writing?.cancel()
        writing = Task { await WidgetWriter.shared.now(title: now.title, artist: now.artist, playing: now.playing, art: now.art) }
    }
    func signedOut() {
        writing?.cancel()
        (shown, updated) = (nil, nil)
        Task { await WidgetWriter.shared.clear() }
    }

    /// Недавнее и сочетания: после входа и когда приложение сворачивают, не чаще раза в пять минут.
    func refresh(force: Bool = false) async {
        guard app.phase == .ready, force || updated.map({ $0.timeIntervalSinceNow < -300 }) ?? true else { return }
        updated = .now
        guard let home: Home = try? await app.core.get("/api/home"), let waves: WavePresetList = try? await app.core.get("/api/wave/presets") else { updated = nil; return }
        let recent = home.shelves.filter { $0.kind == .continue }.flatMap(\.items).compactMap(item).prefix(8)
        await WidgetWriter.shared.library(Array(recent), waves.items.map {
            WidgetPreset(id: $0.id, name: $0.name, icon: $0.icon, mood: $0.settings.mood?.rawValue, activity: $0.settings.activity?.rawValue, character: $0.settings.character?.rawValue, language: $0.settings.language?.rawValue)
        })
    }
    private func item(_ x: ShelfItem) -> WidgetWriter.Recent? {
        func link(_ i: ImageSet?, small: Bool = false) -> String? { i.flatMap { app.url(small ? $0.small : $0.medium) }?.absoluteString }
        switch x {
        case .album(let a):
            return .init(item: WidgetRecentItem(kind: "album", id: a.id, title: a.title, subtitle: a.artist.name, color: a.palette?.first.flatMap(WidgetColor.hex)), images: [link(a.image)].compactMap(\.self))
        case .artist(let a):
            return .init(item: WidgetRecentItem(kind: "artist", id: a.id, title: a.name, subtitle: ""), images: [link(a.image)].compactMap(\.self))
        case .playlist(let p):
            let images = link(p.image).map { [$0] } ?? (p.covers.count >= 4 ? p.covers.prefix(4).compactMap { link($0, small: true) } : [link(p.covers.first)].compactMap(\.self))
            return .init(item: WidgetRecentItem(kind: "playlist", id: p.id, title: p.name, subtitle: "", mix: images.isEmpty && p.kind == .mix), images: images)
        default: return nil
        }
    }
}
