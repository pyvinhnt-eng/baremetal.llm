package org.baremetal.llm.data

import org.baremetal.llm.model.AppSettings

private fun backendChoicesText(backends: List<String>): String = when (backends.size) {
    1 -> backends[0]
    2 -> "${backends[0]} or ${backends[1]}"
    else -> backends.dropLast(1).joinToString(", ") + " or " + backends.last()
}

/**
 * Validates every user-editable setting before it is persisted or applied to
 * the runtime. Returns a human-readable error for the first invalid field, or
 * null when the complete configuration is valid. `maxSeqLen` is the loaded
 * model's limit when known. The two-argument form keeps the legacy backend
 * list for API compatibility; pass the native-reported list where available.
 */
fun validateSettings(next: AppSettings, maxSeqLen: Int?): String? =
    validateSettings(next, maxSeqLen, DEFAULT_BACKENDS)

fun validateSettings(next: AppSettings, maxSeqLen: Int?, supportedBackends: List<String>): String? {
    if (!next.temperature.isFinite() || next.temperature < 0f || next.temperature > 2f) {
        return "temperature must be between 0 and 2"
    }
    if (next.topK < 0 || next.topK > 500) return "top-k must be between 0 and 500"
    if (!next.topP.isFinite() || next.topP <= 0f || next.topP > 1f) {
        return "top-p must be greater than 0 and at most 1"
    }
    if (next.seed < 0L) return "seed must be >= 0"
    val maxContext = maxSeqLen ?: 8192
    if (next.contextLen < 1 || next.contextLen > maxContext) {
        return "context length must be between 1 and $maxContext" +
            if (maxSeqLen != null) " (model max_seq_len)" else ""
    }
    if (next.workers < 1 || next.workers > 16) return "workers must be between 1 and 16"
    val backends = supportedBackends.ifEmpty { DEFAULT_BACKENDS }
    if (next.backend !in backends) {
        return "backend must be ${backendChoicesText(backends)}"
    }
    val maxNewLimit = maxSeqLen?.coerceAtMost(2048) ?: 2048
    if (next.maxNewTokens < 1 || next.maxNewTokens > maxNewLimit) {
        return "max tokens must be between 1 and $maxNewLimit"
    }
    if (next.promptTokens < 1 || next.promptTokens > 2048) {
        return "prompt tokens must be between 1 and 2048"
    }
    if (next.outputTokens < 1 || next.outputTokens > 1024) {
        return "output tokens must be between 1 and 1024"
    }
    if (next.promptTokens + next.outputTokens > next.contextLen) {
        return "prompt tokens + output tokens (${next.promptTokens + next.outputTokens}) must fit in context length (${next.contextLen})"
    }
    if (next.warmupRuns < 0 || next.warmupRuns > 10) return "warm-up runs must be between 0 and 10"
    if (next.measuredRuns < 1 || next.measuredRuns > 50) return "repetitions must be between 1 and 50"
    if (next.themeMode != "system" && next.themeMode != "dark" && next.themeMode != "light") {
        return "theme must be system, dark or light"
    }
    return null
}
