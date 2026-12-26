package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.app.ServerCheck
import rest.daly.wave.app.app
import rest.daly.wave.app.host
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.Words
import rest.daly.wave.core.t

/** Экран до входа: живая волна и одно действие. */
@Composable private fun EntryStage(content: @Composable ColumnScope.() -> Unit) = Box(Modifier.fillMaxSize().background(Ink.ink1)) {
    WaveView(if (LocalWide.current) WaveLayout.Stage else WaveLayout.HeroPhone, Modifier.fillMaxSize())
    val ink = Ink.ink1
    Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.3f to ink.copy(alpha = 0f), 0.62f to ink.copy(alpha = 0.75f), 0.9f to ink)))
    Column(Modifier.align(Alignment.BottomCenter).safeDrawingPadding().verticalScroll(rememberScrollState()).widthIn(max = 468.dp).fillMaxWidth().padding(horizontal = 24.dp, vertical = 16.dp), Arrangement.spacedBy(10.dp), content = content)
}
@Composable private fun EntryTitle(title: String, text: String) = Column(Modifier.padding(bottom = 10.dp), Arrangement.spacedBy(8.dp)) { Label(title, 38, Bold, lines = 4, modifier = Modifier.header(), height = androidx.compose.ui.unit.TextUnit(1.1f, androidx.compose.ui.unit.TextUnitType.Em)); Label(text, 16, color = Ink.text2, lines = 8) }
private fun errorText(code: String?, section: String) = t("$section.$code".takeIf { Words.has(it) } ?: "$section.unknown")

/** Адрес сервера: проверить, показать, чей он, и только потом подключиться. */
@Composable fun ServerScreen() {
    var address by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<ServerCheck?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    fun run(work: suspend () -> Unit) {
        busy = true; failure = null
        app.core.scope.launch { try { work() } catch (e: CoreError) { failure = errorText(e.code, "pages.server.errors") }; busy = false }
    }
    fun check(url: String) { focus.clearFocus(); if (url.isNotBlank()) run { found = app.check(url) } }
    LaunchedEffect(app.offeredServer) { app.offeredServer?.let { address = it; app.offeredServer = null } }
    EntryStage {
        val it = found
        if (it != null) {
            EntryTitle(it.name ?: "DalyWave", t("pages.server.foundVersion", "host" to host(it.url), "version" to (it.version ?: "—")))
            SolidButton(t("pages.server.connect"), busy = busy) { run { app.choose(it) } }
            TextButton(t("pages.server.other"), Modifier.fillMaxWidth()) { found = null }
            return@EntryStage
        }
        EntryTitle(t(if (app.changingServer) "pages.server.change" else "pages.server.title"), t(if (app.session != null) "pages.server.changeText" else "pages.server.lead"))
        Field(address, t("pages.server.placeholder"), keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go), onDone = { check(address) }) { address = it }
        failure?.let { Label(it, 14, color = Ink.danger, lines = 4) }
        SolidButton(t("pages.server.continue"), busy = busy, enabled = address.isNotBlank()) { check(address) }
        val recent = app.server.recent.take(3)
        if (recent.isNotEmpty()) Label(t("pages.server.recent"), 13, Medium, Ink.text3, Modifier.padding(top = 8.dp))
        val scope = rememberCoroutineScope()
        recent.forEach { r ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f).tap { address = r.url; check(r.url) }.heightIn(48.dp), Alignment.CenterStart) { Label(r.name ?: host(r.url), 16) }
                IconButton(Ph.X, t("pages.server.forget", "name" to (r.name ?: r.url)), 16.dp, tint = Ink.text3) { scope.launch { app.forget(r.url) } }
            }
        }
        if (app.server.demo.isNotEmpty()) TextButton(t("pages.server.demo"), Modifier.fillMaxWidth()) { check(app.server.demo) }
        if (app.changingServer) TextButton(t("pages.server.cancel"), Modifier.fillMaxWidth(), Ink.text3) { app.keepServer() }
    }
}

@Composable fun LoginScreen() {
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val demo = app.server.url == app.server.demo
    fun signIn(demo: Boolean) { busy = true; failure = null; app.core.scope.launch { try { app.signIn(demo) } catch (e: CoreError) { failure = e.code }; busy = false } }
    EntryStage {
        val f = failure
        if (f != null) EntryTitle(t(when (f) { "cancelled" -> "pages.login.cancelled.title"; "disabled" -> "pages.login.disabled.title"; "not_registered" -> "pages.login.notRegistered.title"; else -> "pages.login.failed" }), errorText(f, "pages.login.errors"))
        else EntryTitle("DalyWave", t(if (busy) "pages.login.app.waitAny" else if (demo) "pages.login.demo.note" else "pages.login.lead"))
        SolidButton(t(if (demo) "pages.login.demo.button" else if (f == null) "pages.login.signIn" else "pages.login.retry"), busy = busy) { signIn(demo) }
        // На демо можно войти и своим логином: им пользуются проверяющие магазина
        if (demo) TextButton(t("pages.login.signIn"), Modifier.fillMaxWidth(), enabled = !busy) { signIn(false) }
        TextButton(t("pages.login.changeServer", "host" to host(app.server.url)), Modifier.fillMaxWidth(), Ink.text3) { app.leaveServer() }
    }
}

/** Аккаунт есть, доступа ещё нет: экран сам заметит, когда его откроют. */
@Composable fun WaitingScreen() {
    var still by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    LifecycleResumeEffect(Unit) { val job = scope.launch { while (true) { delay(30_000); app.recheck() } }; onPauseOrDispose { job.cancel() } }
    EntryStage {
        EntryTitle(app.user?.let { t("pages.waiting.heading", "name" to it.name) } ?: t("pages.waiting.headingAnon"), t(if (still) "pages.waiting.still" else "pages.waiting.text"))
        SolidButton(t("pages.waiting.check")) { scope.launch { still = false; app.recheck(); still = true } }
        TextButton(t("pages.waiting.logout"), Modifier.fillMaxWidth()) { scope.launch { app.signOut() } }
    }
}
