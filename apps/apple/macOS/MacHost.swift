import AppKit
import IOKit.ps
import Network
import Security
import Synchronization

/// Ответы системы ядру: сеть, наушники, простой компьютера, связка ключей.
final class MacHost: CoreHost, @unchecked Sendable {
    private let monitor = NWPathMonitor()
    private let headphones = Mutex(false)

    /// Журнал приложения: «Консоль» показывает эту папку сама.
    static let logs = URL.libraryDirectory.appending(path: "Logs/\(Bundle.main.bundleIdentifier ?? "rest.daly.wave")")

    @MainActor func config() throws -> JSON {
        // Та же папка, что у прежнего приложения: вход, база и загрузки на месте
        let folder = URL.applicationSupportDirectory.appending(path: Bundle.main.bundleIdentifier ?? "rest.daly.wave")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let env = ProcessInfo.processInfo.environment
        return [
            "dataDir": .string(folder.path(percentEncoded: false)), "configDir": .string(folder.path(percentEncoded: false)),
            "logDir": .string(Self.logs.path(percentEncoded: false)), "platform": "macos", "kind": portable ? "laptop" : "desktop",
            "version": .string(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0"),
            "deviceName": .string(Host.current().localizedName ?? "Mac"),
            "defaultServer": JSON(env["DALYWAVE_DEFAULT_SERVER"]), "demoServer": JSON(env["DALYWAVE_DEMO_SERVER"]),
            "strings": Words.shared.forCore, "locale": .string(Words.shared.code),
            "volumeCap": JSON(env["DW_VOLUME"].flatMap(Double.init)), "legacy": Legacy.read() ?? [:], "desktop": desktop(env),
        ]
    }

    /// Чем ядро ведёт службы компьютера (docs/native/desktop.md). Чего в сборке нет, того нет и в настройках.
    private func desktop(_ env: [String: String]) -> JSON {
        var out: [String: JSON] = ["discordClientId": "1570333340383445002"]
        out["sharedDir"] = .string(Self.shared.path(percentEncoded: false))
        func add(_ key: String, _ url: URL) { if FileManager.default.fileExists(atPath: url.path(percentEncoded: false)) { out[key] = .string(url.path(percentEncoded: false)) } }
        let app = Bundle.main.bundleURL
        #if DEBUG
        // Сборка для разработки не берёт папки настоящего приложения и не обновляется
        let own = URL.applicationSupportDirectory.appending(path: "rest.daly.wave.dev")
        out["fetcherDir"] = .string(own.appending(path: "fetcher").path(percentEncoded: false))
        out["fetcherLog"] = .string(own.appending(path: "fetcher.log").path(percentEncoded: false))
        out["cacheDir"] = .string(URL.cachesDirectory.appending(path: "rest.daly.wave.dev").path(percentEncoded: false))
        out["sharedDir"] = .string(env["DW_SHARED"] ?? own.appending(path: "daly").path(percentEncoded: false))
        if let v = env["DW_FETCHER"] { add("fetcherPath", URL(filePath: v)) }
        if let v = env["DW_SAVER"] { add("saverPath", URL(filePath: v)) }
        if let v = env["DW_UPDATE_SERVER"] { out["updateServer"] = .string(v); add("appPath", app) }
        #else
        add("fetcherPath", app.appending(path: "Contents/MacOS/dalywave-fetcher"))
        add("saverPath", app.appending(path: "Contents/Resources/DalyWave.saver"))
        add("appPath", app)
        #endif
        return .object(out)
    }

    /// Папка домашнего агента, одна на все приложения Daly. DalyCinema живёт в песочнице, поэтому общее место — папка группы
    /// приложений; в сборке без подписи группы нет, и общая папка обычная.
    static let shared: URL = {
        let groups = SecTaskCreateFromSelf(nil).flatMap { SecTaskCopyValueForEntitlement($0, "com.apple.security.application-groups" as CFString, nil) } as? [String]
        let group = groups?.first { $0.hasSuffix(".rest.daly") }
        return group.flatMap { FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: $0) }?.appending(path: "Agent")
            ?? URL.homeDirectory.appending(path: ".config/daly")
    }()

    @MainActor func attach(_ app: AppModel) {
        let core = app.core
        monitor.pathUpdateHandler = { _ in core.signal("network") }
        monitor.start(queue: .global(qos: .utility))
        app.player.watch { [weak self, weak player = app.player] in
            let on = player?.outputs.first(where: \.current).map { ["headphones", "bluetooth"].contains($0.kind) } ?? false
            self?.headphones.withLock { $0 = on }
        }
        // Экран заблокирован давно, а к телефону подключили наушники — «Продолжить здесь?»
        let center = DistributedNotificationCenter.default()
        for (name, on) in [("com.apple.screenIsLocked", true), ("com.apple.screenIsUnlocked", false)] {
            center.addObserver(forName: .init(name), object: nil, queue: .main) { _ in core.send("connect.locked", ["on": .bool(on)]) }
        }
    }

    func ask(_ what: String, _ args: JSON) -> JSON? {
        switch what {
        case "network": return monitor.currentPath.status == .satisfied ? "wifi" : "none"
        case "headphones": return .bool(headphones.withLock { $0 })
        case "idle": return .number(CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: CGEventType(rawValue: ~0)!) * 1000)
        case "systemDownloads": return false
        case "backup.exclude":
            // Скачанную музыку можно скачать снова — в копии Time Machine ей незачем
            var url = URL(filePath: args["dir"].string ?? ""), v = URLResourceValues()
            v.isExcludedFromBackup = true
            try? url.setResourceValues(v)
            return nil
        default: return Keychain.answer(what, args)
        }
    }
}

/// Есть своя батарея — ноутбук.
private var portable: Bool {
    guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(), let list = IOPSCopyPowerSourcesList(info)?.takeRetainedValue() as? [CFTypeRef] else { return false }
    return list.contains { (IOPSGetPowerSourceDescription(info, $0)?.takeUnretainedValue() as? [String: Any])?[kIOPSTypeKey] as? String == kIOPSInternalBatteryType }
}
