package rest.daly.wave.app

import rest.daly.wave.api.*
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.query
import rest.daly.wave.core.t
import rest.daly.wave.ui.name

/** Плейлист, альбом, артист или трек, найденный по словам. */
data class Found(val kind: String, val id: String, val title: String, val subtitle: String = "", val image: String? = null)

/** Включить по просьбе извне: машина, голос, ссылка, «Продолжить». Пустая просьба — волна; track — с какого трека начать. */
suspend fun AppModel.perform(kind: String, id: String, query: String? = null, track: String? = null) {
    if (!whenReady()) return
    if (query != null) { find(query).firstOrNull()?.let { perform(it.kind, it.id) } ?: player.startWave(); return }
    val (tracks, name) = when (kind) {
        "album" -> core.get<AlbumDetail>("/api/albums/$id").let { it.tracks to it.album.title }
        "artist" -> core.get<ArtistDetail>("/api/artists/$id").let { it.topTracks to it.artist.name }
        "playlist" -> core.get<PlaylistDetail>("/api/playlists/$id").let { it.items.map { x -> x.track } to it.playlist.name }
        "track" -> if (id == player.track?.id) { player.play(); return } else core.get<Track>("/api/tracks/$id").let { listOf(it) to it.title }
        "liked" -> core.get<LikedTrackPage>("/api/library/tracks?limit=200").items.map { it.track } to t("pages.liked.title")
        else -> { player.startWave(); return }
    }
    player.play(tracks, when (kind) { "track" -> PlayFrom(ContextType.Search, title = name); "liked" -> PlayFrom(id = kind, title = name); else -> PlayFrom(ContextType.entries.first { it.raw == kind }, id, name) }, at = tracks.indexOfFirst { it.id == track }.takeIf { it >= 0 })
}

fun plain(s: String) = s.lowercase().replace('ё', 'е').split(Regex("""[^\p{L}\p{N}]+""")).filter { it.isNotEmpty() }.joinToString(" ")

/** Свои плейлисты, затем каталог; лучшее совпадение — первым. */
suspend fun AppModel.find(query: String): List<Found> {
    val q = plain(query).ifEmpty { return emptyList() }
    fun close(title: String) = plain(title).let { if (it == q) 3 else if (it.isEmpty()) 0 else if (it.startsWith(q) || q.startsWith(it)) 2 else if (q in it) 1 else 0 }
    if (!library.loaded) library.load()
    val r = core.get<SearchResults>("/api/search?q=${query.query}&limit=5")
    val all = library.playlists.items.mapNotNull { p -> close(p.name).takeIf { it > 0 }?.let { it + 1 to Found("playlist", p.id, p.name, image = (p.image ?: p.covers.firstOrNull())?.medium) } } +
        r.artists.map { close(it.name) to Found("artist", it.id, it.name, image = it.image?.medium) } + r.albums.map { close(it.title) to Found("album", it.id, it.title, it.artist.name, it.image?.medium) } +
        r.tracks.map { close(it.title) to Found("track", it.id, it.title, it.artistLine, it.album?.image?.medium) }
    return all.sortedByDescending { it.first }.map { it.second }
}
