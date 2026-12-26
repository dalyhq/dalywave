package rest.daly.wave.api

import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.longOrNull

/** Чего приложение не знает — пропускает, чего сервер не прислал — берёт по умолчанию; пустое не отправляет. */
val Wire = Json { ignoreUnknownKeys = true; coerceInputValues = true; encodeDefaults = true; explicitNulls = false; isLenient = true }

inline fun <reified T> JsonElement.to(): T = Wire.decodeFromJsonElement(this)
inline fun <reified T> T.json(): JsonElement = Wire.encodeToJsonElement(this)
inline fun <reified T> ByteArray.read(): T = Wire.decodeFromString(decodeToString())

/** Объект из пар; `null` остаётся явным. */
fun obj(vararg pairs: Pair<String, Any?>) = JsonObject(pairs.associate { (k, v) -> k to element(v) })
fun element(v: Any?): JsonElement = when (v) {
    null -> JsonNull
    is JsonElement -> v
    is Raw -> JsonPrimitive(v.raw)
    is String -> JsonPrimitive(v)
    is Number -> JsonPrimitive(v)
    is Boolean -> JsonPrimitive(v)
    is Collection<*> -> JsonArray(v.map(::element))
    is Map<*, *> -> JsonObject(v.entries.associate { it.key.toString() to element(it.value) })
    else -> error("не JSON: ${v::class}")
}

operator fun JsonElement?.get(key: String): JsonElement? = (this as? JsonObject)?.let { it.getValueOrNull(key) }
private fun JsonObject.getValueOrNull(key: String): JsonElement? = if (containsKey(key)) getValue(key).takeIf { it !is JsonNull } else null
private val JsonElement?.one get() = (this as? JsonPrimitive)?.takeIf { it !is JsonNull }
val JsonElement?.string get() = one?.takeIf { it.isString }?.content
val JsonElement?.int get() = one?.run { longOrNull ?: doubleOrNull?.toLong() }?.toInt()
val JsonElement?.long get() = one?.run { longOrNull ?: doubleOrNull?.toLong() }
val JsonElement?.number get() = one?.doubleOrNull
val JsonElement?.bool get() = one?.booleanOrNull
/** Подпись для слов: строка как есть, число — цифрами. */
val JsonElement?.text get() = one?.content.orEmpty()

/** Значение из списка сервера. */
interface Raw { val raw: String }

abstract class RawSerializer<T>(name: String, private val all: List<T>, private val unknown: T) : KSerializer<T> where T : Enum<T>, T : Raw {
    override val descriptor = PrimitiveSerialDescriptor("rest.daly.wave.$name", PrimitiveKind.STRING)
    override fun serialize(encoder: Encoder, value: T) = encoder.encodeString(value.raw)
    override fun deserialize(decoder: Decoder): T = decoder.decodeString().let { s -> all.firstOrNull { it.raw == s } ?: unknown }
}

/** Объединение: какой это случай, говорит поле `tag`. */
abstract class TaggedSerializer<T : Any>(name: String, private val tag: String) : KSerializer<T> {
    override val descriptor = kotlinx.serialization.descriptors.SerialDescriptor("rest.daly.wave.$name", JsonElement.serializer().descriptor)
    abstract fun read(tag: String, o: JsonObject): T
    abstract fun write(v: T): Pair<String, JsonElement?>
    override fun deserialize(decoder: Decoder): T {
        val o = decoder.decodeSerializableValue(JsonObject.serializer())
        return read(o[tag].string.orEmpty(), o)
    }
    override fun serialize(encoder: Encoder, value: T) {
        val (case, body) = write(value)
        encoder.encodeSerializableValue(JsonObject.serializer(), JsonObject(((body as? JsonObject) ?: emptyMap()) + (tag to JsonPrimitive(case))))
    }
}
