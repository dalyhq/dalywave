package rest.daly.wave.system

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.MainActivity
import rest.daly.wave.R
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.core.t

/** Музыку качает ядро; служба лишь не даёт системе усыпить приложение, пока загрузки не кончились. */
class DownloadService : Service() {
    private val scope = MainScope()
    override fun onBind(i: Intent?): IBinder? = null
    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (!show(0)) return START_NOT_STICKY.also { stopSelf() }
        scope.launch {
            var total = 0
            while (true) {
                delay(1000)
                val left = if (booted) left() else 0
                if (left == 0) return@launch stopSelf()
                total = maxOf(total, left)
                show((total - left) * 100 / total)
            }
        }
        return START_NOT_STICKY
    }
    private fun show(percent: Int) = runCatching {
        getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("dalywave_downloads", t("pages.library.filter.downloaded"), NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 2, Intent(this, MainActivity::class.java).putExtra("link", "/library"), PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(this, "dalywave_downloads").setSmallIcon(R.drawable.ic_stat_dalywave).setContentTitle(t("nav.downloading")).setProgress(100, percent, percent == 0).setOngoing(true).setContentIntent(open).setOnlyAlertOnce(true).build()
        ServiceCompat.startForeground(this, 1002, n, if (android.os.Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0)
    }.isSuccess
    /** На Android 15 такой службе отведено шесть часов в сутки — дальше продолжим с открытым приложением. */
    override fun onTimeout(id: Int, type: Int) = stopSelf()
    override fun onDestroy() { scope.cancel(); super.onDestroy() }

    companion object {
        fun left() = app.library.offline.downloads.let { if (it.waitingForWifi) 0 else it.active + it.queued }
        /** Из фона службу запустить нельзя — там загрузки продолжит ядро, пока играет музыка. */
        fun need(c: Context) { runCatching { c.startForegroundService(Intent(c, DownloadService::class.java)) } }
    }
}
