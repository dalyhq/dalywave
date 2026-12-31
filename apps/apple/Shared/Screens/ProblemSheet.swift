import PhotosUI
import SwiftUI

/// «Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет.
struct ProblemSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var busy = false
    @State private var shot: Shot?
    #if os(macOS)
    @State private var picking = false
    #else
    @State private var photo: PhotosPickerItem?
    #endif
    private let key = "components.settings.Problem."
    var body: some View {
        SheetPage(title: t(key + "title"), detents: shot == nil ? [.medium, .large] : [.large]) {
            TextField(t(key + "hint"), text: $text, axis: .vertical).textFieldStyle(.plain).font(.onest(16)).lineLimit(5...10).padding(16).background(Ink.fill2, in: .rect(cornerRadius: 18)).accessibilityLabel(t(key + "what"))
            picture
            VStack(alignment: .leading, spacing: 8) {
                Text(t(key + (app.me?.problems == .developers && app.account?.shareProblems != false ? "toDevelopers" : "toAdmin")))
                if shot != nil { Text(t(key + "shotNote")) }
            }
            .font(.caption2).foregroundStyle(Ink.text3)
            Button(t(key + "send"), action: send).buttonStyle(.solid).disabled(text.trimmed.isEmpty || busy)
        }
    }

    @ViewBuilder private var picture: some View {
        if let shot {
            HStack(spacing: 14) {
                shot.image.resizable().frame(width: shot.size.width, height: shot.size.height).clipShape(.rect(cornerRadius: 8)).accessibilityLabel(t(key + "shotAlt"))
                Button { self.shot = nil } label: { Text(t(key + "shotRemove")).font(.onest(15, .medium)).foregroundStyle(Ink.text2).frame(minHeight: 44) }.buttonStyle(.quiet)
            }
        } else {
            #if os(macOS)
            Button { picking = true } label: { AddShot(title: t(key + "shot")) }.buttonStyle(.quiet)
                .fileImporter(isPresented: $picking, allowedContentTypes: [.image]) { r in if let url = try? r.get() { take(try? Data(contentsOf: url)) } }
            #else
            PhotosPicker(selection: $photo, matching: .images, preferredItemEncoding: .compatible) { [title = t(key + "shot")] in AddShot(title: title) }.buttonStyle(.quiet)
                .onChange(of: photo) {
                    guard let photo else { return }
                    self.photo = nil
                    Task { take(try? await photo.loadTransferable(type: Data.self)) }
                }
            #endif
        }
    }
    private func take(_ data: Data?) {
        shot = data.flatMap(Shot.init)
        if shot == nil { app.show(key + "shotFailed", error: true) }
    }

    private struct Letter: Encodable { var text: String; var screen: String?; var app: String; var system: String; var trail: [Steps.Step]; var shot: String? }
    private func send() {
        busy = true
        let body = Letter(text: String(text.trimmed.prefix(2000)), screen: Steps.place, app: About.version, system: About.system, trail: Steps.all, shot: shot?.data.base64EncodedString())
        Task {
            do {
                try await app.core.run("POST", "/api/problems", .init(model: body))
                dismiss()
                app.show(key + "sent", icon: "check")
            } catch { app.show(key + "failed", error: true); busy = false }
        }
    }
}

private struct AddShot: View {
    let title: String
    var body: some View { Label(title, systemImage: "photo").font(.onest(15, .medium)).foregroundStyle(Ink.text1).frame(minHeight: 44).contentShape(.rect) }
}

/// Снимок для сообщения: небольшой JPEG без сведений о съёмке.
private struct Shot {
    let data: Data
    let image: Image
    /// Превью: не больше 160×120.
    let size: CGSize
    init?(_ raw: Data) {
        guard let data = Images.jpeg(raw, side: 1600), let picture = PlatformImage(data: data) else { return nil }
        self.data = data
        let k = min(160 / picture.size.width, 120 / picture.size.height)
        size = CGSize(width: picture.size.width * k, height: picture.size.height * k)
        #if os(macOS)
        image = Image(nsImage: picture)
        #else
        image = Image(uiImage: picture)
        #endif
    }
}
