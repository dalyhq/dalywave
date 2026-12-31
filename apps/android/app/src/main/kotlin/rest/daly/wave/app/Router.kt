package rest.daly.wave.app

import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.navigation3.runtime.NavKey
import rest.daly.wave.api.PersonRef
import rest.daly.wave.api.PlaylistSummary
import rest.daly.wave.api.Track
import rest.daly.wave.core.Steps

enum class Tab { home, library, friends, search }
enum class SettingsPage { signIn, privacy, playback, equalizer, quality, downloads, wave, appearance, notifications, library, broadcast, about }

sealed interface Route : NavKey {
    /** Вид экрана без номеров и названий: для сообщения о проблеме. Имена классов в выпуске сжаты, а слова в toString — нет. */
    val kind: String get() = when (this) {
        is Root -> tab.name
        is Settings -> "settings" + page?.let { "-" + Steps.word(it.name) }.orEmpty()
        else -> Steps.word(toString().substringBefore('('))
    }

    data class Root(val tab: Tab) : Route
    data class Album(val id: String) : Route
    data class Artist(val id: String) : Route
    data class Playlist(val id: String) : Route
    data class Friend(val id: String) : Route
    data class Folder(val id: String) : Route
    data class Chart(val id: String) : Route
    data class Describe(val text: String = "") : Route
    data class Rewind(val year: Int? = null) : Route
    data class JoinPlaylist(val code: String) : Route
    data class AddFriend(val code: String) : Route
    data class Settings(val page: SettingsPage? = null) : Route
    data class Tv(val code: String = "") : Route
    data object Liked : Route
    data object Recent : Route
    data object Soon : Route
    data object History : Route
    data object Taste : Route
    data object Notifications : Route
    data object Reserve : Route
    data object Imports : Route
    data object Discover : Route
    data object Party : Route
    data class Jam(val code: String) : Route

    companion object {
        fun of(path: String): Route? {
            val uri = Uri.parse(path)
            val p = uri.pathSegments
            val id = p.getOrNull(1)
            return when (p.firstOrNull()) {
                "album" -> id?.let(::Album)
                "artist" -> id?.let(::Artist)
                "playlist" -> if (id == "join" && p.size > 2) JoinPlaylist(p[2]) else id?.let(::Playlist)
                "friends" -> if (id == "add" && p.size > 2) AddFriend(p[2]) else id?.let(::Friend)
                "chart", "charts" -> id?.let(::Chart)
                "liked" -> Liked
                "history" -> History
                "taste" -> Taste
                "settings" -> Settings()
                "notifications" -> Notifications
                "import" -> Imports
                "describe" -> Describe()
                "discover" -> Discover
                "party" -> Party
                "jam" -> id?.let(::Jam)
                "tv" -> Tv(uri.getQueryParameter("code").orEmpty())
                "rewind" -> Rewind(uri.getQueryParameter("year")?.toIntOrNull())
                else -> null
            }
        }
    }
}

/** Что показывает полный плеер. */
enum class PlayerPane { cover, lyrics, queue, about }

/** Окна поверх экранов. */
sealed interface Sheet {
    data class AddToPlaylist(val tracks: List<Track>) : Sheet
    data class Credits(val track: Track) : Sheet
    data class Why(val track: Track) : Sheet
    data class Report(val track: Track) : Sheet
    data object Problem : Sheet
    data class Story(val track: Track) : Sheet
    data class Menu(val track: Track, val inPlayer: Boolean = false, val listen: Boolean = false, val remove: (() -> Unit)? = null, val extra: @androidx.compose.runtime.Composable () -> Unit = {}) : Sheet
    /** Меню чего угодно ещё: альбома, плейлиста, сортировки. */
    class Items(val title: String? = null, val content: @androidx.compose.runtime.Composable () -> Unit) : Sheet
    data class People(val playlist: PlaylistSummary) : Sheet
    data class BuildSet(val playlist: PlaylistSummary) : Sheet
    data class Embed(val kind: String, val id: String, val title: String) : Sheet
    data class Link(val url: String) : Sheet
    data object Devices : Sheet
    data object Wave : Sheet
    data object Sleep : Sheet
    data object NewPlaylist : Sheet
    data object NewFolder : Sheet
    data object Invite : Sheet
    data object Jam : Sheet
}

/** Вопрос перед тем, что нельзя сделать случайно, или поле для имени. */
class Ask(val title: String, val text: String? = null, val yes: String, val danger: Boolean = false, val field: String? = null, val hint: String? = null, val act: (String) -> Unit)

class Router {
    var tab by mutableStateOf(Tab.home)
    private val stacks = Tab.entries.associateWith { mutableStateListOf<Route>(Route.Root(it)) }
    var player by mutableStateOf(false)
    var pane by mutableStateOf(PlayerPane.cover)
    var sheet by mutableStateOf<Sheet?>(null)
    var ask by mutableStateOf<Ask?>(null)
    var query by mutableStateOf("")
    /** Меняется — поставить курсор в поле поиска. */
    var focusSearch by mutableIntStateOf(0)

    fun stack(t: Tab = tab): SnapshotStateList<Route> = stacks.getValue(t)
    val top get() = stack().last()

    /** Открыть экран: плеер и окна сворачиваются, как на сайте. */
    fun go(route: Route) {
        sheet = null; player = false
        if (top != route) stack() += route
    }
    fun back() { stack().let { if (it.size > 1) it.removeAt(it.size - 1) } }
    /** Нажали на открытую вкладку — к её началу. */
    fun select(t: Tab) {
        if (t == tab) { stack(t).let { it.removeRange(1, it.size) }; if (t == Tab.search) focusSearch++ } else tab = t
    }
    fun open(path: String): Boolean {
        // У трека нет своего экрана: его показывает то же окно, что и ссылку из другого сервиса
        if (path.startsWith("/admin")) { app.site(path); return true }
        if (path.startsWith("/track/")) { sheet = Sheet.Link(path); return true }
        val root = when (path.substringBefore('?').trimEnd('/')) { "", "/home" -> Tab.home; "/search" -> Tab.search; "/library" -> Tab.library; "/friends" -> Tab.friends; else -> null }
        if (root == null) return Route.of(path)?.let(::go) != null
        sheet = null; player = false; tab = root
        stack(root).let { it.removeRange(1, it.size) }
        return true
    }
    fun reset() {
        tab = Tab.home; player = false; sheet = null; ask = null; query = ""
        stacks.values.forEach { it.removeRange(1, it.size) }
    }
}
