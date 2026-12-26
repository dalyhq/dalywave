import SwiftUI

/// Экран до входа: живая волна, знак и одно действие.
struct EntryStage<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .bottom) {
                WaveView(layout: g.size.width < 600 ? .heroPhone : .stage).ignoresSafeArea()
                LinearGradient(stops: [.init(color: .clear, location: 0.3), .init(color: Ink.ink1.opacity(0.75), location: 0.62), .init(color: Ink.ink1, location: 0.9)], startPoint: .top, endPoint: .bottom).ignoresSafeArea()
                VStack(alignment: .leading, spacing: 14) { content }
                    .frame(maxWidth: 420, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 20).frame(maxWidth: .infinity)
            }
        }
        .background(Ink.ink1)
    }
}

struct EntryTitle: View {
    var title: String
    var text: String
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.onest(38, .bold, relativeTo: .largeTitle)).tracking(-1).foregroundStyle(Ink.text1)
            Text(text).font(.onest(16)).foregroundStyle(Ink.text2)
        }
        .fixedSize(horizontal: false, vertical: true).padding(.bottom, 6)
    }
}

/// Адрес сервера: проверить, показать, чей он, и только потом подключиться.
struct ServerScreen: View {
    @Environment(AppModel.self) private var app
    @State private var address = ""
    @State private var found: AppModel.ServerCheck?
    @State private var failure: String?
    @State private var busy = false
    @FocusState private var focused: Bool

    var body: some View {
        EntryStage {
            if let found {
                EntryTitle(title: found.name ?? "DalyWave", text: t("pages.server.foundVersion", ["host": URL(string: found.url)?.host() ?? found.url, "version": found.version ?? "—"]))
                Button(t("pages.server.connect")) { run { try await app.choose(found) } }.buttonStyle(.solid).disabled(busy)
                Button(t("pages.server.other")) { withAnimation { self.found = nil } }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text2).frame(maxWidth: .infinity, minHeight: 44)
            } else {
                EntryTitle(title: t(app.changingServer ? "pages.server.change" : "pages.server.title"), text: t(app.session != nil ? "pages.server.changeText" : "pages.server.lead"))
                TextField(t("pages.server.address"), text: $address, prompt: Text(t("pages.server.placeholder")).foregroundStyle(Ink.text3))
                    .font(.onest(17)).foregroundStyle(Ink.text1).textFieldStyle(.plain).focused($focused).autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never).keyboardType(.URL)
                    #endif
                    .submitLabel(.continue).onSubmit { check(address) }
                    .padding(.horizontal, 18).frame(minHeight: 52).background(Ink.fill3, in: .capsule)
                if let failure { Text(failure).font(.onest(14)).foregroundStyle(Ink.danger) }
                Button { check(address) } label: { if busy { ProgressView().tint(Ink.onLight) } else { Text(t("pages.server.continue")) } }
                    .buttonStyle(.solid).disabled(busy || address.trimmingCharacters(in: .whitespaces).isEmpty)
                if !app.server.recent.isEmpty {
                    Text(t("pages.server.recent")).font(.onest(13, .medium)).foregroundStyle(Ink.text3).padding(.top, 8)
                    ForEach(app.server.recent.prefix(3), id: \.url) { r in
                        HStack {
                            Button { address = r.url; check(r.url) } label: { Text(r.name ?? URL(string: r.url)?.host() ?? r.url).font(.onest(16)).foregroundStyle(Ink.text1).frame(maxWidth: .infinity, minHeight: 40, alignment: .leading) }.buttonStyle(.quiet)
                            Button { Task { await app.forget(r.url) } } label: { Image(systemName: "xmark").font(.system(size: 13)).foregroundStyle(Ink.text3).frame(width: 40, height: 40) }
                                .buttonStyle(.quiet).accessibilityLabel(t("pages.server.forget", ["name": r.name ?? r.url]))
                        }
                    }
                }
                Button(t("pages.server.demo")) { check(app.server.demo) }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text2).frame(maxWidth: .infinity, minHeight: 44)
                if app.changingServer { Button(t("pages.server.cancel")) { app.keepServer() }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text3).frame(maxWidth: .infinity, minHeight: 44) }
            }
        }
        .animation(.snappy, value: found?.url)
        .onChange(of: app.offeredServer, initial: true) { if let s = app.offeredServer { address = s; app.offeredServer = nil } }
    }

    private func check(_ url: String) {
        focused = false
        run { found = try await app.check(url) }
    }
    private func run(_ work: @escaping () async throws -> Void) {
        (busy, failure) = (true, nil)
        Task {
            do { try await work() }
            catch { failure = EntryError.text((error as? CoreError)?.code, "pages.server.errors") }
            busy = false
        }
    }
}

