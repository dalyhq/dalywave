import SwiftUI

/// Окно поверх на Mac: размер задаём сами и даём крестик — потянуть вниз тут нельзя.
struct MacSheet: ViewModifier {
    var sheet: Sheet
    @Environment(AppModel.self) private var app
    func body(content: Content) -> some View { page(content).macMenus().scrollIndicators(.never) }
    @ViewBuilder private func page(_ content: Content) -> some View {
        switch sheet {
        case .share: content
        case .newPlaylist, .newFolder: framed(content, 420, 230)
        case .story: framed(content, 560, 700)
        default: framed(content, 480, 620)
        }
    }
    private func framed(_ content: Content, _ width: CGFloat, _ height: CGFloat) -> some View {
        content.frame(width: width, height: height).overlay(alignment: .topTrailing) {
            Button { app.router.sheet = nil } label: { Image(systemName: "xmark").font(.system(size: 13, weight: .semibold)).foregroundStyle(Ink.text3).frame(width: 40, height: 40).contentShape(.rect) }
                .buttonStyle(.quiet).keyboardShortcut(.cancelAction).padding(8).accessibilityLabel(t("window.close"))
        }
    }
}

extension View {
    /// Меню за тихой кнопкой, как на телефоне, — без рамки и стрелки.
    func macMenus() -> some View { menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden) }
}
