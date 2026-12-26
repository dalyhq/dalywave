package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*

/** Плейлист по описанию: сказать словами, послушать, поправить, сохранить. */
@Composable fun DescribeScreen(start: String) {
    val key = "pages.describe."
    var text by remember { mutableStateOf(start) }
    var preview by remember { mutableStateOf<DescribePreview?>(null) }
    val tracks = remember { mutableStateListOf<Track>() }
    // Всё, что уже показали: «пересобрать» предложит другое
    val seen = remember { mutableSetOf<String>() }
    var title by remember { mutableStateOf("") }
    var weekly by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    val keys = LocalFocusManager.current
    fun why(e: Exception) = if ((e as? CoreError)?.status == 429) "tooOften" else "failed"
    fun build(again: Boolean = false) {
        val v = text.trim()
        if (v.isEmpty() || busy) return
        keys.clearFocus()
        if (!again) { seen.clear(); preview = null }
        busy = true; problem = null
        app.core.scope.launchOr({ e -> busy = false; if (preview == null) problem = why(e) else app.show(key + why(e), error = true) }) {
            val p = app.core.api<DescribePreview>("POST", "/api/describe", obj("text" to v, "exclude" to seen.take(500)))
            if (p.items.isEmpty()) { if (preview == null) problem = "empty" else app.show(key + "noMore") }
            else { if (!again) title = p.title; preview = p; tracks.clear(); tracks += p.items.map { it.track }; seen += tracks.map { it.id } }
            busy = false
        }
    }
    fun more(p: DescribePreview) {
        busy = true
        app.core.scope.launchOr({ busy = false; app.show(key + why(it), error = true) }) {
            val l = app.core.api<WaveItems>("POST", "/api/describe/more", obj("brief" to p.brief.json(), "exclude" to seen.take(500), "afterTrackId" to tracks.lastOrNull()?.id, "count" to 10)).items.map { it.track }
            if (l.isEmpty()) app.show(key + "noMore")
            tracks += l; seen += l.map { it.id }; busy = false
        }
    }
    fun save(p: DescribePreview) {
        saving = true
        val name = title.trim().ifEmpty { p.title }
        app.core.scope.launchOr({ saving = false; app.show(key + "saveFailed", error = true) }) {
            val s = app.core.api<PlaylistSummary>("POST", "/api/describe/save", obj("brief" to p.brief.json(), "title" to name, "description" to p.description, "trackIds" to tracks.map { it.id }, "weekly" to weekly))
            app.library.load(); app.show(key + "saved", "title" to name)
            app.router.back(); app.router.go(Route.Playlist(s.id))
        }
    }
    LaunchedEffect(Unit) { if (start.isNotEmpty()) build() else if (preview == null) runCatching { focus.requestFocus() } }
    Page(t(key + "title")) {
        item {
            val hint = t(key + "placeholder")
            Row(Modifier.padding(horizontal = pad).padding(top = 8.dp).fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(Ink.fill2).padding(start = 20.dp, end = 7.dp), Arrangement.spacedBy(10.dp), Alignment.Bottom) {
                BasicTextField(text, { if ('\n' in it) { text = it.replace("\n", ""); build() } else text = it }, Modifier.weight(1f).focusRequester(focus).padding(vertical = 15.dp).semantics { contentDescription = hint }, textStyle = TextStyle(Ink.text1, 17.sp, fontFamily = Onest), cursorBrush = SolidColor(accent()), maxLines = 4,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go), keyboardActions = KeyboardActions { build() }) { inner -> Box { if (text.isEmpty()) Label(hint, 17, color = Ink.text3, modifier = Modifier.silent()); inner() } }
                Box(Modifier.padding(vertical = 7.dp).clip(CircleShape).background(Ink.text1)) { IconButton(Ph.ArrowUp, t(key + "build"), 19.dp, 38.dp, Ink.onLight, enabled = !busy && text.isNotBlank()) { build() } }
            }
        }
        val p = preview
        if (busy && p == null) item { Column(Modifier.fillMaxWidth().padding(48.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) { Spinner(); Note(t(key + "building")) } }
        else if (problem != null) item { EmptyState(Ph.MagnifyingGlass, t(key + problem), if (problem == "empty") t(key + "emptyText") else null) }
        else if (p == null) {
            item { Label(t(key + "try"), 15, SemiBold, Ink.text3, Modifier.padding(horizontal = pad).padding(top = 28.dp, bottom = 4.dp)) }
            for (i in 1..3) item { val x = t(key + "example$i"); Label(x, 17, modifier = Modifier.fillMaxWidth().tap { text = x; build() }.heightIn(48.dp).padding(horizontal = pad, vertical = 12.dp), lines = 2) }
        } else {
            item {
                val name = t(key + "name")
                Column(Modifier.padding(horizontal = pad).padding(top = 26.dp), Arrangement.spacedBy(6.dp)) {
                    BasicTextField(title, { title = it }, Modifier.fillMaxWidth().semantics { contentDescription = name }, textStyle = TextStyle(Ink.text1, 28.sp, Bold, fontFamily = Onest), cursorBrush = SolidColor(accent()), keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done))
                    Note("${Format.count(tracks.size, "track")} · ${Format.length(tracks.sumOf { it.durationMs })}")
                    Row(Modifier.padding(vertical = 10.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                        SolidButton(t(key + "listen"), icon = Ph.PlayFill, wide = false) { app.player.play(tracks.toList(), PlayFrom(ContextType.Search, title = title)) }
                        SoftButton(t(key + "save"), enabled = !saving, height = 52.dp) { save(p) }
                        if (busy) Spinner(Modifier.padding(12.dp)) else IconButton(Ph.ArrowsClockwise, t(key + "rebuild")) { build(true) }
                    }
                }
                Toggle(t(key + "weekly"), weekly, t(key + "weeklyHint")) { weekly = it }
            }
            itemsIndexed(tracks, { _, x -> x.id }) { i, x ->
                TrackRow(x, menu = Sheet.Menu(x, remove = { tracks.remove(x); app.show(key + "removed", "title" to x.title) { tracks.add(i.coerceAtMost(tracks.size), x) } })) {app.player.play(tracks.toList(), PlayFrom(ContextType.Search, title = title), i) }
            }
            item { Box(Modifier.fillMaxWidth().padding(top = 18.dp), Alignment.Center) { SoftButton(t(key + "more"), enabled = !busy) { more(p) } } }
        }
    }
}
