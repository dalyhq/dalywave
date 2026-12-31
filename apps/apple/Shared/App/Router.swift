import Observation
import SwiftUI

enum Tab: Hashable { case home, library, friends, search, playlist(String) }

enum Route: Hashable {
    case album(String), artist(String), playlist(String), liked, friend(String), recent, soon, folder(String), chart(String)
    case history, taste, settings, notifications, reserve, imports, describe(String), discover, rewind(Int?), joinPlaylist(String), addFriend(String), settingsPage(SettingsPage), jam(String)

    init?(path: String) {
        let p = path.split(separator: "?")[0].split(separator: "/").map(String.init)
        switch (p.first, p.dropFirst().first) {
        case ("album", let id?): self = .album(id)
        case ("artist", let id?): self = .artist(id)
        case ("playlist", "join"?) where p.count > 2: self = .joinPlaylist(p[2])
        case ("friends", "add"?) where p.count > 2: self = .addFriend(p[2])
        case ("playlist", let id?): self = .playlist(id)
        case ("friends", let id?): self = .friend(id)
        case ("liked", _): self = .liked
        case ("history", _): self = .history
        case ("taste", _): self = .taste
        case ("settings", _): self = .settings
        case ("notifications", _): self = .notifications
        case ("import", _): self = .imports
        case ("describe", _): self = .describe("")
        case ("discover", _): self = .discover
        case ("rewind", _): self = .rewind(URLComponents(string: path)?.queryItems?.first { $0.name == "year" }?.value.flatMap(Int.init))
        case ("jam", let code?): self = .jam(code)
        default: return nil
        }
    }
    /// Без разделов и мини-плеера.
    var immersive: Bool { switch self { case .discover, .rewind: true; default: false } }
    /// Вид экрана без номеров и названий: для сообщения о проблеме.
    var kind: String { if case .settingsPage(let p) = self { "settings-" + Steps.word(p) } else { Steps.word(self) } }
}

/// Что показывает полный плеер.
enum PlayerPane: Hashable { case cover, lyrics, queue, about }

/// Окна поверх экранов.
enum Sheet: Identifiable, Hashable {
    case tv(String), devices, waveSettings, addToPlaylist([Track]), queue, sleep, credits(Track), newPlaylist, newFolder, share(URL), people(PlaylistSummary), buildSet(PlaylistSummary), recognize, invite, jam, why(Track), report(Track), problem, story(Track), link(String)
    var id: Int { hashValue }
}

/// Вопрос перед тем, что нельзя сделать случайно.
enum Confirm: Hashable { case deletePlaylist(PlaylistSummary), leavePlaylist(PlaylistSummary), removeFriend(PersonRef), deleteFolder(PlaylistFolder) }

@MainActor @Observable
final class Router {
    /// Ушли клавишами с экрана во весь экран — он закрывается, а не остаётся за спиной без разделов и со звуком.
    var tab = Tab.home { didSet { if tab != oldValue, paths[oldValue]?.last?.immersive == true { paths[oldValue]?.removeLast() }; mark() } }
    var paths: [Tab: [Route]] = [:] { didSet { mark() } }
    var player = false { didSet { mark() } }
    var pane = PlayerPane.cover
    /// Экран занимает всё: разделы и мини-плеер прячутся. Решает только то, что сейчас открыто.
    var immersive: Bool { paths[tab]?.last?.immersive == true }
    /// Папка, которой меняют имя.
    var renaming: PlaylistFolder?
    /// Сцена вечеринки поверх всего.
    var party = false { didSet { mark() } }
    var sheet: Sheet?
    var confirm: Confirm?
    /// Что ищут: поле живёт в нижней панели, результаты — на экране.
    var query = ""
    /// Меняется — поставить курсор в поле.
    var focusSearch = 0

    /// Что на экране сейчас — только вид.
    var here: String { party ? "party" : player ? "player" : paths[tab]?.last?.kind ?? Steps.word(tab) }
    @ObservationIgnored private var marked = ""
    private func mark() {
        guard here != marked else { return }
        marked = here
        Steps.screen(marked)
    }

    #if os(macOS)
    @ObservationIgnored let trail = Trail()
    var place: Trail.Place { .init(tab: tab, path: paths[tab] ?? []) }
    #endif

    func path(_ tab: Tab) -> Binding<[Route]> { Binding { self.paths[tab] ?? [] } set: { self.paths[tab] = $0 } }

    /// Открыть экран: плеер сворачивается, как на сайте.
    func go(_ route: Route) {
        closePlayer()
        if paths[tab]?.last != route { paths[tab, default: []].append(route) }
    }

    /// Окно поверх плеера закрывается первым: оба сразу система закрыть не умеет.
    func closePlayer() {
        guard sheet != nil, player else { (sheet, player) = (nil, false); return }
        sheet = nil
        Task { try? await Task.sleep(for: .milliseconds(450)); player = false }
    }

    /// Окно «Где играть» уходит первым: два окна разом система не меняет.
    func openParty() {
        guard sheet != nil else { party = true; return }
        sheet = nil
        Task { try? await Task.sleep(for: .milliseconds(450)); party = true }
    }

    func back() { _ = paths[tab]?.popLast() }

    func open(path: String) {
        switch path.split(separator: "?")[0] {
        case "/", "/home": tab = .home; closePlayer()
        case "/search": tab = .search; closePlayer()
        case "/library": tab = .library; closePlayer()
        case "/friends": tab = .friends; closePlayer()
        case "/party": openParty()
        case "/tv": closePlayer(); sheet = .tv(URLComponents(string: path)?.queryItems?.first { $0.name == "code" }?.value ?? "")
        default: if let r = Route(path: path) { go(r) }
        }
    }

    func reset() { (tab, paths, player, sheet, party) = (.home, [:], false, nil, false) }
}
