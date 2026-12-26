using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace DalyWave.Setup;

static class Program {
    [STAThread]
    private static int Main() {
        var tail = Options.Tail(Environment.CommandLine);
        var o = Options.Read(tail);
        Steps.Find(o);
        var removing = Steps.Payload == null;
        if (removing && o.Moved == null) return Move(tail, o.Silent);
        using var one = new Mutex(true, "DalyWaveSetup", out var mine);
        if (!mine) return 1;
        if (o.Moved != null) Application.ApplicationExit += (_, _) => Vanish();
        if (o.Silent) try {
            if (removing) Steps.Remove(false); else if (Steps.Unfit() != null) return 2; else Steps.Install(o, _ => { });
            if (o.Relaunch) Steps.Launch(o.Rest);
            if (o.Moved != null) Vanish();
            return 0;
        } catch (Exception) { return 3; }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using var w = new Window(o, removing);
        Application.Run(w);
        return w.Done ? 0 : 1;
    }
    /// <summary>Копия во временной папке убирает и себя — как только закроется</summary>
    private static void Vanish() {
        var me = Assembly.GetExecutingAssembly().Location;
        using var p = Process.Start(new ProcessStartInfo("cmd.exe", $"/c ping -n 4 127.0.0.1 >nul & del \"{me}\" \"{Path.Combine(Path.GetTempPath(), "DalyWave-*.old")}\"") { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Path.GetTempPath() });
    }
    /// <summary>Удаляет копия из временной папки: свою папку запущенная программа не удалит</summary>
    private static int Move(string tail, bool wait) {
        var me = Assembly.GetExecutingAssembly().Location;
        var copy = Path.Combine(Path.GetTempPath(), $"DalyWave-{Guid.NewGuid():N}.exe");
        File.Copy(me, copy, true);
        using var p = Process.Start(new ProcessStartInfo(copy, $"{tail} --moved=\"{Path.GetDirectoryName(me)}\"") { UseShellExecute = false, WorkingDirectory = Path.GetTempPath() });
        if (!wait) return 0;
        p?.WaitForExit();
        return p?.ExitCode ?? 1;
    }
}

/// <summary>Одно окно без вопросов: значок, строка состояния и полоска. Установка начинается сразу, в конце открывается приложение</summary>
sealed class Window : Form {
    private static readonly Color page = Color.FromArgb(0x0D, 0x0E, 0x12), snow = Color.FromArgb(0xF4, 0xF5, 0xF8), ink = Color.FromArgb(0x0D, 0x0E, 0x12), text2 = Color.FromArgb(0xA9, 0xAB, 0xB6), track = Color.FromArgb(0x24, 0x26, 0x2E);
    private readonly Options o;
    private readonly bool removing;
    private readonly Label state = new() { AutoSize = false, TextAlign = ContentAlignment.TopCenter, ForeColor = text2, BackColor = Color.Transparent };
    private readonly CheckBox all = new() { AutoSize = true, ForeColor = text2, BackColor = Color.Transparent, Visible = false, FlatStyle = FlatStyle.Flat };
    private readonly Button yes = new() { FlatStyle = FlatStyle.Flat, BackColor = snow, ForeColor = ink, Cursor = Cursors.Hand, Visible = false };
    private readonly Image sign;
    private double value;
    private bool busy;
    public bool Done { get; private set; }

    public Window(Options o, bool removing) {
        (this.o, this.removing) = (o, removing);
        Text = "DalyWave";
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("DalyWave.ico")!) using (var big = new Icon(s, 256, 256)) sign = big.ToBitmap();
        Icon = Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location);
        FormBorderStyle = FormBorderStyle.FixedSingle; MaximizeBox = false; MinimizeBox = false; StartPosition = FormStartPosition.CenterScreen;
        BackColor = page; DoubleBuffered = true; KeyPreview = true;
        ClientSize = new(S(380), S(260));
        Font = new("Segoe UI", 10);
        state.SetBounds(S(32), S(128), S(316), S(56));
        yes.SetBounds(S(120), S(204), S(140), S(36)); yes.FlatAppearance.BorderSize = 0; yes.Font = new("Segoe UI Semibold", 10);
        yes.Click += (_, _) => Go();
        Controls.AddRange([state, all, yes]);
        KeyDown += (_, e) => { if (e.KeyCode == Keys.Escape) Close(); };
        FormClosing += (_, e) => e.Cancel = busy;
        Shown += (_, _) => Begin();
    }
    private int S(int n) => n * DeviceDpi / 96;

    private void Begin() {
        if (removing) {
            all.Text = Words.L("win.setup.removeAll"); all.Visible = true; all.Location = new((ClientSize.Width - all.Width) / 2, S(164)); state.Height = S(30);
            Say(Words.L("win.setup.removeAsk"), Words.L("win.setup.remove")); return;
        }
        if (Steps.Unfit() is { } why) { Say(why); if (o.Relaunch) Steps.Launch(o.Rest); return; }
        Go();
    }
    private void Say(string text, string? button = null) { state.Text = text; yes.Visible = button != null; yes.Text = button ?? ""; if (button != null) yes.Focus(); Invalidate(); }
    private async void Go() {
        busy = true; value = 0; all.Visible = false;
        var everything = all.Checked;
        Say(removing ? Words.L("win.setup.removing") : o.Update ? Words.L("win.setup.updating") : Words.L("win.setup.installing"));
        try {
            var last = 0;
            await Task.Run(() => { if (removing) Steps.Remove(everything); else Steps.Install(o, p => { var now = (int)(p * 300); if (now == last) return; last = now; BeginInvoke(() => { value = p; Invalidate(); }); }); });
            busy = false; Done = true;
            if (!removing && (o.Relaunch || !o.Passive)) Steps.Launch(o.Rest);
            Close();
        } catch (Exception e) {
            busy = false; value = 0;
            Say(e is IOException { HResult: unchecked((int)0x80070070) } ? Words.L("win.setup.noSpace") : $"{Words.L("win.setup.failed")}. {e.Message}", Words.L("win.setup.retry"));
        }
    }

    protected override void OnPaint(PaintEventArgs e) {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias; g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.DrawImage(sign, (ClientSize.Width - S(64)) / 2, S(40), S(64), S(64));
        if (!busy || removing) return;
        var (x, y, w, h) = (S(90), S(212), S(200), Math.Max(2, S(3)));
        using var back = new SolidBrush(track); using var front = new SolidBrush(snow);
        g.FillRectangle(back, x, y, w, h); g.FillRectangle(front, x, y, (float)(w * value), h);
    }
    /// <summary>Тёмная рамка окна вместо белой</summary>
    protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); var on = 1; _ = DwmSetWindowAttribute(Handle, 20, ref on, 4); }
    [System.Runtime.InteropServices.DllImport("dwmapi.dll")] private static extern int DwmSetWindowAttribute(IntPtr window, int what, ref int value, int size);
}
