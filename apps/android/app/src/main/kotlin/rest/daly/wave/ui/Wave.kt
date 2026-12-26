package rest.daly.wave.ui

import android.content.Context
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES20
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.TextureView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.currentStateAsState
import androidx.lifecycle.compose.LocalLifecycleOwner
import rest.daly.wave.app.SoundLevel
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.random.Random

/** Палитры настроений в линейном свете (apps/ui/app/lib/wave/engine.ts): три числа на цвет, четыре цвета. */
object WaveLook {
    private class Mood(dark: List<Int>, light: List<Int>, val energy: Float, val spectrum: Float) {
        val dark = dark.flatMap(::linear).toFloatArray()
        val light = (linear(light[0]) + light.drop(1).flatMap { linear(it).map(::absorb) }).toFloatArray()
    }
    private val moods = mapOf(
        "any" to Mood(listOf(0x07050f, 0x1d1048, 0xb01cf0, 0xffd8ea), listOf(0xfbfafc, 0xe6d6f4, 0xb01cf0, 0x5a14b8), 0.5f, 1f),
        "energetic" to Mood(listOf(0x0e0602, 0x7a2208, 0xff6a1a, 0xffd27a), listOf(0xfffaf6, 0xffd8b8, 0xff7a2a, 0xb83c0a), 0.78f, 0f),
        "happy" to Mood(listOf(0x0c0410, 0x5c0f5e, 0xff4fa8, 0xffe9a8), listOf(0xfff8fb, 0xffd3ea, 0xff4fa8, 0xa8166a), 0.66f, 0f),
        "calm" to Mood(listOf(0x020509, 0x0a2a52, 0x1d8cbc, 0xaef0ff), listOf(0xf6fafd, 0xcfe8f5, 0x2a9ccc, 0x0a5486), 0.42f, 0f),
        "sad" to Mood(listOf(0x05040b, 0x1c1946, 0x5b50c4, 0xd3ccff), listOf(0xf9f8ff, 0xdcd8fb, 0x7a6ee0, 0x372c94), 0.3f, 0f),
    )
    private fun of(mood: String) = moods[mood] ?: moods.getValue("any")
    fun colors(mood: String, light: Boolean) = of(mood).run { if (light) this.light else dark }
    fun energy(mood: String) = of(mood).energy
    fun hasSpectrum(mood: String) = of(mood).spectrum
    private val line = listOf(0x4b21ff, 0xb01cf0, 0xff3d7a, 0xff9a3c).flatMap(::linear)
    val spectrum = line.toFloatArray()
    val spectrumLight = line.map(::absorb).toFloatArray()
    private fun linear(hex: Int) = listOf(hex shr 16 and 255, hex shr 8 and 255, hex and 255).map { (it / 255f).pow(2.2f) }
    /** Краска на бумаге: сколько света она поглощает. */
    private fun absorb(c: Float) = min(4f, -ln(max(c, 0.018f)))
}

enum class WaveLayout(val tilt: Float, val offset: Float, val amp: Float, val freq: Float, val fade: Float = 0f) {
    Hero(0.09f, -0.06f, 1f, 1f, 0.42f), HeroPhone(-0.42f, 0.1f, 1f, 2.2f), Stage(-0.06f, 0f, 0.85f, 1f), StagePhone(-0.18f, 0f, 0.9f, 2f), Card(-0.2f, 0f, 0.9f, 1.6f)
}

/** Кадр волны: всё, что меняется от времени и музыки. */
class WaveFrame(
    val time: Float, val beat: Float, val energy: Float, val bands: FloatArray, val expand: Float = 1f, val flash: Float = 0f, val ripple: FloatArray = floatArrayOf(0f, 9f, 0f),
    val colors: FloatArray = WaveLook.colors("any", false), val spectrum: Float = 1f,
)

/** Что волна делает прямо сейчас. Одна на приложение: переход с главной в плеер её не сбивает. */
object WaveEngine {
    @Volatile var level: SoundLevel? = null
    @Volatile var levels = 0
    /** Сетка долей играющего трека: темп, первая доля и часы трека. */
    class Grid(val bpm: Double, val phaseMs: Double, val position: () -> Int)
    @Volatile var grid: Grid? = null
    @Volatile var playing = false

