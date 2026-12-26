import WatchConnectivity

/// Apple Watch: своего входа у часов нет — iPhone просит у сервера для них отдельный ключ и передаёт.
/// Часы шлют `["request": "pair"]`, ответ — `["server", "token", "userName"]` или `["error": …]`.
final class WatchLink: NSObject, WCSessionDelegate, @unchecked Sendable {
    static let shared = WatchLink()
    private static let delivered = "watch.firstKeyDelivered"

    func start() {
        guard WCSession.isSupported() else { return }
        WCSession.default.delegate = self
        WCSession.default.activate()
    }
    private var ready: Bool { let s = WCSession.default; return WCSession.isSupported() && s.activationState == .activated && s.isPaired && s.isWatchAppInstalled }

    /// Вошли или вышли на iPhone — часы узнают, даже если их приложение закрыто.
    func accountChanged(signedIn: Bool) {
        guard ready else { return }
        if signedIn { push() } else { WCSession.default.transferUserInfo(["error": "signedOut"]) }
    }
    private func push() { Task { let key = await pair(); if ready { WCSession.default.transferUserInfo(key) } } }

    @MainActor private func pair() async -> [String: String] {
        guard let app = AppModel.current else { return ["error": "failed"] }
        guard await app.whenReady() else { return ["error": "signedOut"] }
        struct Key: Codable, Sendable { var token: String; var user: User }
        do {
            let k: Key = try await app.core.api("POST", "/api/auth/app/pair", ["platform": "watchos", "appVersion": .string(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0")])
            return ["server": app.server.url, "token": k.token, "userName": k.user.name]
        } catch { return ["error": Self.code(error)] }
    }
    static func code(_ e: any Error) -> String { switch (e as? CoreError)?.status { case 401: "signedOut"; case 0: "offline"; default: "failed" } }

    func session(_ s: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: (any Error)?) {}
    func sessionDidBecomeInactive(_ s: WCSession) {}
    func sessionDidDeactivate(_ s: WCSession) { s.activate() }
    /// Часы поставили приложение: ключ сразу, чтобы первое открытие не ждало.
    func sessionWatchStateDidChange(_ s: WCSession) {
        guard s.isPaired, s.isWatchAppInstalled, !UserDefaults.standard.bool(forKey: Self.delivered) else { return }
        UserDefaults.standard.set(true, forKey: Self.delivered)
        push()
    }
    func session(_ s: WCSession, didReceiveMessage m: [String: Any], replyHandler: @escaping ([String: Any]) -> Void) {
        guard m["request"] as? String == "pair" else { return replyHandler([:]) }
        nonisolated(unsafe) let reply = replyHandler
        Task { reply(await self.pair()) }
    }
    func session(_ s: WCSession, didReceiveUserInfo info: [String: Any] = [:]) { if info["request"] as? String == "pair" { push() } }
}
