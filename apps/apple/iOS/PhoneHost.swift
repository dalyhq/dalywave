import AVFAudio
import Network
import UIKit

/// Ответы системы ядру: сеть, наушники, связка ключей.
final class PhoneHost: CoreHost, @unchecked Sendable {
    private let monitor = NWPathMonitor()
    private var network: String {
        let p = monitor.currentPath
        return p.status != .satisfied ? "none" : p.usesInterfaceType(.cellular) ? "cellular" : p.usesInterfaceType(.wifi) || p.usesInterfaceType(.wiredEthernet) ? "wifi" : "unknown"
    }

    @MainActor func config() throws -> JSON {
        // Та же папка, что у прежнего приложения: вход, база и загрузки на месте
        let folder = URL.applicationSupportDirectory.appending(path: "rest.daly.wave")
        Self.settle(folder)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let path = folder.path(percentEncoded: false), device = UIDevice.current, pad = device.userInterfaceIdiom == .pad
        let env = ProcessInfo.processInfo.environment
        return [
            "dataDir": .string(path), "configDir": .string(path),
            "platform": pad ? "ipados" : "ios", "kind": pad ? "tablet" : "phone",
            "version": .string(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0"),
            "deviceName": .string(device.name),
            "defaultServer": JSON(env["DALYWAVE_DEFAULT_SERVER"]), "demoServer": JSON(env["DALYWAVE_DEMO_SERVER"]),
            "strings": Words.shared.forCore, "locale": .string(Words.shared.code),
            "volumeCap": JSON(env["DW_VOLUME"].flatMap(Double.init)), "legacy": Legacy.read() ?? [:],
        ]
    }

    /// Первые сборки 0.2.0 держали данные в «Application%20Support»: переезжают на место.
    private static func settle(_ folder: URL) {
        let fm = FileManager.default, stray = URL.libraryDirectory.appending(path: "Application%20Support"), data = stray.appending(path: folder.lastPathComponent)
        guard fm.fileExists(atPath: data.path(percentEncoded: false)) else { return }
        try? fm.createDirectory(at: .applicationSupportDirectory, withIntermediateDirectories: true)
        try? fm.removeItem(at: folder)
        do { try fm.moveItem(at: data, to: folder); try? fm.removeItem(at: stray) } catch { Core.log.error("data folder: \(error)") }
    }

    func attach(_ core: Core) {
        monitor.pathUpdateHandler = { _ in core.signal("network") }
        monitor.start(queue: .global(qos: .utility))
        SystemDownloads.shared.attach(core)
    }

    func ask(_ what: String, _ args: JSON) -> JSON? {
        switch what {
        case "network": return .string(network)
        case "headphones": return .bool(AVAudioSession.sharedInstance().currentRoute.outputs.contains { $0.portType != .builtInSpeaker && $0.portType != .builtInReceiver })
        case "systemDownloads": return true
        case "download.start": SystemDownloads.shared.start(id: args["id"].string ?? "", url: args["url"].string ?? "", dest: args["dest"].string ?? "", cellular: args["cellular"].bool ?? true); return nil
        case "download.cancel": SystemDownloads.shared.cancel(args["id"].string ?? ""); return nil
        case "backup.exclude":
            // Скачанную музыку можно скачать снова — в iCloud ей незачем
            var url = URL(filePath: args["dir"].string ?? "")
            var v = URLResourceValues()
            v.isExcludedFromBackup = true
            try? url.setResourceValues(v)
            return nil
        default: return Keychain.answer(what, args)
        }
    }
}
