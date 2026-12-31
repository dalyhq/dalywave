package rest.daly.wave.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import rest.daly.wave.app.Route
import rest.daly.wave.app.SettingsPage
import rest.daly.wave.app.Tab

class ProblemsTest {
    @Test fun `в шагах нет слов поиска, а повтор не копится`() {
        Steps.screen("home")
        repeat(3) { Steps.api("GET", "/api/search?q=вымысел", 500) }
        assertEquals(listOf("home", "GET /api/search 500"), Steps.all.takeLast(2).map { it.what })
        assertEquals("home", Steps.place)
        repeat(50) { Steps.screen("s$it") }
        assertEquals(30, Steps.all.size)
    }
    @Test fun `от экрана остаётся только вид`() = assertEquals(
        listOf("search", "album", "join-playlist", "describe", "liked", "settings", "settings-sign-in"),
        listOf(Route.Root(Tab.search), Route.Album("42"), Route.JoinPlaylist("код"), Route.Describe("слова человека"), Route.Liked, Route.Settings(), Route.Settings(SettingsPage.signIn)).map { it.kind },
    )
    @Test fun `у сбоя место — его причина`() {
        val c = Crash.of(RuntimeException("обёртка", IllegalStateException("причина")), "1.0.0", "Android 16")
        assertEquals("java.lang.IllegalStateException", c.kind)
        assertEquals("причина", c.message)
        assertTrue(c.frames.first().module.contains("ProblemsTest"))
    }
}