    private var time = 17.3f; private var beat = 0f; private var energy = 0.3f; private var bands = FloatArray(3)
    private var expand = 1f; private var flash = 0f; private var ripple = floatArrayOf(0f, 9f, 0f)
    private var mood = "any"; private var mix = 1f; private var last = 0.0; private var expandAt = -1.0
    private class Look(val dark: FloatArray, val light: FloatArray, val spectrum: Float)
    private fun look(m: String) = Look(WaveLook.colors(m, false), WaveLook.colors(m, true), WaveLook.hasSpectrum(m))
    private var from = look("any"); private var to = from
    private var peak = 0.05f; private var onset = 0f; private var mean = 0f; private var dev = 0f; private var lastOnset = 0.0; private var seen = -1; private var prev = FloatArray(3)

    private fun now() = SystemClock.elapsedRealtimeNanos() / 1e9
    @Synchronized fun setMood(next: String) {
        if (next == mood) return
        from = Look(blend(from.dark, to.dark), blend(from.light, to.light), from.spectrum + (to.spectrum - from.spectrum) * eased())
        to = look(next); mood = next; mix = 0f
    }
    /** Волну запустили: лента разворачивается из линии. */
    @Synchronized fun start() { expand = 0f; expandAt = now(); flash = 0.55f }
    @Synchronized fun skip() { ripple = floatArrayOf(Random.nextFloat() * 0.6f - 0.3f, 0f, 1f); energy *= 0.7f }
    @Synchronized fun like() { flash = 1f }

    private fun eased() = if (mix < 0.5f) 4 * mix * mix * mix else 1 - (-2 * mix + 2).pow(3) / 2
    private fun blend(a: FloatArray, b: FloatArray) = eased().let { k -> FloatArray(a.size) { a[it] + (b[it] - a[it]) * k } }

    @Synchronized fun frame(light: Boolean, still: Boolean): WaveFrame {
        if (!still) step()
        val c = if (light) blend(from.light, to.light) else blend(from.dark, to.dark)
        val s = from.spectrum + (to.spectrum - from.spectrum) * eased()
        return if (still) WaveFrame(time, 0f, max(energy, 0.42f), bands.copyOf(), colors = c, spectrum = s) else WaveFrame(time, beat, energy, bands.copyOf(), expand, flash, ripple.copyOf(), c, s)
    }

    private fun step() {
        val now = now()
        val dt = min(0.25, now - last).toFloat()
        // Волну рисуют два экрана сразу (плеер поверх главной) — время идёт один раз
        if (dt <= 0.004f) return
        last = now
        mix = min(1f, mix + dt / 1.2f)
        if (expandAt >= 0) {
            val k = min(1.0, (now - expandAt) / 1.6).toFloat()
            expand = if (k >= 1) 1f else 1 - 2f.pow(-10 * k)
            if (k >= 1) expandAt = -1.0
        }
        flash *= exp(-dt * 2.6f)
        ripple[1] += dt
        val l = level
        if (playing && l != null) listen(l, dt, now) else {
            for (i in 0..2) bands[i] *= exp(-dt * 3)
            beat = if (playing) pulse() * 0.8f else 0.12f * (0.5f + 0.5f * sin(now * 0.9).toFloat())
            energy += ((if (playing) WaveLook.energy(mood) else 0.16f) - energy) * (1 - exp(-dt * 2.2f))
        }
        time += dt * (0.16f + 0.62f * energy)
    }
    private fun pulse(): Float {
        val g = grid?.takeIf { it.bpm > 0 } ?: return 0f
        val pos = (g.position() - g.phaseMs) / 1000 * (g.bpm / 60)
        if (pos < 0) return 0f
        val phase = (pos - floor(pos)).toFloat()
        return min(1f, phase / 0.035f) * exp(-phase * 5.2f) * (if (pos.toInt() % 4 == 0) 1f else 0.62f)
    }
    private fun listen(l: SoundLevel, dt: Float, now: Double) {
        val raw = FloatArray(3) { ((20 * log10(max(l.bands.getOrElse(it) { 0.0 }.toFloat(), 1e-6f)) + 66) / 60).coerceIn(0f, 1f) }
        for (i in 0..2) bands[i] += (raw[i] - bands[i]) * (1 - exp(-dt * 14))
        if (levels != seen) {
            seen = levels
            var flux = 0f
            for (i in 0..2) flux += max(0f, raw[i] - prev[i]) / 3
            prev = raw
            mean += (flux - mean) * 0.06f
            dev += (abs(flux - mean) - dev) * 0.06f
            if (flux > mean + 1.7f * dev + 0.01f && now - lastOnset > 0.17) { lastOnset = now; onset = 1f }
        }
        onset *= exp(-dt * 7)
        beat = max(pulse() * 0.8f, onset * 0.95f)
        val rms = l.rms.toFloat()
        peak = maxOf(peak * exp(-dt * 0.15f), rms, 0.02f)
        energy += (min(1f, (rms / peak).pow(1.4f) * 0.95f + raw[0] * 0.25f) - energy) * (1 - exp(-dt * 4))
    }
}

