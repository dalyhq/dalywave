import Foundation

/// Любой JSON: то, у чего на сервере нет описания, и мелкие ответы ядра.
enum JSON: Codable, Hashable, Sendable {
    case null, bool(Bool), number(Double), string(String), array([JSON]), object([String: JSON])

    init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let v = try? c.decode(Bool.self) { self = .bool(v) }
        else if let v = try? c.decode(Double.self) { self = .number(v) }
        else if let v = try? c.decode(String.self) { self = .string(v) }
        else if let v = try? c.decode([JSON].self) { self = .array(v) }
        else { self = .object(try c.decode([String: JSON].self)) }
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let v): try c.encode(v)
        // Целое остаётся целым: сервер не примет 3.0 там, где ждёт 3
        case .number(let v): if let i = Int(exactly: v) { try c.encode(i) } else { try c.encode(v) }
        case .string(let v): try c.encode(v)
        case .array(let v): try c.encode(v)
        case .object(let v): try c.encode(v)
        }
    }

    subscript(key: String) -> JSON {
        if case .object(let o) = self { o[key] ?? .null } else { .null }
    }
    var string: String? { if case .string(let v) = self { v } else { nil } }
    var bool: Bool? { if case .bool(let v) = self { v } else { nil } }
    var number: Double? { if case .number(let v) = self { v } else { nil } }
    var int: Int? { number.flatMap { Int(exactly: $0.rounded()) } }
    var array: [JSON] { if case .array(let v) = self { v } else { [] } }
}

extension JSON: ExpressibleByStringLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral,
    ExpressibleByFloatLiteral, ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral, ExpressibleByNilLiteral {
    init(stringLiteral v: String) { self = .string(v) }
    init(booleanLiteral v: Bool) { self = .bool(v) }
    init(integerLiteral v: Int) { self = .number(Double(v)) }
    init(floatLiteral v: Double) { self = .number(v) }
    init(arrayLiteral v: JSON...) { self = .array(v) }
    init(dictionaryLiteral v: (String, JSON)...) { self = .object(Dictionary(v) { _, last in last }) }
    init(nilLiteral: ()) { self = .null }
}

extension JSON {
    init(_ v: String?) { self = v.map(JSON.string) ?? .null }
    init(_ v: Int?) { self = v.map { .number(Double($0)) } ?? .null }

    /// Модель как JSON — для вызовов ядра, которые принимают и её, и простые поля.
    init(model: some Encodable) {
        self = (try? JSONDecoder().decode(JSON.self, from: JSONEncoder().encode(model))) ?? .null
    }
}

/// Ключ контейнера: поля в сгенерированных моделях называются строкой.
struct Key: CodingKey, ExpressibleByStringLiteral {
    let stringValue: String
    var intValue: Int? { nil }
    init(stringLiteral v: String) { stringValue = v }
    init?(stringValue v: String) { stringValue = v }
    init?(intValue: Int) { nil }
}

extension JSON {
    init(_ v: Bool?) { self = v.map(JSON.bool) ?? .null }
    init(_ v: Double?) { self = v.map(JSON.number) ?? .null }

    func decode<T: Decodable>(_: T.Type = T.self) -> T? {
        guard let data = try? JSONEncoder().encode(self) else { return nil }
        do { return try JSONDecoder().decode(T.self, from: data) }
        catch { Core.log.error("JSON → \(T.self, privacy: .public): \(String(describing: error), privacy: .public)"); return nil }
    }
}
