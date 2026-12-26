import Foundation
import os

/// Последний уровень звука: пишет поток ядра, читает рисовальщик волны.
final class LevelMeter: Sendable {
    private struct State { var level: SoundLevel?; var count = 0 }
    private let state = OSAllocatedUnfairLock(initialState: State())
    func put(_ l: SoundLevel) { state.withLock { $0.level = l; $0.count += 1 } }
    func read() -> (SoundLevel?, Int) { state.withLock { ($0.level, $0.count) } }
}
