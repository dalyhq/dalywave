// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.

import SwiftUI

struct RGBA: Hashable, Sendable {
    var r, g, b, a: Double
    init(_ r: Double, _ g: Double, _ b: Double, _ a: Double) { (self.r, self.g, self.b, self.a) = (r, g, b, a) }
    var color: Color { Color(.sRGB, red: r, green: g, blue: b, opacity: a) }
}

/// Цвета сайта: тёмная «Полночь» и светлая.
enum Ink {
    static let brand1 = Color.themed(RGBA(0.2941, 0.1294, 1, 1), RGBA(0.2941, 0.1294, 1, 1))
    static let brand2 = Color.themed(RGBA(0.6902, 0.1098, 0.9412, 1), RGBA(0.6902, 0.1098, 0.9412, 1))
    static let brand3 = Color.themed(RGBA(1, 0.2392, 0.4784, 1), RGBA(1, 0.2392, 0.4784, 1))
    static let brand4 = Color.themed(RGBA(1, 0.6039, 0.2353, 1), RGBA(1, 0.6039, 0.2353, 1))
    static let ink0 = Color.themed(RGBA(0.0157, 0.0196, 0.0275, 1), RGBA(0.949, 0.9529, 0.9608, 1))
    static let ink1 = Color.themed(RGBA(0.0314, 0.0353, 0.0471, 1), RGBA(1, 1, 1, 1))
    static let ink2 = Color.themed(RGBA(0.0549, 0.0627, 0.0824, 1), RGBA(1, 1, 1, 1))
    static let ink3 = Color.themed(RGBA(0.0784, 0.0902, 0.1137, 1), RGBA(0.9333, 0.9412, 0.9529, 1))
    static let ink4 = Color.themed(RGBA(0.1059, 0.1216, 0.1529, 1), RGBA(1, 1, 1, 1))
    static let glass = Color.themed(RGBA(0.051, 0.0588, 0.0784, 0.7), RGBA(1, 1, 1, 0.72))
    static let glassStrong = Color.themed(RGBA(0.0941, 0.1059, 0.1373, 0.86), RGBA(1, 1, 1, 0.88))
    static let glassBar = Color.themed(RGBA(0.0392, 0.0431, 0.0588, 0.82), RGBA(0.9804, 0.9804, 0.9882, 0.84))
    static let hair = Color.themed(RGBA(1, 1, 1, 0.06), RGBA(0.0627, 0.0706, 0.0941, 0.07))
    static let line = Color.themed(RGBA(1, 1, 1, 0.09), RGBA(0.0627, 0.0706, 0.0941, 0.1))
    static let lineStrong = Color.themed(RGBA(1, 1, 1, 0.16), RGBA(0.0627, 0.0706, 0.0941, 0.18))
    static let fill1 = Color.themed(RGBA(1, 1, 1, 0.04), RGBA(0.0627, 0.0706, 0.0941, 0.04))
    static let fill2 = Color.themed(RGBA(1, 1, 1, 0.075), RGBA(0.0627, 0.0706, 0.0941, 0.065))
    static let fill3 = Color.themed(RGBA(1, 1, 1, 0.12), RGBA(0.0627, 0.0706, 0.0941, 0.1))
    static let scrim = Color.themed(RGBA(0.0157, 0.0196, 0.0275, 0.72), RGBA(0.0627, 0.0706, 0.0941, 0.32))
    static let text1 = Color.themed(RGBA(0.9529, 0.9608, 0.9765, 1), RGBA(0.0627, 0.0706, 0.0941, 1))
    static let text2 = Color.themed(RGBA(0.9098, 0.9255, 0.9569, 0.68), RGBA(0.0627, 0.0706, 0.0941, 0.7))
    static let text3 = Color.themed(RGBA(0.9098, 0.9255, 0.9569, 0.56), RGBA(0.0627, 0.0706, 0.0941, 0.6))
    static let text4 = Color.themed(RGBA(0.9098, 0.9255, 0.9569, 0.32), RGBA(0.0627, 0.0706, 0.0941, 0.36))
    static let onLight = Color.themed(RGBA(0.0314, 0.0353, 0.0471, 1), RGBA(1, 1, 1, 1))
    static let success = Color.themed(RGBA(0.498, 0.8627, 0.6824, 1), RGBA(0.1137, 0.498, 0.3216, 1))
    static let warning = Color.themed(RGBA(0.949, 0.7686, 0.4275, 1), RGBA(0.6039, 0.3647, 0, 1))
    static let danger = Color.themed(RGBA(1, 0.502, 0.502, 1), RGBA(0.8, 0.1843, 0.2118, 1))
    static let moodEnergetic1 = Color.themed(RGBA(0.4784, 0.1333, 0.0314, 1), RGBA(0.4784, 0.1333, 0.0314, 1))
    static let moodEnergetic2 = Color.themed(RGBA(1, 0.4157, 0.102, 1), RGBA(1, 0.4157, 0.102, 1))
    static let moodEnergetic3 = Color.themed(RGBA(1, 0.8235, 0.4784, 1), RGBA(1, 0.8235, 0.4784, 1))
    static let moodHappy1 = Color.themed(RGBA(0.3608, 0.0588, 0.3686, 1), RGBA(0.3608, 0.0588, 0.3686, 1))
    static let moodHappy2 = Color.themed(RGBA(1, 0.3098, 0.6588, 1), RGBA(1, 0.3098, 0.6588, 1))
    static let moodHappy3 = Color.themed(RGBA(1, 0.9137, 0.6588, 1), RGBA(1, 0.9137, 0.6588, 1))
    static let moodCalm1 = Color.themed(RGBA(0.0392, 0.1647, 0.3216, 1), RGBA(0.0392, 0.1647, 0.3216, 1))
    static let moodCalm2 = Color.themed(RGBA(0.1137, 0.549, 0.7373, 1), RGBA(0.1137, 0.549, 0.7373, 1))
    static let moodCalm3 = Color.themed(RGBA(0.6824, 0.9412, 1, 1), RGBA(0.6824, 0.9412, 1, 1))
    static let moodSad1 = Color.themed(RGBA(0.1098, 0.098, 0.2745, 1), RGBA(0.1098, 0.098, 0.2745, 1))
    static let moodSad2 = Color.themed(RGBA(0.3569, 0.3137, 0.7686, 1), RGBA(0.3569, 0.3137, 0.7686, 1))
    static let moodSad3 = Color.themed(RGBA(0.8275, 0.8, 1, 1), RGBA(0.8275, 0.8, 1, 1))
    static let veil = Color.themed(RGBA(0.0314, 0.0392, 0.0549, 0.55), RGBA(0.0627, 0.0706, 0.0941, 0.42))
    static let scrollThumb = Color.themed(RGBA(1, 1, 1, 0.16), RGBA(0.0627, 0.0706, 0.0941, 0.18))
    static let scrollThumbHover = Color.themed(RGBA(1, 1, 1, 0.3), RGBA(0.0627, 0.0706, 0.0941, 0.36))
    static let scrollOverlay = Color.themed(RGBA(1, 1, 1, 0.26), RGBA(0.0627, 0.0706, 0.0941, 0.24))
    static let scrollOverlayHover = Color.themed(RGBA(1, 1, 1, 0.46), RGBA(0.0627, 0.0706, 0.0941, 0.44))
    static let overlay = Color.themed(RGBA(0, 0, 0, 0.5), RGBA(0.0627, 0.0706, 0.0941, 0.28))
    static let sheet = Color.themed(RGBA(0.0941, 0.1059, 0.1373, 0.92), RGBA(0.9804, 0.9804, 0.9882, 0.94))
    static let sheetSolid = Color.themed(RGBA(0.0941, 0.1059, 0.1373, 1), RGBA(0.9804, 0.9804, 0.9882, 1))
    static let sheet2 = Color.themed(RGBA(0.1176, 0.1294, 0.1647, 0.92), RGBA(1, 1, 1, 0.96))
    static let float = Color.themed(RGBA(0.0941, 0.1059, 0.1373, 0.8), RGBA(1, 1, 1, 0.86))
    static let floatBar = Color.themed(RGBA(0.0863, 0.0941, 0.1216, 0.72), RGBA(1, 1, 1, 0.8))
    static let floatRing = Color.themed(RGBA(1, 1, 1, 0.07), RGBA(0.0627, 0.0706, 0.0941, 0.08))
    static let floatDrop = Color.themed(RGBA(0, 0, 0, 0.9), RGBA(0.0627, 0.0706, 0.0941, 0.2))
    static let knob = Color.themed(RGBA(1, 1, 1, 1), RGBA(1, 1, 1, 1))
    static let glassBtn = Color.themed(RGBA(0.0314, 0.0392, 0.0549, 0.45), RGBA(1, 1, 1, 0.72))
    static let glassBtnHover = Color.themed(RGBA(0.1098, 0.1216, 0.1569, 0.6), RGBA(1, 1, 1, 0.9))
    static let stage = Color.themed(RGBA(0.0078, 0.0196, 0.0353, 1), RGBA(0.9843, 0.9804, 0.9882, 1))
    static let cardGlass = Color.themed(RGBA(0.0392, 0.0471, 0.0627, 0.6), RGBA(1, 1, 1, 0.72))
    static let sideBg = Color.themed(RGBA(0.0314, 0.0353, 0.0471, 1), RGBA(0.9529, 0.9529, 0.9608, 1))
    static let sideEdge = Color.themed(RGBA(1, 1, 1, 0.06), RGBA(0, 0, 0, 0))
    static let sideHover = Color.themed(RGBA(1, 1, 1, 0.04), RGBA(0.0627, 0.0706, 0.0941, 0.05))
    static let sideActive = Color.themed(RGBA(1, 1, 1, 0.075), RGBA(0.0627, 0.0706, 0.0941, 0.08))
    static let chart1 = Color.themed(RGBA(1, 0.3098, 0.5451, 1), RGBA(0.8784, 0.1882, 0.4353, 1))
    static let chart2 = Color.themed(RGBA(0.5569, 0.8471, 0.9608, 1), RGBA(0.1176, 0.5608, 0.7529, 1))
    static let chart3 = Color.themed(RGBA(0.7137, 0.6706, 1, 1), RGBA(0.4353, 0.3725, 0.8784, 1))
    static let chart4 = Color.themed(RGBA(1, 0.698, 0.4196, 1), RGBA(0.851, 0.4549, 0.0588, 1))
    static let chart5 = Color.themed(RGBA(0.498, 0.8627, 0.6824, 1), RGBA(0.1216, 0.6039, 0.3882, 1))
    static let chart6 = Color.themed(RGBA(1, 0.5608, 0.8392, 1), RGBA(0.7882, 0.2275, 0.6039, 1))
}

