import Foundation
import Observation
import SwiftUI

/// Приложение целиком: ядро, вход, плеер, медиатека. Экраны берут его из окружения.
@MainActor @Observable
final class AppModel {
    enum Phase: Equatable { case starting, server, login, waiting, ready, broken(String) }

    private(set) var phase = Phase.starting { didSet { if phase != oldValue { Steps.screen(phase == .ready ? router.here : Steps.word(phase)) } } }
    private(set) var server = ServerInfo() { didSet { motion.server = URL(string: server.url) } }
    private(set) var session: AppSession?
    private(set) var me: Me?
    private(set) var config: ServerConfig?
    /// Настройки, которые следуют за человеком на все его устройства.
    private(set) var account: UserSettings?
    private(set) var eq = EqState()
    /// Непрочитанные уведомления — значок на иконке.
    var unread = 0
    /// Что видят друзья; приватная сессия видна и в плеере, и в «Друзьях».
    var privacy: Privacy?
    var toasts: [CoreToast] = []
    /// Сколько отправлено: ключ — номер отправки, доля 0…1.
    private(set) var uploads: [String: Double] = [:]
    @ObservationIgnored private var undos: [Int: () -> Void] = [:]
    /// Ссылка dalywave://server?url=… — адрес только подставляется в поле.
    var offeredServer: String?
    /// Меняют сервер: текущий остаётся, пока не выбран новый.
    private(set) var changingServer = false

    /// Для Siri, виджетов и других входов мимо экрана.
    static weak var current: AppModel?

    let core: Core
    let player: Player
    let library: Library
    let router = Router()
    let hook = Hook()
    let friends: Friends
    let jam: JamHost
    let party: PartyHost
    let motion: Motion
    /// Последнее событие сервера — экраны сами решают, перечитать ли себя.
    @ObservationIgnored let live = LiveBus()

    init(config: JSON, host: any CoreHost) throws {
        let (events, feed) = AsyncStream.makeStream(of: (String, Data).self)
        let levels = LevelMeter()
        core = try Core(config: config, host: host) { name, data in
            // Уровни идут мимо главного потока: их читает только волна
            if name == "player.level" {
                if let l = try? JSONDecoder().decode(SoundLevel.self, from: data) { levels.put(l) }
            } else { feed.yield((name, data)) }
        }
        player = Player(core: core, levels: levels)
        library = Library(core: core)
        friends = Friends(core: core)
        jam = JamHost(core: core)
        party = PartyHost(core: core, jam: jam)
        motion = Motion(core: core, library: library)
        WaveEngine.shared.levels = levels
        library.url = { [weak self] in self?.url($0) }
        jam.onReaction = { [weak self] in self?.show("jam.reacted", ["name": $0], icon: "heart") }
        jam.onError = { [weak self] in self?.show($0, error: true) }
        party.onError = { [weak self] in self?.show("party.failed", error: true) }
        party.onDj = { [weak player] in if let player, player.now.device.dj, player.now.transition != "dj" { player.transition("dj") } }
        Task { [weak self] in
            for await (name, data) in events { self?.event(name, data) }
        }
        Self.current = self
        Task { await start() }
        #if DEBUG
        Drive.start(self)
        #endif
    }

    var isDemo: Bool { me?.demo == true }
    let recognizer = Recognizer()
    /// Узнанную песню сервер ищет в каталоге: без каталога кнопки нет.
    var canRecognize: Bool { config?.deezer == true }
    var isAdmin: Bool { me?.permissions.contains(.admin) == true }
    var user: User? { me?.user ?? session?.user }

    private struct Boot: Codable, Sendable { var server: ServerInfo; var session: AppSession?; var offline: OfflineStatus?; var player: JSON; var sleep: SleepState; var account: UserSettings?; var eq: EqState? }

