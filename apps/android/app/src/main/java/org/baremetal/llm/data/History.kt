package org.baremetal.llm.data

import org.json.JSONObject
import org.baremetal.llm.model.HistoryEntry
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

fun thermalStatusName(status: Int): String = when (status) {
    0 -> "NONE"
    1 -> "LIGHT"
    2 -> "MODERATE"
    3 -> "SEVERE"
    4 -> "CRITICAL"
    5 -> "EMERGENCY"
    6 -> "SHUTDOWN"
    else -> "N/A"
}

fun formatTimestamp(ms: Long): String =
    SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date(ms))

fun formatMillisC(mc: Int?): String =
    if (mc == null) "N/A" else String.format(Locale.US, "%.1f °C", mc / 1000.0)

private fun JSONObject.optStringOrNull(key: String): String? =
    if (isNull(key)) null else optString(key)

private fun JSONObject.optIntOrNull(key: String): Int? =
    if (isNull(key)) null else optInt(key)

fun parseHistoryEntry(
    fileName: String,
    timestampMs: Long,
    recordJson: String,
    metaJson: String?,
): HistoryEntry {
    val record = JSONObject(recordJson)
    val meta = metaJson?.let { JSONObject(it) }
    val config = record.optJSONObject("config")
    val promptCount = config?.optJSONArray("prompt_tokens")?.length() ?: 0
    val runs = record.optJSONArray("runs")
    var sumPrefill = 0.0
    var sumDecode = 0.0
    var sumTtft = 0.0
    var count = 0
    var firstTempStart: Int? = null
    var lastTempEnd: Int? = null
    if (runs != null) {
        for (i in 0 until runs.length()) {
            val run = runs.optJSONObject(i) ?: continue
            val prefillNs = run.optLong("prefill_ns", 0L)
            val ttftNs = run.optLong("ttft_ns", 0L)
            val latencies = run.optJSONArray("token_latencies_ns")
            var decodeNs = 0L
            val steps = latencies?.length() ?: 0
            if (latencies != null) {
                for (j in 0 until latencies.length()) {
                    decodeNs += latencies.optLong(j, 0L)
                }
            }
            sumPrefill += if (prefillNs > 0) promptCount * 1e9 / prefillNs else 0.0
            sumDecode += if (decodeNs > 0 && steps > 0) steps * 1e9 / decodeNs else 0.0
            sumTtft += ttftNs / 1e6
            count += 1
            val start = run.optIntOrNull("temperature_start_mc")
            val end = run.optIntOrNull("temperature_end_mc")
            if (firstTempStart == null && start != null) firstTempStart = start
            if (end != null) lastTempEnd = end
        }
    }
    val meanPrefill = if (count > 0) sumPrefill / count else 0.0
    val meanDecode = if (count > 0) sumDecode / count else 0.0
    val meanTtft = if (count > 0) sumTtft / count else 0.0
    val backend = record.optString("backend", "N/A")
    val provenance = parseExecutionProvenance(record)
    val quantization = record.optString("quantization", "N/A")
    val evidence = record.optString("evidence", "N/A")
    val device = record.optString("device", "N/A")
    val summary = String.format(
        Locale.US,
        "%s · %s · %d run(s) · prefill %.2f tok/s · decode %.2f tok/s · TTFT %.2f ms",
        backend,
        quantization,
        count,
        meanPrefill,
        meanDecode,
        meanTtft,
    )
    return HistoryEntry(
        fileName = fileName,
        timestampMs = timestampMs,
        recordJson = recordJson,
        summary = summary,
        evidence = evidence,
        device = device,
        backend = backend,
        quantization = quantization,
        runsCount = count,
        meanPrefillTokS = meanPrefill,
        meanDecodeTokS = meanDecode,
        meanTtftMs = meanTtft,
        thermalStatusStart = meta?.optInt("thermal_status_start", -1) ?: -1,
        thermalStatusEnd = meta?.optInt("thermal_status_end", -1) ?: -1,
        batteryTempStartMc = firstTempStart,
        batteryTempEndMc = lastTempEnd,
        isEmulator = meta?.optBoolean("is_emulator", false) ?: false,
        provenance = provenance,
    )
}

private fun csvField(raw: String): String {
    val needsQuote = raw.any { it == ',' || it == '"' || it == '\n' || it == '\r' }
    return if (needsQuote) "\"" + raw.replace("\"", "\"\"") + "\"" else raw
}

private fun JSONObject.text(key: String): String = if (isNull(key)) "" else optString(key, "").orEmpty()

private fun JSONObject.numberOrEmpty(key: String): String {
    if (!has(key) || isNull(key)) return ""
    val value = opt(key)
    return value?.toString() ?: ""
}

