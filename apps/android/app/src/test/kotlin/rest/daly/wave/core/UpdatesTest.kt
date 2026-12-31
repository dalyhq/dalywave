package rest.daly.wave.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdatesTest {
    @Test fun `свой сервер первый, сервер проекта запасной`() {
        assertEquals(listOf("https://music.example", Updates.PROJECT), Updates.servers("https://music.example/"))
        assertEquals(listOf(Updates.PROJECT), Updates.servers("${Updates.PROJECT}/"))
        assertEquals(listOf(Updates.PROJECT), Updates.servers(""))
    }
    @Test fun `новее по числам, а не по буквам`() {
        fun newer(v: String) = Updates.newer(NewApp(v, "https://example.org/x.apk"), Updates.code("0.9.3")!!)
        assertTrue(newer("0.10.0") && newer("1.0.0") && newer("0.9.4"))
        assertFalse(newer("0.9.3") || newer("0.9.2") || newer("0.10") || newer("../1.0.0") || newer("1.0.0-rc.1"))
    }
    @Test fun `спрашивает раз в шесть часов`() {
        val now = 100 * 3_600_000L
        assertTrue(Updates.due(0, now) && Updates.due(now - 6 * 3_600_000, now) && Updates.due(now + 1, now))
        assertFalse(Updates.due(now - 3_600_000, now))
    }
    @Test fun `чужой или старый файл не ставится`() {
        val mine = AppBuild("rest.daly.wave", 3_000, setOf("a"))
        assertEquals(null, Updates.fault(AppBuild("rest.daly.wave", 3_001, setOf("a", "b")), mine))
        assertEquals(Updates.Fault.NotApp, Updates.fault(null, mine))
        assertEquals(Updates.Fault.OtherApp, Updates.fault(AppBuild("org.example", 3_001, setOf("a")), mine))
        assertEquals(Updates.Fault.NotNewer, Updates.fault(AppBuild("rest.daly.wave", 3_000, setOf("a")), mine))
        assertEquals(Updates.Fault.OtherKey, Updates.fault(AppBuild("rest.daly.wave", 3_001, setOf("b")), mine))
    }
}
