import Foundation
import Observation

/// Живые обложки и клипы: что есть у трека и где клип должен быть под музыку.
@MainActor @Observable
final class Motion {
    struct Clip: Equatable {
        var url: URL
        var sync: ClipSync?
        /// Секунда клипа для этой секунды трека; `nil` — здесь кадров клипа нет.
        func seconds(at ms: Int) -> Double? {
            let p = Double(ms)
            guard let sync else { return nil }
            if let parts = sync.segments, !parts.isEmpty {
                for s in parts { let v = (p - Double(s.offsetMs)) / s.rate; if v >= Double(s.videoStartMs), v < Double(s.videoEndMs) { return v / 1000 } }
                return nil
            }
            let v = (p - Double(sync.offsetMs)) / sync.rate / 1000
            return v >= 0 ? v : nil
        }
    }
    private var known: [String: TrackClip] = [:]
    private let core: Core
    private let library: Library
    init(core: Core, library: Library) { (self.core, self.library) = (core, library) }

    var allowed: Bool { Prefs.shared.motion && library.offline.online && !(Prefs.shared.motionWifi && library.offline.network == "cellular") }
    func reset() { known = [:] }

    func load(_ tracks: [Track]) async {
        guard allowed else { return }
        // Клип на сервере ещё ищется — спросим ещё пару раз
        for _ in 0..<4 where !Task.isCancelled {
            let ask = tracks.map(\.id).filter { known[$0] == nil || known[$0]?.state == .pending || known[$0]?.motion?.state == .pending }
            guard !ask.isEmpty else { return }
            guard let l: ClipList = try? await core.api("POST", "/api/clips", ["trackIds": .array(ask.map(JSON.string))]) else { return }
            for c in l.items { known[c.trackId] = c }
            try? await Task.sleep(for: .seconds(7))
        }
    }
    func resolve(_ path: String?) -> URL? { path.flatMap { URL(string: $0, relativeTo: server)?.absoluteURL } }
    @ObservationIgnored var server: URL?

    func hasClip(_ t: Track) -> Bool { known[t.id]?.state == .ready }
    /// «Скрыть клип» — у себя; отмена возвращает.
    func hide(_ t: Track, _ app: AppModel) {
        let was = known[t.id], path = "/api/tracks/\(t.id)/clip/hide"
        known[t.id]?.state = .none
        Task {
            do { try await core.run("POST", path); app.show("track.clipHidden", icon: "check") { Task { try? await self.core.run("DELETE", path); self.known[t.id] = was } } }
            catch { known[t.id] = was; app.show("track.clipFailed", error: true) }
        }
    }

    func clip(_ t: Track?) -> Clip? {
        guard allowed, Prefs.shared.clip != .off, let c = t.flatMap({ known[$0.id] }), c.state == .ready, c.sync != nil, let url = resolve(c.url) else { return nil }
        return Clip(url: url, sync: c.sync)
    }
    func cover(_ t: Track?) -> URL? {
        guard allowed, let m = t.flatMap({ known[$0.id] })?.motion, m.state == .ready else { return nil }
        return resolve(m.square ?? m.tall)
    }
}
