import AVFoundation
import Foundation
import Observation

/// «Слушать вместе», сторона гостя: чужая очередь, свои треки, голос за пропуск и «Слушать у себя».
/// Токен гостя действует только на `/api/jam/guest/*` этой сессии, поэтому запросы идут мимо ядра.
@MainActor @Observable
final class JamVisit {
    enum Phase { case loading, join, inside, ended, removed }
    enum Listening { case off, loading, on, unavailable }
    struct Heart: Identifiable { let id = UUID(); var name: String; var x: Double }

    private(set) var phase = Phase.loading
    private(set) var invite: JamInvite?
    private(set) var view: JamGuestView?
    private(set) var now: JamNow?
    private(set) var hearts: [Heart] = []
    private(set) var listening = Listening.off
    private(set) var busy = false
    @ObservationIgnored var onError: (String) -> Void = { _ in }
    @ObservationIgnored var onListen: () -> Void = {}

    let code: String
    private let core: Core
    private let server: URL?
    /// Вернулись на экран — тот же гость, а не ещё один с тем же именем.
    private static var tokens: [String: String] = [:]
    private var token: String? { get { Self.tokens[code] } set { Self.tokens[code] = newValue } }
    /// Время сервера минус время здесь.
    @ObservationIgnored private var offset: TimeInterval = 0
    @ObservationIgnored private var at = Date.now
    @ObservationIgnored private var tasks: [Task<Void, Never>] = []
    @ObservationIgnored private var socket: URLSessionWebSocketTask?
    @ObservationIgnored private let audio = AVPlayer()
    @ObservationIgnored private var loaded: String?

    init(code: String, server: String, core: Core) { (self.code, self.server, self.core) = (code, URL(string: server), core) }

    // MARK: вход и выход

    func start() async {
        guard tasks.isEmpty, phase == .loading else { return }
        do { invite = try await core.get("/api/jam/join/\(code.query)") }
        catch { phase = .ended; return }
        if token != nil { enter() } else { phase = .join }
    }

