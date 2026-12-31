import Foundation

/// Ссылка `dalywave://…` из DalyHub, браузера, уведомления. Формат один на все платформы: docs/app-links.md
struct AppLink {
    /// Включить, а не показать: `play?type=album&id=…&track=…`; без type — то, что играло.
    struct Play: Equatable { var type: String?, id = "", track: String? }

    let path: String
    let host: String
    private let query: [URLQueryItem]

    init?(_ url: URL) {
        // Сборка для разработки на Mac слушает свою схему и настоящему приложению не мешает
        guard ["dalywave", "dalywave-dev"].contains(url.scheme?.lowercased()), let host = url.host(), !host.isEmpty else { return nil }
        self.host = host
        query = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? []
        var rest = URLComponents()
        rest.queryItems = query.filter { $0.name != "server" }
        path = "/" + host + url.path() + (rest.queryItems?.isEmpty == false ? "?" + (rest.percentEncodedQuery ?? "") : "")
    }
    subscript(_ name: String) -> String? { query.first { $0.name == name }?.value }

    /// Прислать ссылку может кто угодно, а id уходит в адреса сервера.
    private static func plain(_ s: String) -> Bool { !s.isEmpty && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") } }

    var play: Play? {
        guard host == "play" else { return nil }
        guard let type = self["type"] else { return Play() }
        if type == "liked" { return Play(type: type, track: self["track"]) }
        guard Self.kinds.contains(type), let id = self["id"], Self.plain(id) else { return nil }
        return Play(type: type, id: id, track: self["track"])
    }

    private static let kinds = ["album", "artist", "playlist", "track"]
    /// По какому адресу проверить, что это музыка нашего сервера. nil — по ссылке не понять.
    var probe: String? {
        if let p = play { return p.type.flatMap { Self.kinds.contains($0) ? "/api/\($0)s/\(p.id)" : nil } }
        let parts = path.split(separator: "?")[0].split(separator: "/").map(String.init)
        return parts.count == 2 && Self.kinds.contains(parts[0]) && Self.plain(parts[1]) ? "/api/\(parts[0])s/\(parts[1])" : nil
    }

    /// Ссылка названа для другого адреса. Это ещё не чужой сервер: дома к своему ходят и по домашнему адресу.
    func elsewhere(_ base: String) -> Bool {
        guard let server = self["server"] else { return false }
        // Порт по умолчанию — не порт: http и https одного сервера — один и тот же сервер
        func place(_ s: String) -> [String]? {
            guard let u = URL(string: s), let host = u.host()?.lowercased(), let scheme = u.scheme?.lowercased() else { return nil }
            return [host, u.port.flatMap { $0 == ["http": 80, "https": 443][scheme] ? nil : String($0) } ?? ""]
        }
        guard let asked = place(server) else { return true }
        return asked != place(base)
    }
}
