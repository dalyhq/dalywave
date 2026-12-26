import AppKit
import UserNotifications

/// Уведомления, пока приложение открыто: окно не впереди — новость показывает система.
@MainActor
final class Notices: NSObject, UNUserNotificationCenterDelegate {
    static let shared = Notices()
    private weak var app: AppModel?

    func start(_ app: AppModel) {
        self.app = app
        UNUserNotificationCenter.current().delegate = self
        Task { [weak app] in
            guard let events = app?.live.events else { return }
            for await e in events { if case .notificationNew(let n) = e, !NSApp.isActive { await show(n) } }
        }
    }

    private func show(_ n: AppNotification) async {
        let center = UNUserNotificationCenter.current()
        // Разрешение спрашиваем, когда есть что показать
        guard (try? await center.requestAuthorization(options: [.alert, .sound, .badge])) == true else { return }
        let c = UNMutableNotificationContent()
        (c.title, c.body) = (n.title, n.body)
        if let l = n.link { c.userInfo = ["link": l] }
        try? await center.add(UNNotificationRequest(identifier: n.id, content: c, trigger: nil))
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive r: UNNotificationResponse) async {
        let link = r.notification.request.content.userInfo["link"] as? String
        await MainActor.run {
            AppDelegate.shared.windows.showMain()
            if let link, link.hasPrefix("/") { app?.visit(link) }
        }
    }
}
