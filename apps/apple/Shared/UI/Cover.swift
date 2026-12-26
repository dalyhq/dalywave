import CoreImage
import SwiftUI

#if os(macOS)
typealias PlatformImage = NSImage
#else
typealias PlatformImage = UIImage
#endif

/// Картинки сервера. Адрес содержит версию (`?v=`), поэтому скачанное не устаревает и годится без сети.
actor Images {
    static let shared = Images()
    private let session: URLSession = {
        let c = URLSessionConfiguration.default
        c.urlCache = URLCache(memoryCapacity: 16 << 20, diskCapacity: 512 << 20, directory: URL.cachesDirectory.appending(path: "covers"))
        c.requestCachePolicy = .returnCacheDataElseLoad
        c.httpMaximumConnectionsPerHost = 6
        return URLSession(configuration: c)
    }()
    private nonisolated(unsafe) let memory: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        c.totalCostLimit = 96 << 20
        return c
    }()
    private var loading: [String: Task<CGImage?, Never>] = [:]

    nonisolated func cached(_ url: URL, _ variant: String = "") -> CGImage? { memory.object(forKey: (url.absoluteString + variant) as NSString) }

    /// Своя картинка перед отправкой: не больше `side` по длинной стороне.
    static func png(_ image: CGImage) -> Data? {
        let out = NSMutableData()
        guard let d = CGImageDestinationCreateWithData(out, "public.png" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(d, image, nil)
        return CGImageDestinationFinalize(d) ? out as Data : nil
    }
    static func jpeg(_ data: Data, side: Int) -> Data? {
        let options = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: side, kCGImageSourceCreateThumbnailWithTransform: true] as CFDictionary
        guard let source = CGImageSourceCreateWithData(data as CFData, nil), let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options) else { return nil }
        let out = NSMutableData()
        guard let to = CGImageDestinationCreateWithData(out, "public.jpeg" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(to, image, [kCGImageDestinationLossyCompressionQuality: 0.88] as CFDictionary)
        return CGImageDestinationFinalize(to) ? out as Data : nil
    }
    func load(_ url: URL) async -> CGImage? { await once(url.absoluteString) { await Self.fetch(self.session, url) } }

    /// Размытая и приглушённая обложка — фон плеера. Считается один раз и растягивается: живое размытие греет телефон.
    func backdrop(_ url: URL) async -> CGImage? {
        guard let source = await load(url) else { return nil }
        return await once(url.absoluteString + "#backdrop") {
            let size = CGFloat(96)
            let input = CIImage(cgImage: source)
            let image = input.transformed(by: .init(scaleX: size / input.extent.width, y: size / input.extent.height)).clampedToExtent()
                .applyingFilter("CIGaussianBlur", parameters: [kCIInputRadiusKey: 13])
                .applyingFilter("CIColorControls", parameters: [kCIInputSaturationKey: 1.35])
                .applyingFilter("CIColorMatrix", parameters: [
                    "inputRVector": CIVector(x: 0.42), "inputGVector": CIVector(x: 0, y: 0.42), "inputBVector": CIVector(x: 0, y: 0, z: 0.42),
                ])
            return CIContext(options: [.cacheIntermediates: false]).createCGImage(image, from: CGRect(x: 0, y: 0, width: size, height: size))
        }
    }

    private func once(_ key: String, _ make: @escaping @Sendable () async -> CGImage?) async -> CGImage? {
        if let hit = memory.object(forKey: key as NSString) { return hit }
        if let task = loading[key] { return await task.value }
        let task = Task { await make() }
        loading[key] = task
        let image = await task.value
        loading[key] = nil
        if let image { memory.setObject(image, forKey: key as NSString, cost: image.bytesPerRow * image.height) }
        return image
    }

    private static let sizes = ["250.jpg", "500.jpg", "1000.jpg"]
    /// Нет сети — та же обложка другого размера, если она уже на устройстве.
    private static func bytes(_ session: URLSession, _ url: URL) async -> Data? {
        if let (data, response) = try? await session.data(from: url) { return (response as? HTTPURLResponse)?.statusCode == 200 ? data : nil }
        guard let size = sizes.first(where: { url.lastPathComponent == $0 }) else { return nil }
        for other in sizes where other != size {
            guard let near = URL(string: url.absoluteString.replacing("/" + size, with: "/" + other)) else { continue }
            if let (data, _) = try? await session.data(for: URLRequest(url: near, cachePolicy: .returnCacheDataDontLoad)) { return data }
        }
        return nil
    }

    /// Обложка скачанного трека ложится рядом: без сети она уже есть.
    func keep(_ url: URL) async { _ = try? await session.data(from: url) }

    private static func fetch(_ session: URLSession, _ url: URL) async -> CGImage? {
        guard let data = await bytes(session, url), let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        // Распаковка здесь, а не на главном потоке при прокрутке
        return CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
    }
}

