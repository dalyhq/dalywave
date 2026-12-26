import CoreImage
import MetalKit
import SwiftUI
import simd

/// Настроение волны: палитра и энергия (apps/ui/app/lib/wave/engine.ts).
enum WaveLook {
    typealias Four = [SIMD3<Float>]
    static let dark: [String: ([UInt32], Float, Float)] = [
        "any": ([0x07050f, 0x1d1048, 0xb01cf0, 0xffd8ea], 0.5, 1),
        "energetic": ([0x0e0602, 0x7a2208, 0xff6a1a, 0xffd27a], 0.78, 0),
        "happy": ([0x0c0410, 0x5c0f5e, 0xff4fa8, 0xffe9a8], 0.66, 0),
        "calm": ([0x020509, 0x0a2a52, 0x1d8cbc, 0xaef0ff], 0.42, 0),
        "sad": ([0x05040b, 0x1c1946, 0x5b50c4, 0xd3ccff], 0.3, 0),
    ]
    static let light: [String: [UInt32]] = [
        "any": [0xfbfafc, 0xe6d6f4, 0xb01cf0, 0x5a14b8],
        "energetic": [0xfffaf6, 0xffd8b8, 0xff7a2a, 0xb83c0a],
        "happy": [0xfff8fb, 0xffd3ea, 0xff4fa8, 0xa8166a],
        "calm": [0xf6fafd, 0xcfe8f5, 0x2a9ccc, 0x0a5486],
        "sad": [0xf9f8ff, 0xdcd8fb, 0x7a6ee0, 0x372c94],
    ]
    static let spectrum: Four = [0x4b21ff, 0xb01cf0, 0xff3d7a, 0xff9a3c].map(linear)

    static func linear(_ hex: UInt32) -> SIMD3<Float> {
        pow(SIMD3(Float(hex >> 16 & 255), Float(hex >> 8 & 255), Float(hex & 255)) / 255, SIMD3(repeating: 2.2))
    }
    /// Краска на бумаге: сколько света она поглощает.
    static func absorb(_ c: SIMD3<Float>) -> SIMD3<Float> { simd_min(SIMD3(repeating: 4), -log(simd_max(c, SIMD3(repeating: 0.018)))) }
    static func palette(_ mood: String, light on: Bool) -> Four {
        let c = (on ? light[mood] ?? light["any"]! : (dark[mood] ?? dark["any"]!).0).map(linear)
        return on ? [c[0]] + c.dropFirst().map(absorb) : c
    }
}

/// Что волна делает прямо сейчас. Одна на приложение: переход с главной в плеер её не сбивает.
@MainActor
final class WaveEngine {
    static let shared = WaveEngine()
    enum Layout { case hero, heroPhone, stage, stagePhone, card
        /// Наклон, сдвиг, размах, частота
        var v: SIMD4<Float> {
            switch self {
            case .hero: SIMD4(0.09, -0.06, 1, 1)
            case .heroPhone: SIMD4(-0.42, 0.1, 1, 2.2)
            case .stage: SIMD4(-0.06, 0, 0.85, 1)
            case .stagePhone: SIMD4(-0.18, 0, 0.9, 2)
            case .card: SIMD4(-0.2, 0, 0.9, 1.6)
            }
        }
        var fade: SIMD2<Float> { self == .hero ? SIMD2(0.42, 0) : .zero }
    }

    var levels: LevelMeter?
    /// Сетка долей играющего трека: темп, первая доля и часы трека.
    var grid: (bpm: Double, phaseMs: Double, position: () -> Int)?
    private(set) var playing = false

    private(set) var time: Float = 17.3
    private(set) var beat: Float = 0, energy: Float = 0.3, bands = SIMD3<Float>.zero
    private(set) var expand: Float = 1, flash: Float = 0, ripple = SIMD3<Float>(0, 9, 0)
    private var mood = "any"
    private var from: (dark: WaveLook.Four, light: WaveLook.Four, spectrum: Float)
    private var to: (dark: WaveLook.Four, light: WaveLook.Four, spectrum: Float)
    private var mix: Float = 1
    private var last = 0.0
    private var expandAt = -1.0
    private var peak: Float = 0.05, onset: Float = 0, mean: Float = 0, dev: Float = 0, lastOnset = 0.0, seen = -1, prev = SIMD3<Float>.zero

