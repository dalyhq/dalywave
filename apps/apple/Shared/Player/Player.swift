import Foundation
import Observation

/// Плеер для экранов: зеркало состояния ядра и команды ему.
@MainActor @Observable
final class Player {
    private(set) var now = NowPlaying()
    private(set) var queue = PlayQueue()
    private(set) var peaks: [Double] = []
    private(set) var devices: [PlayDevice] = []
    private(set) var sleep = SleepState()
    /// Куда может идти звук — ядро присылает только на компьютере.
    private(set) var outputs: [AudioOutput] = []
    var output: AudioOutput? { outputs.first(where: \.current) }
    /// Позиция пришла от ядра в этот момент; между событиями её досчитывает экран.
    private(set) var position = PlayPosition()
    private var positionAt = Date.now
    /// Уровни звука для волны — читает только рисовальщик, экраны от них не обновляются.
    @ObservationIgnored let levels: LevelMeter
    @ObservationIgnored private var watchers: [() -> Void] = []
    /// Экран блокировки и виджеты узнают об изменениях и без экрана.
    func watch(_ f: @escaping () -> Void) { watchers.append(f) }
    private func onChange() { for f in watchers { f() } }

    private let core: Core
    init(core: Core, levels: LevelMeter) { (self.core, self.levels) = (core, levels) }

    var track: Track? { now.track }
    var isPlaying: Bool { now.playing }
    var duration: Int { position.durationMs > 0 ? position.durationMs : now.durationMs > 0 ? now.durationMs : track?.durationMs ?? 0 }

    func positionMs(at date: Date = .now) -> Int {
        guard position.moving else { return position.positionMs }
        return min(duration, position.positionMs + max(0, Int(date.timeIntervalSince(positionAt) * 1000)))
    }

    /// Играет ли сейчас этот альбом, плейлист, артист.
    func isSource(_ type: ContextType, _ id: String) -> Bool { now.context?.type == type && now.context?.id == id }

    // MARK: события ядра

    func apply(state json: JSON) {
        struct View: Codable, Sendable { var now: NowPlaying; var queue: PlayQueue; var peaks: [Double]?; var devices: [PlayDevice]; var positionMs: Int }
        guard let v: View = json.decode() else { return }
        (now, queue, peaks, devices) = (v.now, v.queue, v.peaks ?? [], v.devices)
        position = PlayPosition(positionMs: v.positionMs, durationMs: v.now.durationMs, moving: false)
        onChange()
    }

    func event(_ name: String, _ data: Data) -> Bool {
        func read<T: Decodable>(_ into: ReferenceWritableKeyPath<Player, T>) {
            do { self[keyPath: into] = try JSONDecoder().decode(T.self, from: data) }
            catch { Core.log.error("\(name, privacy: .public): \(String(describing: error), privacy: .public)") }
        }
        switch name {
        case "player.now": read(\.now)
        case "player.queue": read(\.queue)
        case "player.peaks": peaks = (try? JSONDecoder().decode([Double]?.self, from: data)) ?? []
        case "player.position":
            read(\.position)
            positionAt = .now
        case "connect.devices": read(\.devices)
        case "audio.sleep": read(\.sleep)
        case "audio.outputs": if data.count > 4 { read(\.outputs) } else { refreshOutputs() }
        default: return false
        }
        onChange()
        return true
    }

    // MARK: команды

    func toggle() { core.send("player.toggle") }
    func play() { core.send("player.play") }
    func pause() { core.send("player.pause") }
    func next() { core.send("player.next") }
    func previous() { core.send("player.prev") }

    func seek(to ms: Int) {
        position.positionMs = ms
        positionAt = .now
        core.send("player.seek", ["positionMs": .number(Double(ms))])
        onChange()
    }