/// Картинка с сервера: появляется мягко, пока грузится — ровный тон.
struct RemoteImage: View {
    let url: URL?
    var backdrop = false
    @State private var image: CGImage?
    @State private var shown: URL?

    var body: some View {
        // Обложка в памяти рисуется сразу, без мигания
        let ready = shown == url ? image : url.flatMap { Images.shared.cached($0, backdrop ? "#backdrop" : "") }
        ZStack {
            if !backdrop { Ink.fill2 }
            if let ready { Image(decorative: ready, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill).transition(.opacity) }
        }
        .task(id: url) {
            guard let url else { (image, shown) = (nil, nil); return }
            let loaded = backdrop ? await Images.shared.backdrop(url) : await Images.shared.load(url)
            guard !Task.isCancelled else { return }
            if ready == nil { withAnimation(.easeOut(duration: 0.25)) { (image, shown) = (loaded, url) } } else { (image, shown) = (loaded, url) }
        }
    }
}

/// Обложка нужного размера: 250, 500 или 1000 точек — по тому, сколько займёт на экране.
struct Cover: View {
    var image: ImageSet?
    var size: CGFloat?
    var radius: CGFloat = 10
    var round = false
    var symbol = "music.note"
    @Environment(AppModel.self) private var app
    @Environment(\.displayScale) private var scale

    private var url: URL? {
        guard let image else { return nil }
        let px = (size ?? 360) * scale
        return app.url(px <= 260 ? image.small : px <= 520 ? image.medium : image.large)
    }

    var body: some View {
        let shape = round ? AnyShape(.circle) : AnyShape(.rect(cornerRadius: radius))
        Color.clear.aspectRatio(1, contentMode: .fit)
            .overlay { if image == nil { Placeholder(symbol: symbol) } else { RemoteImage(url: url) } }
            .frame(width: size, height: size).clipShape(shape).accessibilityHidden(true)
    }
}

private struct Placeholder: View {
    var symbol: String
    var body: some View {
        GeometryReader { g in
            Ink.fill3.overlay { Image(systemName: symbol).font(.system(size: g.size.width * 0.34, weight: .medium)).foregroundStyle(Ink.text3) }
        }
    }
}

/// Обложка плейлиста: своя, собранная из четырёх или нота.
struct PlaylistCover: View {
    var playlist: PlaylistSummary
    var size: CGFloat?
    var radius: CGFloat = 10

    var body: some View {
        if playlist.image != nil || playlist.covers.count < 4 {
            Cover(image: playlist.image ?? playlist.covers.first, size: size, radius: radius, symbol: "music.note.list")
        } else {
            let half = size.map { $0 / 2 }
            Grid(horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach([0, 2], id: \.self) { i in
                    GridRow { ForEach(0..<2) { Cover(image: playlist.covers[i + $0], size: half, radius: 0) } }
                }
            }
            .aspectRatio(1, contentMode: .fit).frame(width: size, height: size).clipShape(.rect(cornerRadius: radius)).accessibilityHidden(true)
        }
    }
}

/// Обложка «Любимых треков».
struct LikedCover: View {
    var size: CGFloat
    var radius: CGFloat = 10
    var body: some View {
        RoundedRectangle(cornerRadius: radius).fill(Color(hex: "#c92c66")!).frame(width: size, height: size)
            .overlay { Image(systemName: "heart.fill").font(.system(size: size * 0.38)).foregroundStyle(.white) }.accessibilityHidden(true)
    }
}

/// Человек: фотография или первая буква.
struct Avatar: View {
    var name: String
    var url: String?
    var size: CGFloat = 36
    @Environment(AppModel.self) private var app

    /// Цвет всегда один и тот же для одного имени.
    private var tint: Color {
        let tones = ["#3f6f8f", "#8f4f6b", "#6a6240", "#4d7458", "#6b5a94", "#8a5a3c", "#7a4a5e", "#4a5568"]
        return Color(hex: tones[name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) & 0xffff } % tones.count])!
    }

    var body: some View {
        ZStack {
            tint
            Text(name.prefix(1).uppercased()).font(.system(size: size * 0.42, weight: .semibold)).foregroundStyle(.white)
            if let url { RemoteImage(url: app.url(url)) }
        }
        .frame(width: size, height: size).clipShape(.circle).accessibilityHidden(true)
    }
}