    private init() {
        from = (WaveLook.palette("any", light: false), WaveLook.palette("any", light: true), 1)
        to = from
    }

    func setMood(_ next: String) {
        guard next != mood else { return }
        from = (blend(from.dark, to.dark), blend(from.light, to.light), from.spectrum + (to.spectrum - from.spectrum) * eased)
        to = (WaveLook.palette(next, light: false), WaveLook.palette(next, light: true), (WaveLook.dark[next] ?? WaveLook.dark["any"]!).2)
        (mood, mix) = (next, 0)
    }
    func setPlaying(_ on: Bool) { playing = on }
    /// Волну запустили: лента разворачивается из линии.
    func start() { (expand, expandAt, flash) = (0, CACurrentMediaTime(), 0.55) }
    func skip() { ripple = SIMD3(Float.random(in: -0.3...0.3), 0, 1); energy *= 0.7 }
    func like() { flash = 1 }

    private var eased: Float { mix < 0.5 ? 4 * mix * mix * mix : 1 - Darwin.pow(-2 * mix + 2, 3) / 2 }
    private func blend(_ a: WaveLook.Four, _ b: WaveLook.Four) -> WaveLook.Four { zip(a, b).map { simd_mix($0, $1, SIMD3(repeating: eased)) } }
    func colors(light: Bool) -> (WaveLook.Four, Float) {
        (light ? blend(from.light, to.light) : blend(from.dark, to.dark), from.spectrum + (to.spectrum - from.spectrum) * eased)
    }

    func step() {
        let now = CACurrentMediaTime()
        let dt = Float(min(0.25, now - last))
        // Волну рисуют два экрана сразу (плеер поверх главной) — время идёт один раз
        guard dt > 0.004 else { return }
        last = now
        mix = min(1, mix + dt / 1.2)
        if expandAt >= 0 {
            let k = Float(min(1, (now - expandAt) / 1.6))
            expand = k >= 1 ? 1 : 1 - Darwin.pow(2, -10 * k)
            if k >= 1 { expandAt = -1 }
        }
        flash *= exp(-dt * 2.6)
        ripple.y += dt
        let (level, count) = levels?.read() ?? (nil, 0)
        if playing, let level, count > 0 { listen(level, count, dt, now) }
        else {
            bands *= exp(-dt * 3)
            beat = playing ? gridPulse() * 0.8 : 0.12 * (0.5 + 0.5 * Float(sin(now * 0.9)))
            energy += ((playing ? WaveLook.dark[mood]?.1 ?? 0.5 : 0.16) - energy) * (1 - exp(-dt * 2.2))
        }
        time += dt * (0.16 + 0.62 * energy)
    }

    private func gridPulse() -> Float {
        guard let grid, grid.bpm > 0 else { return 0 }
        let pos = (Double(grid.position()) - grid.phaseMs) / 1000 * (grid.bpm / 60)
        guard pos >= 0 else { return 0 }
        let phase = Float(pos - pos.rounded(.down))
        return min(1, phase / 0.035) * exp(-phase * 5.2) * (Int(pos) % 4 == 0 ? 1 : 0.62)
    }

    private func listen(_ l: SoundLevel, _ count: Int, _ dt: Float, _ now: Double) {
        let raw = SIMD3<Float>((0..<3).map { i in
            min(1, max(0, (20 * log10(max(Float(l.bands.count > i ? l.bands[i] : 0), 1e-6)) + 66) / 60))
        })
        bands += (raw - bands) * (1 - exp(-dt * 14))
        if count != seen {
            seen = count
            let flux = (simd_max(.zero, raw - prev)).sum() / 3
            prev = raw
            mean += (flux - mean) * 0.06
            dev += (abs(flux - mean) - dev) * 0.06
            if flux > mean + 1.7 * dev + 0.01, now - lastOnset > 0.17 { (lastOnset, onset) = (now, 1) }
        }
        onset *= exp(-dt * 7)
        beat = max(gridPulse() * 0.8, onset * 0.95)
        let rms = Float(l.rms)
        peak = max(peak * exp(-dt * 0.15), rms, 0.02)
        let target = min(1, Darwin.pow(rms / peak, 1.4) * 0.95 + raw.x * 0.25)
        energy += (target - energy) * (1 - exp(-dt * 4))
    }
}

