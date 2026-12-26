import Foundation
import Observation

/// Слова приложения — те же файлы, что у сайта (apps/ui/i18n/locales): новый язык появляется сразу везде.
@Observable
final class Words: @unchecked Sendable {
    static let shared = Words()

    /// Языки, которые есть в приложении: код и своё название.
    static let available: [(code: String, name: String)] = {
        let files = Bundle.main.urls(forResourcesWithExtension: "json", subdirectory: "locales") ?? []
        return files.map { $0.deletingPathExtension().lastPathComponent }.sorted()
            .map { ($0, Locale(identifier: $0).localizedString(forLanguageCode: $0)?.capitalized ?? $0) }
    }()

    private(set) var code: String
    private var table: [String: String]
    private let fallback: [String: String]

    /// Выбор человека; `nil` — как в системе.
    var choice: String? {
        didSet {
            UserDefaults.standard.set(choice, forKey: "locale")
            code = Self.resolve(choice)
            table = Self.load(code)
        }
    }

    private init() {
        let choice = UserDefaults.standard.string(forKey: "locale") ?? Self.before()
        let code = Self.resolve(choice)
        self.choice = choice
        self.code = code
        table = Self.load(code)
        fallback = code == "en" ? [:] : Self.load("en")
    }

    var locale: Locale { Locale(identifier: code) }

    /// Язык прежнего приложения — из его `settings.json`, один раз. Совпал с системным — дальше решает система.
    private static func before() -> String? {
        let store = UserDefaults.standard
        guard !store.bool(forKey: "legacy.locale") else { return nil }
        store.set(true, forKey: "legacy.locale")
        let file = URL.applicationSupportDirectory.appending(path: "\(Bundle.main.bundleIdentifier ?? "")/settings.json")
        guard let root = (try? Data(contentsOf: file)).flatMap({ try? JSONSerialization.jsonObject(with: $0) }) as? [String: Any],
              let code = root["locale"] as? String, available.contains(where: { $0.code == code }), code != resolve(nil) else { return nil }
        store.set(code, forKey: "locale")
        return code
    }

    private static func resolve(_ choice: String?) -> String {
        let codes = available.map(\.code)
        // По-русски читают и те, у кого в системе белорусский или казахский
        let close = ["be": "ru", "kk": "ru"]
        for want in [choice].compactMap({ $0 }) + Locale.preferredLanguages {
            let short = String(want.prefix { $0 != "-" && $0 != "_" })
            if let hit = codes.first(where: { $0 == want || $0 == short }) ?? close[short] { return hit }
        }
        return "en"
    }

    private static func load(_ code: String) -> [String: String] {
        guard let url = Bundle.main.url(forResource: code, withExtension: "json", subdirectory: "locales"),
              let root = (try? Data(contentsOf: url)).flatMap({ try? JSONSerialization.jsonObject(with: $0) }) else { return [:] }
        var out: [String: String] = [:]
        func walk(_ v: Any, _ path: String) {
            switch v {
            case let d as [String: Any]: for (k, x) in d { walk(x, path.isEmpty ? k : "\(path).\(k)") }
            case let a as [Any]: for (i, x) in a.enumerated() { walk(x, "\(path).\(i)") }
            case let s as String: out[path] = s
            default: break
            }
        }
        walk(root, "")
        return out
    }

    func has(_ key: String) -> Bool { table[key] != nil || fallback[key] != nil }

    func text(_ key: String, _ args: [String: String]) -> String {
        var s = table[key] ?? fallback[key] ?? key
        for (k, v) in args { s = s.replacingOccurrences(of: "{\(k)}", with: v) }
        return s
    }

    /// Форма для числа: «трек | трека | треков».
    func plural(_ key: String, _ n: Int, _ args: [String: String]) -> String {
        let forms = text(key, ["n": n.formatted(.number.locale(locale))].merging(args) { $1 }).components(separatedBy: " | ")
        return forms[min(Self.form(abs(n), forms.count, slavic: code == "ru" || code == "uk"), forms.count - 1)]
    }

    static func form(_ n: Int, _ count: Int, slavic: Bool) -> Int {
        guard slavic, count >= 3 else { return n == 1 ? 0 : 1 }
        let (ten, hundred) = (n % 10, n % 100)
        if ten == 1, hundred != 11 { return 0 }
        return (2...4).contains(ten) && !(12...14).contains(hundred) ? 1 : 2
    }

    /// Подписи, которые нужны ядру: имена миксов и волны переводит оно.
    var forCore: JSON {
        var out: [String: JSON] = ["wave": .string(t("wave.title")), "suggested": .string(t("player.suggested")), "appName": "DalyWave"]
        for (k, v) in fallback.merging(table, uniquingKeysWith: { $1 }) where k.hasPrefix("utils.mixTitles.") {
            out["mix." + k.dropFirst("utils.mixTitles.".count)] = .string(v)
        }
        return code == "ru" ? .object(out.filter { !$0.key.hasPrefix("mix.") }) : .object(out)
    }
}

func t(_ key: String, _ args: [String: String] = [:]) -> String { Words.shared.text(key, args) }
func t(_ key: String, n: Int, _ args: [String: String] = [:]) -> String { Words.shared.plural(key, n, args) }