    func play(_ tracks: [Track], from source: PlayFrom, at index: Int? = nil, shuffle: Bool? = nil) {
        guard !tracks.isEmpty else { return }
        core.send("player.playTracks", [
            "tracks": .array(tracks.map(JSON.init(model:))), "context": source.json,
            "index": JSON(index), "shuffle": JSON(shuffle),
        ])
    }

    func like(_ track: Track? = nil) { core.send("library.like", ["track": track.map(JSON.init(model:)) ?? .null]) }
    func dislike(_ track: Track? = nil) { core.send("wave.dislike", ["track": track.map(JSON.init(model:)) ?? .null]) }
    func notNow() { core.send("wave.notNow") }
    func more() { core.send("wave.more") }

    func shuffle(_ on: Bool? = nil) { core.send("player.shuffle", ["on": JSON(on)]) }
    func loop(_ mode: LoopMode? = nil) { core.send("player.repeat", ["mode": JSON(mode?.rawValue)]) }

    func startWave(_ settings: WaveSettings? = nil, seed: JSON? = nil, title: String? = nil) {
        core.send("wave.start", ["settings": settings.map(JSON.init(model:)) ?? .null, "seed": seed ?? .null, "title": JSON(title)])
    }
    func setWave(_ settings: WaveSettings) {
        now.wave.settings = settings
        core.send("wave.set", ["settings": .init(model: settings)])
    }

    func playNext(_ track: Track) { core.send("queue.playNext", ["track": .init(model: track)]) }
    func enqueue(_ tracks: [Track], title: String) { core.send("queue.add", ["tracks": .array(tracks.map(JSON.init(model:))), "title": .string(title)]) }
    func jump(_ e: Entry) { core.send("queue.jump", ["uid": .string(e.uid)]) }
    func remove(_ e: Entry) { core.send("queue.remove", ["uid": .string(e.uid)]) }
    /// Подобранное умным перемешиванием: убрать и больше не предлагать.
    func drop(_ e: Entry) { core.send("queue.drop", ["uid": .string(e.uid)]) }
    func keep(_ e: Entry) { core.send("queue.keep", ["uid": .string(e.uid)]) }
    func clearManual() { core.send("queue.clear") }
    func move(from: Int, to: Int) { core.send("queue.move", ["from": .number(Double(from)), "to": .number(Double(to))]) }

    func select(_ device: PlayDevice) { core.send("connect.select", ["id": .string(device.id)]) }
    func playHere() { core.send("connect.here", ["play": true]) }
    func update(_ device: PlayDevice, _ patch: JSON) { core.send("connect.update", ["id": .string(device.id), "patch": patch]) }
    func version(_ kind: VersionKind) { core.send("player.version", ["kind": .string(kind.rawValue)]) }

    func transition(_ mode: String) { core.send("player.transition", ["mode": .string(mode)]) }
    func expressiveness(_ v: Double) { core.send("player.expressiveness", ["value": .number(v)]) }
    func normalize(_ on: Bool) { core.send("player.normalize", ["on": .bool(on)]) }
    func volume(_ v: Double) { core.send("player.volume", ["volume": .number(v)]) }
    /// `nil` — туда же, куда вся система.
    func output(_ o: AudioOutput?) { core.send("audio.output", ["id": JSON(o?.id)]); refreshOutputs() }
    func refreshOutputs() { Task { try? await Task.sleep(for: .milliseconds(250)); if let l: [AudioOutput] = try? await core.call("audio.outputs") { outputs = l; onChange() } } }
    func mute(_ on: Bool) { core.send("player.muted", ["muted": .bool(on)]) }
    func sleep(_ timer: JSON) { core.send("audio.sleep", ["timer": timer]) }

    func preview(_ track: Track, startMs: Int? = nil) async -> Bool {
        (try? await core.call("player.preview", ["track": .init(model: track), "startMs": JSON(startMs)])) ?? false
    }
    func stopPreview(resume: Bool? = nil) { core.send("player.previewStop", ["resume": JSON(resume)]) }
}
