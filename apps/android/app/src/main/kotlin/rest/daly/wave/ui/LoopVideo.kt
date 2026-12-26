package rest.daly.wave.ui

import android.view.TextureView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.exoplayer.ExoPlayer
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.max

/** Видео — обычно без звука: живая обложка по кругу или клип под музыку (`position` — где он должен быть). Звук играет ядро. */
@Composable fun LoopVideo(url: String, playing: Boolean, modifier: Modifier = Modifier, sound: Boolean = false, position: (() -> Long?)? = null) {
    val context = LocalContext.current
    var shown by remember(url) { mutableStateOf(false) }
    val player = remember(url) {
        ExoPlayer.Builder(context).build().apply {
            volume = if (sound) 1f else 0f
            repeatMode = if (position == null) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
            trackSelectionParameters = trackSelectionParameters.buildUpon().setTrackTypeDisabled(androidx.media3.common.C.TRACK_TYPE_AUDIO, !sound).build()
            setMediaItem(MediaItem.fromUri(url)); prepare()
        }
    }
    DisposableEffect(player) { onDispose { player.release() } }
    LaunchedEffect(player, playing) { player.playWhenReady = playing }
    // Разошлись с музыкой заметно — догнать
    if (position != null) LaunchedEffect(player) {
        while (true) {
            val want = position()
            if (want != null && player.playbackState == Player.STATE_READY && abs(player.currentPosition - want) > 350) player.seekTo(want + 50)
            shown = shown && want != null
            delay(500)
        }
    }
    AndroidView({ TextureView(it) }, modifier.clipToBounds().alpha(if (shown) 1f else 0f), onRelease = { player.clearVideoTextureView(it) }) { view ->
        player.setVideoTextureView(view)
        player.addListener(object : Player.Listener {
            override fun onRenderedFirstFrame() { shown = true }
            // Кадр заполняет место целиком, лишнее по краям обрезано
            override fun onVideoSizeChanged(v: VideoSize) {
                val w = view.width.toFloat(); val h = view.height.toFloat()
                if (v.width == 0 || w == 0f || h == 0f) return
                val vw = v.width * v.pixelWidthHeightRatio
                val k = max(w / vw, h / v.height)
                view.setTransform(android.graphics.Matrix().apply { setScale(vw * k / w, v.height * k / h, w / 2, h / 2) })
            }
        })
    }
}
