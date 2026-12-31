package rest.daly.wave.system

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.IntentCompat
import androidx.core.content.edit
import androidx.core.content.pm.PackageInfoCompat
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import rest.daly.wave.BuildConfig
import rest.daly.wave.api.read
import rest.daly.wave.app.AppModel
import rest.daly.wave.app.Prefs
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.core.AppBuild
import rest.daly.wave.core.Core
import rest.daly.wave.core.NewApp
import rest.daly.wave.core.Updates
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlin.coroutines.coroutineContext

/**
 * Новая версия приложения: спрашиваем свой сервер, а он берёт выпуски с GitHub. По Wi-Fi файл скачивается сам, по
 * мобильной сети — по нажатию. Первый раз установку подтверждает человек; дальше Android 12 и новее разрешает
 * приложению обновлять себя молча — это делается, когда оно свёрнуто и музыка не играет.
 */
class AppUpdate(private val c: Context, private val app: AppModel) {
    enum class Stage { Idle, Loading, Installing, Closed, Failed, Full }
    /** Вышедшая версия новее этой. */
    var found by mutableStateOf<NewApp?>(null); private set
    var stage by mutableStateOf(Stage.Idle); private set
    var percent by mutableStateOf(0); private set
    /** Файл скачан и проверен. */
    var ready by mutableStateOf(false); private set

    private val pm = c.packageManager
    private val folder = File(c.cacheDir, "update")
    private var work: Job? = null
    private var visible = false
    /** После запуска спрашиваем сразу: найденное в прошлый раз не помним. */
    private var asked = false
    private var session = 0
    /** Ставим молча: вопрос системы показывать некому. */
    private var quiet = false
    /** Окно системы «Обновить приложение?» открывает MainActivity. */
    var confirm: (Intent) -> Unit = {}
    private val installer by lazy {
        runCatching { if (Build.VERSION.SDK_INT >= 30) pm.getInstallSourceInfo(c.packageName).installingPackageName else @Suppress("DEPRECATION") pm.getInstallerPackageName(c.packageName) }.getOrNull()
    }
    private val mine by lazy { build(pm.getPackageInfo(c.packageName, SIGNED))!! }
    /** Отладочной сборке обновляться не на что; для проверок — `drive "update"`. */
    private val able get() = (!BuildConfig.DEBUG || Prefs.store.getBoolean(FORCED, false)) && !Updates.fromStore(installer)

    fun shown(on: Boolean) {
        visible = on
        if (on) {
            // Вернулись из настроек системы с разрешением — продолжаем сами
            if (stage == Stage.Closed && pm.canRequestPackageInstalls()) { stage = Stage.Idle; run() }
            app.core.scope.launch { check() }
        } else app.core.scope.launch { delay(5_000); byItself() }
    }

    private suspend fun check() {
        if (!able || work?.isActive == true || app.server.url.isEmpty()) return
        if (!asked || Updates.due(Prefs.store.getLong(ASKED, 0), System.currentTimeMillis())) {
            val next = withContext(Dispatchers.IO) { ask() } ?: return
            asked = true
            Prefs.store.edit { putLong(ASKED, System.currentTimeMillis()) }
            if (work?.isActive == true || stage == Stage.Installing) return
            found = next.firstOrNull()
        }
        ready = found?.let { a -> withContext(Dispatchers.IO) { file(a).exists() && fault(file(a)) == null } } == true
        val keep = found?.let(::file)
        withContext(Dispatchers.IO) { folder.listFiles()?.filter { it != keep }?.forEach(File::delete) }
        if (found != null && !ready && !c.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered) load(install = false)
    }
    /** Пусто — новее нет, `null` — никто не ответил. */
    private fun ask(): List<NewApp>? {
        var heard = false
        for (s in Updates.servers(app.server.url)) try {
            val h = open("$s/api/updates/android/universal/${BuildConfig.VERSION_NAME}")
            try {
                if (h.responseCode == 200) h.inputStream.use { it.readBytes() }.read<NewApp>().let { if (Updates.newer(it, mine.code)) return listOf(it) }
                heard = heard || h.responseCode in listOf(200, 204)
            } finally { h.disconnect() }
        } catch (e: Exception) { Log.i(Core.TAG, "обновление, $s: ${e.message}") }
        return if (heard) emptyList() else null
    }
    private fun open(url: String) = (URL(url).openConnection() as HttpURLConnection).apply { connectTimeout = 15_000; readTimeout = 60_000; setRequestProperty("User-Agent", "DalyWave/${BuildConfig.VERSION_NAME} Android") }
    private fun file(a: NewApp) = File(folder, "DalyWave-${a.version}.apk")

