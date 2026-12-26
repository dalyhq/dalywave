import Foundation
import Observation

/// «Слушать вместе», сторона хозяина: гости заходят по ссылке без аккаунта и добавляют треки.
@MainActor @Observable
final class JamHost {
    private(set) var jam: Jam?
    private(set) var busy = false
    @ObservationIgnored var onReaction: (String) -> Void = { _ in }
    @ObservationIgnored var onError: (String) -> Void = { _ in }
    private let core: Core
    init(core: Core) { self.core = core }

    func load() async { if let o: JamOverview = try? await core.get("/api/jam") { jam = o.jam } }
    func reset() { jam = nil }

    func apply(_ e: ServerEvent) {
        switch e {
        case .jamChanged(let c): if c.ended == true, jam?.id == c.jamId { jam = nil } else { Task { await load() } }
        case .jamReaction(let r): if r.jamId == jam?.id { onReaction(r.guestName) }
        default: break
        }
    }

    /// Строка под «Слушать вместе»: зачем это или сколько гостей.
    var hint: String {
        guard let jam else { return t("jam.hint") }
        return jam.guests.isEmpty ? t("jam.running") : t("jam.withGuests", ["n": "\(jam.guests.count)"])
    }

    /// Кто из гостей добавил трек — подпись в очереди.
    func addedBy(_ trackId: String) -> String? { jam?.requests.first { $0.status == .added && $0.track.id == trackId }?.guestName }

    func start() { run("jam.startFailed") { self.jam = try await self.core.api("POST", "/api/jam") } }
    func update(_ patch: JSON) { run { self.jam = try await self.core.api("PATCH", "/api/jam", patch) } }
    func answer(_ r: JamRequest, _ yes: Bool) { run { self.jam = try await self.core.api("POST", "/api/jam/requests/\(r.id)/\(yes ? "approve" : "decline")") } }
    func remove(_ g: JamGuest) { run { try await self.core.run("DELETE", "/api/jam/guests/\(g.id)"); await self.load() } }
    func end() { run { try await self.core.run("DELETE", "/api/jam"); self.jam = nil } }

    private func run(_ failed: String = "jam.failed", _ act: @escaping () async throws -> Void) {
        guard !busy else { return }
        busy = true
        Task {
            do { try await act() } catch { onError((error as? CoreError)?.code == "nothing_playing" ? "jam.nothingPlaying" : failed) }
            busy = false
        }
    }
}