/** Контекст OpenGL ES 2 на своём окне: экран или видео-история. */
class Egl(window: Any, recordable: Boolean = false) {
    private val display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY).also { EGL14.eglInitialize(it, IntArray(1), 0, IntArray(1), 0) }
    private val context: EGLContext
    private val surface: EGLSurface
    init {
        val configs = arrayOfNulls<EGLConfig>(1)
        val want = intArrayOf(EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8, EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT) + (if (recordable) intArrayOf(0x3142, 1) else intArrayOf()) + EGL14.EGL_NONE
        check(EGL14.eglChooseConfig(display, want, 0, configs, 0, 1, IntArray(1), 0) && configs[0] != null) { "нет настройки EGL" }
        context = EGL14.eglCreateContext(display, configs[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE), 0)
        surface = EGL14.eglCreateWindowSurface(display, configs[0], window, intArrayOf(EGL14.EGL_NONE), 0)
        check(EGL14.eglMakeCurrent(display, surface, surface, context)) { "EGL ${EGL14.eglGetError()}" }
    }
    /** Настоящий размер кадра: система меняет его, не спрашивая. */
    fun size() = IntArray(2).also { EGL14.eglQuerySurface(display, surface, EGL14.EGL_WIDTH, it, 0); EGL14.eglQuerySurface(display, surface, EGL14.EGL_HEIGHT, it, 1) }
    fun show(timeNs: Long? = null): Boolean { timeNs?.let { EGLExt.eglPresentationTimeANDROID(display, surface, it) }; return EGL14.eglSwapBuffers(display, surface) }
    fun close() {
        EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
        EGL14.eglDestroySurface(display, surface); EGL14.eglDestroyContext(display, context); EGL14.eglReleaseThread()
    }
}

/** Собранная программа OpenGL: полноэкранный треугольник и именованные параметры. */
open class Program(vertex: String, fragment: String) {
    val id = GLES20.glCreateProgram()
    private val names = mutableMapOf<String, Int>()
    init {
        for ((type, text) in listOf(GLES20.GL_VERTEX_SHADER to vertex, GLES20.GL_FRAGMENT_SHADER to fragment)) {
            val s = GLES20.glCreateShader(type)
            GLES20.glShaderSource(s, text); GLES20.glCompileShader(s); GLES20.glAttachShader(id, s)
            GLES20.glGetShaderInfoLog(s).takeIf { it.isNotBlank() }?.let { Log.w("DalyWave", "шейдер: $it") }
        }
        GLES20.glBindAttribLocation(id, 0, "aPos")
        GLES20.glLinkProgram(id)
    }
    fun at(name: String) = names.getOrPut(name) { GLES20.glGetUniformLocation(id, name) }
    fun set(name: String, vararg v: Float) = when (v.size) { 1 -> GLES20.glUniform1f(at(name), v[0]); 2 -> GLES20.glUniform2fv(at(name), 1, v, 0); 3 -> GLES20.glUniform3fv(at(name), 1, v, 0); else -> GLES20.glUniform4fv(at(name), 1, v, 0) }
    fun triangle() { GLES20.glEnableVertexAttribArray(0); GLES20.glVertexAttribPointer(0, 2, GLES20.GL_FLOAT, false, 0, corners); GLES20.glDrawArrays(GLES20.GL_TRIANGLES, 0, 3) }
    companion object { private val corners = ByteBuffer.allocateDirect(24).order(ByteOrder.nativeOrder()).asFloatBuffer().apply { put(floatArrayOf(-1f, -1f, 3f, -1f, -1f, 3f)); position(0) } }
}

