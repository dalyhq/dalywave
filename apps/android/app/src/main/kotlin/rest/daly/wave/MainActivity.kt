package rest.daly.wave

import android.app.SearchManager
import android.content.Intent
import android.os.Bundle
import android.provider.MediaStore
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.browser.customtabs.CustomTabColorSchemeParams
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.net.toUri
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.element
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.app.perform
import rest.daly.wave.core.Words
import rest.daly.wave.system.Debug
import rest.daly.wave.system.Push
import rest.daly.wave.ui.Root

class MainActivity : ComponentActivity() {
    private val permission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { Push.answered(it) }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        enableEdgeToEdge()
        if (state == null) handle(intent)
        setContent { Root() }
    }
    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); setIntent(intent); handle(intent) }
    override fun onConfigurationChanged(c: android.content.res.Configuration) { super.onConfigurationChanged(c); Words.refresh() }

    /** Ядро могло ещё не подняться: ссылка подождёт его. */
    private fun ready(f: () -> Unit) = lifecycleScope.launch { while (!booted) delay(30); f() }
    override fun onStart() { super.onStart(); Words.refresh(); ready { app.browse = ::browse; app.core.signal("visible", element(true)); Push.ask = { permission.launch(it) }; Push.refresh(); app.updates.confirm = { i -> runCatching { startActivity(i) } }; app.updates.shown(true) } }
    override fun onResume() { super.onResume(); if (booted) app.returned() }
    override fun onStop() { super.onStop(); if (booted) { app.core.signal("visible", element(false)); app.updates.shown(false) } }
    override fun onUserInteraction() { if (booted) app.core.signal("touched") }

    private fun handle(i: Intent) {
        ready {
            if (Debug.run(i)) return@ready
            when {
                i.action == Intent.ACTION_SEND -> app.share(i.getStringExtra(Intent.EXTRA_TEXT).orEmpty())
                // «Включи …» голосом
                i.action == MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH -> app.core.scope.launch { runCatching { app.perform("wave", "", i.getStringExtra(SearchManager.QUERY)?.ifBlank { null }) } }
                i.data != null -> app.open(i.data!!)
                i.getBooleanExtra("player", false) -> app.router.player = app.player.track != null
                i.getStringExtra("link") != null -> Push.open(i.getStringExtra("link")!!)
            }
        }
    }
    private fun browse(url: String) {
        val night = CustomTabColorSchemeParams.Builder().setToolbarColor(0xFF08090C.toInt()).build()
        val tab = CustomTabsIntent.Builder().setDefaultColorSchemeParams(night).setColorScheme(CustomTabsIntent.COLOR_SCHEME_DARK).setShowTitle(true).build()
        runCatching { tab.launchUrl(this, url.toUri()) }.onFailure { runCatching { startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) }.onFailure { app.show("common.loadFailed", error = true); app.returned() } }
    }
}
