package rest.daly.wave.ui

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import java.io.File
import java.util.UUID

private const val K = "pages.import."
private const val S = "components.import.Status."
private const val R = "components.import.Review."
private const val UPLOAD = "import"
private const val YANDEX = "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d"
private data class FileRow(val id: String, val name: String, val state: String, val failed: Boolean = false)

/** Перенос музыки: откуда → ход → что не нашлось. */
@Composable fun ImportScreen() {
    val context = LocalContext.current
    var mode by remember { mutableStateOf("spotify") }
    var past by remember { mutableStateOf(emptyList<ImportSummary>()) }
    var current by remember { mutableStateOf<ImportSummary?>(null) }
    var busy by remember { mutableStateOf(false) }
    var sending by remember { mutableStateOf<Job?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    var link by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    var needLogin by remember { mutableStateOf(false) }
    var list by remember { mutableStateOf("") }
    var listTitle by remember { mutableStateOf("") }
    var toLikes by remember { mutableStateOf(false) }
    val files = remember { mutableStateListOf<FileRow>() }
    val scope = app.core.scope

    suspend fun loadPast() { runCatching { app.core.get<ImportList>("/api/imports") }.onSuccess { past = it.items } }
    LaunchedEffect(Unit) { loadPast(); if (current == null) current = past.firstOrNull { it.status == ImportStatus.Running } }
    LaunchedEffect(current?.id) {
        while (current?.status == ImportStatus.Running) {
            delay(1500)
            val c = current ?: break
            val fresh = runCatching { app.core.get<ImportSummary>("/api/imports/${c.id}") }.getOrNull() ?: continue
            if (current?.id == c.id) { current = fresh; if (fresh.status != ImportStatus.Running) { loadPast(); app.library.load() } }
        }
    }
    fun start(path: String, body: JsonObject) {
        busy = true; problem = null
        scope.launchOr({ e ->
            busy = false
            problem = when ((e as CoreError).code) {
                "yandex_login_required" -> { needLogin = true; "yandex.needLogin" }
                "yandex_token", "yandex_token_rejected" -> "yandex.badKey"
                "yandex_link" -> "yandex.badLink"
                "yandex_not_found" -> "yandex.notFound"
                "yandex_region" -> "yandex.region"
                "youtube_link" -> "youtube.badLink"
                "youtube_not_found" -> "youtube.notFound"
                else -> { app.show(K + "uploadFailed", error = true); null }
            }
        }) { current = app.core.api("POST", path, body); link = ""; token = ""; needLogin = false; list = ""; listTitle = ""; busy = false }
    }
    fun remove(c: ImportSummary, done: String) = launch(K + "uploadFailed") {
        app.core.run("DELETE", "/api/imports/${c.id}")
        current = if (done == "stopped") runCatching { app.core.get<ImportSummary>("/api/imports/${c.id}") }.getOrNull() else null
        app.show(K + done); loadPast()
    }
    fun name(uri: Uri) = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: uri.lastPathSegment.orEmpty().substringAfterLast('/')
    // Ядро читает файл с диска, а «Файлы» дают только поток: отправляем свою копию
    suspend fun <T> own(uri: Uri, limit: Long, act: suspend (File) -> T): T? = withContext(Dispatchers.IO) {
        val file = File(context.cacheDir, UUID.randomUUID().toString())
        try { runCatching { context.contentResolver.openInputStream(uri)!!.use { i -> file.outputStream().use { i.copyTo(it) } } }.onFailure { throw CoreError(message = it.message.orEmpty()) }; if (file.length() > limit) null else act(file) } finally { file.delete() }
    }
    suspend fun send(uris: List<Uri>) {
        val c = current?.takeIf { it.status == ImportStatus.Running && it.kind == ImportKind.Files } ?: app.core.api<ImportSummary>("POST", "/api/imports/files", obj())
        current = c
        val batch = uris.map { it to FileRow(UUID.randomUUID().toString(), name(it), t(K + "files.waiting")) }
        files += batch.map { it.second }
        for ((uri, row) in batch) {
            val done = try {
                val x = own(uri, Long.MAX_VALUE) { f -> app.upload<ImportItem>("PUT", "/api/imports/${c.id}/files?name=${row.name.query}", f.path, context.contentResolver.getType(uri) ?: "application/octet-stream", row.id) }!!
                row.copy(state = x.track?.let { "${it.artistLine} — ${it.title}" } ?: t(K + when (x.status) { ImportItemStatus.Pending -> "files.processing"; ImportItemStatus.Skipped -> "files.skipped"; else -> "files.unmatched" }))
            } catch (_: CoreError) { row.copy(state = t(K + "uploadFailed"), failed = true) }
            files.indexOfFirst { it.id == row.id }.let { if (it >= 0) files[it] = done }
        }
        current = app.core.api("POST", "/api/imports/${c.id}/finish"); loadPast()
    }
    fun picked(uris: List<Uri>) {
        val first = uris.firstOrNull() ?: return
        sending = scope.launchOr({ app.show(K + "uploadFailed", error = true) }) {
            when (mode) {
                "list" -> {
                    list = own(first, 4L shl 20) { it.readText() } ?: return@launchOr app.show(K + "list.tooBig", error = true)
                    if (listTitle.isEmpty()) listTitle = name(first).substringBeforeLast('.')
                }
                "files" -> send(uris)
                else -> current = own(first, 500L shl 20) { app.upload<ImportSummary>("POST", (if (mode == "spotify") "/api/imports/spotify" else "/api/imports/youtube/takeout") + "?name=${name(first).query}", it.path, "application/zip", UPLOAD) }
                    ?: return@launchOr app.show("$K$mode.tooBig", error = true)
            }
        }
    }
    val one = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { picked(listOfNotNull(it)) }
    val many = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { picked(it) }
    fun pick() = when (mode) { "files" -> many.launch(arrayOf("audio/*", "application/ogg")); "list" -> one.launch(arrayOf("text/*", "application/vnd.apple.mpegurl", "audio/x-mpegurl", "audio/mpegurl", "application/octet-stream")); else -> one.launch(arrayOf("application/zip", "application/x-zip-compressed", "application/json", "application/octet-stream")) }

    Page(t(K + "title")) {
        val c = current
        val share = app.uploads[UPLOAD]
        when {
            share != null && c == null -> item { Going(t(S + "title.upload"), t(S + "detail.upload", "pct" to (share * 100).toInt()), share.toFloat()) { sending?.cancel() } }
            c != null && c.status == ImportStatus.Running && c.kind != ImportKind.Files -> item {
                val applying = c.phase == ImportPhase.Applying
                Going(t(S + if (applying) "title.apply" else "title.match"), if (applying) t(S + "detail.apply") else if (c.total == 0) t(S + "detail.matchStart") else t(S + "detail.match", "done" to c.processed, "total" to c.total), if (c.total > 0) c.processed.toFloat() / c.total else null) { remove(c, "stopped") }
            }
            c != null -> {
                item {
                    Column(Modifier.padding(horizontal = pad, vertical = 12.dp), Arrangement.spacedBy(12.dp)) {
                        Label(t(S + when (c.status) { ImportStatus.Failed -> "title.failed"; ImportStatus.Cancelled -> "title.cancelled"; ImportStatus.Running -> "title.match"; else -> "title.done" }), 26, Bold)
                        Label(result(c), 16, color = Ink.text2, lines = 4)
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            if (c.status == ImportStatus.Running) SoftButton(t(K + "files.more")) { mode = "files"; pick() } else {
                                SoftButton(t(K + if (c.playlistId == null) "openLibrary" else "openPlaylist")) { app.router.open(c.playlistId?.let { "/playlist/$it" } ?: "/library") }
                                SoftButton(t(K + "again")) { current = null; files.clear() }
                                IconButton(Ph.DotsThreeVertical, t("common.more"), 22.dp, 40.dp, Ink.text2) { app.router.sheet = Sheet.Items(c.title) { MenuRow(Ph.Trash, t(K + "forget"), tint = Ink.danger) { remove(c, "forgotten") } } }
                            }
                        }
                    }
                }
                items(files, { it.id }) { f ->
                    Row(Modifier.fillMaxWidth().heightIn(44.dp).padding(horizontal = pad), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        Label(f.name, 15, modifier = Modifier.weight(1f)); Note(app.uploads[f.id]?.let { t(K + "files.uploading", "pct" to (it * 100).toInt()) } ?: f.state, Modifier.widthIn(max = 190.dp), if (f.failed) Ink.danger else Ink.text3)
                    }
                }
                if (c.unmatched > 0) item(c.id) { Review(c) }
            }
            else -> {
                // YouTube по ссылке ищет загрузчик: без него этого способа нет
                item { TextTabs(listOf("spotify", "yandex", "youtube", "list", "files").filter { it != "youtube" || app.config?.downloader == true }.map { it to t(K + "mode.$it") }, mode) { mode = it; problem = null; link = "" } }
                item(mode) {
                    val plain = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Uri)
                    @Composable fun Hint(k: String) = Label(t(K + k), 15, color = Ink.text2, lines = 8)
                    @Composable fun Go(off: Boolean, k: String = "go", act: () -> Unit) { problem?.let { Label(t(K + it), 14, color = Ink.danger, lines = 3) }; SolidButton(t(K + k), busy = busy, enabled = !off, onClick = act) }
                    Column(Modifier.padding(horizontal = pad, vertical = 16.dp).widthIn(max = 560.dp), Arrangement.spacedBy(14.dp)) {
                        when (mode) {
                            "spotify" -> { Hint("spotify.where"); SolidButton(t(K + "spotify.pick"), onClick = ::pick) }
                            "yandex" -> {
                                Field(link, t(K + "yandex.placeholder"), keyboard = plain) { link = it; problem = null }
                                if (needLogin) {
                                    Step(1, t(K + "yandex.step1")) { SoftButton(t(K + "yandex.open")) { app.browse(YANDEX) } }; Step(2, t(K + "yandex.step2"))
                                    Field(token, t(K + "yandex.keyPlaceholder"), keyboard = plain) { token = it; problem = null }; Hint("yandex.keyNote")
                                } else TextButton(t(K + "yandex.all"), Modifier.offset((-12).dp), Ink.text2) { needLogin = true }
                                Go(link.isBlank() && token.isBlank()) { start("/api/imports/yandex", obj("url" to link.trim().ifEmpty { null }, "token" to token.trim().ifEmpty { null })) }
                            }
                            "youtube" -> {
                                Field(link, t(K + "youtube.placeholder"), keyboard = plain) { link = it; problem = null }
                                Go(link.isBlank()) { start("/api/imports/youtube", obj("url" to link.trim())) }
                                Hint("youtube.where"); SoftButton(t(K + "youtube.pick"), onClick = ::pick)
                            }
                            "list" -> {
                                Field(list, t(K + "list.placeholder"), lines = 6) { list = it }
                                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { Box(Modifier.weight(1f)) { Hint("list.formats") }; SoftButton(t(K + "list.file"), onClick = ::pick) }
                                Choices { Choice(t(K + "list.toPlaylist"), !toLikes) { toLikes = false }; Choice(t(K + "list.toLikes"), toLikes) { toLikes = true } }
                                if (!toLikes) Field(listTitle, t(K + "list.titlePlaceholder")) { listTitle = it }
                                Go(list.isBlank(), "list.go") { start("/api/imports/list", obj("text" to list, "target" to if (toLikes) "likes" else "playlist", "playlistTitle" to listTitle.trim().takeIf { !toLikes && it.isNotEmpty() })) }
                            }
                            "files" -> { Hint("files.dropHint"); SolidButton(t(K + "files.pick"), onClick = ::pick) }
                        }
                    }
                }
                if (past.isNotEmpty()) item { Section(t(K + "history.title"), Modifier.padding(top = 12.dp)) }
                items(past, { it.id }) { s ->
                    val outcome = when (s.status) { ImportStatus.Running -> t(K + "history.running"); ImportStatus.Failed -> t(K + "history.failed"); ImportStatus.Cancelled -> t(K + "history.cancelled"); else -> t(K + "history.found", "found" to s.matched) }
                    Row(Modifier.fillMaxWidth().tap { current = s }.heightIn(56.dp).padding(horizontal = pad, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Label(s.title, 16); Note("${Format.ago(s.createdAt)} · $outcome") }; Glyph(Ph.CaretRight, 18.dp, Ink.text3) }
                }
            }
        }
    }
}
@Composable private fun Step(n: Int, text: String, end: @Composable () -> Unit = {}) = Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { Label("$n", 15, SemiBold, Ink.text3); Label(text, 15, modifier = Modifier.weight(1f), lines = 4); end() }
@Composable private fun Going(title: String, detail: String, share: Float?, stop: () -> Unit) = Column(Modifier.padding(horizontal = pad, vertical = 12.dp).widthIn(max = 560.dp), Arrangement.spacedBy(14.dp)) {
    Label(title, 26, Bold, lines = 2)
    if (share != null) Progress(share) else androidx.compose.material3.LinearProgressIndicator(Modifier.fillMaxWidth(), Ink.text1, Ink.fill3)
    Label(detail, 15, color = Ink.text2, lines = 3); SoftButton(t(K + "stop"), onClick = stop)
}
private fun result(c: ImportSummary): String {
    if (c.status == ImportStatus.Failed) return t(S + "detail.failed")
    if (c.status == ImportStatus.Cancelled) return t(S + "detail.cancelled")
    val x = c.stats
    val parts = listOf(x.files to "files", x.likes to "likes", x.playlists to "playlists", x.albums to "albums", x.artists to "artists", x.plays to "plays").mapNotNull { (n, k) -> n?.takeIf { it > 0 }?.let { t("${S}count.$k", it) } }
    return if (parts.isEmpty()) t(S + if (c.matched == 0) "result.nothing" else "result.nothingNew") else t(S + "result.added", "what" to parts.joinToString())
}

