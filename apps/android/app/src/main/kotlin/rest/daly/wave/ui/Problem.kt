package rest.daly.wave.ui

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import rest.daly.wave.system.About
import java.io.ByteArrayOutputStream

/** «Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет. */
@Composable fun ProblemSheet() {
    val context = LocalContext.current
    var text by rememberSaveable { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    /** base64 и то же картинкой. */
    var shot by remember { mutableStateOf<Pair<String, ImageBitmap>?>(null) }
    val key = "components.settings.Problem."
    val pick = rememberLauncherForActivityResult(PickVisualMedia()) { uri ->
        if (uri != null) app.core.scope.launch { shot = withContext(Dispatchers.IO) { runCatching { snapshot(context, uri) }.getOrNull() }.also { if (it == null) app.show(key + "shotFailed", error = true) } }
    }
    SheetTitle(t(key + "title"))
    Column(Modifier.padding(horizontal = 24.dp, vertical = 10.dp), Arrangement.spacedBy(14.dp)) {
        Field(text, t(key + "hint"), lines = 8) { text = it }
        shot?.let { (_, image) ->
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                Image(image, t(key + "shotAlt"), Modifier.heightIn(max = 120.dp).widthIn(max = 160.dp).clip(RoundedCornerShape(8.dp)))
                TextButton(t(key + "shotRemove")) { shot = null }
            }
        } ?: SoftButton(t(key + "shot"), icon = Ph.Image) { pick.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) }
        Note(t(key + if (app.me?.problems == ProblemReaders.Developers && app.account?.shareProblems != false) "toDevelopers" else "toAdmin"), lines = 6)
        if (shot != null) Note(t(key + "shotNote"), lines = 3)
        SolidButton(t(key + "send"), enabled = text.isNotBlank(), busy = busy) {
            busy = true
            app.core.scope.launchOr({ busy = false; app.show(key + "failed", error = true) }) {
                app.core.run("POST", "/api/problems", Letter(text.trim().take(2000), About.version, About.system, Steps.place, Steps.all, shot?.first).json())
                app.router.sheet = null; app.show(key + "sent")
            }
        }
    }
}

/** Небольшой JPEG без сведений о съёмке. */
private fun snapshot(context: Context, uri: Uri): Pair<String, ImageBitmap> {
    val b = picture(context, uri, 1600)
    val out = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, 85, it) }.toByteArray()
    return Base64.encodeToString(out, Base64.NO_WRAP) to b.asImageBitmap()
}
