// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.
#nullable enable
namespace DalyWave.Core;

public readonly record struct Rgba(double R, double G, double B, double A);

/// <summary>Цвета сайта: тёмная «Полночь» и светлая</summary>
public static class Palette {
    public static readonly (Rgba Dark, Rgba Light) Brand1 = (new(0.2941, 0.1294, 1, 1), new(0.2941, 0.1294, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Brand2 = (new(0.6902, 0.1098, 0.9412, 1), new(0.6902, 0.1098, 0.9412, 1));
    public static readonly (Rgba Dark, Rgba Light) Brand3 = (new(1, 0.2392, 0.4784, 1), new(1, 0.2392, 0.4784, 1));
    public static readonly (Rgba Dark, Rgba Light) Brand4 = (new(1, 0.6039, 0.2353, 1), new(1, 0.6039, 0.2353, 1));
    public static readonly (Rgba Dark, Rgba Light) Ink0 = (new(0.0157, 0.0196, 0.0275, 1), new(0.949, 0.9529, 0.9608, 1));
    public static readonly (Rgba Dark, Rgba Light) Ink1 = (new(0.0314, 0.0353, 0.0471, 1), new(1, 1, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Ink2 = (new(0.0549, 0.0627, 0.0824, 1), new(1, 1, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Ink3 = (new(0.0784, 0.0902, 0.1137, 1), new(0.9333, 0.9412, 0.9529, 1));
    public static readonly (Rgba Dark, Rgba Light) Ink4 = (new(0.1059, 0.1216, 0.1529, 1), new(1, 1, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Glass = (new(0.051, 0.0588, 0.0784, 0.7), new(1, 1, 1, 0.72));
    public static readonly (Rgba Dark, Rgba Light) GlassStrong = (new(0.0941, 0.1059, 0.1373, 0.86), new(1, 1, 1, 0.88));
    public static readonly (Rgba Dark, Rgba Light) GlassBar = (new(0.0392, 0.0431, 0.0588, 0.82), new(0.9804, 0.9804, 0.9882, 0.84));
    public static readonly (Rgba Dark, Rgba Light) Hair = (new(1, 1, 1, 0.06), new(0.0627, 0.0706, 0.0941, 0.07));
    public static readonly (Rgba Dark, Rgba Light) Line = (new(1, 1, 1, 0.09), new(0.0627, 0.0706, 0.0941, 0.1));
    public static readonly (Rgba Dark, Rgba Light) LineStrong = (new(1, 1, 1, 0.16), new(0.0627, 0.0706, 0.0941, 0.18));
    public static readonly (Rgba Dark, Rgba Light) Fill1 = (new(1, 1, 1, 0.04), new(0.0627, 0.0706, 0.0941, 0.04));
    public static readonly (Rgba Dark, Rgba Light) Fill2 = (new(1, 1, 1, 0.075), new(0.0627, 0.0706, 0.0941, 0.065));
    public static readonly (Rgba Dark, Rgba Light) Fill3 = (new(1, 1, 1, 0.12), new(0.0627, 0.0706, 0.0941, 0.1));
    public static readonly (Rgba Dark, Rgba Light) Scrim = (new(0.0157, 0.0196, 0.0275, 0.72), new(0.0627, 0.0706, 0.0941, 0.32));
    public static readonly (Rgba Dark, Rgba Light) Text1 = (new(0.9529, 0.9608, 0.9765, 1), new(0.0627, 0.0706, 0.0941, 1));
    public static readonly (Rgba Dark, Rgba Light) Text2 = (new(0.9098, 0.9255, 0.9569, 0.68), new(0.0627, 0.0706, 0.0941, 0.7));
    public static readonly (Rgba Dark, Rgba Light) Text3 = (new(0.9098, 0.9255, 0.9569, 0.56), new(0.0627, 0.0706, 0.0941, 0.6));
    public static readonly (Rgba Dark, Rgba Light) Text4 = (new(0.9098, 0.9255, 0.9569, 0.32), new(0.0627, 0.0706, 0.0941, 0.36));
    public static readonly (Rgba Dark, Rgba Light) OnLight = (new(0.0314, 0.0353, 0.0471, 1), new(1, 1, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Success = (new(0.498, 0.8627, 0.6824, 1), new(0.1137, 0.498, 0.3216, 1));
    public static readonly (Rgba Dark, Rgba Light) Warning = (new(0.949, 0.7686, 0.4275, 1), new(0.6039, 0.3647, 0, 1));
    public static readonly (Rgba Dark, Rgba Light) Danger = (new(1, 0.502, 0.502, 1), new(0.8, 0.1843, 0.2118, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodEnergetic1 = (new(0.4784, 0.1333, 0.0314, 1), new(0.4784, 0.1333, 0.0314, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodEnergetic2 = (new(1, 0.4157, 0.102, 1), new(1, 0.4157, 0.102, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodEnergetic3 = (new(1, 0.8235, 0.4784, 1), new(1, 0.8235, 0.4784, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodHappy1 = (new(0.3608, 0.0588, 0.3686, 1), new(0.3608, 0.0588, 0.3686, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodHappy2 = (new(1, 0.3098, 0.6588, 1), new(1, 0.3098, 0.6588, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodHappy3 = (new(1, 0.9137, 0.6588, 1), new(1, 0.9137, 0.6588, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodCalm1 = (new(0.0392, 0.1647, 0.3216, 1), new(0.0392, 0.1647, 0.3216, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodCalm2 = (new(0.1137, 0.549, 0.7373, 1), new(0.1137, 0.549, 0.7373, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodCalm3 = (new(0.6824, 0.9412, 1, 1), new(0.6824, 0.9412, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodSad1 = (new(0.1098, 0.098, 0.2745, 1), new(0.1098, 0.098, 0.2745, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodSad2 = (new(0.3569, 0.3137, 0.7686, 1), new(0.3569, 0.3137, 0.7686, 1));
    public static readonly (Rgba Dark, Rgba Light) MoodSad3 = (new(0.8275, 0.8, 1, 1), new(0.8275, 0.8, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) Veil = (new(0.0314, 0.0392, 0.0549, 0.55), new(0.0627, 0.0706, 0.0941, 0.42));
    public static readonly (Rgba Dark, Rgba Light) ScrollThumb = (new(1, 1, 1, 0.16), new(0.0627, 0.0706, 0.0941, 0.18));
    public static readonly (Rgba Dark, Rgba Light) ScrollThumbHover = (new(1, 1, 1, 0.3), new(0.0627, 0.0706, 0.0941, 0.36));
    public static readonly (Rgba Dark, Rgba Light) ScrollOverlay = (new(1, 1, 1, 0.26), new(0.0627, 0.0706, 0.0941, 0.24));
    public static readonly (Rgba Dark, Rgba Light) ScrollOverlayHover = (new(1, 1, 1, 0.46), new(0.0627, 0.0706, 0.0941, 0.44));
    public static readonly (Rgba Dark, Rgba Light) Overlay = (new(0, 0, 0, 0.5), new(0.0627, 0.0706, 0.0941, 0.28));
    public static readonly (Rgba Dark, Rgba Light) Sheet = (new(0.0941, 0.1059, 0.1373, 0.92), new(0.9804, 0.9804, 0.9882, 0.94));
    public static readonly (Rgba Dark, Rgba Light) SheetSolid = (new(0.0941, 0.1059, 0.1373, 1), new(0.9804, 0.9804, 0.9882, 1));
    public static readonly (Rgba Dark, Rgba Light) Sheet2 = (new(0.1176, 0.1294, 0.1647, 0.92), new(1, 1, 1, 0.96));
    public static readonly (Rgba Dark, Rgba Light) Float = (new(0.0941, 0.1059, 0.1373, 0.8), new(1, 1, 1, 0.86));
    public static readonly (Rgba Dark, Rgba Light) FloatBar = (new(0.0863, 0.0941, 0.1216, 0.72), new(1, 1, 1, 0.8));
    public static readonly (Rgba Dark, Rgba Light) FloatRing = (new(1, 1, 1, 0.07), new(0.0627, 0.0706, 0.0941, 0.08));
    public static readonly (Rgba Dark, Rgba Light) FloatDrop = (new(0, 0, 0, 0.9), new(0.0627, 0.0706, 0.0941, 0.2));
    public static readonly (Rgba Dark, Rgba Light) Knob = (new(1, 1, 1, 1), new(1, 1, 1, 1));
    public static readonly (Rgba Dark, Rgba Light) GlassBtn = (new(0.0314, 0.0392, 0.0549, 0.45), new(1, 1, 1, 0.72));
    public static readonly (Rgba Dark, Rgba Light) GlassBtnHover = (new(0.1098, 0.1216, 0.1569, 0.6), new(1, 1, 1, 0.9));
    public static readonly (Rgba Dark, Rgba Light) Stage = (new(0.0078, 0.0196, 0.0353, 1), new(0.9843, 0.9804, 0.9882, 1));
    public static readonly (Rgba Dark, Rgba Light) CardGlass = (new(0.0392, 0.0471, 0.0627, 0.6), new(1, 1, 1, 0.72));
    public static readonly (Rgba Dark, Rgba Light) SideBg = (new(0.0314, 0.0353, 0.0471, 1), new(0.9529, 0.9529, 0.9608, 1));
    public static readonly (Rgba Dark, Rgba Light) SideEdge = (new(1, 1, 1, 0.06), new(0, 0, 0, 0));
    public static readonly (Rgba Dark, Rgba Light) SideHover = (new(1, 1, 1, 0.04), new(0.0627, 0.0706, 0.0941, 0.05));
    public static readonly (Rgba Dark, Rgba Light) SideActive = (new(1, 1, 1, 0.075), new(0.0627, 0.0706, 0.0941, 0.08));
    public static readonly (Rgba Dark, Rgba Light) Chart1 = (new(1, 0.3098, 0.5451, 1), new(0.8784, 0.1882, 0.4353, 1));
    public static readonly (Rgba Dark, Rgba Light) Chart2 = (new(0.5569, 0.8471, 0.9608, 1), new(0.1176, 0.5608, 0.7529, 1));
    public static readonly (Rgba Dark, Rgba Light) Chart3 = (new(0.7137, 0.6706, 1, 1), new(0.4353, 0.3725, 0.8784, 1));
    public static readonly (Rgba Dark, Rgba Light) Chart4 = (new(1, 0.698, 0.4196, 1), new(0.851, 0.4549, 0.0588, 1));
    public static readonly (Rgba Dark, Rgba Light) Chart5 = (new(0.498, 0.8627, 0.6824, 1), new(0.1216, 0.6039, 0.3882, 1));
    public static readonly (Rgba Dark, Rgba Light) Chart6 = (new(1, 0.5608, 0.8392, 1), new(0.7882, 0.2275, 0.6039, 1));
}

/// <summary>Размеры сайта</summary>
public static class Sizes {
    public const double FsDisplay = 56;
    public const double FsH1 = 40;
    public const double FsH2 = 28;
    public const double FsH3 = 22;
    public const double FsH4 = 17;
    public const double FsBody = 14;
    public const double FsSmall = 13;
    public const double FsCaption = 12;
    public const double FsMicro = 11;
    public const double S1 = 4;
    public const double S2 = 8;
    public const double S3 = 12;
    public const double S4 = 16;
    public const double S5 = 20;
    public const double S6 = 24;
    public const double S8 = 32;
    public const double S10 = 40;
    public const double S12 = 48;
    public const double S16 = 64;
    public const double R1 = 6;
    public const double R2 = 8;
    public const double R3 = 12;
    public const double R4 = 16;
    public const double R5 = 24;
    public const double R6 = 32;
    public const double RPill = 999;
}

/// <summary>Цвет настроения волны: акцент и спектр линии</summary>
public static class MoodPalette {
    public static readonly Dictionary<string, (Rgba Dark, Rgba Light)> Accent = new() {
        ["any"] = (new(1, 0.4941, 0.702, 1), new(0.8157, 0.1412, 0.3686, 1)),
        ["energetic"] = (new(1, 0.698, 0.4196, 1), new(0.7098, 0.302, 0, 1)),
        ["happy"] = (new(1, 0.5608, 0.8392, 1), new(0.7216, 0.1373, 0.498, 1)),
        ["calm"] = (new(0.5569, 0.8471, 0.9608, 1), new(0.0392, 0.451, 0.6275, 1)),
        ["sad"] = (new(0.7137, 0.6706, 1, 1), new(0.3569, 0.298, 0.8, 1)),
    };
    public static readonly Dictionary<string, Rgba[]> Spectrum = new() {
        ["any"] = [new(0.2941, 0.1294, 1, 1), new(0.6902, 0.1098, 0.9412, 1), new(1, 0.2392, 0.4784, 1), new(1, 0.6039, 0.2353, 1)],
        ["energetic"] = [new(0.4784, 0.1333, 0.0314, 1), new(1, 0.4157, 0.102, 1), new(1, 0.8235, 0.4784, 1), new(1, 0.4157, 0.102, 1)],
        ["happy"] = [new(0.3608, 0.0588, 0.3686, 1), new(1, 0.3098, 0.6588, 1), new(1, 0.9137, 0.6588, 1), new(1, 0.3098, 0.6588, 1)],
        ["calm"] = [new(0.0392, 0.1647, 0.3216, 1), new(0.1137, 0.549, 0.7373, 1), new(0.6824, 0.9412, 1, 1), new(0.1137, 0.549, 0.7373, 1)],
        ["sad"] = [new(0.1098, 0.098, 0.2745, 1), new(0.3569, 0.3137, 0.7686, 1), new(0.8275, 0.8, 1, 1), new(0.3569, 0.3137, 0.7686, 1)],
    };
}