/// Раскладка совпадает с WaveUniforms в Wave.msl.
private struct WaveUniforms {
    var c0, c1, c2, c3, s0, s1, s2, s3, layout, bands, ripple: SIMD4<Float>
    var res, fade: SIMD2<Float>
    var time, beat, energy, expand, flash, spectrum, light, additive: Float
}

@MainActor
final class WaveRenderer: NSObject, MTKViewDelegate {
    fileprivate nonisolated static let device = MTLCreateSystemDefaultDevice()
    /// Шейдер собирается один раз и не на главном потоке.
    fileprivate static let pipeline = Task.detached(priority: .userInitiated) { () -> (any MTLRenderPipelineState)? in
        guard let device, let url = Bundle.main.url(forResource: "Wave", withExtension: "msl"),
              let source = try? String(contentsOf: url, encoding: .utf8) else { return nil }
        do {
            let lib = try device.makeLibrary(source: source, options: nil)
            let d = MTLRenderPipelineDescriptor()
            d.vertexFunction = lib.makeFunction(name: "waveVertex")
            d.fragmentFunction = lib.makeFunction(name: "waveFragment")
            d.colorAttachments[0].pixelFormat = .bgra8Unorm
            return try device.makeRenderPipelineState(descriptor: d)
        } catch {
            Core.log.error("волна: \(String(describing: error), privacy: .public)")
            return nil
        }
    }
    static func warm() { _ = pipeline }

    var layout = WaveEngine.Layout.hero, light = false, additive = false, still = false
    private let queue = device?.makeCommandQueue()
    private var state: (any MTLRenderPipelineState)?

    func attach(_ view: MTKView) {
        view.device = Self.device
        view.delegate = self
        view.colorPixelFormat = .bgra8Unorm
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = 30
        view.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        Task { [weak self, weak view] in
            self?.state = await Self.pipeline.value
            #if os(macOS)
            view?.needsDisplay = true
            #else
            view?.setNeedsDisplay()
            #endif
        }
    }

    func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

    func draw(in view: MTKView) {
        guard let state, let queue, view.drawableSize.width > 1, let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable,
              let buffer = queue.makeCommandBuffer(), let enc = buffer.makeRenderCommandEncoder(descriptor: pass) else { return }
        let e = WaveEngine.shared
        if !still { e.step() }
        func four(_ v: SIMD3<Float>) -> SIMD4<Float> { SIMD4(v, 0) }
        let (c, spectrum) = e.colors(light: light)
        let s = light ? WaveLook.spectrum.map(WaveLook.absorb) : WaveLook.spectrum
        var u = WaveUniforms(
            c0: four(c[0]), c1: four(c[1]), c2: four(c[2]), c3: four(c[3]), s0: four(s[0]), s1: four(s[1]), s2: four(s[2]), s3: four(s[3]),
            layout: layout.v, bands: four(e.bands), ripple: four(still ? SIMD3(0, 9, 0) : e.ripple),
            res: SIMD2(Float(view.drawableSize.width), Float(view.drawableSize.height)), fade: layout.fade,
            time: e.time, beat: still ? 0 : e.beat, energy: still ? max(e.energy, 0.42) : e.energy, expand: still ? 1 : e.expand,
            flash: still ? 0 : e.flash, spectrum: spectrum, light: light ? 1 : 0, additive: additive ? 1 : 0)
        enc.setRenderPipelineState(state)
        enc.setFragmentBytes(&u, length: MemoryLayout<WaveUniforms>.stride, index: 0)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        enc.endEncoding()
        buffer.present(drawable)
        buffer.commit()
    }
}