/** Что не нашлось: одно нажатие на похожее, поиск или «пропустить». */
@Composable private fun Review(job: ImportSummary) {
    val items = remember { mutableStateListOf<ImportItem>() }
    var cursor by remember { mutableStateOf<String?>(null) }
    suspend fun load(c: String?) { runCatching { app.core.get<ImportItemPage>("/api/imports/${job.id}/items?status=unmatched&limit=50" + c?.let { "&cursor=${it.query}" }.orEmpty()) }.onSuccess { if (c == null) items.clear(); items += it.items; cursor = it.nextCursor } }
    LaunchedEffect(job.unmatched) { if (items.isEmpty()) load(null) }
    fun fix(i: ImportItem, body: JsonObject, done: String = "added") {
        val at = items.indexOf(i)
        items.remove(i)
        app.core.scope.launchOr({ items.add(at.coerceIn(0, items.size), i); app.show(R + "fixFailed", error = true) }) { app.core.run("PUT", "/api/imports/${job.id}/items/${i.id}", body); app.show(R + done) }
    }
    Column(Modifier.padding(horizontal = pad, vertical = 14.dp), Arrangement.spacedBy(18.dp)) {
        Column { Label(t(K + "review.title", "n" to job.unmatched), 20, Bold, modifier = Modifier.header()); Note(t(K + "review.sub"), lines = 3) }
        items.forEach { i ->
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Label(if (i.artist.isEmpty()) i.title else "${i.artist} — ${i.title}", 16, Medium, lines = 2)
                val c = i.candidates.firstOrNull()
                c?.let { Label("${t(R + "guess")} ${it.artist} — ${it.title}", 14, color = Ink.text2, lines = 2) }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    c?.let { SoftButton(t(R + "yes")) { fix(i, obj("deezerId" to it.deezerId)) } }
                    SoftButton(t(R + "find")) { app.router.sheet = Sheet.Items(i.title) { Find(listOf(i.artist, i.title).filter { it.isNotEmpty() }.joinToString(" ")) { x -> app.router.sheet = null; fix(i, obj("trackId" to x.id)) } } }
                    TextButton(t(R + "skip"), color = Ink.text3) { fix(i, obj("skip" to true), "skipped") }
                }
            }
        }
        cursor?.let { c -> SoftButton(t(R + "more")) { launch(null) { load(c) } } }
    }
}
@Composable private fun Find(first: String, pick: (Track) -> Unit) {
    var query by remember { mutableStateOf(first) }
    var found by remember { mutableStateOf<List<Track>?>(null) }
    LaunchedEffect(query) { delay(220); if (query.isNotBlank()) runCatching { app.core.get<SearchResults>("/api/search?limit=24&q=${query.query}") }.onSuccess { found = it.tracks } }
    SearchField(query, t(R + "searchPlaceholder"), Modifier.padding(horizontal = pad).padding(bottom = 8.dp)) { query = it }
    if (found?.isEmpty() == true) Note(t(R + "nothing"), Modifier.padding(horizontal = pad, vertical = 16.dp))
    found?.forEach { x -> Line(x.fullTitle, x.artistLine, height = 60.dp, onClick = { pick(x) }) { Cover(x.album?.image, size = 48.dp, radius = 8.dp) } }
}