    /** Нажали «Обновить». */
    fun run() {
        if (found == null || stage == Stage.Installing || stage == Stage.Loading) return
        if (!pm.canRequestPackageInstalls()) { stage = Stage.Closed; allow(); return }
        if (ready) install(false) else load(install = true)
    }
    private fun allow() {
        for (i in listOf(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${c.packageName}")), Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES), Intent(Settings.ACTION_SECURITY_SETTINGS)))
            if (runCatching { c.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isSuccess) return
    }
    private fun load(install: Boolean) {
        val a = found ?: return
        percent = 0; stage = Stage.Loading
        work = app.core.scope.launch {
            try {
                withContext(Dispatchers.IO) { fetch(a) }
                ready = true; stage = Stage.Idle
                if (install) install(false)
            } catch (e: CancellationException) { throw e } catch (e: Exception) {
                Log.w(Core.TAG, "обновление ${a.version}: ${e.message}")
                // Скачивали сами — человеку знать незачем, попробуем в другой раз
                stage = if (!install) Stage.Idle else if (e is Full) Stage.Full else Stage.Failed
            }
        }
    }
    private class Full : IOException("нет места")
    private suspend fun fetch(a: NewApp) {
        folder.mkdirs()
        val part = File(folder, "part")
        val h = open(a.url)
        try {
            if (h.responseCode != 200) throw IOException("ответ ${h.responseCode}")
            val size = h.contentLengthLong
            // Место нужно и файлу, и его копии у системы
            if (folder.usableSpace < size * 2) throw Full()
            h.inputStream.use { from -> part.outputStream().use { to ->
                val some = ByteArray(1 shl 17); var have = 0L
                while (true) {
                    coroutineContext.ensureActive()
                    val n = from.read(some); if (n < 0) break
                    to.write(some, 0, n); have += n
                    if (size > 0) (have * 100 / size).toInt().let { if (it != percent) percent = it }
                }
                if (size > 0 && have != size) throw IOException("пришло $have из $size")
            } }
            fault(part)?.let { throw IOException(it.name) }
            if (!part.renameTo(file(a))) throw IOException("файл не переименован")
        } finally { h.disconnect(); part.delete() }
    }
    private fun fault(f: File) = Updates.fault(build(pm.getPackageArchiveInfo(f.path, SIGNED), past = true), mine)
    @Suppress("DEPRECATION")
    private fun build(p: PackageInfo?, past: Boolean = false): AppBuild? {
        if (p == null) return null
        val info = if (Build.VERSION.SDK_INT >= 28) p.signingInfo else null
        // Ключ могли сменить по правилам Android: тогда прежний — в истории подписи нового файла
        val keys = if (Build.VERSION.SDK_INT >= 28 && info != null) (if (past && !info.hasMultipleSigners()) info.signingCertificateHistory else info.apkContentsSigners) else p.signatures
        return AppBuild(p.packageName, PackageInfoCompat.getLongVersionCode(p), keys.orEmpty().map { k -> MessageDigest.getInstance("SHA-256").digest(k.toByteArray()).joinToString("") { "%02x".format(it) } }.toSet())
    }

    /** Свернули, и музыки нет: перезапуск никто не заметит. Молча Android ставит только то, что приложение ставило само. */
    private fun byItself() {
        val idle = !visible && !app.player.isPlaying && DownloadService.left() == 0 && stage != Stage.Installing
        if (idle && ready && able && Build.VERSION.SDK_INT >= 31 && installer == c.packageName && pm.canRequestPackageInstalls()) install(true)
    }
    private fun install(quiet: Boolean) {
        val f = found?.let(::file) ?: return
        this.quiet = quiet
        stage = Stage.Installing
        app.core.scope.launch { try { withContext(Dispatchers.IO) { commit(f) } } catch (e: IOException) { failed("${e.message}") } catch (e: RuntimeException) { failed("${e.message}") } }
    }
    private fun failed(why: String, full: Boolean = false) {
        Log.w(Core.TAG, "обновление не встало: $why")
        stage = if (quiet) Stage.Idle else if (full) Stage.Full else Stage.Failed
    }
    private fun commit(f: File) {
        // Кэш могли почистить или подменить
        fault(f)?.let { ready = false; f.delete(); throw IOException(it.name) }
        val shop = pm.packageInstaller
        for (s in shop.mySessions) runCatching { shop.abandonSession(s.sessionId) }
        val id = shop.createSession(SessionParams(SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(c.packageName); setSize(f.length()); setInstallReason(PackageManager.INSTALL_REASON_USER)
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
        })
        session = id
        try {
            shop.openSession(id).use { s ->
                s.openWrite("app", 0, f.length()).use { out -> f.inputStream().use { it.copyTo(out, 1 shl 17) }; s.fsync(out) }
                // Ответ дописывает система: намерение изменяемое, но адресат в нём только наш
                s.commit(PendingIntent.getBroadcast(c, id, Intent(c, InstallReceiver::class.java), PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0).intentSender)
            }
        } catch (e: Exception) { runCatching { shop.abandonSession(id) }; throw e }
    }

    /** Система ответила. Успеха здесь не видно: приложение уже заменили и закрыли. */
    fun heard(i: Intent) {
        // Брошенная раньше установка тоже отвечает
        if (i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, 0) != session) return
        when (val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                stage = Stage.Idle
                if (quiet || !visible) runCatching { pm.packageInstaller.abandonSession(session) }
                else IntentCompat.getParcelableExtra(i, Intent.EXTRA_INTENT, Intent::class.java)?.let(confirm)
            }
            // Передумали: строка остаётся, какой была
            PackageInstaller.STATUS_SUCCESS, PackageInstaller.STATUS_FAILURE_ABORTED -> stage = Stage.Idle
            else -> failed("$s ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}", s == PackageInstaller.STATUS_FAILURE_STORAGE)
        }
    }
    /** Только для отладочной сборки: спросить сейчас. */
    fun force() { if (BuildConfig.DEBUG) { Prefs.store.edit { putBoolean(FORCED, true); remove(ASKED) }; asked = false; app.core.scope.launch { check() } } }

    private companion object {
        const val ASKED = "update.asked"
        const val FORCED = "update.forced"
        @Suppress("DEPRECATION") val SIGNED = PackageManager.GET_SIGNATURES or if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else 0
    }
}

/** Сюда система говорит, чем кончилась установка. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) { if (booted) app.updates.heard(i) }
}