/// Волна кадр за кадром в картинку — для видео-истории.
final class WaveStill {
    private let state: any MTLRenderPipelineState, queue: any MTLCommandQueue, target: any MTLTexture
    private let spectrum: WaveLook.Four, colors: WaveLook.Four
    init?() async {
        guard let device = WaveRenderer.device, let state = await WaveRenderer.pipeline.value, let queue = device.makeCommandQueue() else { return nil }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 540, height: 960, mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]
        guard let target = device.makeTexture(descriptor: d) else { return nil }
        (self.state, self.queue, self.target, spectrum, colors) = (state, queue, target, WaveLook.spectrum, WaveLook.palette("any", light: false))
    }
    func draw(time: Float, beat: Float, energy: Float, bands: SIMD3<Float>, expand: Float, flash: Float) -> CIImage? {
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = target
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].storeAction = .store
        guard let buffer = queue.makeCommandBuffer(), let enc = buffer.makeRenderCommandEncoder(descriptor: pass) else { return nil }
        func four(_ v: SIMD3<Float>) -> SIMD4<Float> { SIMD4(v, 0) }
        var u = WaveUniforms(
            c0: four(colors[0]), c1: four(colors[1]), c2: four(colors[2]), c3: four(colors[3]), s0: four(spectrum[0]), s1: four(spectrum[1]), s2: four(spectrum[2]), s3: four(spectrum[3]),
            layout: SIMD4(-0.18, 0, 0.9, 2), bands: four(bands), ripple: SIMD4(0, 9, 0, 0), res: SIMD2(Float(target.width), Float(target.height)), fade: .zero,
            time: time, beat: beat, energy: energy, expand: expand, flash: flash, spectrum: 1, light: 0, additive: 1)
        enc.setRenderPipelineState(state)
        enc.setFragmentBytes(&u, length: MemoryLayout<WaveUniforms>.stride, index: 0)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        enc.endEncoding()
        buffer.commit()
        buffer.waitUntilCompleted()
        return CIImage(mtlTexture: target, options: [.colorSpace: CGColorSpace(name: CGColorSpace.sRGB) as Any])?.oriented(.downMirrored)
    }
}

/// Живая волна.
struct WaveView {
    var layout: WaveEngine.Layout
    /// Только свет — поверх обложки.
    var additive = false
    var active = true
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var phase

    @MainActor func makeCoordinator() -> WaveRenderer { WaveRenderer() }

    @MainActor private func make(_ r: WaveRenderer) -> WaveCanvas {
        let v = WaveCanvas()
        #if os(macOS)
        v.layer?.isOpaque = !additive
        #else
        v.isOpaque = !additive
        v.isUserInteractionEnabled = false
        #endif
        r.attach(v)
        return v
    }

    @MainActor private func update(_ v: WaveCanvas, _ r: WaveRenderer) {
        (r.layout, r.additive, r.light, r.still) = (layout, additive, scheme == .light && !additive, reduceMotion)
        v.isPaused = !active || phase == .background || reduceMotion
        v.enableSetNeedsDisplay = v.isPaused
        if v.isPaused {
            #if os(macOS)
            v.needsDisplay = true
            #else
            v.setNeedsDisplay()
            #endif
        }
    }
}

/// Волне хватает половинной чёткости: рисунок мягкий, а видеокарта почти не греется.
final class WaveCanvas: MTKView {
    private func fit() {
        let (w, h) = (bounds.width, bounds.height)
        guard w > 1, h > 1 else { return }
        let scale = min(1.5, (1_000_000 / (w * h)).squareRoot())
        drawableSize = CGSize(width: (w * scale).rounded(), height: (h * scale).rounded())
    }
    #if os(macOS)
    override func layout() { super.layout(); fit() }
    #else
    override func layoutSubviews() { super.layoutSubviews(); fit() }
    #endif
}

#if os(macOS)
extension WaveView: NSViewRepresentable {
    func makeNSView(context: Context) -> WaveCanvas { make(context.coordinator) }
    func updateNSView(_ v: WaveCanvas, context: Context) { update(v, context.coordinator) }
}
#else
extension WaveView: UIViewRepresentable {
    func makeUIView(context: Context) -> WaveCanvas { make(context.coordinator) }
    func updateUIView(_ v: WaveCanvas, context: Context) { update(v, context.coordinator) }
}
#endif