fun buildCsv(entry: HistoryEntry): String {
    val record = JSONObject(entry.recordJson)
    val config = record.optJSONObject("config") ?: JSONObject()
    val sampler = config.optJSONObject("sampler") ?: JSONObject()
    val promptTokens = config.optJSONArray("prompt_tokens")
    val promptCount = promptTokens?.length() ?: 0
    val headers = listOf(
        "record_file", "timestamp_ms", "schema_version", "device", "hardware_variant",
        "boot_env", "firmware", "git_commit", "build_id", "compiler", "target_features",
        "backend", "model_sha256", "model_arch", "quantization", "prompt_tokens_count",
        "prompt_sha256", "output_tokens", "context_len", "workers", "warmup_runs",
        "measured_runs", "temperature", "top_k", "top_p", "seed", "stop_at_eos",
        "ui_enabled", "model_load_ns", "engine_init_ns", "weight_bytes", "kv_cache_bytes",
        "scratch_bytes", "peak_engine_alloc_bytes", "system_available_bytes",
        "energy_method", "energy_joules", "evidence", "failure", "run_index",
        "prefill_ns", "ttft_ns", "decode_steps", "mean_decode_ns", "prefill_tok_s",
        "decode_tok_s", "temperature_start_mc", "temperature_end_mc", "cpu_khz_start",
        "cpu_khz_end", "cancelled", "thermal_status_start", "thermal_status_end",
        "thermal_status_note", "battery_temp_note",
        "requested_backend", "effective_backend", "accelerator_device_class",
        "accelerator_ops", "cpu_ops", "fallback_ops", "last_fallback_reason",
    )
    val sb = StringBuilder()
    sb.append(headers.joinToString(",")).append('\n')
    val common = mutableListOf<String>()
    common += entry.fileName
    common += entry.timestampMs.toString()
    common += record.numberOrEmpty("schema_version")
    common += record.text("device")
    common += record.text("hardware_variant")
    common += record.text("boot_env")
    common += record.text("firmware")
    common += record.text("git_commit")
    common += record.text("build_id")
    common += record.text("compiler")
    common += record.text("target_features")
    common += record.text("backend")
    common += record.text("model_sha256")
    common += record.text("model_arch")
    common += record.text("quantization")
    common += promptCount.toString()
    common += record.text("prompt_sha256")
    common += config.numberOrEmpty("output_tokens")
    common += config.numberOrEmpty("context_len")
    common += config.numberOrEmpty("workers")
    common += config.numberOrEmpty("warmup_runs")
    common += config.numberOrEmpty("measured_runs")
    common += sampler.numberOrEmpty("temperature")
    common += sampler.numberOrEmpty("top_k")
    common += sampler.numberOrEmpty("top_p")
    common += sampler.numberOrEmpty("seed")
    common += config.numberOrEmpty("stop_at_eos")
    common += config.numberOrEmpty("ui_enabled")
    common += record.numberOrEmpty("model_load_ns")
    common += record.numberOrEmpty("engine_init_ns")
    common += record.numberOrEmpty("weight_bytes")
    common += record.numberOrEmpty("kv_cache_bytes")
    common += record.numberOrEmpty("scratch_bytes")
    common += record.numberOrEmpty("peak_engine_alloc_bytes")
    common += record.numberOrEmpty("system_available_bytes")
    common += record.text("energy_method")
    common += record.numberOrEmpty("energy_joules")
    common += record.text("evidence")
    common += record.text("failure")
    val runs = record.optJSONArray("runs")
    val runRows = mutableListOf<List<String>>()
    if (runs != null && runs.length() > 0) {
        for (i in 0 until runs.length()) {
            val run = runs.optJSONObject(i) ?: continue
            val prefillNs = run.optLong("prefill_ns", 0L)
            val ttftNs = run.optLong("ttft_ns", 0L)
            val latencies = run.optJSONArray("token_latencies_ns")
            val steps = latencies?.length() ?: 0
            var decodeNs = 0L
            if (latencies != null) {
                for (j in 0 until latencies.length()) decodeNs += latencies.optLong(j, 0L)
            }
            val prefillTokS = if (prefillNs > 0) promptCount * 1e9 / prefillNs else 0.0
            val decodeTokS = if (decodeNs > 0 && steps > 0) steps * 1e9 / decodeNs else 0.0
            val meanDecodeNs = if (steps > 0) decodeNs.toDouble() / steps else 0.0
            runRows += listOf(
                i.toString(),
                prefillNs.toString(),
                ttftNs.toString(),
                steps.toString(),
                String.format(Locale.US, "%.2f", meanDecodeNs),
                String.format(Locale.US, "%.4f", prefillTokS),
                String.format(Locale.US, "%.4f", decodeTokS),
                run.numberOrEmpty("temperature_start_mc"),
                run.numberOrEmpty("temperature_end_mc"),
                run.numberOrEmpty("cpu_khz_start"),
                run.numberOrEmpty("cpu_khz_end"),
                run.numberOrEmpty("cancelled"),
                entry.thermalStatusStart.toString(),
                entry.thermalStatusEnd.toString(),
                "supplementary Android PowerManager.getCurrentThermalStatus, not calibrated",
                "supplementary Android BatteryManager sticky intent EXTRA_TEMPERATURE (tenths C -> mC)",
            )
        }
    }
    if (runRows.isEmpty()) {
        runRows += listOf("", "", "", "", "", "", "", "", "", "", "", "", entry.thermalStatusStart.toString(), entry.thermalStatusEnd.toString(), "supplementary", "supplementary")
    }
    val provenance = entry.provenance
    val provenanceCells = listOf(
        provenance.requestedBackendText(),
        provenance.effectiveBackendText(),
        provenance.deviceClassText(),
        provenance.acceleratorOpsText(),
        provenance.cpuOpsText(),
        provenance.fallbackOpsText(),
        provenance.lastFallbackReasonText(),
    )
    for (run in runRows) {
        val row = (common + run + provenanceCells).map(::csvField)
        sb.append(row.joinToString(",")).append('\n')
    }
    return sb.toString()
}
