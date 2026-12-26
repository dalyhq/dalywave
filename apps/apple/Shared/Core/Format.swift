import Foundation

enum Format {
    /// 3:07, 1:02:07
    static func clock(_ ms: Int) -> String {
        let s = max(0, ms / 1000)
        return s >= 3600 ? String(format: "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : String(format: "%d:%02d", s / 60, s % 60)
    }
    /// 1 ч 12 мин
    static func length(_ ms: Int) -> String {
        let m = max(1, ms / 60000)
        return m >= 60 ? t("format.duration.hours", ["h": "\(m / 60)", "m": "\(m % 60)"]) : t("format.duration.minutes", ["m": "\(m)"])
    }
    static func count(_ n: Int, _ noun: String) -> String { "\(n.formatted(.number.locale(Words.shared.locale))) \(t("format.noun.\(noun)", n: n))" }

    static func date(_ iso: String) -> Date? {
        (try? Date(iso, strategy: .iso8601.time(includingFractionalSeconds: true))) ?? (try? Date(iso, strategy: .iso8601))
            ?? (try? Date(iso, strategy: .iso8601.year().month().day()))
    }
    /// «только что», «5 мин назад», «вчера», «3 марта»
    static func ago(_ iso: String) -> String {
        guard let d = date(iso) else { return "" }
        let m = Int(Date.now.timeIntervalSince(d) / 60)
        if m < 1 { return t("format.relative.justNow") }
        if m < 60 { return t("format.relative.minutes", ["n": "\(m)"]) }
        if Calendar.current.isDateInToday(d) { return t("format.relative.hours", ["n": "\(m / 60)"]) }
        return Calendar.current.isDateInYesterday(d) ? t("format.relative.yesterday") : day(d)
    }
    static func day(_ d: Date) -> String {
        let c = Calendar.current.dateComponents([.day, .month, .year], from: d)
        let args = ["d": "\(c.day!)", "month": t("format.monthLong.\(c.month! - 1)"), "y": "\(c.year!)"]
        return t(c.year == Calendar.current.component(.year, from: .now) ? "format.date.dayMonth" : "format.date.dayMonthYear", args)
    }
    static func bytes(_ n: Int) -> String {
        var (v, i) = (Double(n), 0)
        while v >= 1024, i < 4 { v /= 1024; i += 1 }
        return "\(v.formatted(.number.precision(.fractionLength(v < 10 && i > 1 ? 1 : 0)).locale(Words.shared.locale))) \(t("format.bytes.\(i)"))"
    }
}

extension Track {
    /// Исполнители одной строкой.
    var artistLine: String { artists.map(\.name).joined(separator: ", ") }
    var fullTitle: String { version.isEmpty ? title : "\(title) \(version)" }
}
