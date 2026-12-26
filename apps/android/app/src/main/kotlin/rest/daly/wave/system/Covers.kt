package rest.daly.wave.system

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import java.io.File
import java.io.FileNotFoundException
import java.net.URL

/** Обложки для машины: Android Auto не ходит в сеть сам и берёт картинки только у приложения. */
class Covers : ContentProvider() {
    override fun onCreate() = true
    override fun getType(uri: Uri) = "image/jpeg"
    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val url = uri.getQueryParameter("url").orEmpty()
        // Только картинки своего сервера: иначе через нас можно было бы скачать что угодно
        if (!booted || mode != "r" || app.server.url.isEmpty() || !url.startsWith(app.server.url.trimEnd('/') + "/")) throw FileNotFoundException()
        val file = File(context!!.cacheDir, "auto/${url.hashCode().toUInt()}").apply { parentFile!!.mkdirs() }
        if (!file.exists()) runCatching {
            val part = File.createTempFile("cover", null, file.parentFile)
            URL(url).openConnection().apply { connectTimeout = 5000; readTimeout = 5000 }.getInputStream().use { i -> part.outputStream().use(i::copyTo) }
            part.renameTo(file)
        }.onFailure { throw FileNotFoundException() }
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }
    override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?) = null
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0

    companion object { fun uri(c: Context, url: String): Uri = Uri.Builder().scheme("content").authority("${c.packageName}.covers").path("cover").appendQueryParameter("url", url).build() }
}
