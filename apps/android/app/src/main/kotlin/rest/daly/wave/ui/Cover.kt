package rest.daly.wave.ui

import android.graphics.Bitmap
import android.graphics.Paint
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import coil3.SingletonImageLoader
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.request.crossfade
import coil3.request.transformations
import coil3.size.Size
import coil3.toBitmap
import coil3.transform.Transformation
import rest.daly.wave.api.ImageSet
import rest.daly.wave.api.PlaylistSummary
import rest.daly.wave.app.app

/** Картинка с сервера: появляется мягко, пока грузится — ровный тон. */
@Composable fun RemoteImage(url: String?, modifier: Modifier = Modifier, tone: Color = Ink.fill2) {
    // Без сети картинка не нашлась — появится сама, когда сеть вернётся
    var failed by remember(url) { mutableStateOf(false) }
    key(failed && app.library.offline.online) { AsyncImage(url?.let(app::url), null, modifier.background(tone), onError = { failed = true }, contentScale = ContentScale.Crop) }
}

/** Обложка нужного размера: 250, 500 или 1000 точек — по тому, сколько займёт на экране. */
@Composable fun Cover(image: ImageSet?, modifier: Modifier = Modifier, size: Dp? = null, radius: Dp = 12.dp, round: Boolean = false, icon: Ph = Ph.MusicNote) {
    val shape: Shape = if (round) CircleShape else RoundedCornerShape(radius)
    val box = (if (size != null) modifier.size(size) else modifier.aspectRatio(1f)).clip(shape)
    if (image == null) { Blank(icon, box); return }
    val px = with(LocalDensity.current) { (size ?: 360.dp).toPx() }
    RemoteImage(if (px <= 260) image.small else if (px <= 520) image.medium else image.large, box)
}
@Composable private fun Blank(icon: Ph, modifier: Modifier) = BoxWithConstraints(modifier.background(Ink.fill3), Alignment.Center) { Glyph(icon, maxWidth * 0.38f, Ink.text3) }

/** Обложка плейлиста: своя, собранная из четырёх или нота. */
@Composable fun PlaylistCover(p: PlaylistSummary, modifier: Modifier = Modifier, size: Dp? = null, radius: Dp = 12.dp) {
    if (p.image != null || p.covers.size < 4) { Cover(p.image ?: p.covers.firstOrNull(), modifier, size, radius, icon = Ph.Playlist); return }
    Column((if (size != null) modifier.size(size) else modifier.aspectRatio(1f)).clip(RoundedCornerShape(radius))) {
        for (i in 0..1) Row(Modifier.weight(1f).fillMaxWidth()) { for (j in 0..1) RemoteImage(p.covers[i * 2 + j].let { if (size != null && size <= 72.dp) it.small else it.medium }, Modifier.weight(1f).fillMaxSize()) }
    }
}
/** Обложка «Любимых треков». */
@Composable fun LikedCover(size: Dp, radius: Dp = 12.dp, modifier: Modifier = Modifier) =
    Box(modifier.size(size).clip(RoundedCornerShape(radius)).background(Color(0xFFC92C66)), Alignment.Center) { Glyph(Ph.HeartFill, size * 0.43f, Color.White) }

/** Человек: фотография или первая буква. Цвет всегда один и тот же для одного имени. */
@Composable fun Avatar(name: String, url: String?, size: Dp = 36.dp, modifier: Modifier = Modifier) {
    val tones = longArrayOf(0xFF3F6F8F, 0xFF8F4F6B, 0xFF6A6240, 0xFF4D7458, 0xFF6B5A94, 0xFF8A5A3C, 0xFF7A4A5E, 0xFF4A5568)
    Box(modifier.size(size).clip(CircleShape).background(Color(tones[name.codePoints().toArray().fold(0) { a, c -> (a * 31 + c) and 0xffff } % tones.size])), Alignment.Center) {
        Label(name.take(1).uppercase(), size.value * 0.42f, SemiBold, Color.White, Modifier.silent())
        if (url != null) RemoteImage(url, Modifier.fillMaxSize(), Color.Transparent)
    }
}

/** Размытая обложка под плеером: размытие системы есть только с Android 12, поэтому считаем сами на крошечной копии. */
@Composable fun Backdrop(url: String, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val request = remember(url) { ImageRequest.Builder(context).data(app.url(url)).size(Size(250, 250)).transformations(Blur).allowHardware(false).crossfade(600).build() }
    AsyncImage(request, null, modifier, contentScale = ContentScale.Crop)
}
/** Картинка для готового кадра: истории и «Итогов». */
suspend fun bitmap(context: android.content.Context, url: String?, blur: Boolean = false): Bitmap? {
    val r = ImageRequest.Builder(context).data(app.url(url ?: return null)).allowHardware(false).apply { if (blur) transformations(Blur) }.build()
    return (SingletonImageLoader.get(context).execute(r) as? SuccessResult)?.image?.toBitmap()
}
private object Blur : Transformation() {
    override val cacheKey = "blur"
    override suspend fun transform(input: Bitmap, size: Size): Bitmap {
        val n = 32
        val px = IntArray(n * n).also { input.scale(n, n).getPixels(it, 0, n, 0, 0, n, n) }
        repeat(3) { for (across in listOf(true, false)) {
            val from = px.copyOf()
            for (y in 0 until n) for (x in 0 until n) {
                var r = 0; var g = 0; var b = 0
                for (d in -3..3) { val k = ((if (across) x else y) + d).coerceIn(0, n - 1); val c = from[if (across) y * n + k else k * n + x]; r += c shr 16 and 255; g += c shr 8 and 255; b += c and 255 }
                px[y * n + x] = (255 shl 24) or (r / 7 shl 16) or (g / 7 shl 8) or b / 7
            }
        } }
        // Крупнее с билинейным сглаживанием: на весь экран растянется без ступенек
        return createBitmap(256, 256).also { out -> android.graphics.Canvas(out).drawBitmap(createBitmap(n, n).apply { setPixels(px, 0, n, 0, 0, n, n) }, null, android.graphics.Rect(0, 0, 256, 256), Paint(Paint.FILTER_BITMAP_FLAG)) }
    }
}
