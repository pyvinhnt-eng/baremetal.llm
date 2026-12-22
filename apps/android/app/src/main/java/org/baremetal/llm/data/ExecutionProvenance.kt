package org.baremetal.llm.data

import org.baremetal.llm.model.ExecutionProvenance
import org.json.JSONObject
import java.util.Locale

private fun JSONObject.provenanceStringOrNull(key: String): String? {
    if (!has(key) || isNull(key)) return null
    val value = opt(key)?.toString()?.trim().orEmpty()
    return value.ifEmpty { null }
}

private fun JSONObject.provenanceLongOrNull(key: String): Long? {
    if (!has(key) || isNull(key)) return null
    return when (val value = opt(key)) {
        is Number -> value.toLong()
        is String -> value.trim().toLongOrNull()
        else -> null
    }
}

/**
 * Parses the top-level `execution_provenance` object carried by
 * `nativeStats`, `nativeMetrics` and benchmark records. A missing object
 * (old native library or old saved record) stays unknown; it is never filled
 * in from the record's `backend` key or any default.
 */
fun parseExecutionProvenance(record: JSONObject): ExecutionProvenance {
    val provenance = record.optJSONObject("execution_provenance") ?: return ExecutionProvenance()
    return ExecutionProvenance(
        present = true,
        requestedBackend = provenance.provenanceStringOrNull("requested_backend"),
        effectiveBackend = provenance.provenanceStringOrNull("effective_backend"),
        acceleratorDeviceClass = provenance.provenanceStringOrNull("accelerator_device_class"),
        acceleratorOps = provenance.provenanceLongOrNull("accelerator_ops"),
        cpuOps = provenance.provenanceLongOrNull("cpu_ops"),
        fallbackOps = provenance.provenanceLongOrNull("fallback_ops"),
        lastFallbackReason = provenance.provenanceStringOrNull("last_fallback_reason"),
    )
}

const val UNKNOWN_PROVENANCE = "unknown"

fun deviceClassText(raw: String?): String = when (raw?.trim()?.lowercase(Locale.US)) {
    "cpu" -> "cpu"
    "gpu" -> "gpu"
    "dsp" -> "dsp"
    else -> UNKNOWN_PROVENANCE
}

fun ExecutionProvenance.requestedBackendText(): String =
    if (present) requestedBackend ?: UNKNOWN_PROVENANCE else UNKNOWN_PROVENANCE

fun ExecutionProvenance.effectiveBackendText(): String =
    if (present) effectiveBackend ?: UNKNOWN_PROVENANCE else UNKNOWN_PROVENANCE

fun ExecutionProvenance.deviceClassText(): String = when {
    !present -> UNKNOWN_PROVENANCE
    acceleratorDeviceClass == null -> "none (no accelerator attached)"
    else -> deviceClassText(acceleratorDeviceClass)
}

fun ExecutionProvenance.acceleratorOpsText(): String =
    if (present) acceleratorOps?.toString() ?: UNKNOWN_PROVENANCE else UNKNOWN_PROVENANCE

fun ExecutionProvenance.cpuOpsText(): String =
    if (present) cpuOps?.toString() ?: UNKNOWN_PROVENANCE else UNKNOWN_PROVENANCE

fun ExecutionProvenance.fallbackOpsText(): String =
    if (present) fallbackOps?.toString() ?: UNKNOWN_PROVENANCE else UNKNOWN_PROVENANCE

fun ExecutionProvenance.lastFallbackReasonText(): String = when {
    !present -> UNKNOWN_PROVENANCE
    lastFallbackReason == null -> "none"
    else -> lastFallbackReason
}

/**
 * Returns a plain-words warning when native reported a different effective
 * backend from the one requested, or null when they match or are unknown.
 */
fun backendMismatchText(provenance: ExecutionProvenance): String? {
    if (!provenance.present) return null
    val requested = provenance.requestedBackend ?: return null
    val effective = provenance.effectiveBackend ?: return null
    if (requested.equals(effective, ignoreCase = true)) return null
    // "aarch64" runs as e.g. "aarch64-neon-dotprod": the same backend, named in full.
    if (effective.startsWith("$requested-", ignoreCase = true)) return null
    return "Requested backend \"$requested\" differs from effective backend \"$effective\": execution ran on \"$effective\"."
}
