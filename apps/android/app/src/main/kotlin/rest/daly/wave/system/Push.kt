package rest.daly.wave.system

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import rest.daly.wave.MainActivity
import rest.daly.wave.R
import rest.daly.wave.api.obj
import rest.daly.wave.app.Phase
import rest.daly.wave.app.Prefs
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.app.launch
import rest.daly.wave.core.t
import java.util.TimeZone

/** Уведомления вне приложения: разрешение, адрес устройства на сервере и нажатие. */
object Push {
    private lateinit var context: Context
    private var token: String? = null
    private var pending: String? = null
    private var sent: String? = null
    /** Система разрешает показывать. */
    var allowed by mutableStateOf(false); private set
    var ask: (String) -> Unit = {}
    val available get() = Messaging.available
    val on get() = available && allowed && !Prefs.pushOff

    fun start(c: Context) {
        context = c
        c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("dalywave_news", t("notify.title"), NotificationManager.IMPORTANCE_DEFAULT))
        refresh()
    }
    fun refresh() { allowed = NotificationManagerCompat.from(context).areNotificationsEnabled(); if (on) Messaging.token(::received) }
    fun turn(on: Boolean) {
        Prefs.pushOff = !on
        val old = token
        if (on) {
            if (allowed) refresh() else if (Build.VERSION.SDK_INT >= 33 && !asked) { asked = true; ask(Manifest.permission.POST_NOTIFICATIONS) }
            else context.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } else if (old != null) { sent = null; launch("notify.disableFailed") { app.core.run("DELETE", "/api/notifications/push", obj("token" to old)); Messaging.forget() } }
    }
    private var asked = false
    fun answered(yes: Boolean) { allowed = yes; refresh() }
    fun received(t: String) { token = t; android.os.Handler(android.os.Looper.getMainLooper()).post { if (booted) send() } }
    /** Вошли в аккаунт — адрес нужен и ему; система его меняет, поэтому отправляем при каждом запуске. */
    private fun send() {
        val key = "$token ${app.user?.id} ${app.server.url}"
        if (!on || token == null || app.phase != Phase.ready || app.isDemo || sent == key) return
        sent = key
        launch(null) { app.core.run("POST", "/api/notifications/push", obj("channel" to "fcm", "token" to token, "name" to Host.deviceName, "utcOffsetMin" to TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000)) }
    }
    /** Нажали до того, как приложение вошло, — откроем, когда войдёт. */
    fun open(link: String) { if (app.phase == Phase.ready) app.router.open(link) else pending = link }
    fun ready() { pending?.let(app.router::open); pending = null; send() }

    fun show(c: Context, title: String?, body: String?, link: String?, tag: String?) {
        if (!NotificationManagerCompat.from(c).areNotificationsEnabled()) return
        val open = PendingIntent.getActivity(c, tag.hashCode(), Intent(c, MainActivity::class.java).putExtra("link", link ?: "/notifications"), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        c.getSystemService(NotificationManager::class.java).notify(tag, 1, NotificationCompat.Builder(c, "dalywave_news").setSmallIcon(R.drawable.ic_stat_dalywave).setContentTitle(title).setContentText(body).setStyle(NotificationCompat.BigTextStyle().bigText(body)).setContentIntent(open).setAutoCancel(true).build())
    }
}