    private func start() async {
        do {
            let boot: Boot = try await core.call("state")
            server = boot.server
            session = boot.session
            if let o = boot.offline { library.offline = o }
            player.apply(state: boot.player)
            account = boot.account
            eq = boot.eq ?? EqState()
            await settle()
        } catch { phase = .broken((error as? CoreError)?.message ?? error.localizedDescription) }
    }

    /// Какой экран показывать: сервер, вход, ожидание доступа или приложение.
    private func settle() async {
        guard server.chosen, !changingServer else { phase = .server; return }
        guard session != nil else { (me, phase) = (nil, .login); return }
        do {
            let fresh: Me = try await core.get("/api/auth/me")
            me = fresh
            core.send("auth.save", ["user": .init(model: fresh.user)])
            phase = fresh.roles.isEmpty ? .waiting : .ready
        } catch let e as CoreError where e.status == 401 {
            (session, me, phase) = (nil, nil, .login)
            return
        } catch {
            // Сервер молчит, но вход был: приложение открывается и без сети
            phase = .ready
        }
        guard phase == .ready else { return }
        async let c = try? core.get("/api/config", as: ServerConfig.self)
        async let l: Void = library.load()
        async let f: Void = friends.load()
        async let j: Void = jam.load()
        async let p: Void = party.load()
        async let n = try? core.get("/api/notifications?limit=1", as: NotificationPage.self)
        async let v = try? core.get("/api/friends/privacy", as: Privacy.self)
        async let a = try? core.get("/api/settings", as: UserSettings.self)
        _ = await (l, f, j, p)
        account = await a ?? account
        unread = await n?.unread ?? unread
        privacy = await v ?? privacy
        config = await c ?? config
        Crashes.start(self)
    }

    func recheck() async { await settle() }

    private func event(_ name: String, _ data: Data) {
        if player.event(name, data) || library.event(name, data) { return }
        switch name {
        case "toast":
            guard let t = try? JSONDecoder().decode(CoreToast.self, from: data) else { return }
            show(t)
        case "toast.dismiss":
            if let id = (try? JSONDecoder().decode(JSON.self, from: data))?["id"].int { dismiss(id) }
        case "session":
            struct Change: Codable { var server: ServerInfo; var session: AppSession? }
            guard let c = try? JSONDecoder().decode(Change.self, from: data) else { return }
            let changed = c.server.url != server.url || (c.session?.user?.id != session?.user?.id)
            (server, session) = (c.server, c.session)
            if changed { me = nil; library.reset(); friends.reset(); jam.reset(); party.reset(); motion.reset(); router.reset() }
            Task { await settle() }
        case "upload.progress":
            if let j = try? JSONDecoder().decode(JSON.self, from: data), let id = j["id"].string { uploads[id] = j["progress"].number }
        case "auth.expired":
            (session, me, phase) = (nil, nil, .login)
        case "live":
            guard let e = try? JSONDecoder().decode(ServerEvent.self, from: data) else { return }
            switch e {
            case .libraryChanged: library.reloadSoon()
            case .friendsChanged: Task { await friends.load() }
            case .friendsActivity(let a): friends.apply(a)
            case .notificationNew: unread += 1
            case .notificationRead(let r): unread = r.unread
            default: break
            }
            jam.apply(e)
            party.apply(e)
            live.send(e)
        case "live.open":
            if (try? JSONDecoder().decode(JSON.self, from: data))?["again"].bool == true {
                library.reloadSoon()
                Task { await friends.load(); await jam.load(); await party.load() }
            }
        case "fatal": phase = .broken((try? JSONDecoder().decode(CoreError.self, from: data))?.message ?? "")
        default: onHostEvent?(name, data)
        }
    }
    /// События служб самого компьютера: загрузчик, обновления.
    @ObservationIgnored var onHostEvent: ((String, Data) -> Void)?

    // MARK: сервер и вход

    struct ServerCheck: Codable, Sendable { var url: String; var name: String?; var version: String? }

