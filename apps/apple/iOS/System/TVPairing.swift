import Network
import UIKit

/// Apple TV рядом. Недавние серверы лежат в iCloud — телевизор с тем же Apple ID предложит их сам. А пока
/// приложение открыто, оно ищет в сети телевизор на экране входа и спрашивает, пустить ли его.
/// Разговор — строки JSON: hello → code → approved или error; код подтверждает этот iPhone.
@MainActor
final class TVPairing {
    static let shared = TVPairing()
    private weak var app: AppModel?
    private var browser: NWBrowser?
    private var connection: NWConnection?
    /// «Не сейчас» не повторяется, пока телевизор не уйдёт из сети.
    private var asked: Set<String> = []

    func refresh(_ app: AppModel, active: Bool) {
        self.app = app
        publish()
        if active, app.phase == .ready, !app.isDemo { browse() } else { browser?.cancel(); browser = nil }
    }

    private func publish() {
        guard let server = app?.server, server.chosen else { return }
        var list = server.recent.map { (url: $0.url, name: $0.name) }
        if !list.contains(where: { $0.url == server.url }) { list.insert((server.url, nil), at: 0) }
        let store = NSUbiquitousKeyValueStore.default, time = Date.now.timeIntervalSince1970 * 1000
        let rows: [[String: Any]] = list.prefix(8).enumerated().map { i, s in
            var row: [String: Any] = ["url": s.url, "usedAt": time - Double(i)]
            if let n = s.name { row["name"] = n }
            return row
        }
        if (store.array(forKey: "servers") as? [[String: Any]])?.map({ $0["url"] as? String }) == rows.map({ $0["url"] as? String }) { return }
        store.set(rows, forKey: "servers")
        store.synchronize()
    }

    private func browse() {
        guard browser == nil else { return }
        let b = NWBrowser(for: .bonjour(type: "_dalywave-pair._tcp", domain: nil), using: .tcp)
        b.browseResultsChangedHandler = { results, _ in
            let found = results.compactMap { r in if case .service(let name, _, _, _) = r.endpoint { (name, r.endpoint) } else { nil } }
            Task { @MainActor in self.found(found) }
        }
        b.start(queue: .main)
        browser = b
    }
    private func found(_ list: [(String, NWEndpoint)]) {
        asked.formIntersection(list.map(\.0))
        guard let (name, endpoint) = list.first(where: { !asked.contains($0.0) }) else { return }
        asked.insert(name)
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
        guard var top = scene?.keyWindow?.rootViewController else { return }
        while let p = top.presentedViewController { top = p }
        let ask = UIAlertController(title: String(format: String(localized: "%@ wants to connect"), name), message: String(localized: "The Apple TV will sign in to DalyWave with your account on this server."), preferredStyle: .alert)
        ask.addAction(UIAlertAction(title: String(localized: "Not now"), style: .cancel))
        ask.addAction(UIAlertAction(title: String(localized: "Allow"), style: .default) { _ in Task { await self.connect(endpoint) } })
        top.present(ask, animated: true)
    }

    private func connect(_ endpoint: NWEndpoint) async {
        guard let app else { return }
        connection?.cancel()
        let c = NWConnection(to: endpoint, using: .tcp)
        connection = c
        c.start(queue: .main)
        // Телевизор не ответил за минуту — закрываем
        let timer = Task { try await Task.sleep(for: .seconds(60)); c.cancel() }
        defer { timer.cancel() }
        send(["type": "hello", "server": .string(app.server.url), "name": .string(UIDevice.current.model)], c)
        var buffer = Data()
        while buffer.count < 16_384, let part = await Self.receive(c) {
            buffer += part
            while let end = buffer.firstIndex(of: 0x0A) {
                let line = buffer[buffer.startIndex..<end]
                buffer = Data(buffer[buffer.index(after: end)...])
                guard let m = try? JSONDecoder().decode(JSON.self, from: line), m["type"].string == "code", let code = m["userCode"].string else { continue }
                do { try await app.core.run("POST", "/api/auth/tv/approve", ["userCode": .string(code)]); send(["type": "approved"], c) }
                catch { send(["type": "error", "code": .string(WatchLink.code(error))], c) }
                try? await Task.sleep(for: .seconds(2))
                return c.cancel()
            }
        }
        c.cancel()
    }
    private func send(_ m: JSON, _ c: NWConnection) {
        guard var data = try? JSONEncoder().encode(m) else { return }
        data.append(0x0A)
        c.send(content: data, completion: .contentProcessed { _ in })
    }
    private nonisolated static func receive(_ c: NWConnection) async -> Data? {
        await withCheckedContinuation { k in c.receive(minimumIncompleteLength: 1, maximumLength: 4096) { data, _, _, error in k.resume(returning: error == nil ? data : nil) } }
    }
}
