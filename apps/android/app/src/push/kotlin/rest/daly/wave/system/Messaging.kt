package rest.daly.wave.system

import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

object Messaging {
    const val available = true
    fun token(got: (String) -> Unit) { FirebaseMessaging.getInstance().token.addOnSuccessListener(got) }
    fun forget() { FirebaseMessaging.getInstance().deleteToken() }
}

class MessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) = Push.received(token)
    /** Приложение открыто — уведомление показываем сами, закрыто — его уже показала система. */
    override fun onMessageReceived(m: RemoteMessage) = Push.show(this, m.notification?.title ?: m.data["title"], m.notification?.body ?: m.data["body"], m.data["link"], m.data["id"] ?: m.messageId)
}
