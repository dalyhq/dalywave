import Foundation
import Observation

/// Режим вечеринки: сцена для телевизора или проектора, гости с QR и настройки, которые меняют волну хозяина.
@MainActor @Observable
final class PartyHost {
    private(set) var party: Party?
    private(set) var busy = false
    @ObservationIgnored var onError: () -> Void = {}
    /// «Диджей» включается там, где играет звук, если устройство это умеет.
    @ObservationIgnored var onDj: () -> Void = {}
    private let core: Core
    private let jam: JamHost
    init(core: Core, jam: JamHost) { (self.core, self.jam) = (core, jam) }

    var active: Bool { party?.active == true }

    func load() async { if let p: Party = try? await core.get("/api/party") { party = p } }
    func reset() { party = nil }
    func apply(_ e: ServerEvent) { if case .partyChanged(let p) = e { party = p } }

    /// Сцена открыта — вечеринка идёт, и «Слушать вместе» для QR открыто.
    func open() async {
        await load()
        if active { await jam.load() } else { await update(["active": true]) }
    }

    func update(_ patch: JSON) async {
        guard !busy else { return }
        busy = true
        do {
            party = try await core.api("PATCH", "/api/party", patch)
            if patch["active"].bool == true { await jam.load() }
            if party?.settings.dj == true, patch["active"].bool == true || patch["dj"].bool == true { onDj() }
        } catch { onError() }
        busy = false
    }
}
