package rest.daly.wave.system

import android.content.Context
import android.graphics.*
import android.media.*
import android.opengl.GLES20
import android.opengl.GLUtils
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withTranslation
import rest.daly.wave.R
import rest.daly.wave.ui.*
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.*

/** Видео-история: 1080×1920, 30 кадров в секунду, собирается на телефоне. Обложка и слова — готовые слои, волна — тот же шейдер. */
class StoryVideo(private val context: Context, private val wav: File, private val ms: Int, back: Bitmap?, cover: Bitmap?, title: String, artist: String, private val lines: List<Pair<Int, String>>) {
    /** Слой в точках кадра 1080×1920; `y` — середина по высоте. */
    private class Layer(val image: Bitmap, val y: Float)
    private val back = back?.let(::shade)
    private val cover = Layer(art(cover), 609f)
    private val words = listOf(Layer(text(title, R.font.onest_bold, 63f, Color.WHITE, 1), 1090f), Layer(text(artist, R.font.onest_medium, 43f, 0xB3FFFFFF.toInt(), 1), 1166f), Layer(brand(), 1824f))
    private val rows = lines.map { (_, s) -> Layer(text(s, R.font.onest_semibold, 54f, Color.WHITE, 3, 24f), 1380f) }

    /** Работает в одном потоке от начала до конца: так требует OpenGL. */
    fun render(to: File, step: (Float) -> Unit) {
        val (pcm, rate, channels) = pcm()
        val levels = levels(pcm, rate, channels)
        val sound = Encoder(MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, rate, channels).apply { setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC); setInteger(MediaFormat.KEY_BIT_RATE, 192_000) })
        val (w, h) = listOf(1080 to 1920, 720 to 1280).first { (w, h) -> w == 720 || MediaCodecList(MediaCodecList.REGULAR_CODECS).findEncoderForFormat(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h)) != null }
        val video = Encoder(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface); setInteger(MediaFormat.KEY_BIT_RATE, if (w == 1080) 8_000_000 else 5_000_000)
            setInteger(MediaFormat.KEY_FRAME_RATE, FPS); setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
        }, true)
        val muxer = MediaMuxer(to.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        var egl: Egl? = null
        try {
            sound.feed(pcm, rate * channels * 2)
            egl = Egl(video.surface!!, true)
            val wave = WaveProgram(context)
            val picture = Program("attribute vec2 aPos;void main(){gl_Position=vec4(aPos,0.0,1.0);}", PICTURE)
            val textures = (listOfNotNull(back, cover.image) + words.map { it.image } + rows.map { it.image }).associateWith(::texture)
            fun put(b: Bitmap, x: Float, y: Float, pw: Float, ph: Float, alpha: Float) {
                GLES20.glUseProgram(picture.id); GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, textures.getValue(b))
                picture.set("uSize", w.toFloat(), h.toFloat()); picture.set("uRect", x, y, pw, ph); picture.set("uAlpha", alpha); picture.triangle()
            }
            fun put(l: Layer, alpha: Float, k: Float = 1f, dy: Float = 0f) = put(l.image, 540 - l.image.width * k / 2, l.y - l.image.height * k / 2 + dy, l.image.width * k, l.image.height * k, alpha)
            GLES20.glViewport(0, 0, w, h); GLES20.glEnable(GLES20.GL_BLEND); GLES20.glBlendFunc(GLES20.GL_ONE, GLES20.GL_ONE_MINUS_SRC_ALPHA); GLES20.glClearColor(0f, 0f, 0f, 1f)
            val total = ms * FPS / 1000
            var clock = 17.3f; var tracks: Pair<Int, Int>? = null; var heard = 0
            fun write(end: Boolean) = video.drain(end) { data, info ->
                val (v, a) = tracks ?: (muxer.addTrack(video.format!!) to muxer.addTrack(sound.format!!)).also { tracks = it; muxer.start() }
                while (heard < sound.out.size && sound.out[heard].second.presentationTimeUs <= info.presentationTimeUs) sound.out[heard++].let { muxer.writeSampleData(a, it.first, it.second) }
                muxer.writeSampleData(v, data, info)
            }
            for (f in 0 until total) {
                if (Thread.interrupted()) throw InterruptedException()
                val t = f / FPS.toFloat(); val l = levels.getOrElse(f) { levels.last() }
                clock += (0.16f + 0.62f * l.energy) / FPS
                GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
                back?.let { put(it, 0f, 0f, 1080f, 1920f, 1f) }
                wave.draw(WaveFrame(clock, l.beat, l.energy, l.bands, ease(t / 1.4f), max(0f, 0.4f - t)), w, h, WaveLayout.StagePhone, false, true)
                val k = ease(t / 0.5f)
                put(cover, k, (0.94f + 0.06f * k) * (1 + 0.012f * l.beat), 24 * (1 - k))
                words.forEach { put(it, ease((t - 0.15f) / 0.5f)) }
                lines.indexOfLast { it.first <= t * 1000 }.takeIf { it >= 0 }?.let { i -> val a = ease((t * 1000 - lines[i].first) / 300f); put(rows[i], a, dy = 12 * (1 - a)) }
                egl.show(f * 1_000_000_000L / FPS)
                write(false)
                if (f % 6 == 0) step(f / total.toFloat())
            }
            video.codec.signalEndOfInputStream(); write(true)
            tracks?.second?.let { a -> while (heard < sound.out.size) sound.out[heard++].let { muxer.writeSampleData(a, it.first, it.second) } }
            muxer.stop()
        } finally { egl?.close(); video.close(); sound.close(); runCatching { muxer.release() } }
    }

    private class Encoder(format: MediaFormat, picture: Boolean = false) {
        val codec: MediaCodec = MediaCodec.createEncoderByType(format.getString(MediaFormat.KEY_MIME)!!).apply { configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE) }
        val surface = if (picture) codec.createInputSurface() else null
        var format: MediaFormat? = null; private set
        val out = mutableListOf<Pair<ByteBuffer, MediaCodec.BufferInfo>>()
        init { codec.start() }
        fun drain(end: Boolean, sink: (ByteBuffer, MediaCodec.BufferInfo) -> Unit) {
            val info = MediaCodec.BufferInfo()
            while (true) {
                val i = codec.dequeueOutputBuffer(info, if (end) 20_000 else 0)
                if (i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) format = codec.outputFormat
                else if (i >= 0) {
                    if (info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) sink(codec.getOutputBuffer(i)!!, info)
                    codec.releaseOutputBuffer(i, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
                } else if (!end) return
            }
        }
        /** Весь звук сразу: полминуты сжатого звука — меньше мегабайта. */
        fun feed(pcm: ByteBuffer, second: Int) {
            val keep = { b: ByteBuffer, i: MediaCodec.BufferInfo -> out += ByteBuffer.allocateDirect(i.size).apply { b.position(i.offset); b.limit(i.offset + i.size); put(b); flip() } to MediaCodec.BufferInfo().apply { set(0, i.size, i.presentationTimeUs, i.flags) }; Unit }
            val data = pcm.duplicate()
            while (true) {
                val i = codec.dequeueInputBuffer(10_000)
                if (i >= 0) {
                    val b = codec.getInputBuffer(i)!!; val at = data.position(); val n = min(b.remaining(), data.remaining())
                    b.put(data.duplicate().apply { limit(at + n) }); data.position(at + n)
                    codec.queueInputBuffer(i, 0, n, at * 1_000_000L / second, if (n == 0) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0)
                    if (n == 0) break
                }
                drain(false, keep)
            }
            drain(true, keep)
        }
        fun close() { runCatching { codec.stop() }; codec.release(); surface?.release() }
    }

    /** Отсчёты из WAV: формат и данные лежат отдельными кусками. */
    private fun pcm(): Triple<ByteBuffer, Int, Int> {
        val b = ByteBuffer.wrap(wav.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        var rate = 44_100; var channels = 2; var at = 12
        while (at + 8 <= b.limit()) {
            val name = b.getInt(at); val size = b.getInt(at + 4)
            if (name == 0x20746d66) { channels = b.getShort(at + 10).toInt(); rate = b.getInt(at + 12); check(b.getShort(at + 22).toInt() == 16) { "WAV не 16 бит" } }
            if (name == 0x61746164) { b.position(at + 8); b.limit(if (size < 0) b.limit() else min(b.limit(), at + 8 + size)); return Triple(b.slice().order(ByteOrder.LITTLE_ENDIAN), rate, channels) }
            at += 8 + size + (size and 1)
        }
        error("в WAV нет звука")
    }

    private class Level(val energy: Float, val beat: Float, val bands: FloatArray)
    /** Звук → движение волны (apps/ui/app/lib/story/levels.ts). */
    private fun levels(pcm: ByteBuffer, rate: Int, channels: Int): List<Level> {
        val x = pcm.asShortBuffer(); val n = x.remaining() / channels; val per = rate / FPS; val dt = 1f / FPS
        val aLow = 1 - exp(-2 * PI.toFloat() * 150 / rate); val aMid = 1 - exp(-2 * PI.toFloat() * 2000 / rate)
        fun norm(v: Float) = ((20 * log10(max(v, 1e-6f)) + 66) / 60).coerceIn(0f, 1f)
        var low = 0f; var mid = 0f; var peak = 0.05f; var energy = 0.3f; var onset = 0f; var mean = 0f; var dev = 0f; var last = -FPS; var prev = FloatArray(3)
        return List((n + per - 1) / per) { f ->
            val sum = FloatArray(4); val end = min(n, (f + 1) * per)
            for (i in f * per until end) {
                var v = 0f
                for (c in 0 until channels) v += x.get(i * channels + c) / 32768f
                v /= channels; low += aLow * (v - low); mid += aMid * (v - mid)
                sum[0] += v * v; sum[1] += low * low; sum[2] += (mid - low) * (mid - low); sum[3] += (v - mid) * (v - mid)
            }
            val s = sum.map { sqrt(it / max(1, end - f * per)) }
            val bands = FloatArray(3) { norm(s[it + 1]) }
            peak = maxOf(peak * exp(-dt * 0.15f), s[0], 0.02f)
            energy += (((s[0] / peak).pow(1.4f) * 0.95f + bands[0] * 0.25f).coerceIn(0f, 1f) - energy) * (1 - exp(-dt * 4))
            var flux = 0f
            for (i in 0..2) flux += max(0f, bands[i] - prev[i]) / 3
            prev = bands; mean += (flux - mean) * 0.06f; dev += (abs(flux - mean) - dev) * 0.06f
            if (flux > mean + 1.7f * dev + 0.01f && f - last > FPS * 0.17) { last = f; onset = 1f }
            onset *= exp(-dt * 7)
            Level(energy, onset * 0.95f * min(1f, s[0] / peak), bands)
        }
    }

    // Слои кадра
    private fun texture(b: Bitmap): Int = IntArray(1).also { GLES20.glGenTextures(1, it, 0) }[0].also {
        GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, it)
        for ((k, v) in listOf(GLES20.GL_TEXTURE_MIN_FILTER to GLES20.GL_LINEAR, GLES20.GL_TEXTURE_MAG_FILTER to GLES20.GL_LINEAR, GLES20.GL_TEXTURE_WRAP_S to GLES20.GL_CLAMP_TO_EDGE, GLES20.GL_TEXTURE_WRAP_T to GLES20.GL_CLAMP_TO_EDGE)) GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, k, v)
        GLUtils.texImage2D(GLES20.GL_TEXTURE_2D, 0, b, 0)
    }
    /** Размытая обложка во весь кадр: сочнее и темнее. */
    private fun shade(b: Bitmap) = createBitmap(270, 480).also {
        val m = ColorMatrix().apply { setSaturation(1.4f); postConcat(ColorMatrix(floatArrayOf(1f, 0f, 0f, 0f, -46f, 0f, 1f, 0f, 0f, -46f, 0f, 0f, 1f, 0f, -46f, 0f, 0f, 0f, 1f, 0f))) }
        val w = b.height * 270 / 480
        Canvas(it).drawBitmap(b, Rect((b.width - w) / 2, 0, (b.width + w) / 2, b.height), Rect(0, 0, 270, 480), Paint(Paint.FILTER_BITMAP_FLAG).apply { colorFilter = ColorMatrixColorFilter(m) })
    }
    private fun art(b: Bitmap?) = createBitmap(960, 960).also { to ->
        val c = Canvas(to); val r = RectF(120f, 120f, 840f, 840f)
        c.drawRoundRect(RectF(r).apply { offset(0f, 36f) }, 36f, 36f, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x8C000000.toInt(); maskFilter = BlurMaskFilter(60f, BlurMaskFilter.Blur.NORMAL) })
        c.drawRoundRect(r, 36f, 36f, Paint(Paint.ANTI_ALIAS_FLAG).apply {
            if (b == null) color = 0xFF1A1A1A.toInt() else shader = BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply { setLocalMatrix(Matrix().apply { setRectToRect(RectF(0f, 0f, b.width.toFloat(), b.height.toFloat()), r, Matrix.ScaleToFit.FILL) }) }
        })
    }
    private fun text(s: String, font: Int, size: Float, tone: Int, lines: Int, shadow: Float = 0f): Bitmap {
        val p = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { typeface = ResourcesCompat.getFont(context, font); textSize = size; color = tone; letterSpacing = -0.015f; if (shadow > 0) setShadowLayer(shadow, 0f, 0f, 0x59000000) }
        val l = StaticLayout.Builder.obtain(s, 0, s.length, p, 900).setAlignment(Layout.Alignment.ALIGN_CENTER).setMaxLines(lines).setEllipsize(TextUtils.TruncateAt.END).setIncludePad(false).build()
        return createBitmap(980, l.height + 60).also { b -> Canvas(b).withTranslation(40f, 30f) { l.draw(this) } }
    }
    private fun brand() = createBitmap(300, 60).also { b ->
        val c = Canvas(b)
        val p = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { typeface = ResourcesCompat.getFont(context, R.font.onest_semibold); textSize = 31.5f; color = 0x99FFFFFF.toInt() }
        val x = (300 - 57 - p.measureText("DalyWave")) / 2
        c.withTranslation(x, 10f) { drawPath(markPath(39f), Paint(p).apply { style = Paint.Style.STROKE; strokeWidth = 4.5f; strokeCap = Paint.Cap.ROUND }) }
        c.drawText("DalyWave", x + 57, 41f, p)
    }

    companion object {
        const val FPS = 30
        val lengths = listOf(10_000, 15_000, 30_000)
        private fun ease(k: Float) = 1 - (1 - k.coerceIn(0f, 1f)).pow(3)
        private const val PICTURE = "precision highp float;uniform vec2 uSize;uniform vec4 uRect;uniform float uAlpha;uniform sampler2D uTex;" +
            "void main(){vec2 p=vec2(gl_FragCoord.x,uSize.y-gl_FragCoord.y)*1080.0/uSize.x;vec2 uv=(p-uRect.xy)/uRect.zw;if(uv.x<0.0||uv.y<0.0||uv.x>1.0||uv.y>1.0)discard;gl_FragColor=texture2D(uTex,uv)*uAlpha;}"
    }
}
