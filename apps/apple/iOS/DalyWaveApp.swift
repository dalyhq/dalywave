import AuthenticationServices
import Intents
import SwiftUI

@main
struct DalyWaveApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate

    var body: some Scene {
        WindowGroup {
            Group {
                switch delegate.app {
                case .success(let app): RootView().environment(app).modifier(PhoneEnvironment(app: app, widgets: delegate.widgets))
                case .failure(let e): EmptyState(symbol: "exclamationmark.triangle", title: t("common.crashed"), text: e.localizedDescription)
                }
            }
            .background(Ink.ink1)
        }
    }
}

final class AppDelegate: NSObject, UIApplicationDelegate {
    let host = PhoneHost()
    private(set) var app: Result<AppModel, any Error> = .failure(CoreError())
    private var media: NowPlayingCenter?
    private(set) var widgets: WidgetSync?

    func application(_ application: UIApplication, willFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        WaveRenderer.warm()
        app = Result { try AppModel(config: host.config(), host: host) }
        if let model = try? app.get() {
            host.attach(model.core)
            media = NowPlayingCenter(model)
            Push.shared.start(model)
            widgets = WidgetSync(model)
            FocusWave.shared.app = model
            Beat.shared.start(model)
            WatchLink.shared.start()
        }
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) { Push.shared.received(token) }
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession id: String, completionHandler: @escaping () -> Void) {
        nonisolated(unsafe) let done = completionHandler
        SystemDownloads.shared.woken { done() }
    }
    /// Телефон стоит прямо, а сцену вечеринки можно положить набок.
    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        if UIDevice.current.userInterfaceIdiom == .pad { .all } else if (try? app.get())?.router.party == true { .allButUpsideDown } else { .portrait }
    }
    /// Siri и HomePod: расширение разобрало запрос, играет приложение.
    func application(_ application: UIApplication, handlerFor intent: INIntent) -> Any? { intent is INPlayMediaIntent ? SiriRequests() : nil }
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        if options.shortcutItem != nil { Self.recognize() }
        let c = UISceneConfiguration(name: nil, sessionRole: session.role)
        c.delegateClass = QuickActions.self
        return c
    }
    /// Долгое нажатие на значок → «Распознать».
    static func recognize() { Task { if let app = AppModel.current, await app.whenReady(), app.canRecognize { app.recognizer.stop(); app.router.sheet = .recognize } } }
    func applicationWillTerminate(_ application: UIApplication) { (try? app.get())?.core.close() }
}

final class QuickActions: NSObject, UIWindowSceneDelegate {
    func windowScene(_ scene: UIWindowScene, performActionFor item: UIApplicationShortcutItem) async -> Bool { AppDelegate.recognize(); return true }
}

/// То, что есть только у iPhone и iPad: окно входа, вывод звука, жизнь приложения.
private struct PhoneEnvironment: ViewModifier {
    let app: AppModel
    let widgets: WidgetSync?
    @Environment(\.webAuthenticationSession) private var web
    @Environment(\.scenePhase) private var phase
    @State private var route = AudioRoute.shared

    func body(content: Content) -> some View {
        content
            .environment(\.openSignIn, OpenSignIn { url in
                do { return try await web.authenticate(using: url, callbackURLScheme: "dalywave", preferredBrowserSession: nil) }
                catch let e as ASWebAuthenticationSessionError where e.code == .canceledLogin { return nil }
            })
            .environment(\.routePicker, AnyView(RoutePicker()))
            .environment(\.outputName, route.name)
            .environment(\.playerExtras, AnyView(BeatItem()))
            .environment(\.waveExtras, AnyView(FocusToggle()))
            .onOpenURL { app.open($0) }
            .onChange(of: app.phase, initial: true) { signed($1) }
            .onChange(of: app.canRecognize, initial: true) { UIApplication.shared.shortcutItems = $1 ? [UIApplicationShortcutItem(type: "rest.daly.wave.recognize", localizedTitle: t("components.recognize.Button.label"), localizedSubtitle: nil, icon: UIApplicationShortcutIcon(systemImageName: "shazam.logo"))] : [] }
            .onChange(of: app.unread) { Push.shared.badge($1) }
            .onChange(of: phase, initial: true) {
                app.core.signal("visible", .bool($1 == .active))
                TVPairing.shared.refresh(app, active: $1 == .active)
                if $1 == .active { FocusWave.shared.check(); Task { await Push.shared.refresh() } }
                app.core.signal("levels", .bool($1 == .active))
                // Свернули — отправить прослушивания, пока система не усыпила
                if $1 == .background {
                    let task = UIApplication.shared.beginBackgroundTask()
                    Task { async let w: Void? = widgets?.refresh(); try? await Task.sleep(for: .seconds(3)); _ = await w; UIApplication.shared.endBackgroundTask(task) }
                }
            }
    }
    private func signed(_ phase: AppModel.Phase) {
        switch phase {
        case .ready:
            Push.shared.ready()
            SiriRequests.prepare()
            FocusWave.shared.check()
            TVPairing.shared.refresh(app, active: true)
            WatchLink.shared.accountChanged(signedIn: true)
            // Сначала экран и звук, виджеты — чуть позже
            Task { try? await Task.sleep(for: .seconds(8)); await widgets?.refresh(force: true) }
        case .login, .server:
            widgets?.signedOut()
            WatchLink.shared.accountChanged(signedIn: false)
        default: break
        }
    }
}
