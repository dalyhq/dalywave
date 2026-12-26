import Foundation
import Security

/// Токен устройства — в той же записи связки ключей, что у прежнего приложения: вход переживает обновление.
enum Keychain {
    // Сборка для разработки на Mac — отдельное приложение со своим входом
    private static let service = Bundle.main.bundleIdentifier ?? "rest.daly.wave"

    private static func query(_ server: String) -> [CFString: Any] {
        var q: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: "device-token \(server)"]
        #if !os(macOS)
        // На Mac прежнее приложение держит ключ в обычной связке ключей входа
        q[kSecUseDataProtectionKeychain] = true
        #endif
        return q
    }

    static func load(_ server: String) -> Result<String?, KeychainError> {
        var out: CFTypeRef?
        let status = SecItemCopyMatching(query(server).merging([kSecReturnData: true, kSecMatchLimit: kSecMatchLimitOne]) { $1 } as CFDictionary, &out)
        switch status {
        case errSecSuccess: return .success((out as? Data).flatMap { String(data: $0, encoding: .utf8) })
        case errSecItemNotFound: return .success(nil)
        default: return .failure(KeychainError(status: status))
        }
    }

    static func store(_ server: String, _ token: String) -> Result<String?, KeychainError> {
        let data = Data(token.utf8)
        var status = SecItemUpdate(query(server) as CFDictionary, [kSecValueData: data] as CFDictionary)
        if status == errSecItemNotFound {
            // Музыка играет и на заблокированном экране — ключ нужен и там
            var item = query(server)
            item[kSecValueData] = data
            #if !os(macOS)
            item[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlock
            #endif
            status = SecItemAdd(item as CFDictionary, nil)
        }
        return status == errSecSuccess ? .success(nil) : .failure(KeychainError(status: status))
    }

    static func delete(_ server: String) -> Result<String?, KeychainError> {
        let status = SecItemDelete(query(server) as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound ? .success(nil) : .failure(KeychainError(status: status))
    }

    /// Вопрос ядра `secret.*` → `{ok}` или `{error}`.
    static func answer(_ what: String, _ args: JSON) -> JSON? {
        let server = args["server"].string ?? ""
        #if DEBUG
        // Проверки: токен стенда вместо связки ключей
        if what == "secret.load", let token = ProcessInfo.processInfo.environment["DALYWAVE_DEV_TOKEN"] { return ["ok": .string(token)] }
        #endif
        let result: Result<String?, KeychainError>
        switch what {
        case "secret.load": result = load(server)
        case "secret.store": result = store(server, args["token"].string ?? "")
        case "secret.delete": result = delete(server)
        default: return nil
        }
        switch result {
        case .success(let v): return ["ok": JSON(v)]
        case .failure(let e): return ["error": .string(e.localizedDescription)]
        }
    }
}

struct KeychainError: LocalizedError {
    let status: OSStatus
    var errorDescription: String? { (SecCopyErrorMessageString(status, nil) as String?) ?? "OSStatus \(status)" }
}
