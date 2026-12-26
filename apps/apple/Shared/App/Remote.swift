import SwiftUI

/// Ответ сервера на экране: сперва то, что уже показывали, потом свежее.
@MainActor @Observable
final class Remote<T: Codable & Sendable> {
    private(set) var value: T?
    private(set) var error: CoreError?
    @ObservationIgnored private var path = ""

    init(_ value: T? = nil) { self.value = value }

    func load(_ path: String, _ core: Core) async {
        if path != self.path {
            self.path = path
            value = RemoteCache.shared.get(path)
        }
        do {
            let fresh: T = try await core.get(path)
            guard path == self.path else { return }
            RemoteCache.shared.put(path, fresh)
            (value, error) = (fresh, nil)
        } catch {
            guard path == self.path, !Task.isCancelled else { return }
            self.error = error as? CoreError ?? CoreError()
        }
    }
    func edit(_ change: (inout T) -> Void) {
        guard var v = value else { return }
        change(&v)
        value = v
        RemoteCache.shared.put(path, v)
    }
}

/// Последние ответы сервера: вернулись на экран — он уже нарисован.
@MainActor
final class RemoteCache {
    static let shared = RemoteCache()
    private var items: [String: Any] = [:]
    private var order: [String] = []
    func get<T>(_ path: String) -> T? { items[path] as? T }
    func put(_ path: String, _ v: Any) {
        if items.updateValue(v, forKey: path) == nil { order.append(path) }
        if order.count > 80 { items[order.removeFirst()] = nil }
    }
    func clear() { (items, order) = ([:], []) }
}

/// Экран, который показывает один ответ сервера: загрузка, ошибка с повтором, обновление.
struct RemoteView<T: Codable & Sendable, Content: View>: View {
    let path: String
    /// Поменялось — перечитать.
    var version = 0
    @ViewBuilder var content: (T, Remote<T>) -> Content
    @State private var remote = Remote<T>()
    @Environment(AppModel.self) private var app

    private struct Key: Hashable { var path: String; var version: Int }

    var body: some View {
        ZStack {
            if let v = remote.value { content(v, remote) }
            else if let e = remote.error {
                ErrorView(error: e) { await remote.load(path, app.core) }
            } else {
                // Быстрый ответ приходит раньше, чем колесо успеет мелькнуть
                Spinner()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: Key(path: path, version: version)) { await remote.load(path, app.core) }
        .refreshable { await remote.load(path, app.core) }
    }
}

struct Spinner: View {
    @State private var visible = false
    var body: some View {
        ProgressView().tint(Ink.text3).opacity(visible ? 1 : 0)
            .task { try? await Task.sleep(for: .milliseconds(350)); withAnimation { visible = true } }
    }
}

struct ErrorView: View {
    var error: CoreError
    var retry: () async -> Void
    var body: some View {
        EmptyState(
            symbol: error.isNetwork ? "wifi.slash" : "exclamationmark.circle",
            title: t(error.status == 404 ? "common.notFound" : error.isNetwork ? "common.offline" : "common.loadFailed"),
            text: error.isNetwork ? nil : t(error.status == 404 ? "common.notFoundText" : "common.loadFailedText")
        ) {
            if error.status != 404 { Button(t("common.retry")) { Task { await retry() } }.buttonStyle(.soft) }
        }
    }
}

/// Пусто: значок, слово и, если есть что сделать, одна кнопка.
struct EmptyState<Actions: View>: View {
    var symbol: String
    var title: String
    var text: String?
    @ViewBuilder var actions: Actions
    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: symbol).font(.system(size: 34, weight: .light)).foregroundStyle(Ink.text3).padding(.bottom, 6)
            Text(title).font(.onest(18, .semibold)).foregroundStyle(Ink.text1)
            if let text { Text(text).font(.onest(15)).foregroundStyle(Ink.text2) }
            actions.padding(.top, 12)
        }
        .multilineTextAlignment(.center).frame(maxWidth: 340).padding(32).frame(maxWidth: .infinity)
    }
}
extension EmptyState where Actions == EmptyView {
    init(symbol: String, title: String, text: String? = nil) { self.init(symbol: symbol, title: title, text: text) { EmptyView() } }
}