class WaveProgram(context: Context) : Program("attribute vec2 aPos;void main(){gl_Position=vec4(aPos,0.0,1.0);}", context.assets.open("wave.frag").use { it.readBytes().decodeToString() }) {
    fun draw(f: WaveFrame, w: Int, h: Int, l: WaveLayout, light: Boolean, additive: Boolean) {
        GLES20.glUseProgram(id)
        val s = if (light) WaveLook.spectrumLight else WaveLook.spectrum
        for (i in 0..3) { set("uC$i", f.colors[i * 3], f.colors[i * 3 + 1], f.colors[i * 3 + 2]); set("uS$i", s[i * 3], s[i * 3 + 1], s[i * 3 + 2]) }
        set("uRes", w.toFloat(), h.toFloat()); set("uTime", f.time); set("uBeat", f.beat); set("uEnergy", f.energy); set("uBands", *f.bands); set("uExpand", f.expand); set("uFlash", f.flash); set("uRipple", *f.ripple)
        set("uSpectrum", f.spectrum); set("uLayout", l.tilt, l.offset, 0f, l.amp); set("uFade", l.fade, 0f); set("uFreq", l.freq); set("uBox", 0f, 0f, 0f, 0f); set("uBoxR", 0f)
        set("uLight", if (light) 1f else 0f); set("uAdditive", if (additive) 1f else 0f)
        triangle()
    }
}

/** Рисует волну в своём потоке, пока она на экране. */
private class WaveSurface(context: Context) : TextureView(context), TextureView.SurfaceTextureListener {
    @Volatile var layout = WaveLayout.Hero; @Volatile var light = false; @Volatile var additive = false; @Volatile var still = false
    private val lock = Object()
    private var running = false; private var thread: Thread? = null
    @Volatile private var closed = false; @Volatile private var dirty = true
    private var w = 1; private var h = 1

    init { surfaceTextureListener = this; isOpaque = false }
    fun update(run: Boolean) = synchronized(lock) { running = run; dirty = true; lock.notifyAll() }

    /** Волне хватает половинной чёткости: рисунок мягкий, а видеокарта почти не греется. */
    private fun fit(s: SurfaceTexture, width: Int, height: Int) {
        val density = resources.displayMetrics.density
        val dw = max(1f, width / density); val dh = max(1f, height / density)
        val k = min(1.5f, sqrt(1_000_000 / (dw * dh)))
        w = max(1, (dw * k).toInt()); h = max(1, (dh * k).toInt())
        s.setDefaultBufferSize(w, h)
    }
    override fun onSurfaceTextureAvailable(s: SurfaceTexture, width: Int, height: Int) {
        fit(s, width, height); closed = false
        thread = Thread({ runCatching { loop(s) }.onFailure { Log.e("DalyWave", "волна: $it") } }, "wave").apply { priority = Thread.NORM_PRIORITY - 1; start() }
    }
    override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, width: Int, height: Int) { fit(s, width, height); update(running) }
    override fun onSurfaceTextureUpdated(s: SurfaceTexture) {}
    override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean {
        closed = true
        synchronized(lock) { lock.notifyAll() }
        thread?.join(500); thread = null
        return true
    }
    private fun loop(s: SurfaceTexture) {
        val egl = Egl(s)
        val program = WaveProgram(context)
        while (!closed) {
            val at = SystemClock.uptimeMillis()
            // После погасшего экрана TextureView молча возвращает буферу полный размер
            s.setDefaultBufferSize(w, h)
            val (fw, fh) = egl.size()
            GLES20.glViewport(0, 0, fw, fh)
            GLES20.glClearColor(0f, 0f, 0f, 0f); GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
            program.draw(WaveEngine.frame(light, still), fw, fh, layout, light, additive)
            if (!egl.show()) break
            dirty = false
            synchronized(lock) {
                if (running) lock.wait(max(1L, 33 - (SystemClock.uptimeMillis() - at))) else while (!closed && !running && !dirty) lock.wait()
            }
        }
        egl.close()
    }
}

/** «Убрать анимацию» в настройках системы. */
@Composable fun reduceMotion(): Boolean {
    val context = LocalContext.current
    return remember { Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }
}

/** Живая волна. `additive` — только свет, поверх обложки. */
@Composable fun WaveView(layout: WaveLayout, modifier: Modifier = Modifier, additive: Boolean = false, active: Boolean = true) {
    val light = LocalLight.current && !additive
    val still = reduceMotion()
    val state by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    AndroidView(::WaveSurface, modifier.silent()) {
        it.layout = layout; it.light = light; it.additive = additive; it.still = still
        it.update(active && !still && state.isAtLeast(Lifecycle.State.STARTED))
    }
}
