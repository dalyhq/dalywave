import AVFoundation
import AVKit
import Observation
import SwiftUI

/// Куда идёт звук: наушники, AirPlay или сам телефон.
@MainActor @Observable
final class AudioRoute {
    static let shared = AudioRoute()
    /// Имя вывода; `nil` — динамик телефона.
    private(set) var name: String?
    private init() { refresh() }
    func refresh() {
        let out = AVAudioSession.sharedInstance().currentRoute.outputs.first
        name = out.flatMap { [.builtInSpeaker, .builtInReceiver].contains($0.portType) ? nil : $0.portName }
    }
}

/// Системное окно AirPlay: сама кнопка прозрачная, рисует её лист устройств.
struct RoutePicker: UIViewRepresentable {
    func makeUIView(context: Context) -> AVRoutePickerView {
        let v = AVRoutePickerView()
        v.prioritizesVideoDevices = false
        (v.tintColor, v.activeTintColor) = (.clear, .clear)
        return v
    }
    func updateUIView(_ v: AVRoutePickerView, context: Context) {}
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: AVRoutePickerView, context: Context) -> CGSize? { CGSize(width: proposal.width ?? 60, height: proposal.height ?? 60) }
}
