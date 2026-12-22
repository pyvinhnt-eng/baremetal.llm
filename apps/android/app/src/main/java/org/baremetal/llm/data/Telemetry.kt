package org.baremetal.llm.data

import org.baremetal.llm.model.CpuCore
import org.baremetal.llm.model.TelemetryInference
import org.baremetal.llm.model.TelemetryMemory
import org.baremetal.llm.model.TelemetrySnapshot
import org.baremetal.llm.ui.fmtBytes
import org.json.JSONObject

private fun JSONObject.optDoubleOrNull(key: String): Double? {
    if (!has(key) || isNull(key)) return null
    val value = optDouble(key, Double.NaN)
    return if (value.isFinite()) value else null
}

private fun JSONObject.optLongOrNull(key: String): Long? {
    if (!has(key) || isNull(key)) return null
    return try {
        optLong(key)
    } catch (_: Throwable) {
        null
    }
}

private fun JSONObject.optIntOrNullValue(key: String): Int? {
    if (!has(key) || isNull(key)) return null
    return optInt(key)
}

/**
 * Parses the JSON returned by `NativeBridge.nativeMetrics` (built from the
 * shared Rust `telemetry` crate definitions). Missing or null fields stay null
 * so the UI renders them as N/A instead of inventing a value.
 */
fun parseTelemetry(json: String): TelemetrySnapshot {
    val root = JSONObject(json)
    val inference = root.optJSONObject("inference") ?: JSONObject()
    val memory = root.optJSONObject("memory") ?: JSONObject()
    val cpus = mutableListOf<CpuCore>()
    val cpuArray = root.optJSONArray("cpus")
    if (cpuArray != null) {
        for (i in 0 until cpuArray.length()) {
            val cpu = cpuArray.optJSONObject(i) ?: continue
            cpus += CpuCore(
                id = cpu.optInt("id", i),
                online = cpu.optBoolean("online", true),
                curKhz = cpu.optLongOrNull("cur_khz"),
                policy = if (!cpu.has("policy") || cpu.isNull("policy")) null else cpu.optString("policy"),
            )
        }
    }
    return TelemetrySnapshot(
        sessionActive = root.optBoolean("session_active", false),
        backend = root.optString("backend", ""),
        workers = root.optInt("workers", 0),
        position = root.optInt("position", 0),
        contextLen = root.optInt("context_len", 0),
        inference = TelemetryInference(
            prefillTokS = inference.optDoubleOrNull("prefill_tok_s"),
            decodeTokS = inference.optDoubleOrNull("decode_tok_s"),
            e2eTokS = inference.optDoubleOrNull("e2e_tok_s"),
            ttftMs = inference.optDoubleOrNull("ttft_ms"),
            itlP50Ms = inference.optDoubleOrNull("itl_p50_ms"),
            itlP95Ms = inference.optDoubleOrNull("itl_p95_ms"),
            renderMsPerToken = inference.optDoubleOrNull("render_ms_per_token"),
            idleMs = inference.optDoubleOrNull("idle_ms"),
            generatedTokens = inference.optInt("generated_tokens", 0),
            contextUsed = inference.optInt("context_used", 0),
            contextLimit = inference.optInt("context_limit", 0),
            activeWorkers = inference.optInt("active_workers", 0),
        ),
        memory = TelemetryMemory(
            weightsBytes = memory.optLongOrNull("weights_bytes"),
            kvCacheBytes = memory.optLongOrNull("kv_cache_bytes"),
            scratchBytes = memory.optLongOrNull("scratch_bytes"),
            enginePeakBytes = memory.optLongOrNull("engine_peak_bytes"),
            engineCurrentBytes = memory.optLongOrNull("engine_current_bytes"),
            framebufferBytes = memory.optLongOrNull("framebuffer_bytes"),
            kernelRuntimeBytes = memory.optLongOrNull("kernel_runtime_bytes"),
            firmwareReservedBytes = memory.optLongOrNull("firmware_reserved_bytes"),
            heapFreeBytes = memory.optLongOrNull("heap_free_bytes"),
            heapTotalBytes = memory.optLongOrNull("heap_total_bytes"),
        ),
        cpus = cpus,
        provenance = parseExecutionProvenance(root),
    )
}

/** Formats an optional measured value, returning `N/A` when unavailable. */
fun fmtOpt(value: Double?, decimals: Int = 2): String =
    if (value == null || !value.isFinite()) "N/A" else String.format(java.util.Locale.US, "%.${decimals}f", value)

fun fmtOptLong(value: Long?): String = when (value) {
    null -> "N/A"
    else -> fmtBytes(value)
}

fun fmtKhz(khz: Long?): String = when {
    khz == null -> "N/A"
    khz >= 1000L -> String.format(java.util.Locale.US, "%.0f MHz", khz / 1000.0)
    else -> "$khz kHz"
}

const val EMULATED_VCPU_REASON = "emulated vCPU — sysfs value is not a real clock"
const val MIN_PLAUSIBLE_CPU_KHZ = 100_000L // 100 MHz

data class CpuFrequencyDisplay(val value: String, val reason: String)

/**
 * Android emulator `scaling_cur_freq` values are synthetic (the AVD has been
 * observed to report 1-2 kHz), and any reading below 100 MHz is physically
 * implausible for a running Android CPU. Both cases are presented as N/A with
 * an explicit reason instead of a fake clock number.
 */
fun cpuFrequencyDisplay(curKhz: Long?, isEmulator: Boolean): CpuFrequencyDisplay {
    if (isEmulator) {
        val raw = if (curKhz != null) " (sysfs reported $curKhz kHz)" else ""
        return CpuFrequencyDisplay("N/A", "$EMULATED_VCPU_REASON$raw")
    }
    if (curKhz == null) {
        return CpuFrequencyDisplay("N/A", "sysfs scaling_cur_freq unreadable")
    }
    if (curKhz < MIN_PLAUSIBLE_CPU_KHZ) {
        return CpuFrequencyDisplay(
            "N/A",
            "implausible reading $curKhz kHz (< 100 MHz) — treated as N/A",
        )
    }
    return CpuFrequencyDisplay(
        fmtKhz(curKhz),
        "sysfs scaling_cur_freq read-only; not modified",
    )
}

fun thermalStatusLabel(status: Int?): String = when (status) {
    null -> "N/A"
    0 -> "NONE"
    1 -> "LIGHT"
    2 -> "MODERATE"
    3 -> "SEVERE"
    4 -> "CRITICAL"
    5 -> "EMERGENCY"
    6 -> "SHUTDOWN"
    else -> "N/A"
}
