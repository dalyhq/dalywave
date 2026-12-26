import Foundation
import Observation

/// Друзья: список и кто что слушает. Живое — событиями, список — перечитыванием.
@MainActor @Observable
final class Friends {
    private(set) var list = FriendList(shared: SharedFriends(state: .off))
    private(set) var loaded = false
    private(set) var error: CoreError?
    /// Поменялся список — страница друга перечитывает себя.
    private(set) var version = 0
    private let core: Core
    init(core: Core) { self.core = core }

    func load() async {
        do { 
            let fresh: FriendList = try await core.get("/api/friends")
            if fresh.friends.map(\.person.id) != list.friends.map(\.person.id) || fresh.incoming != list.incoming || fresh.outgoing != list.outgoing { version += 1 }
            (list, loaded, error) = (fresh, true, nil)
        }
        catch { self.error = error as? CoreError }
    }
    func reset() { (list, loaded, error) = (FriendList(shared: SharedFriends(state: .off)), false, nil) }

    func apply(_ e: FriendActivityEvent) {
        guard let i = list.friends.firstIndex(where: { $0.person.id == e.userId }) else { return }
        list.friends[i].activity = e.activity
    }
}
