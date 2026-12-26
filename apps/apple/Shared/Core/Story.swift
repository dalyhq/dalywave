import AVFoundation
import CoreImage
import Metal

/// Видео-история: вертикальное 1080×1920, 30 кадров в секунду, собирается на устройстве.
/// Готовые слои (обложка, подписи, строки текста) приходят картинками, волна рисуется тем же шейдером.
struct Story: Sendable {
    static let size = CGSize(width: 1080, height: 1920), fps = 30
    static let lengths = [10_000, 15_000, 30_000]
    struct Line: Sendable { var at: Double; var image: CGImage }

    var audio: URL
    var ms: Int
    var backdrop: CGImage?
    var cover: CGImage?
    var text: CGImage?
    var lines: [Line] = []

    enum Failure: Error { case audio, video }

    func render(progress: @escaping @Sendable (Double) -> Void) async throws -> URL {
        let levels = try Self.levels(audio)
        guard let wave = await WaveStill() else { throw Failure.video }
        let to = URL.temporaryDirectory.appending(path: "DalyWave-\(UUID().uuidString.prefix(8)).mp4")
        let writer = try AVAssetWriter(url: to, fileType: .mp4)
        let video = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: Self.size.width, AVVideoHeightKey: Self.size.height,
            AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 8_000_000, AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel],
        ])
        let frames = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: video, sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey as String: Self.size.width, kCVPixelBufferHeightKey as String: Self.size.height,
            kCVPixelBufferMetalCompatibilityKey as String: true,
        ])
        let asset = AVURLAsset(url: audio)
        guard let track = try await asset.loadTracks(withMediaType: .audio).first else { throw Failure.audio }
        let reader = try AVAssetReader(asset: asset)
        let source = AVAssetReaderTrackOutput(track: track, outputSettings: [AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false])
        let sound = AVAssetWriterInput(mediaType: .audio, outputSettings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 44_100, AVNumberOfChannelsKey: 2, AVEncoderBitRateKey: 192_000])
        (video.expectsMediaDataInRealTime, sound.expectsMediaDataInRealTime) = (false, false)
        reader.add(source)
        writer.add(video)
        writer.add(sound)
        guard reader.startReading(), writer.startWriting() else { throw writer.error ?? reader.error ?? Failure.video }
        writer.startSession(atSourceTime: .zero)

        let context = CIContext(options: [.cacheIntermediates: false])
        let rect = CGRect(origin: .zero, size: Self.size), total = ms * Self.fps / 1000
        let back = backdrop.map { Self.fill(CIImage(cgImage: $0), rect).applyingFilter("CIColorControls", parameters: [kCIInputSaturationKey: 1.4, kCIInputBrightnessKey: -0.18]).cropped(to: rect) } ?? CIImage(color: .black).cropped(to: rect)
        let art = cover.map(CIImage.init(cgImage:)), words = text.map(CIImage.init(cgImage:)), rows = lines.map { ($0.at, CIImage(cgImage: $0.image)) }
        var clock: Float = 17.3, heard = 0.0, soundDone = false
        for f in 0..<total {
            try Task.checkCancellation()
            let t = Double(f) / Double(Self.fps), l = levels.isEmpty ? Level() : levels[min(f, levels.count - 1)]
            clock += (0.16 + 0.62 * l.energy) / Float(Self.fps)
            // Звук идёт чуть впереди видео, иначе запись ждёт его вечно
            while !soundDone, heard < t + 1 {
                try await Self.ready(sound, writer)
                if let b = source.copyNextSampleBuffer() { heard = CMSampleBufferGetPresentationTimeStamp(b).seconds; sound.append(b) } else { soundDone = true; sound.markAsFinished() }
            }
            try await Self.ready(video, writer)
            guard let pool = frames.pixelBufferPool else { throw writer.error ?? Failure.video }
            var made: CVPixelBuffer?
            CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made)
            guard let buffer = made else { throw Failure.video }
            autoreleasepool {
                var image = back
                if let light = wave.draw(time: clock, beat: l.beat, energy: l.energy, bands: l.bands, expand: Float(Self.ease(t / 1.4)), flash: Float(max(0, 0.4 - t))) { image = Self.fill(light, rect).composited(over: image) }
                if let art {
                    let k = (0.94 + 0.06 * Self.ease(t / 0.5)) * (1 + 0.012 * Double(l.beat)), c = CGPoint(x: 540, y: 1310)
                    image = Self.fade(art.transformed(by: .init(translationX: -c.x, y: -c.y).concatenating(.init(scaleX: k, y: k)).concatenating(.init(translationX: c.x, y: c.y - 24 * (1 - Self.ease(t / 0.5))))), Self.ease(t / 0.5)).composited(over: image)
                }
                if let words { image = Self.fade(words, Self.ease((t - 0.15) / 0.5)).composited(over: image) }
                if let row = rows.last(where: { $0.0 <= t * 1000 }) {
                    let k = Self.ease((t * 1000 - row.0) / 300)
                    image = Self.fade(row.1.transformed(by: .init(translationX: 0, y: -12 * (1 - k))), k).composited(over: image)
                }
                context.render(image.cropped(to: rect), to: buffer, bounds: rect, colorSpace: CGColorSpace(name: CGColorSpace.sRGB))
            }
            guard frames.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(f), timescale: CMTimeScale(Self.fps))) else { throw writer.error ?? Failure.video }
            if f % 6 == 0 { progress(Double(f) / Double(total)) }
        }
        video.markAsFinished()
        if !soundDone { sound.markAsFinished() }
        writer.endSession(atSourceTime: CMTime(value: CMTimeValue(total), timescale: CMTimeScale(Self.fps)))
        await writer.finishWriting()
        guard writer.status == .completed else { throw writer.error ?? Failure.video }
        return to
    }

    private static func ready(_ input: AVAssetWriterInput, _ writer: AVAssetWriter) async throws {
        var waited = 0
        while !input.isReadyForMoreMediaData {
            guard writer.status == .writing, waited < 5000 else { throw writer.error ?? Failure.video }
            try await Task.sleep(for: .milliseconds(2))
            waited += 2
        }
    }
    private static func ease(_ k: Double) -> Double { 1 - pow(1 - min(1, max(0, k)), 3) }
    private static func fade(_ i: CIImage, _ a: Double) -> CIImage { a >= 1 ? i : i.applyingFilter("CIColorMatrix", parameters: ["inputAVector": CIVector(x: 0, y: 0, z: 0, w: a)]) }
    private static func fill(_ i: CIImage, _ r: CGRect) -> CIImage {
        let k = max(r.width / i.extent.width, r.height / i.extent.height)
        return i.transformed(by: .init(scaleX: k, y: k)).transformed(by: .init(translationX: (r.width - i.extent.width * k) / 2, y: (r.height - i.extent.height * k) / 2))
    }

    // MARK: звук → движение волны (apps/ui/app/lib/story/levels.ts)

    struct Level { var energy: Float = 0.3, beat: Float = 0, bands = SIMD3<Float>.zero }
    static func levels(_ url: URL) throws -> [Level] {
        let file = try AVAudioFile(forReading: url)
        guard let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: AVAudioFrameCount(file.length)) else { throw Failure.audio }
        try file.read(into: buffer)
        guard let data = buffer.floatChannelData, buffer.frameLength > 0 else { throw Failure.audio }
        let n = Int(buffer.frameLength), channels = Int(buffer.format.channelCount), rate = Float(buffer.format.sampleRate), per = Int(rate) / fps
        let (aLow, aMid) = (1 - exp(-2 * Float.pi * 150 / rate), 1 - exp(-2 * Float.pi * 2000 / rate))
        func norm(_ x: Float) -> Float { min(1, max(0, (20 * log10(max(x, 1e-6)) + 66) / 60)) }
        var (low, mid, peak, energy, onset, mean, dev) = (Float(0), Float(0), Float(0.05), Float(0.3), Float(0), Float(0), Float(0))
        var prev = SIMD3<Float>.zero, last = -fps, out: [Level] = []
        let dt = 1 / Float(fps)
        for f in 0..<((n + per - 1) / per) {
            var s = SIMD4<Float>.zero
            let end = min(n, (f + 1) * per)
            for i in (f * per)..<end {
                var x: Float = 0
                for c in 0..<channels { x += data[c][i] }
                x /= Float(channels)
                low += aLow * (x - low)
                mid += aMid * (x - mid)
                s += SIMD4(x * x, low * low, (mid - low) * (mid - low), (x - mid) * (x - mid))
            }
            s /= Float(max(1, end - f * per))
            let rms = s.x.squareRoot(), bands = SIMD3(norm(s.y.squareRoot()), norm(s.z.squareRoot()), norm(s.w.squareRoot()))
            peak = max(peak * exp(-dt * 0.15), rms, 0.02)
            energy += (min(1, max(0, pow(rms / peak, 1.4) * 0.95 + bands.x * 0.25)) - energy) * (1 - exp(-dt * 4))
            let flux = (0..<3).reduce(Float(0)) { $0 + max(0, bands[$1] - prev[$1]) } / 3
            prev = bands
            mean += (flux - mean) * 0.06
            dev += (abs(flux - mean) - dev) * 0.06
            if flux > mean + 1.7 * dev + 0.01, Double(f - last) > Double(fps) * 0.17 { (last, onset) = (f, 1) }
            onset *= exp(-dt * 7)
            out.append(Level(energy: energy, beat: onset * 0.95 * min(1, rms / peak), bands: bands))
        }
        return out
    }
}
