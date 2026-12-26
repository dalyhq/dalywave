package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import kotlinx.serialization.Serializable
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.query
import rest.daly.wave.core.t

/** Фото артистов для плиток жанров: берутся из каталога и помнятся неделю. */
@Serializable data class GenreArt(val at: Long = 0, val items: Map<String, ImageSet> = emptyMap())

private class Genre(val id: String, val query: String, val seed: String, val color: Long)
private val moods = listOf(WaveMood.Energetic to 0xFF9A3A12, WaveMood.Happy to 0xFF8A2468, WaveMood.Calm to 0xFF14557A, WaveMood.Sad to 0xFF363080)
private val genres = listOf(
    Genre("ruRap", "русский рэп", "Mzlff", 0xFF331BA3), Genre("hyperpop", "hyperpop", "5opka", 0xFF72179A), Genre("phonk", "phonk", "Kordhell", 0xFF7E1430),
    Genre("alt", "альтернатива", "Lowborn", 0xFF1F474A), Genre("popPunk", "pop punk", "кис-кис", 0xFFA32C52), Genre("electronic", "electronic", "Moderat", 0xFF1B4087),
    Genre("indie", "indie", "Хадн Дадн", 0xFF7C421A), Genre("rock", "рок", "Кино", 0xFF3D404B),
)

/** «Настроения и жанры»: настроение включает волну, жанр ищет по каталогу. Плитки — ровной заливкой: цвет несут шар настроения и фото артиста. */
@Composable fun Browse(search: (String) -> Unit) {
    LaunchedEffect(Unit) {
        val fresh = System.currentTimeMillis() - Prefs.genreArt.at < 7 * 24 * 3600_000L
        val at = if (fresh) Prefs.genreArt.at else System.currentTimeMillis()
        // Каждое найденное фото сохраняется сразу: ушли с экрана — остальные догрузятся в другой раз
        genres.filter { !fresh || it.id !in Prefs.genreArt.items }.forEach { g ->
            val found = try { app.core.get<SearchResults>("/api/search?q=${g.seed.query}&scope=catalog&limit=3").artists } catch (_: CoreError) { return@forEach }
            val image = (found.find { it.name.equals(g.seed, true) } ?: found.firstOrNull())?.image ?: return@forEach
            Prefs.genreArt = GenreArt(at, Prefs.genreArt.items + (g.id to image))
        }
    }
    val wide = LocalWide.current
    val gap = if (wide) 16.dp else 10.dp
    val wave = app.player.now.wave
    Column(Modifier.padding(top = 20.dp)) {
        Section(t("components.search.Browse.title"))
        BoxWithConstraints(Modifier.padding(horizontal = pad).padding(top = 6.dp)) {
            val n = if (wide) ((maxWidth + gap) / (190.dp + gap)).toInt().coerceAtLeast(2) else 2
            val tiles = moods.map { (mood, color) ->
                @Composable { m: Modifier ->
                    Tile(t("wave.mood.${mood.raw}"), color, m, wave.active && wave.settings.mood == mood, { app.player.startWave(WaveSettings(mood = mood)) }) { Box(Modifier.offset(14.dp, 18.dp)) { MoodDot(mood, if (wide) 76.dp else 64.dp) } }
                }
            } + genres.map { g ->
                @Composable { m: Modifier ->
                    Tile(t("components.search.Browse.genre.${g.id}"), g.color, m, false, { search(g.query) }) { Prefs.genreArt.items[g.id]?.let { Box(Modifier.offset(12.dp, 6.dp).rotate(24f)) { Cover(it, size = if (wide) 72.dp else 64.dp, radius = 6.dp) } } }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(gap)) {
                tiles.chunked(n).forEach { line -> Row(horizontalArrangement = Arrangement.spacedBy(gap)) { line.forEach { it(Modifier.weight(1f)) }; repeat(n - line.size) { Spacer(Modifier.weight(1f)) } } }
            }
        }
    }
}
@Composable private fun Tile(name: String, color: Long, modifier: Modifier, on: Boolean, onClick: () -> Unit, corner: @Composable () -> Unit) =
    Box(modifier.height(if (LocalWide.current) 112.dp else 96.dp).tap(shape = RoundedCornerShape(14.dp), onClick = onClick).background(Color(color)).semantics { selected = on }) {
        Box(Modifier.align(Alignment.BottomEnd)) { corner() }
        // При крупном шрифте длинному слову нужна вся ширина, иначе оно рвётся посередине
        Label(name, 16, Bold, Color.White, Modifier.padding(12.dp).padding(end = if (LocalDensity.current.fontScale > 1.15f) 0.dp else 44.dp), lines = 2)
        if (on) Box(Modifier.align(Alignment.BottomStart).padding(12.dp)) { Glyph(Ph.Waveform, 18.dp, Color.White) }
    }
