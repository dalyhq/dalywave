import SwiftUI
import UserNotifications

/// Уведомления Apple: разрешение, адрес устройства на сервере, значок и нажатие.
@MainActor @Observable
final class Push: NSObject, UNUserNotificationCenterDelegate {
    static let shared = Push()
    private(set) var status = UNAuthorizationStatus.notDetermined
    private(set) var token: String?
    @ObservationIgnored weak var app: AppModel?
    @ObservationIgnored private var pending: String?

    var on: Bool { status == .authorized && !Prefs.shared.pushOff }

    func start(_ app: AppModel) {
        self.app = app
        UNUserNotificationCenter.current().delegate = self
        Task { await refresh() }
    }
    /// При каждом запуске адрес отправляется заново: система его меняет.
    func refresh() async {
        status = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        if on { UIApplication.shared.registerForRemoteNotifications() }
    }
    func turn(_ on: Bool) async {
        Prefs.shared.pushOff = !on
        if on {
            _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .badge, .sound])
            await refresh()
            if token != nil { await send() }
        } else {
            UIApplication.shared.unregisterForRemoteNotifications()
            if let token { do { try await app?.core.run("DELETE", "/api/notifications/push", ["token": .string(token)]) } catch { app?.show("notify.disableFailed", error: true) } }
        }
    }
    func received(_ data: Data) {
        token = data.map { String(format: "%02x", $0) }.joined()
        Task { await send() }
    }
    /// Вошли в аккаунт — адрес нужен и ему.
    func send() async {
        guard on, let token, let app, app.phase == .ready, !app.isDemo else { return }
        #if DEBUG
        let environment = "sandbox"
        #else
        let environment = "production"
        #endif
        try? await app.core.run("POST", "/api/notifications/push", ["channel": "apns", "token": .string(token), "environment": .string(environment), "name": .string(UIDevice.current.name), "utcOffsetMin": .number(Double(TimeZone.current.secondsFromGMT() / 60))])
    }
    func badge(_ n: Int) { if status == .authorized { UNUserNotificationCenter.current().setBadgeCount(n) } }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive r: UNNotificationResponse) async {
        guard let link = r.notification.request.content.userInfo["link"] as? String, link.hasPrefix("/") else { return }
        await MainActor.run { open(link) }
    }
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent n: UNNotification) async -> UNNotificationPresentationOptions { [.banner, .list, .badge] }

    /// Нажали до того, как приложение вошло, — откроем, когда войдёт.
    private func open(_ link: String) { if app?.phase == .ready { app?.visit(link) } else { pending = link } }
    func ready() { if let pending { app?.visit(pending) }; pending = nil; Task { await send() } }
}

struct PushSection: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var open
    var body: some View {
        let push = Push.shared
        Section {
            Toggle(t("notify.device"), isOn: Binding { push.on } set: { on in
                if on, push.status == .denied, let url = URL(string: UIApplication.openNotificationSettingsURLString) { Prefs.shared.pushOff = false; open(url) }
                else { Task { await push.turn(on) } }
            })
            if push.on {
                Button(t("notify.test")) { Task { do { let r: PushTest = try await app.core.api("POST", "/api/notifications/test"); app.show(r.devices > 0 ? "notify.testSent" : "notify.testFailed", error: r.devices == 0) } catch { app.show("notify.testFailed", error: true) } } }
            }
        } footer: { if push.status == .denied { Text(t("notify.deniedApp")) } }
        .task { await push.refresh() }
    }
}
