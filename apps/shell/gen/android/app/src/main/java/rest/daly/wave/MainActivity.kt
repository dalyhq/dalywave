package rest.daly.wave

import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONArray
import kotlin.math.roundToInt

class MainActivity : TauriActivity() {
    private var webViewRef: WebView? = null
    @Volatile
    private var safeInsetsPx = intArrayOf(0, 0, 0, 0)

    inner class InsetsBridge {
        @JavascriptInterface
        fun get(): String = JSONArray(safeInsetsPx).toString()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)

        DalyWaveBridge.init(this)
        DalyWaveBridge.setActivity(this)
        applySystemBarsTheme(DalyWaveBridge.currentThemeChoice)

        ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { _, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val density = resources.displayMetrics.density.coerceAtLeast(1f)
            safeInsetsPx = intArrayOf(
                (bars.top / density).roundToInt(),
                (bars.right / density).roundToInt(),
                (bars.bottom / density).roundToInt(),
                (bars.left / density).roundToInt(),
            )
            pushInsetsToWebView()
            insets
        }

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val wv = webViewRef
                if (wv != null && wv.canGoBack()) {
                    wv.goBack()
                } else {
                    moveTaskToBack(true)
                }
            }
        })

        handlePushIntent(intent)
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        webViewRef = webView
        webView.addJavascriptInterface(InsetsBridge(), "DalyWaveInsets")
        ViewCompat.requestApplyInsets(window.decorView)
        pushInsetsToWebView()
    }

    override fun onStart() {
        super.onStart()
        DalyWaveBridge.setActivity(this)
        DalyWaveBridge.onBackground(false)
    }

    override fun onResume() {
        super.onResume()
        DalyWaveBridge.setActivity(this)
        applySystemBarsTheme(DalyWaveBridge.currentThemeChoice)
        ViewCompat.requestApplyInsets(window.decorView)
        pushInsetsToWebView()
    }

    override fun onStop() {
        super.onStop()
        DalyWaveBridge.onBackground(true)
    }

    override fun onDestroy() {
        DalyWaveBridge.clearActivity(this)
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handlePushIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applySystemBarsTheme(DalyWaveBridge.currentThemeChoice)
        ViewCompat.requestApplyInsets(window.decorView)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        DalyWaveBridge.onPermissionsResult(requestCode, grantResults)
    }

    fun applySystemBarsTheme(choice: Int) {
        val isDark = when (choice) {
            1 -> true
            2 -> false
            else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        }
        val bg = if (isDark) 0xFF08090C.toInt() else 0xFFFFFFFF.toInt()
        window.decorView.setBackgroundColor(bg)
        webViewRef?.setBackgroundColor(bg)
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.isAppearanceLightStatusBars = !isDark
        controller.isAppearanceLightNavigationBars = !isDark
    }

    private fun pushInsetsToWebView() {
        val wv = webViewRef ?: return
        val ins = safeInsetsPx
        val js = "(function(){var s=document.documentElement.style;" +
            "s.setProperty('--safe-top','${ins[0]}px');" +
            "s.setProperty('--safe-right','${ins[1]}px');" +
            "s.setProperty('--safe-bottom','${ins[2]}px');" +
            "s.setProperty('--safe-left','${ins[3]}px');})()"
        wv.post { wv.evaluateJavascript(js, null) }
    }

    private fun handlePushIntent(intent: Intent?) {
        val link = intent?.getStringExtra(PlaybackService.EXTRA_PUSH_LINK)
            ?: intent?.getStringExtra("link")
        if (!link.isNullOrBlank() && link.startsWith("dalywave://")) {
            intent?.removeExtra(PlaybackService.EXTRA_PUSH_LINK)
            intent?.removeExtra("link")
            DalyWaveBridge.nativePushOpen(link)
        }
    }
}