    func check(_ url: String) async throws -> ServerCheck { try await core.call("server.check", ["url": .string(url)]) }
    func choose(_ s: ServerCheck) async throws {
        changingServer = false
        _ = try await core.data("server.set", ["url": .string(s.url), "name": JSON(s.name)])
        await settle()
    }
    func leaveServer() { (changingServer, phase) = (true, .server) }
    func keepServer() { changingServer = false; Task { await settle() } }
    func forget(_ url: String) async { server = (try? await core.call("server.forget", ["url": .string(url)])) ?? server }

    /// Войти: `open` показывает страницу входа и возвращает ссылку, на которой она закончилась.
    func signIn(demo: Bool = false, open: (URL) async throws -> URL?) async throws {
        let start: String = try await core.call("auth.begin", ["redirect": "dalywave://auth", "demo": .bool(demo)])
        guard let url = URL(string: start), let back = try await open(url) else {
            core.send("auth.cancel")
            return
        }
        _ = try await core.data("auth.complete", ["url": .string(back.absoluteString)])
    }

    func signOut() async {
        do { _ = try await core.data("auth.logout") }
        catch { show("auth.logoutFailed", error: true) }
    }

    func open(_ url: URL) {
        guard let link = AppLink(url) else { return }
        switch link.host {
        case "server":
            offeredServer = link["url"]
            if offeredServer != nil { leaveServer() }
        case "auth": Task { _ = try? await core.data("auth.complete", ["url": .string(url.absoluteString)]) }
        // Из «Поделиться» другого приложения: ссылка на песню или текст, в котором она есть
        case "share":
            let text = link["url"] ?? link["text"] ?? ""
            if let song = text.firstMatch(of: /https?:\/\/\S+/) { router.sheet = .link(String(song.output)) }
        default: Task { await follow(link) }
        }
    }
    /// Место или музыка по ссылке. Сервер по ней не меняем: незнакомый адрес — смотрим, есть ли такое у нас.
    private func follow(_ link: AppLink) async {
        guard await whenReady() else { return show("link.signIn", error: true) }
        do {
            if link.elsewhere(server.url) {
                guard let probe = link.probe else { return show("link.elsewhere", error: true) }
                do { _ = try await core.api("GET", probe, as: JSON.self) }
                catch let e as CoreError where e.status == 404 { return show("link.elsewhere", error: true) }
            }
            switch link.host {
            case "play":
                guard let p = link.play else { return }
                try await perform(p.type.map { VoiceCommand(action: "play", kind: $0, id: p.id, track: p.track) } ?? VoiceCommand(action: "resume"))
            case "wave": try await perform(VoiceCommand(action: "wave", mood: link["mood"], activity: link["activity"], character: link["character"], language: link["language"]))
            default: visit(link.path)
            }
        } catch { show("pl.failed", error: true) }
    }

    /// Ссылка из уведомления или другого приложения: трек — листом, админка — на сайте.
    func visit(_ path: String) {
        let p = (path.split(separator: "?").first ?? "").split(separator: "/").map(String.init)
        switch p.first {
        case "track" where p.count > 1:
            Task {
                do { let x: Track = try await core.get("/api/tracks/\(p[1])"); router.sheet = .credits(x) }
                catch { show("pl.failed", error: true) }
            }
        case "admin": Task { if let url = await site(path) { openSite?(url) } }
        default: router.open(path: path)
        }
    }
    @ObservationIgnored var openSite: ((URL) -> Void)?

    /// Отправить файл с ходом загрузки: он виден в `uploads[id]`.
    func upload<T: Decodable & Sendable>(_ method: String, _ path: String, file: URL, mime: String, id: String) async throws -> T {
        defer { uploads[id] = nil }
        uploads[id] = 0
        return try await core.call("upload", ["method": .string(method), "path": .string(path), "file": .string(file.path(percentEncoded: false)), "mime": .string(mime), "id": .string(id)])
    }

