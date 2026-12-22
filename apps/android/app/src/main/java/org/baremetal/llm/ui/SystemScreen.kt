package org.baremetal.llm.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import org.baremetal.llm.AppViewModel
import org.baremetal.llm.BuildConfig
import org.baremetal.llm.data.acceleratorOpsText
import org.baremetal.llm.data.backendMismatchText
import org.baremetal.llm.data.cpuFrequencyDisplay
import org.baremetal.llm.data.cpuOpsText
import org.baremetal.llm.data.deviceClassText
import org.baremetal.llm.data.effectiveBackendText
import org.baremetal.llm.data.fallbackOpsText
import org.baremetal.llm.data.formatMillisC
import org.baremetal.llm.data.formatTimestamp
import org.baremetal.llm.data.fmtOpt
import org.baremetal.llm.data.fmtOptLong
import org.baremetal.llm.data.lastFallbackReasonText
import org.baremetal.llm.data.requestedBackendText
import org.baremetal.llm.data.thermalStatusLabel
import org.baremetal.llm.engine.BenchRunner
import org.baremetal.llm.model.AppSettings
import org.baremetal.llm.model.AppUiState
import org.baremetal.llm.model.ExecutionProvenance

@Composable
fun SystemScreen(vm: AppViewModel, state: AppUiState, settings: AppSettings, modifier: Modifier) {
    val palette = LocalBmllmPalette.current
    val system = state.system
    val snapshot = system.metrics
    val active = snapshot?.sessionActive == true
    val inference = snapshot?.inference
    val memory = snapshot?.memory
    val isEmulator = remember { BenchRunner.isEmulator() }

    LaunchedEffect(Unit) {
        while (isActive) {
            vm.refreshTelemetry()
            delay(500)
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Bottom,
        ) {
            Text(
                "System",
                style = MaterialTheme.typography.headlineSmall,
                modifier = Modifier.weight(1f),
            )
            Text(
                system.lastUpdatedMs?.let { "updated ${formatTimestamp(it)}" } ?: "waiting for first sample",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
            )
        }
        Text(
            "Live telemetry from the shared Rust telemetry definitions via JNI. Unavailable measurements show N/A.",
            style = MaterialTheme.typography.bodySmall,
            color = palette.metadata,
            modifier = Modifier.padding(bottom = 4.dp),
        )
        system.error?.let { ErrorBanner(it, onDismiss = vm::dismissSystemError) }

        SectionCard("App build") {
            MetricRow("Version", "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})")
            MetricRow("Git commit (short)", BuildConfig.GIT_COMMIT_SHORT)
            MetricRow("Git commit (full)", BuildConfig.GIT_COMMIT_FULL)
            MetricRow("Working tree", if (BuildConfig.GIT_DIRTY) "dirty" else "clean")
        }

        SectionCard("Inference performance") {
            val sessionAvailable = active
            MetricRow("Prefill", if (sessionAvailable) "${fmtOpt(inference?.prefillTokS)} tok/s" else "N/A")
            MetricRow("Decode (engine compute)", if (sessionAvailable) "${fmtOpt(inference?.decodeTokS)} tok/s" else "N/A")
            MetricRow(
                "End-to-end throughput",
                if (sessionAvailable) "${fmtOpt(inference?.e2eTokS)} tok/s" else "N/A",
                hint = "not measured on Android; N/A rather than estimated",
            )
            MetricRow("Time to first token", if (sessionAvailable) "${fmtOpt(inference?.ttftMs)} ms" else "N/A")
            MetricRow("ITL median", if (sessionAvailable) "${fmtOpt(inference?.itlP50Ms)} ms" else "N/A")
            MetricRow("ITL p95", if (sessionAvailable) "${fmtOpt(inference?.itlP95Ms)} ms" else "N/A")
            MetricRow(
                "Render time per token",
                if (sessionAvailable) "${fmtOpt(inference?.renderMsPerToken)} ms" else "N/A",
                hint = "Compose UI render time is not measured by the engine",
            )
            MetricRow("Generated tokens", if (sessionAvailable) inference?.generatedTokens?.toString() ?: "N/A" else "N/A")
            MetricRow(
                "Context",
                if (sessionAvailable) "${inference?.contextUsed ?: 0} / ${inference?.contextLimit ?: 0}" else "N/A",
            )
            MetricRow(
                "Configured workers",
                if (sessionAvailable) inference?.activeWorkers?.toString() ?: "N/A" else "N/A",
                hint = "active_workers reports the session's configured worker count; per-worker activity is not sampled on Android",
            )
        }

        SectionCard("Execution provenance (what really ran)") {
            val provenance = snapshot?.provenance ?: ExecutionProvenance()
            MetricRow("Requested backend", provenance.requestedBackendText())
            MetricRow("Effective backend", provenance.effectiveBackendText())
            MetricRow(
                "Device class",
                provenance.deviceClassText(),
                hint = "adapter device_class(); never inferred from a backend name",
            )
            MetricRow("Accelerator ops", provenance.acceleratorOpsText())
            MetricRow(
                "CPU ops",
                provenance.cpuOpsText(),
                hint = "includes operators planned for the CPU; only fallback ops are counted as fallbacks",
            )
            MetricRow("Fallback ops", provenance.fallbackOpsText())
            MetricRow("Last fallback reason", provenance.lastFallbackReasonText())
            backendMismatchText(provenance)?.let { message ->
                Text(
                    message,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.amber,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
            if (!provenance.present) {
                Text(
                    "execution_provenance was not reported by the native library or saved record; values are shown as unknown rather than assumed.",
                    style = MaterialTheme.typography.labelSmall,
                    color = palette.metadata,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }

        SectionCard("Decode throughput sparkline") {
            Sparkline(
                values = system.decodeHistory,
                label = "Decode throughput",
                modifier = Modifier.padding(vertical = 2.dp),
            )
            val latest = system.decodeHistory.lastOrNull()
            Text(
                if (latest != null) {
                    "${system.decodeHistory.size} measured sample(s) · latest ${fmtOpt(latest)} tok/s"
                } else {
                    "No measured samples yet — the graph is empty until tokens have actually been generated."
                },
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                modifier = Modifier.padding(top = 4.dp),
            )
        }

        SectionCard("Memory breakdown (engine-managed)") {
            MetricRow(
                "Engine heap current (CountingAlloc)",
                fmtOptLong(memory?.engineCurrentBytes),
                hint = "Shared CountingAlloc metric, comparable with bare metal",
            )
            MetricRow(
                "Engine heap peak (CountingAlloc)",
                fmtOptLong(memory?.enginePeakBytes),
            )
            MetricRow("Resident weights", fmtOptLong(memory?.weightsBytes))
            MetricRow("KV cache", fmtOptLong(memory?.kvCacheBytes))
            MetricRow("Activation / scratch", fmtOptLong(memory?.scratchBytes))
            MetricRow("Framebuffer", fmtOptLong(memory?.framebufferBytes))
            MetricRow("Kernel / runtime", fmtOptLong(memory?.kernelRuntimeBytes))
            MetricRow("Firmware reserved", fmtOptLong(memory?.firmwareReservedBytes))
            MetricRow("Heap free", fmtOptLong(memory?.heapFreeBytes))
            MetricRow("Heap total", fmtOptLong(memory?.heapTotalBytes))
            Text(
                "Fields not exposed by Android stay N/A. Storage/expert-cache metrics are future metrics and are not shown until measured.",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                modifier = Modifier.padding(top = 4.dp),
            )
        }

        SectionCard("Android process memory (separate)") {
            MetricRow(
                "process RSS (not comparable)",
                fmtOptLong(system.processRssBytes),
                hint = "Android process resident set; shown separately and not comparable with the engine CountingAlloc metrics above.",
            )
        }

        SectionCard("Thermal & per-core frequency") {
            MetricRow(
                "Thermal status",
                thermalStatusLabel(system.thermalStatus),
                hint = "Android PowerManager.getCurrentThermalStatus() when available; N/A otherwise",
            )
            MetricRow(
                "Battery temperature",
                formatMillisC(system.batteryTempMc),
                hint = "Platform-supplied supplementary reading (BatteryManager), not a calibrated CPU sensor",
            )
            val cpus = snapshot?.cpus.orEmpty()
            if (cpus.isEmpty()) {
                MetricRow("CPU frequencies", "N/A", hint = "cpufreq sysfs not readable")
            } else {
                cpus.forEach { core ->
                    val policy = core.policy ?: "policy N/A"
                    val display = cpuFrequencyDisplay(core.curKhz, isEmulator)
                    MetricRow(
                        "CPU ${core.id} · $policy" + if (!core.online) " (offline)" else "",
                        display.value,
                        hint = display.reason,
                    )
                }
            }
            Text(
                "Frequency readings are read-only from /sys/devices/system/cpu/*/cpufreq/scaling_cur_freq; governors are never changed. " +
                    "Emulator sysfs values are synthetic and shown as N/A; readings below 100 MHz are treated as implausible N/A.",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                modifier = Modifier.padding(top = 4.dp),
            )
        }

        SectionCard("Worker configuration") {
            MetricRow(
                "Session configured workers",
                if (active) snapshot?.workers?.toString() ?: "N/A" else "N/A",
                hint = "worker count the active session was created with",
            )
            MetricRow("Configured workers (settings)", settings.workers.toString())
            MetricRow("Active backend", if (active) snapshot?.backend?.ifEmpty { "N/A" } ?: "N/A" else "N/A")
            MetricRow("Configured backend", settings.backend)
            MetricRow(
                "Session context",
                if (active) "${snapshot?.contextLen ?: 0} tokens" else "N/A",
            )
            MetricRow("Configured context", settings.contextLen.toString())
            MetricRow("Model", state.chat.selectedModel ?: "N/A")
            MetricRow(
                "Session rebuild needed",
                if (state.chat.sessionRebuildNeeded) "yes" else if (state.chat.sessionReady) "no" else "N/A",
            )
        }
    }
}
