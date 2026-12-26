import Observation
import SwiftUI

/// Настройки этого устройства. То, что следует за человеком, хранит сервер (`AppModel.account`).
@MainActor @Observable
final class Prefs {
    static let shared = Prefs()
    enum Theme: String, CaseIterable { case dark, light, system }
    enum ScrubberKind: String, CaseIterable { case wave, line }
    enum ClipStyle: String, CaseIterable { case square, wide, backdrop, cinema, off }

    var theme: Theme { didSet { save("theme", theme.rawValue) } }
    var scrubber: ScrubberKind { didSet { save("scrubber", scrubber.rawValue) } }
    /// Живые обложки и клипы вместо картинки.
    var motion: Bool { didSet { save("motion", motion) } }
    var clip: ClipStyle { didSet { save("clip", clip.rawValue) } }
    var motionWifi: Bool { didSet { save("motionWifi", motionWifi) } }
    /// Человек сам выключил уведомления: больше не предлагать.
    var pushOff: Bool { didSet { save("pushOff", pushOff) } }

    private init() {
        let d = UserDefaults.standard
        theme = d.string(forKey: "dw.theme").flatMap(Theme.init) ?? .dark
        scrubber = d.string(forKey: "dw.scrubber").flatMap(ScrubberKind.init) ?? .wave
        motion = d.object(forKey: "dw.motion") as? Bool ?? true
        clip = d.string(forKey: "dw.clip").flatMap(ClipStyle.init) ?? .square
        motionWifi = d.bool(forKey: "dw.motionWifi")
        pushOff = d.bool(forKey: "dw.pushOff")
    }
    private func save(_ key: String, _ v: Any) { UserDefaults.standard.set(v, forKey: "dw." + key) }

    var scheme: ColorScheme? { theme == .system ? nil : theme == .light ? .light : .dark }
}