    /// Поменять настройку: на экране сразу, при отказе сервера — обратно.
    func setAccount(_ patch: JSON) {
        let before = account
        if case .object(var o) = account.map(JSON.init(model:)) ?? .null, case .object(let p) = patch {
            o.merge(p) { $1 }
            account = JSON.object(o).decode() ?? account
        }
        Task {
            do { account = try await core.api("PATCH", "/api/settings", patch) }
            catch { account = before; show("settingsSync.failed", error: true) }
        }
    }
    func setEq(_ v: EqState) { eq = v; core.send("audio.eq", .init(model: v)) }

    /// Короткое действие с друзьями: сделать и перечитать список.
    func act(_ method: String, _ path: String, _ body: JSON = .null, done: String? = nil) {
        Task {
            do { try await core.run(method, path, body); if let done { show(done, icon: "check") } }
            catch { show("friends.failed", error: true) }
            await friends.load()
        }
    }

    /// Дать доступ к списку друзей или привязать вход: окно провайдера, без нового входа в приложение.
    func connect(provider: String, purpose: String, open: (URL) async throws -> URL?) async {
        do {
            let ticket: BrowserTicket = try await core.api("POST", "/api/auth/oidc/\(provider.query)/connect", ["purpose": .string(purpose), "redirectUri": "dalywave://auth"])
            guard let url = self.url(ticket.url), let back = try await open(url) else { return }
            let error = URLComponents(url: back, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == "error" }?.value
            if let error { if error != "cancelled" { show("connect.error.\(error)", error: true) } }
            await friends.load()
        } catch { show("friends.failed", error: true) }
    }

    /// Страница сайта для браузера, уже со входом. Старый сервер так не умеет — просто адрес.
    func site(_ path: String) async -> URL? {
        let ticket = try? await core.api("POST", "/api/auth/site", ["next": .string(path)], as: BrowserTicket.self)
        return url(ticket?.url ?? path)
    }

    // MARK: уведомления

    func show(_ t: CoreToast) {
        withAnimation(.snappy) {
            toasts.removeAll { $0.key == t.key }
            toasts.append(t)
            if toasts.count > 2 { toasts.removeFirst() }
        }
        Task {
            try? await Task.sleep(for: .milliseconds(t.durationMs ?? 4000))
            dismiss(t.id)
        }
    }
    /// Своё уведомление экрана, без ядра.
    func show(_ key: String, _ args: [String: String] = [:], icon: String? = nil, error: Bool = false, undo: (() -> Void)? = nil) {
        let id = -Int.random(in: 1...Int(Int32.max))
        if let undo { undos[id] = undo }
        show(CoreToast(id: id, key: key, args: args.mapValues(JSON.string), icon: icon, error: error, undo: undo == nil ? nil : id, durationMs: undo == nil ? nil : 6000))
    }
    func dismiss(_ id: Int) { withAnimation(.snappy) { toasts.removeAll { $0.id == id } }; undos[id] = nil }
    func act(_ id: Int, from toast: CoreToast) {
        // Свои «Отменить» экрана — с отрицательным номером, остальные знает ядро
        if let undo = undos[id] { undo() } else { core.signal("act", .number(Double(id))) }
        dismiss(toast.id)
    }

    /// Ссылка на картинку или страницу сервера.
    func url(_ path: String) -> URL? { URL(string: path, relativeTo: URL(string: server.url))?.absoluteURL }
}

/// События сервера для открытых экранов.
@MainActor
final class LiveBus {
    private var listeners: [UUID: (ServerEvent) -> Void] = [:]
    func send(_ e: ServerEvent) { for l in listeners.values { l(e) } }
    var events: AsyncStream<ServerEvent> {
        AsyncStream { c in
            let id = UUID()
            listeners[id] = { c.yield($0) }
            c.onTermination = { [weak self] _ in Task { @MainActor in self?.listeners[id] = nil } }
        }
    }
}

extension AppModel {
    /// «Играть», когда ничего не выбрано, — волна.
    func playPause() { if player.track == nil { player.startWave() } else { player.toggle() } }
}
