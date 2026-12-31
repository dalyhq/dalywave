import Foundation
import os

/// Ошибка ядра: по `code` экран выбирает слова.
struct CoreError: Error, Codable, Hashable, Sendable {
    var status = 0
    var code = "internal"
    var message = ""
    var isNetwork: Bool { status == 0 }
}

/// То, что ядро спрашивает у системы. Ответ нужен сразу, из любого потока.
protocol CoreHost: AnyObject, Sendable {
    func ask(_ what: String, _ args: JSON) -> JSON?
}

/// Ядро приложения (crates/client): вызвать, сообщить, слушать события.
final class Core: Sendable {
    typealias Listener = @Sendable (_ name: String, _ json: Data) -> Void

    private struct State {
        var next: UInt64 = 1
        var waiting: [UInt64: CheckedContinuation<Data, any Error>] = [:]
    }

    private let state = OSAllocatedUnfairLock(initialState: State())
    private let handle = OSAllocatedUnfairLock<UInt?>(initialState: nil)
    private let host: any CoreHost
    private let listener: Listener
    static let log = Logger(subsystem: "rest.daly.wave", category: "core")
    /// Журнал приложения; пишет ядро (`crates/client/app/src/journal.rs`).
    #if os(macOS)
    static let journal = MacHost.logs.appending(path: "DalyWave.log")
    #else
    static let journal = URL.applicationSupportDirectory.appending(path: "rest.daly.wave/logs/DalyWave.log")
    #endif

    init(config: JSON, host: any CoreHost, listener: @escaping Listener) throws {
        self.host = host
        self.listener = listener
        let c = DwHost(
            // Ядро живёт до конца процесса, поэтому и мост не освобождается
            ctx: Unmanaged.passRetained(self).toOpaque(),
            event: { ctx, name, json, len in
                let me = Unmanaged<Core>.fromOpaque(ctx!).takeUnretainedValue()
                me.event(String(cString: name), Data(bytes: json, count: len))
            },
            reply: { ctx, id, ok, json, len in
                let me = Unmanaged<Core>.fromOpaque(ctx!).takeUnretainedValue()
                me.reply(id, ok == 1, Data(bytes: json, count: len))
            },
            ask: { ctx, what, json, len, slot in
                let me = Unmanaged<Core>.fromOpaque(ctx!).takeUnretainedValue()
                let args = (try? JSONDecoder().decode(JSON.self, from: Data(bytes: json, count: len))) ?? .null
                guard let answer = me.host.ask(String(cString: what), args), let data = try? JSONEncoder().encode(answer) else { return }
                data.withUnsafeBytes { dw_answer(slot, $0.bindMemory(to: UInt8.self).baseAddress!, data.count) }
            })
        let body = try JSONEncoder().encode(config)
        let p = body.withUnsafeBytes { dw_start($0.bindMemory(to: UInt8.self).baseAddress!, body.count, c) }
        guard let p else { throw CoreError(status: 500, code: "internal", message: "ядро не запустилось") }
        let address = UInt(bitPattern: p)
        handle.withLock { $0 = address }
    }

    private var client: OpaquePointer? { handle.withLock { $0 }.flatMap(OpaquePointer.init(bitPattern:)) }

    private func event(_ name: String, _ json: Data) {
        guard name == "log" else { return listener(name, json) }
        guard let line = try? JSONDecoder().decode([String: String].self, from: json) else { return }
        let text = "\(line["target"] ?? ""): \(line["message"] ?? "")"
        switch line["level"] {
        case "error": Core.log.error("\(text, privacy: .public)")
        case "warn": Core.log.warning("\(text, privacy: .public)")
        default: Core.log.info("\(text, privacy: .public)")
        }
    }

    private func reply(_ id: UInt64, _ ok: Bool, _ json: Data) {
        guard let c = state.withLock({ $0.waiting.removeValue(forKey: id) }) else { return }
        if ok { c.resume(returning: json) } else { c.resume(throwing: (try? JSONDecoder().decode(CoreError.self, from: json)) ?? CoreError()) }
    }

    func data(_ name: String, _ body: JSON = .null) async throws -> Data {
        guard let client else { throw CoreError() }
        let json = try JSONEncoder().encode(body)
        do {
            return try await withCheckedThrowingContinuation { c in
                let id = state.withLock { s in
                    s.next += 1
                    s.waiting[s.next] = c
                    return s.next
                }
                json.withUnsafeBytes { dw_call(client, id, name, $0.bindMemory(to: UInt8.self).baseAddress, json.count) }
            }
        } catch {
            // Отказ сервера — шаг для сообщения о проблеме
            if let method = body["method"].string, let path = body["path"].string { await Steps.api(method, path, (error as? CoreError)?.status ?? 0) }
            throw error
        }
    }

    func call<T: Decodable & Sendable>(_ name: String, _ body: JSON = .null, as: T.Type = T.self) async throws -> T {
        let data = try await data(name, body)
        do { return try JSONDecoder().decode(T.self, from: data) }
        catch {
            Core.log.error("\(name, privacy: .public): ответ не разобран: \(String(describing: error), privacy: .public)")
            throw CoreError(status: 500, code: "bad_answer", message: String(describing: error))
        }
    }

    /// Команда, ответ которой не нужен; ошибка попадёт в журнал.
    func send(_ name: String, _ body: JSON = .null) {
        Task {
            do { _ = try await data(name, body) }
            catch { Core.log.error("\(name, privacy: .public): \(String(describing: error), privacy: .public)") }
        }
    }

    func signal(_ name: String, _ body: JSON = .null) {
        guard let client, let json = try? JSONEncoder().encode(body) else { return }
        json.withUnsafeBytes { dw_signal(client, name, $0.bindMemory(to: UInt8.self).baseAddress, json.count) }
    }

    /// Досчитать и отправить прослушивания — до 2,5 с; на Mac ещё и дождаться загрузчика и поставить обновление.
    func close() {
        if let client { dw_close(client) }
    }

    // MARK: API сервера

    func api<T: Decodable & Sendable>(_ method: String, _ path: String, _ body: JSON = .null, as: T.Type = T.self) async throws -> T {
        try await call("api", ["method": .string(method), "path": .string(path), "body": body])
    }
    func get<T: Decodable & Sendable>(_ path: String, as: T.Type = T.self) async throws -> T { try await api("GET", path) }
    /// Запрос без полезного ответа.
    func run(_ method: String, _ path: String, _ body: JSON = .null) async throws {
        _ = try await data("api", ["method": .string(method), "path": .string(path), "body": body])
    }
}

extension String {
    /// Значение для адреса запроса.
    var query: String { addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))) ?? self }
}
