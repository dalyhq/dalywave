import AppKit
import AuthenticationServices

/// Системное окно входа: браузер по умолчанию с его сохранёнными входами.
@MainActor
final class WebSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    private var session: ASWebAuthenticationSession?

    static func run(_ url: URL) async throws -> URL? {
        let me = WebSignIn()
        defer { me.session = nil }
        return try await withCheckedThrowingContinuation { done in
            let s = ASWebAuthenticationSession(url: url, callback: .customScheme("dalywave")) { @Sendable back, error in
                if let e = error as? ASWebAuthenticationSessionError, e.code == .canceledLogin { done.resume(returning: nil) }
                else if let error { done.resume(throwing: error) }
                else { done.resume(returning: back) }
            }
            s.presentationContextProvider = me
            me.session = s
            s.start()
        }
    }
    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor { NSApp.keyWindow ?? AppDelegate.shared.windows.main }
}
