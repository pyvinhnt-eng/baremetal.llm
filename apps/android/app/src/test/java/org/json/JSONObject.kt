package org.json

/**
 * Minimal JVM-test implementation of the Android `org.json` surface used by
 * the Kotlin parsers. Android's mockable `android.jar` ships throwing stubs,
 * so local JVM tests need a working parser; only tested methods are provided.
 */
class JSONObject {
    private val values = LinkedHashMap<String, Any?>()

    constructor()

    constructor(source: String) {
        val parsed = JsonParser(source).parseDocument()
        if (parsed !is JSONObject) throw JSONException("JSONObject text must begin with '{'")
        values.putAll(parsed.values)
    }

    internal fun putValue(key: String, value: Any?) {
        values[key] = value ?: NULL
    }

    fun put(key: String, value: Any?): JSONObject {
        putValue(key, value)
        return this
    }

    fun has(key: String): Boolean = values.containsKey(key)

    fun isNull(key: String): Boolean {
        if (!values.containsKey(key)) return true
        val value = values[key]
        return value == null || value === NULL
    }

    fun opt(key: String): Any? {
        val value = values[key] ?: return null
        return if (value === NULL) null else value
    }

    fun optJSONObject(key: String): JSONObject? = opt(key) as? JSONObject

    fun optJSONArray(key: String): JSONArray? = opt(key) as? JSONArray

    fun optString(key: String): String = optString(key, "")

    fun optString(key: String, fallback: String): String {
        if (!has(key) || isNull(key)) return fallback
        return opt(key)?.toString() ?: fallback
    }

    fun optInt(key: String): Int = optInt(key, 0)

    fun optInt(key: String, fallback: Int): Int = when (val value = opt(key)) {
        is Number -> value.toInt()
        is String -> value.trim().toIntOrNull() ?: fallback
        is Boolean -> if (value) 1 else 0
        else -> fallback
    }

    fun optLong(key: String): Long = optLong(key, 0L)

    fun optLong(key: String, fallback: Long): Long = when (val value = opt(key)) {
        is Number -> value.toLong()
        is String -> value.trim().toLongOrNull() ?: fallback
        else -> fallback
    }

    fun optDouble(key: String): Double = optDouble(key, Double.NaN)

    fun optDouble(key: String, fallback: Double): Double = when (val value = opt(key)) {
        is Number -> value.toDouble()
        is String -> value.trim().toDoubleOrNull() ?: fallback
        else -> fallback
    }

    fun optBoolean(key: String): Boolean = optBoolean(key, false)

    fun optBoolean(key: String, fallback: Boolean): Boolean = when (val value = opt(key)) {
        is Boolean -> value
        is String -> when (value.trim().lowercase()) {
            "true" -> true
            "false" -> false
            else -> fallback
        }
        else -> fallback
    }

    companion object {
        @JvmField
        val NULL: Any = Any()
    }
}
