import AVFAudio
import CoreHaptics
import SwiftUI

/// «Почувствуй бит»: телефон вздрагивает на сильных долях играющего трека, пока приложение на экране.
@MainActor @Observable
final class Beat {
    static let shared = Beat()
    static let supported = CHHapticEngine.capabilitiesForHardware().supportsHaptics
    private(set) var enabled = UserDefaults.standard.bool(forKey: "dw.beat")
    /// Для этого трека нет сетки долей.
    private(set) var silent: String?

    @ObservationIgnored private weak var app: AppModel?
    @ObservationIgnored private var work: Task<Void, Never>?
    @ObservationIgnored private var engine: CHHapticEngine?
    @ObservationIgnored private var pending: (any CHHapticPatternPlayer)?
    @ObservationIgnored private var grids: [String: [Pulse]] = [:]
    struct Pulse: Sendable { var at: Double; var strength: Double }

    func start(_ app: AppModel) { self.app = app; if enabled { run() } }
    func set(_ on: Bool) {
        enabled = on
        UserDefaults.standard.set(on, forKey: "dw.beat")
        if on { app?.show("beat.on", icon: "iphone.radiowaves.left.and.right"); run() } else { work?.cancel(); rest() }
    }

    private func run() {
        guard Self.supported else { return }
        work?.cancel()
        work = Task { [weak self] in
            while !Task.isCancelled, let wait = await self?.step() { try? await Task.sleep(for: .milliseconds(wait)) }
        }
    }
    private var last: (track: String, at: Double, when: Date)?
    private var fired = -1.0

    /// Один шаг: поставить ближайший удар и вернуть, через сколько смотреть снова, мс.
    private func step() async -> Double {
        guard let app, UIApplication.shared.applicationState == .active else { rest(); return 1000 }
        let now = app.player.now
        guard now.playing, !now.buffering, !now.device.remote, !now.device.mirrored, let id = now.track?.id else { rest(); return 200 }
        guard let grid = await grid(id, app.core) else { return 1500 }
        guard !grid.isEmpty else { return 500 }
        wake()
        // Звук доходит до ушей позже: у наушников — до 0,2 с. AirPlay ядро уже учитывает само
        let s = AVAudioSession.sharedInstance()
        let lag = s.currentRoute.outputs.contains { $0.portType == .airPlay } ? 0 : (s.outputLatency + s.ioBufferDuration) * 1000
        let heard = Double(app.player.positionMs()) - lag + 12
        if last.map({ $0.track != id || abs($0.at + Date.now.timeIntervalSince($0.when) * 1000 - heard) > 150 }) ?? true { cancel() }
        last = (id, heard, .now)
        guard let next = grid.first(where: { $0.at > max(heard, fired) }) else { return 300 }
        let wait = next.at - heard
        if wait > 150 { return min(wait - 100, 200) }
        tap(next.strength, after: wait / 1000)
        fired = next.at
        return wait + 20
    }
    private func grid(_ id: String, _ core: Core) async -> [Pulse]? {
        if let g = grids[id] { return g }
        struct Analysis: Codable, Sendable { var beatsMs: [Double]?; var downbeatsMs: [Double]?; var energyCurve: [Double]? }
        let a: Analysis?
        do { a = try await core.call("analysis", ["trackId": .string(id)]) } catch { return nil }
        let beats = a?.beatsMs ?? [], strong = a?.downbeatsMs ?? [], energy = a?.energyCurve ?? []
        var at = strong.count >= 4 ? strong : beats.count >= 16 ? stride(from: 0, to: beats.count, by: 4).map { beats[$0] } : []
        at = at.filter { $0 >= 0 }.sorted()
        let top = energy.max() ?? 0
        let g = at.count < 4 ? [] : at.map { ms in Pulse(at: ms, strength: 0.4 + 0.6 * (top > 0 && Int(ms / 1000) < energy.count ? min(1, max(0, energy[Int(ms / 1000)] / top)) : 0.5)) }
        if grids.count > 8 { grids = [:] }
        grids[id] = g
        silent = g.isEmpty ? id : nil
        return g
    }

    private func wake() {
        guard engine == nil, let e = try? CHHapticEngine() else { return }
        e.playsHapticsOnly = true
        e.resetHandler = { [weak e] in try? e?.start() }
        try? e.start()
        engine = e
    }
    private func tap(_ strength: Double, after: Double) {
        guard let engine else { return }
        let event = CHHapticEvent(eventType: .hapticTransient, parameters: [.init(parameterID: .hapticIntensity, value: Float(strength)), .init(parameterID: .hapticSharpness, value: Float(0.35 + 0.4 * strength))], relativeTime: 0)
        guard let p = try? CHHapticPattern(events: [event], parameters: []), let player = try? engine.makePlayer(with: p) else { return }
        // Движок мог остановить звонок или Siri — поднять к следующей доле
        do { try player.start(atTime: engine.currentTime + max(0, after)); pending = player } catch { try? engine.start() }
    }
    private func cancel() { try? pending?.stop(atTime: CHHapticTimeImmediate); (pending, fired) = (nil, -1) }
    private func rest() { cancel(); engine?.stop(); (engine, last) = (nil, nil) }
}

/// Пункт меню плеера; у iPad вибрации нет — нет и пункта.
struct BeatItem: View {
    @State private var beat = Beat.shared
    @Environment(AppModel.self) private var app
    var body: some View {
        if Beat.supported {
            Toggle(isOn: Binding { beat.enabled } set: { beat.set($0) }) {
                Label(t("beat.label"), systemImage: "iphone.radiowaves.left.and.right")
                if beat.enabled, let id = beat.silent, id == app.player.track?.id { Text(t("beat.noGrid")) }
            }
        }
    }
}