    func join(_ name: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            let j: JamJoined = try await core.api("POST", "/api/jam/join/\(code.query)", ["name": name.isEmpty ? .null : .string(String(name.prefix(32)))])
            token = j.token
            enter()
        } catch {
            switch (error as? CoreError)?.code {
            case "jam_ended": phase = .ended
            case "too_many_requests": onError("slowDown")
            default: onError("joinFailed")
            }
        }
    }

    func leave() async {
        _ = try? await send("POST", "leave")
        token = nil
        close()
        (view, now, phase) = (nil, nil, .join)
    }

    /// Экран закрыли: гость остаётся в сессии, звук и связь — нет.
    func close() {
        tasks.forEach { $0.cancel() }
        tasks = []
        socket?.cancel(with: .goingAway, reason: nil)
        socket = nil
        silence()
    }

    private func enter() {
        phase = .inside
        tasks = [
            Task { [weak self] in await self?.connect() },
            Task { [weak self] in while !Task.isCancelled { try? await Task.sleep(for: .milliseconds(500)); await self?.follow() } },
        ]
    }

    private func gone(_ to: Phase) { token = nil; close(); phase = to }

    // MARK: связь

    private func send(_ method: String, _ path: String, _ body: JSON? = nil) async throws -> Data {
        guard let token, let url = URL(string: "/api/jam/guest" + (path.isEmpty ? "" : "/" + path), relativeTo: server) else { throw CoreError() }
        var r = URLRequest(url: url, timeoutInterval: 20)
        r.httpMethod = method
        r.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        if let body { r.httpBody = try JSONEncoder().encode(body); r.setValue("application/json", forHTTPHeaderField: "Content-Type") }
        let (data, reply) = try await URLSession.shared.data(for: r)
        let status = (reply as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            var e = CoreError(status: status, code: "internal")
            if let j = try? JSONDecoder().decode(JSON.self, from: data) { e.code = j["code"].string ?? j["error"]["code"].string ?? e.code }
            switch e.code {
            case "jam_ended", "unauthorized": gone(.ended)
            case "jam_removed": gone(.removed)
            default: break
            }
            throw e
        }
        return data
    }
    private func ask<T: Decodable>(_ method: String, _ path: String, _ body: JSON? = nil) async throws -> T { try await JSONDecoder().decode(T.self, from: send(method, path, body)) }

    private func refresh() async {
        guard let v: JamGuestView = try? await ask("GET", "") else { return }
        view = v
        set(v.now)
    }
    private func set(_ n: JamNow?) {
        if let n, let d = Format.date(n.at) { (at, offset) = (d, d.timeIntervalSinceNow) }
        now = n
    }

    /// События сессии; пропала связь — подключаемся снова и перечитываем.
    private func connect() async {
        var wait = 1.0
        while !Task.isCancelled, phase == .inside, let token {
            await refresh()
            guard phase == .inside, var c = server.flatMap({ URLComponents(url: $0, resolvingAgainstBaseURL: false) }) else { return }
            (c.scheme, c.path, c.queryItems) = (c.scheme == "http" ? "ws" : "wss", "/api/jam/guest/ws", [URLQueryItem(name: "token", value: token)])
            guard let url = c.url else { return }
            let s = URLSession.shared.webSocketTask(with: url)
            socket = s
            s.resume()
            while !Task.isCancelled, let m = try? await s.receive() {
                wait = 1
                guard case .string(let text) = m, let e = try? JSONDecoder().decode(ServerEvent.self, from: Data(text.utf8)) else { continue }
                apply(e)
            }
            s.cancel(with: .goingAway, reason: nil)
            guard !Task.isCancelled, phase == .inside else { return }
            try? await Task.sleep(for: .seconds(wait))
            wait = min(20, wait * 2)
        }
    }

    private func apply(_ e: ServerEvent) {
        switch e {
        case .jamNow(let e): set(e.now); Task { await follow() }
        case .jamChanged(let e):
            if e.ended == true { gone(.ended) }
            else if let r = e.removed, r == view?.me.id { gone(.removed) }
            else { Task { await refresh() } }
        case .jamReaction(let e):
            let h = Heart(name: e.guestName, x: .random(in: 0.2...0.8))
            hearts.append(h)
            Task { try? await Task.sleep(for: .seconds(2.2)); hearts.removeAll { $0.id == h.id } }
        default: break
        }
    }

    /// Позиция у хозяина: между событиями идёт сама.
    func positionMs(at date: Date = .now) -> Int {
        guard let n = now else { return 0 }
        guard n.playing else { return n.positionMs }
        let ms = n.positionMs + max(0, Int((date.timeIntervalSince(at) + offset) * 1000))
        return n.durationMs > 0 ? min(n.durationMs, ms) : ms
    }

    // MARK: что может гость

    enum Mark { case queued, pending }
    func mark(_ id: String) -> Mark? {
        let mine = view?.mine.filter { $0.track.id == id } ?? []
        if mine.contains(where: { $0.status == .pending }) { return .pending }
        if now?.current?.track.id == id || now?.queue.contains(where: { $0.track.id == id }) == true || mine.contains(where: { $0.status == .added }) { return .queued }
        return nil
    }

    func search(_ q: String) async throws -> [JamTrack] {
        struct Found: Decodable { var items: [JamTrack] }
        do { return try await (ask("GET", "search?q=\(q.query)") as Found).items }
        catch let e as CoreError where phase == .inside { onError(e.code == "too_many_requests" ? "slowDown" : "searchFailed"); throw e }
    }

    /// `true` — уже в очереди, `false` — ждёт хозяина, `nil` — не вышло.
    func add(_ x: JamTrack) async -> Bool? {
        guard !busy else { return nil }
        busy = true
        defer { busy = false }
        do {
            let r: JamRequest = try await ask("POST", "queue", ["trackId": .string(x.id)])
            view?.mine.insert(r, at: 0)
            return r.status != .pending
        } catch {
            guard phase == .inside else { return nil }
            let words = ["already_queued": "alreadyQueued", "nothing_playing": "nothingPlaying", "too_many_pending": "tooManyPending", "forbidden": "addingOff", "explicit_off": "explicitOff", "too_many_requests": "slowDown"]
            onError(words[(error as? CoreError)?.code ?? ""] ?? "addFailed")
            return nil
        }
    }

    func react() async {
        do { _ = try await send("POST", "react", ["kind": "heart"]) }
        catch { if (error as? CoreError)?.code == "too_many_requests" { onError("slowDown") } }
    }

    func skip() async {
        do { view?.skip = try await ask("POST", "skip") }
        catch { if phase == .inside { onError((error as? CoreError)?.code == "nothing_playing" ? "nothingPlaying" : "skipFailed") } }
    }

    // MARK: «Слушать у себя»

    func toggleListen() async {
        guard listening == .off else { return silence() }
        // Своя музыка и чужая вместе не играют
        onListen()
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setCategory(.playback)
        try? AVAudioSession.sharedInstance().setActive(true)
        #endif
        listening = .loading
        await follow()
    }

    private func silence() {
        audio.pause()
        audio.replaceCurrentItem(with: nil)
        (loaded, listening) = (nil, .off)
    }

    /// Тот же трек с той же позиции: разошлись больше чем на 1,2 секунды — догоняем.
    private func follow() async {
        guard listening != .off, let n = now else { return }
        guard let id = n.current?.track.id, n.live else { audio.pause(); return }
        if loaded != id {
            (loaded, listening) = (id, .loading)
            audio.pause()
            do {
                let s: JamStream = try await ask("GET", "stream/\(id)")
                guard loaded == id, listening != .off, let url = URL(string: s.url, relativeTo: server) else { return }
                audio.replaceCurrentItem(with: AVPlayerItem(url: url))
            } catch {
                guard loaded == id, listening != .off else { return }
                if (error as? CoreError)?.code == "forbidden" { silence() } else { listening = .unavailable }
                return
            }
        }
        guard listening != .unavailable, let item = audio.currentItem else { return }
        if item.status == .failed { listening = .unavailable; return }
        guard item.status == .readyToPlay else { return }
        let want = Double(positionMs()) / 1000
        if abs(audio.currentTime().seconds - want) > (n.playing ? 1.2 : 1) { await audio.seek(to: CMTime(seconds: want, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) }
        if n.playing, listening != .off { audio.play() } else { audio.pause() }
        if listening == .loading { listening = .on }
    }
}

extension JamTrack {
    var fullTitle: String { version.isEmpty ? title : "\(title) (\(version))" }
    var artistLine: String { artists.joined(separator: ", ") }
}
