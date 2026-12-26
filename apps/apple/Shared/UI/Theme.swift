import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

extension Color {
    /// Цвет, который сам меняется вместе с темой.
    static func themed(_ dark: RGBA, _ light: RGBA) -> Color {
        #if os(macOS)
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? NSColor(dark.color) : NSColor(light.color) })
        #else
        Color(uiColor: UIColor { $0.userInterfaceStyle == .light ? UIColor(light.color) : UIColor(dark.color) })
        #endif
    }

    init?(hex: String) {
        guard let n = UInt32(hex.trimmingCharacters(in: ["#"]), radix: 16) else { return nil }
        self.init(.sRGB, red: Double(n >> 16 & 255) / 255, green: Double(n >> 8 & 255) / 255, blue: Double(n & 255) / 255)
    }
}

/// Акцент зависит от настроения волны — как на сайте.
enum Accent {
    static let moods = MoodPalette.accent.mapValues { Color.themed($0.dark, $0.light) }
    static func of(_ mood: WaveMood?) -> Color { moods[mood?.rawValue ?? "any"] ?? moods["any"]! }
}

extension Font {
    /// Onest — шрифт DalyWave. Размер растёт вместе с системной настройкой текста.
    static func onest(_ size: CGFloat, _ weight: Font.Weight = .regular, relativeTo style: Font.TextStyle = .body) -> Font {
        let name = switch weight {
        case .bold, .heavy, .black: "Onest-Bold"
        case .semibold: "Onest-SemiBold"
        case .medium: "Onest-Medium"
        default: "Onest-Regular"
        }
        return .custom(name, size: size, relativeTo: style)
    }
    static let screenTitle = onest(34, .bold, relativeTo: .largeTitle)
    static let section = onest(20, .bold, relativeTo: .title3)
    static let rowTitle = onest(16, .medium)
    static let caption2 = onest(13, .regular, relativeTo: .footnote)
}

/// Поля экрана: телефон — 20, шире — 32.
struct ScreenPadding: ViewModifier {
    @Environment(\.horizontalSizeClass) private var width
    func body(content: Content) -> some View { content.padding(.horizontal, width == .compact ? 20 : 32) }
}
extension View {
    func screenPadding() -> some View { modifier(ScreenPadding()) }
}

/// Тихая кнопка: сама ничего не рисует, только откликается на нажатие.
struct QuietButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.55 : 1).contentShape(.rect)
    }
}
/// Главная кнопка: белая на тёмном, чёрная на светлом.
struct SolidButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.onest(17, .semibold)).foregroundStyle(Ink.onLight)
            .frame(maxWidth: .infinity, minHeight: 52).background(Ink.text1, in: .capsule)
            .opacity(!enabled ? 0.4 : configuration.isPressed ? 0.8 : 1)
    }
}
/// Второстепенная кнопка — серая капсула.
struct SoftButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.onest(15, .medium)).foregroundStyle(Ink.text1).lineLimit(1)
            .padding(.horizontal, 16).frame(minHeight: 38).background(Ink.fill3, in: .capsule)
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}
extension ButtonStyle where Self == QuietButtonStyle { static var quiet: Self { .init() } }
extension ButtonStyle where Self == SolidButtonStyle { static var solid: Self { .init() } }
extension ButtonStyle where Self == SoftButtonStyle { static var soft: Self { .init() } }