enum EntryError {
    static func text(_ code: String?, _ section: String) -> String {
        let key = "\(section).\(code ?? "unknown")"
        return t(Words.shared.has(key) ? key : "\(section).unknown")
    }
}

/// Показать страницу входа и дождаться ссылки dalywave://auth.
struct OpenSignIn: Sendable { var run: @MainActor @Sendable (URL) async throws -> URL? }
extension EnvironmentValues { @Entry var openSignIn = OpenSignIn { _ in nil } }

struct LoginScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openSignIn) private var open
    @State private var failure: String?
    @State private var busy = false
    @State private var changing = false

    var body: some View {
        EntryStage {
            if let failure { EntryTitle(title: t(failure == "cancelled" ? "pages.login.cancelled.title" : failure == "disabled" ? "pages.login.disabled.title" : failure == "not_registered" ? "pages.login.notRegistered.title" : "pages.login.failed"), text: EntryError.text(failure, "pages.login.errors")) }
            else { EntryTitle(title: "DalyWave", text: t(busy ? "pages.login.app.waitAny" : isDemo ? "pages.login.demo.note" : "pages.login.lead")) }
            Button { signIn(demo: isDemo) } label: { if busy { ProgressView().tint(Ink.onLight) } else { Text(t(isDemo ? "pages.login.demo.button" : failure == nil ? "pages.login.signIn" : "pages.login.retry")) } }
                .buttonStyle(.solid).disabled(busy)
            // На демо можно войти и своим логином: им пользуются проверяющие App Store
            if isDemo { Button(t("pages.login.signIn")) { signIn() }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text2).frame(maxWidth: .infinity, minHeight: 44).disabled(busy) }
            Button(t("pages.login.changeServer", ["host": app.server.host])) { app.leaveServer() }
                .buttonStyle(.quiet).font(.onest(15)).foregroundStyle(Ink.text3).frame(maxWidth: .infinity, minHeight: 44)
        }
    }
    private var isDemo: Bool { app.server.url == app.server.demo }

    private func signIn(demo: Bool = false) {
        (busy, failure) = (true, nil)
        Task {
            do { try await app.signIn(demo: demo, open: open.run) }
            catch { failure = (error as? CoreError)?.code ?? "unknown" }
            busy = false
        }
    }
}

/// Аккаунт есть, доступа ещё нет: экран сам заметит, когда его откроют.
struct WaitingScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.scenePhase) private var phase
    @State private var still = false

    var body: some View {
        EntryStage {
            EntryTitle(title: app.user.map { t("pages.waiting.heading", ["name": $0.name]) } ?? t("pages.waiting.headingAnon"), text: t(still ? "pages.waiting.still" : "pages.waiting.text"))
            Button(t("pages.waiting.check")) { Task { still = false; await app.recheck(); still = true } }.buttonStyle(.solid)
            Button(t("pages.waiting.logout")) { Task { await app.signOut() } }.buttonStyle(.quiet).font(.onest(16, .medium)).foregroundStyle(Ink.text2).frame(maxWidth: .infinity, minHeight: 44)
        }
        .task(id: phase) {
            while phase == .active, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(30))
                await app.recheck()
            }
        }
    }
}
