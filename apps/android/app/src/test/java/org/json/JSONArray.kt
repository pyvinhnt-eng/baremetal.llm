package org.json

/** Minimal JVM-test counterpart to Android's `org.json.JSONArray`. */
class JSONArray {
    private val values = ArrayList<Any?>()

    fun length(): Int = values.size

    internal fun addValue(value: Any?) {
        values += value ?: JSONObject.NULL
    }

    fun opt(index: Int): Any? {
        val value = values.getOrNull(index) ?: return null
        return if (value === JSONObject.NULL) null else value
    }

    fun isNull(index: Int): Boolean {
        if (index !in values.indices) return true
        val value = values[index]
        return value == null || value === JSONObject.NULL
    }

    fun optJSONObject(index: Int): JSONObject? = opt(index) as? JSONObject

    fun optJSONArray(index: Int): JSONArray? = opt(index) as? JSONArray

    fun optString(index: Int): String = optString(index, "")

    fun optString(index: Int, fallback: String): String {
        if (isNull(index)) return fallback
        return opt(index)?.toString() ?: fallback
    }

    fun optLong(index: Int): Long = optLong(index, 0L)

    fun optLong(index: Int, fallback: Long): Long = when (val value = opt(index)) {
        is Number -> value.toLong()
        is String -> value.trim().toLongOrNull() ?: fallback
        else -> fallback
    }

    fun optInt(index: Int): Int = optInt(index, 0)

    fun optInt(index: Int, fallback: Int): Int = when (val value = opt(index)) {
        is Number -> value.toInt()
        is String -> value.trim().toIntOrNull() ?: fallback
        else -> fallback
    }

    fun optDouble(index: Int): Double = optDouble(index, Double.NaN)

    fun optDouble(index: Int, fallback: Double): Double = when (val value = opt(index)) {
        is Number -> value.toDouble()
        is String -> value.trim().toDoubleOrNull() ?: fallback
        else -> fallback
    }
}
