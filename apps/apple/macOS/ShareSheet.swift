import AppKit
import SwiftUI

/// Готовый файл: показать, сохранить или отправить системным «Поделиться».
struct ShareSheet: View {
    var url: URL
    @Environment(AppModel.self) private var app
    var body: some View {
        VStack(spacing: 18) {
            Image(nsImage: NSWorkspace.shared.icon(forFile: url.path(percentEncoded: false))).resizable().frame(width: 64, height: 64)
            Text(url.lastPathComponent).font(.onest(16, .medium)).foregroundStyle(Ink.text1).lineLimit(1).truncationMode(.middle)
            HStack(spacing: 10) {
                Button(t("common.cancel")) { app.router.sheet = nil }.keyboardShortcut(.cancelAction)
                ShareLink(item: url) { Text(t("share.action")) }
                Button(t("common.save")) { save() }.keyboardShortcut(.defaultAction)
            }
            .buttonStyle(.soft)
        }
        .padding(28).frame(width: 380).presentationBackground(Ink.sheetSolid)
    }
    private func save() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = url.lastPathComponent
        panel.directoryURL = .downloadsDirectory
        guard panel.runModal() == .OK, let to = panel.url else { return }
        do {
            _ = try? FileManager.default.removeItem(at: to)
            try FileManager.default.copyItem(at: url, to: to)
            app.router.sheet = nil
        } catch { app.show("export.failed", error: true) }
    }
}
