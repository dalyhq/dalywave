import SwiftUI

/// Подключить телевизор: код с его экрана — и подтвердить вход. QR ведёт сюда уже с кодом.
struct TvSheet: View {
    @State var code: String
    @Environment(AppModel.self) private var app
    @State private var login: TvLogin?
    @State private var done = false
    @State private var busy = false
    @State private var problem: String?
    @FocusState private var typing: Bool
    private let key = "pages.tv."

    /// Как на экране: KQ7M-4TXP.
    private static func pretty(_ raw: String) -> String {
        let c = raw.uppercased().filter { $0.isASCII && ($0.isLetter || $0.isNumber) }.prefix(8)
        return c.count > 4 ? "\(c.prefix(4))-\(c.dropFirst(4))" : String(c)
    }
    var body: some View {
        VStack(spacing: 18) {
            Image(systemName: done ? "checkmark.circle" : "tv").font(.system(size: 34)).foregroundStyle(Ink.text2)
            VStack(spacing: 6) {
                Text(done ? t(key + "doneTitle") : login.map { t(key + "confirmTitle", ["name": $0.deviceName]) } ?? t(key + "title")).font(.section).foregroundStyle(Ink.text1)
                Text(t(key + (done ? "doneHint" : login == nil ? "hint" : "confirmHint"))).font(.onest(15)).foregroundStyle(Ink.text3)
            }
            .multilineTextAlignment(.center)
            if !done {
                if let login { Text(Self.pretty(login.userCode)).font(.onest(30, .semibold)).monospaced().foregroundStyle(Ink.text1) }
                else {
                    TextField(t(key + "code"), text: Binding { code } set: { code = Self.pretty($0); problem = nil })
                        .textFieldStyle(.plain).font(.onest(28, .semibold)).multilineTextAlignment(.center).autocorrectionDisabled().focused($typing).onSubmit(check)
                        #if os(iOS)
                        .textInputAutocapitalization(.characters)
                        #endif
                        .frame(height: 60).background(Ink.fill2, in: .rect(cornerRadius: 16))
                }
                if let problem { Text(problem).font(.onest(14)).foregroundStyle(Ink.danger) }
                HStack(spacing: 12) {
                    if login != nil { Button(t(key + "cancel")) { login = nil; code = "" }.buttonStyle(.soft) }
                    Button(t(key + (login == nil ? "next" : "approve"))) { if login == nil { check() } else { approve() } }.buttonStyle(.soft).disabled(busy)
                }
            }
        }
        .padding(28).frame(maxWidth: 420).frame(maxWidth: .infinity)
        .presentationDetents([.medium]).presentationBackground(Ink.sheetSolid)
        .onAppear { code = Self.pretty(code); if code.count == 9 { check() } else { typing = true } }
    }
    private func check() {
        let c = code.filter { $0 != "-" }
        guard c.count == 8 else { problem = t(key + "short"); return }
        run { login = try await app.core.get("/api/auth/tv/\(c)") }
    }
    private func approve() {
        guard let c = login?.userCode else { return }
        run { try await app.core.run("POST", "/api/auth/tv/approve", ["userCode": .string(c)]); done = true }
    }
    private func run(_ work: @escaping () async throws -> Void) {
        busy = true
        Task { do { try await work(); problem = nil } catch { (problem, login) = (t(key + "unknown"), nil) }; busy = false }
    }
}
