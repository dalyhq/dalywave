import Foundation

/// Текст песни для показа: строки, проигрыши и оценка слов (apps/ui/app/utils/lyrics.ts).
/// Сервер знает только начало каждой строки; конец строки и время слов — оценка по слогам.
struct LyricItem: Identifiable, Hashable, Sendable {
    enum Kind: Hashable, Sendable { case line, pause, end }
    struct Word: Hashable, Sendable {
        var text: String
        var start: Double, end: Double
        func progress(_ ms: Double) -> Double { min(1, max(0, (ms - start) / max(120, end - start))) }
    }
    var id = 0
    var kind: Kind
    var start: Double, end: Double
    var main = ""
    /// Подпевка «(…)» — отдельной строкой помельче.
    var backing = ""
    /// Пусто — строка загорается целиком.
    var words: [Word] = []

    /// Строка загорается чуть раньше: глаз успевает к началу пения.
    static let lead = 250.0
    /// Прокрутил сам — столько лента ждёт, потом возвращается.
    static let resume = 6.0

    static func syllables(_ word: some StringProtocol) -> Int { max(1, word.lowercased().filter { "аеёиоуыэюяєіїaeiouyäöüéèáíóúàùâêîôûæøå".contains($0) }.count) }
    static func sing(_ text: String) -> Double { min(7000, max(1300, Double(text.split(separator: " ").reduce(0) { $0 + syllables($1) }) * 240 + 500)) }

    static func build(_ source: [LyricsLine], durationMs: Int) -> [LyricItem] {
        let lines = source.map { (at: max(0, Double($0.tMs)), text: $0.text.trimmingCharacters(in: .whitespaces)) }.sorted { $0.at < $1.at }
        guard let first = lines.first(where: { !$0.text.isEmpty }) else { return [] }
        let total = max(Double(durationMs), (lines.last?.at ?? 0) + 1)
        var out: [LyricItem] = []
        if first.at >= 4000 { out.append(LyricItem(kind: .pause, start: 0, end: first.at)) }
        for (k, l) in lines.enumerated() {
            let next = k + 1 < lines.count ? lines[k + 1] : nil
            if l.text.isEmpty {
                // Пустая строка — проигрыш; короткий вдох не показываем
                guard l.at >= first.at, out.last?.kind == .line else { continue }
                let after = lines[(k + 1)...].first { !$0.text.isEmpty }
                let end = after?.at ?? total
                if end - l.at >= 3000 { out.append(LyricItem(kind: after == nil ? .end : .pause, start: l.at, end: end)) }
                continue
            }
            var backing = l.text.matches(of: /\(([^)]*)\)/).map { $0.1.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: " ")
            var main = l.text.replacing(/\([^)]*\)/, with: "").replacing(/\s+/, with: " ").trimmingCharacters(in: .whitespaces)
            if main.isEmpty { (main, backing) = (backing, "") }
            guard !main.isEmpty else { continue }
            let estimate = sing(main), slot = (next?.at ?? total) - l.at
            var item = LyricItem(kind: .line, start: l.at, end: next?.at ?? total, main: main, backing: backing)
            var tail: LyricItem?
            if let next, !next.text.isEmpty, slot > estimate + 5000 {
                item.end = l.at + estimate
                tail = LyricItem(kind: .pause, start: item.end, end: next.at)
            } else if next == nil, slot > estimate + 3000 {
                item.end = l.at + estimate
                tail = LyricItem(kind: .end, start: item.end, end: total)
            }
            // Слова по очереди — только когда конец строки известен и темп похож на пение
            let parts = main.split(separator: " "), syl = parts.map(syllables), sum = syl.reduce(0, +)
            let pace = (item.end - item.start) / Double(sum)
            if tail == nil, let next, !next.text.isEmpty, sum > 1, (120...600).contains(pace) {
                let span = (item.end - item.start) * (backing.isEmpty ? 0.9 : 0.7)
                var done = 0
                for (w, s) in zip(parts, syl) {
                    let a = item.start + span * Double(done) / Double(sum)
                    done += s
                    item.words.append(Word(text: String(w), start: a, end: item.start + span * Double(done) / Double(sum)))
                }
            }
            out.append(item)
            if let tail { out.append(tail) }
        }
        for i in out.indices { out[i].id = i }
        return out
    }

    /// Текущий пункт: последний, что уже начался.
    static func current(_ items: [LyricItem], _ ms: Double) -> Int? { items.lastIndex { $0.start <= ms + lead } }
}

/// Текст без времени: строфы, повторы припева свёрнуты.
struct LyricStanza: Identifiable, Hashable, Sendable {
    var id: Int
    var lines: [String]
    var repeated: Bool

    static func build(_ text: String) -> [LyricStanza] {
        var seen: Set<String> = []
        let all = text.replacing("\r", with: "").split(separator: /\n\s*\n/).map { $0.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }
        return all.filter { !$0.isEmpty }.enumerated().map { i, lines in
            let key = lines.joined(separator: "\n").lowercased().filter { $0.isLetter || $0.isNumber }
            return LyricStanza(id: i, lines: lines, repeated: !seen.insert(key).inserted && lines.count > 1)
        }
    }
}