/// Размеры сайта.
enum Size {
    static let fsDisplay: CGFloat = 56
    static let fsH1: CGFloat = 40
    static let fsH2: CGFloat = 28
    static let fsH3: CGFloat = 22
    static let fsH4: CGFloat = 17
    static let fsBody: CGFloat = 14
    static let fsSmall: CGFloat = 13
    static let fsCaption: CGFloat = 12
    static let fsMicro: CGFloat = 11
    static let s1: CGFloat = 4
    static let s2: CGFloat = 8
    static let s3: CGFloat = 12
    static let s4: CGFloat = 16
    static let s5: CGFloat = 20
    static let s6: CGFloat = 24
    static let s8: CGFloat = 32
    static let s10: CGFloat = 40
    static let s12: CGFloat = 48
    static let s16: CGFloat = 64
    static let r1: CGFloat = 6
    static let r2: CGFloat = 8
    static let r3: CGFloat = 12
    static let r4: CGFloat = 16
    static let r5: CGFloat = 24
    static let r6: CGFloat = 32
    static let rPill: CGFloat = 999
}

/// Цвет настроения волны: акцент и спектр линии.
enum MoodPalette {
    static let accent: [String: (dark: RGBA, light: RGBA)] = [
        "any": (RGBA(1, 0.4941, 0.702, 1), RGBA(0.8157, 0.1412, 0.3686, 1)),
        "energetic": (RGBA(1, 0.698, 0.4196, 1), RGBA(0.7098, 0.302, 0, 1)),
        "happy": (RGBA(1, 0.5608, 0.8392, 1), RGBA(0.7216, 0.1373, 0.498, 1)),
        "calm": (RGBA(0.5569, 0.8471, 0.9608, 1), RGBA(0.0392, 0.451, 0.6275, 1)),
        "sad": (RGBA(0.7137, 0.6706, 1, 1), RGBA(0.3569, 0.298, 0.8, 1)),
    ]
    static let spectrum: [String: [RGBA]] = [
        "any": [RGBA(0.2941, 0.1294, 1, 1), RGBA(0.6902, 0.1098, 0.9412, 1), RGBA(1, 0.2392, 0.4784, 1), RGBA(1, 0.6039, 0.2353, 1)],
        "energetic": [RGBA(0.4784, 0.1333, 0.0314, 1), RGBA(1, 0.4157, 0.102, 1), RGBA(1, 0.8235, 0.4784, 1), RGBA(1, 0.4157, 0.102, 1)],
        "happy": [RGBA(0.3608, 0.0588, 0.3686, 1), RGBA(1, 0.3098, 0.6588, 1), RGBA(1, 0.9137, 0.6588, 1), RGBA(1, 0.3098, 0.6588, 1)],
        "calm": [RGBA(0.0392, 0.1647, 0.3216, 1), RGBA(0.1137, 0.549, 0.7373, 1), RGBA(0.6824, 0.9412, 1, 1), RGBA(0.1137, 0.549, 0.7373, 1)],
        "sad": [RGBA(0.1098, 0.098, 0.2745, 1), RGBA(0.3569, 0.3137, 0.7686, 1), RGBA(0.8275, 0.8, 1, 1), RGBA(0.3569, 0.3137, 0.7686, 1)],
    ]
}
