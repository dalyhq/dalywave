package rest.daly.wave.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import rest.daly.wave.core.t
import kotlin.math.abs
import kotlin.math.max

/** QR-код ссылки (ISO 18004): байты, коррекция M, версии 1–10 — до 213 знаков. Ради него библиотеку не тянем. */
class Qr(text: String) {
    private val data = text.toByteArray()
    private val version = (1..10).first { data.size + (if (it < 10) 2 else 3) <= total[it - 1] - ecc[it - 1] * blocks[it - 1] }
    val size = version * 4 + 17
    private val dark = Array(size) { BooleanArray(size) }
    private val fixed = Array(size) { BooleanArray(size) }
    operator fun get(x: Int, y: Int) = dark[y][x]
    private fun put(x: Int, y: Int, on: Boolean) { if (x in 0 until size && y in 0 until size) { dark[y][x] = on; fixed[y][x] = true } }

    init {
        for (i in 0 until size) { put(6, i, i % 2 == 0); put(i, 6, i % 2 == 0) }
        for ((cx, cy) in listOf(3 to 3, size - 4 to 3, 3 to size - 4)) for (dy in -4..4) for (dx in -4..4) max(abs(dx), abs(dy)).let { put(cx + dx, cy + dy, it != 2 && it != 4) }
        val align = if (version == 1) emptyList() else if (version < 7) listOf(6, size - 7) else listOf(6, version * 2 + 8, size - 7)
        for (y in align) for (x in align) if (!(x == 6 && y == 6 || x == 6 && y == size - 7 || x == size - 7 && y == 6)) for (dy in -2..2) for (dx in -2..2) put(x + dx, y + dy, max(abs(dx), abs(dy)) != 1)
        // Коррекция M (00) и маска 0; версия пишется начиная с седьмой
        val format = 0x5412
        fun bit(i: Int) = format shr i and 1 == 1
        for (i in 0..5) put(8, i, bit(i))
        put(8, 7, bit(6)); put(8, 8, bit(7)); put(7, 8, bit(8))
        for (i in 9..14) put(14 - i, 8, bit(i))
        for (i in 0..7) put(size - 1 - i, 8, bit(i))
        for (i in 8..14) put(8, size - 15 + i, bit(i))
        put(8, size - 8, true)
        if (version >= 7) {
            var rem = version
            repeat(12) { rem = rem shl 1 xor (rem shr 11) * 0x1F25 }
            val bits = version shl 12 or rem
            for (i in 0..17) { val on = bits shr i and 1 == 1; put(size - 11 + i % 3, i / 3, on); put(i / 3, size - 11 + i % 3, on) }
        }
        val code = words()
        var i = 0
        var right = size - 1
        while (right >= 1) {
            if (right == 6) right = 5
            for (v in 0 until size) for (j in 0..1) {
                val x = right - j
                val y = if (right + 1 and 2 == 0) size - 1 - v else v
                if (!fixed[y][x]) { dark[y][x] = (i < code.size * 8 && code[i shr 3].toInt() shr (7 - (i and 7)) and 1 == 1) != ((x + y) % 2 == 0); i++ }
            }
            right -= 2
        }
    }

    /** Данные блоками с их проверочными байтами, перемежая. */
    private fun words(): ByteArray {
        val n = total[version - 1]; val e = ecc[version - 1]; val b = blocks[version - 1]
        val bits = ArrayList<Boolean>()
        fun add(v: Int, len: Int) { for (k in len - 1 downTo 0) bits += v shr k and 1 == 1 }
        add(4, 4); add(data.size, if (version < 10) 8 else 16); data.forEach { add(it.toInt() and 255, 8) }
        val room = (n - e * b) * 8
        add(0, minOf(4, room - bits.size)); add(0, (8 - bits.size % 8) % 8)
        var pad = 0xEC
        while (bits.size < room) { add(pad, 8); pad = pad xor (0xEC xor 0x11) }
        val raw = IntArray(room / 8) { k -> (0..7).fold(0) { a, j -> a shl 1 or if (bits[k * 8 + j]) 1 else 0 } }
        val short = b - n % b
        var at = 0
        val parts = List(b) { k -> raw.copyOfRange(at, at + n / b - e + if (k < short) 0 else 1).also { at += it.size } }
        val checks = parts.map { rest(it, e) }
        return ((0..parts.last().size).flatMap { k -> parts.mapNotNull { it.getOrNull(k) } } + (0 until e).flatMap { k -> checks.map { it[k] } }).map { it.toByte() }.toByteArray()
    }
    private fun mul(x: Int, y: Int): Int { var z = 0; for (i in 7 downTo 0) { z = z shl 1 xor (z shr 7) * 0x11D; z = z xor (y shr i and 1) * x }; return z }
    private fun rest(d: IntArray, n: Int): IntArray {
        val div = IntArray(n).also { it[n - 1] = 1 }
        var root = 1
        repeat(n) { for (j in 0 until n) div[j] = mul(div[j], root) xor if (j + 1 < n) div[j + 1] else 0; root = mul(root, 2) }
        val r = IntArray(n)
        for (b in d) { val f = b xor r[0]; for (j in 0 until n) r[j] = (if (j + 1 < n) r[j + 1] else 0) xor mul(div[j], f) }
        return r
    }
    private companion object {
        val total = intArrayOf(26, 44, 70, 100, 134, 172, 196, 242, 292, 346)
        val ecc = intArrayOf(10, 16, 26, 18, 24, 16, 18, 22, 22, 26)
        val blocks = intArrayOf(1, 1, 1, 2, 2, 4, 4, 4, 5, 5)
    }
}

@Composable fun QrCode(text: String, size: Dp = 184.dp, label: String = t("components.friends.InviteLink.qr")) {
    val qr = remember(text) { Qr(text) }
    Canvas(Modifier.size(size).clip(RoundedCornerShape(size * 0.087f)).background(Color.White).padding(size * 0.076f).aspectRatio(1f).semantics { contentDescription = label }) {
        val m = this.size.width / qr.size
        for (y in 0 until qr.size) for (x in 0 until qr.size) if (qr[x, y]) drawRect(Color.Black, Offset(x * m, y * m), Size(m + 0.5f, m + 0.5f))
    }
}
