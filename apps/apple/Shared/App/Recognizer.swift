import AVFoundation
import Observation
import ShazamKit

/// «Распознать»: Shazam слушает микрофон, сервер находит песню в каталоге.
@MainActor @Observable
final class Recognizer {
    enum Phase: Equatable { case idle, listening, resolving, nomatch, failed(String), found(Recognition) }
    private(set) var phase = Phase.idle
    private(set) var heard: RecognizeRequest?
    private(set) var history: [Recognition] = []
    @ObservationIgnored private var work: Task<Void, Never>?
    @ObservationIgnored private var session: SHManagedSession?
    private static let limit = Duration.seconds(15)

    func start(_ app: AppModel) {
        work?.cancel()
        (phase, heard) = (.listening, nil)
        work = Task {
            let playing = app.player.isPlaying && !app.player.now.device.remote && !app.player.now.device.mirrored
            // Своя музыка мешает слушать чужую: не узнали — продолжится, узнали — останется на паузе
            if playing { app.player.pause() }
            do {
                let match = try await listen()
                try Task.checkCancellation()
                (heard, phase) = (match, .resolving)
                do {
                    let r: Recognition = try await app.core.api("POST", "/api/recognize/resolve", .init(model: match))
                    try Task.checkCancellation()
                    history = [r] + history.filter { $0.id != r.id }
                    phase = .found(r)
                } catch { if !Task.isCancelled { phase = .failed("network") } }
            } catch {
                if playing { app.player.play() }
                guard !Task.isCancelled else { return }
                phase = switch error { case Failure.noMatch: .nomatch; case Failure.permission: .failed("permission"); case Failure.noMicrophone: .failed("no_microphone"); default: .failed("shazam") }
            }
        }
    }
    func show(_ r: Recognition) { phase = .found(r) }
    func stop() { work?.cancel(); session?.cancel(); (work, session, phase) = (nil, nil, .idle) }

    private enum Failure: Error { case noMatch, permission, noMicrophone, shazam }
    private func listen() async throws -> RecognizeRequest {
        #if DEBUG
        // В симуляторе слушать нечего: DW_RECOGNIZE="Название|Исполнитель"
        if let mock = ProcessInfo.processInfo.environment["DW_RECOGNIZE"] {
            try await Task.sleep(for: .seconds(2))
            let p = mock.split(separator: "|").map(String.init)
            guard p.count > 1 else { throw Failure.noMatch }
            return RecognizeRequest(artist: p[1], title: p[0])
        }
        #endif
        guard await AVCaptureDevice.requestAccess(for: .audio) else { throw Failure.permission }
        guard AVCaptureDevice.default(for: .audio) != nil else { throw Failure.noMicrophone }
        let s = SHManagedSession()
        session = s
        let timer = Task { try await Task.sleep(for: Self.limit); s.cancel() }
        defer { timer.cancel(); session = nil }
        switch await s.result() {
        case .match(let m):
            guard let x = m.mediaItems.first, let title = x.title else { throw Failure.noMatch }
            return RecognizeRequest(appleMusicId: x.appleMusicID, artist: x.artist ?? "", artworkUrl: x.artworkURL?.absoluteString, isrc: x.isrc, shazamId: x.shazamID, title: title)
        case .noMatch: throw Failure.noMatch
        case .error(let e, _):
            Core.log.error("shazam: \(String(describing: e), privacy: .public)")
            throw timer.isCancelled || (e as? SHError)?.code == .matchAttemptFailed ? Failure.shazam : Failure.noMatch
        }
    }

    func loadHistory(_ app: AppModel) async { if let p: RecognitionPage = try? await app.core.get("/api/recognize/history?limit=20") { history = p.items } }
    func remove(_ r: Recognition, _ app: AppModel) {
        let before = history
        history.removeAll { $0.id == r.id }
        Task { do { try await app.core.run("DELETE", "/api/recognize/history/\(r.id)") } catch { history = before; app.show("components.recognize.History.removeFailed", error: true) } }
    }
}
