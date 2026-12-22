package org.baremetal.llm.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.baremetal.llm.AppViewModel
import org.baremetal.llm.data.acceleratorOpsText
import org.baremetal.llm.data.backendMismatchText
import org.baremetal.llm.data.cpuOpsText
import org.baremetal.llm.data.deviceClassText
import org.baremetal.llm.data.effectiveBackendText
import org.baremetal.llm.data.fallbackOpsText
import org.baremetal.llm.data.formatMillisC
import org.baremetal.llm.data.formatTimestamp
import org.baremetal.llm.data.fmtOpt
import org.baremetal.llm.data.isBackendSupported
import org.baremetal.llm.data.lastFallbackReasonText
import org.baremetal.llm.data.requestedBackendText
import org.baremetal.llm.data.thermalStatusName
import org.baremetal.llm.model.AppSettings
import org.baremetal.llm.model.AppUiState
import org.baremetal.llm.model.HistoryEntry
import java.util.Locale

@Composable
private fun ThermalSupplementary(entry: HistoryEntry) {
    Text(
        "Supplementary thermal data (Android APIs, not calibrated): " +
            "PowerManager thermal status start=${thermalStatusName(entry.thermalStatusStart)} " +
            "end=${thermalStatusName(entry.thermalStatusEnd)}; " +
            "BatteryManager sticky-intent battery temp " +
            "start=${formatMillisC(entry.batteryTempStartMc)} " +
            "end=${formatMillisC(entry.batteryTempEndMc)}",
        style = MaterialTheme.typography.bodySmall,
        color = LocalBmllmPalette.current.metadata,
    )
}

@Composable
private fun ResultSummary(entry: HistoryEntry) {
    val palette = LocalBmllmPalette.current
    MetricRow("Prefill (mean)", "${fmtOpt(entry.meanPrefillTokS)} tok/s")
    MetricRow("Decode (mean)", "${fmtOpt(entry.meanDecodeTokS)} tok/s")
    MetricRow("TTFT (mean)", "${fmtOpt(entry.meanTtftMs)} ms")
    MetricRow("Measured runs", entry.runsCount.toString())
    MetricRow("Backend", entry.backend)
    MetricRow("Requested backend", entry.provenance.requestedBackendText())
    MetricRow("Effective backend", entry.provenance.effectiveBackendText())
    MetricRow("Device class", entry.provenance.deviceClassText())
    MetricRow("Accelerator ops", entry.provenance.acceleratorOpsText())
    MetricRow("CPU ops", entry.provenance.cpuOpsText())
    MetricRow("Fallback ops", entry.provenance.fallbackOpsText())
    MetricRow("Last fallback reason", entry.provenance.lastFallbackReasonText())
    backendMismatchText(entry.provenance)?.let { message ->
        Text(message, style = MaterialTheme.typography.bodySmall, color = palette.amber)
    }
    MetricRow("Quantization", entry.quantization)
    MetricRow(
        "Device / evidence",
        "${entry.device} · ${entry.evidence}" + if (entry.isEmulator) " (emulator)" else "",
    )
    ThermalSupplementary(entry)
    Text(
        "Schema-v1 record persisted in app-private storage (${entry.fileName}.json).",
        style = MaterialTheme.typography.labelSmall,
        color = palette.metadata,
        modifier = Modifier.padding(top = 2.dp),
    )
}

@Composable
fun BenchmarkScreen(vm: AppViewModel, state: AppUiState, settings: AppSettings, modifier: Modifier) {
    val bench = state.bench
    val palette = LocalBmllmPalette.current
    val jsonExport = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/json"),
    ) { uri -> if (uri != null) vm.completeExport(uri) }
    val csvExport = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("text/csv"),
    ) { uri -> if (uri != null) vm.completeExport(uri) }

    val configError = when {
        settings.promptTokens + settings.outputTokens > settings.contextLen ->
            "Prompt tokens + output tokens (${settings.promptTokens + settings.outputTokens}) exceed context length (${settings.contextLen}). Adjust Benchmark/Settings before running."
        !isBackendSupported(settings.backend, state.backendCapabilities.backends) ->
            "Unsupported backend (supported: ${state.backendCapabilities.backends.joinToString(", ")})"
        else -> null
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text("Benchmark", style = MaterialTheme.typography.headlineSmall)
        Text(
            "Same BenchConfig semantics and schema v1 as bare metal via the shared benchmark crate through JNI. " +
                "Runs are headless (ui_enabled = false); the UI does not update during a run.",
            style = MaterialTheme.typography.bodySmall,
            color = palette.metadata,
        )
        Text(
            "Model: ${state.chat.selectedModel ?: "none"} · backend ${settings.backend}",
            style = MaterialTheme.typography.labelMedium,
            color = palette.primary,
            modifier = Modifier.padding(top = 2.dp),
        )

        SectionCard("Configuration") {
            val locked = bench.running
            StepperRow(
                "Prompt tokens",
                settings.promptTokens.toString(),
                { vm.updateSettings { it.copy(promptTokens = (it.promptTokens - 4).coerceAtLeast(1)) } },
                { vm.updateSettings { it.copy(promptTokens = (it.promptTokens + 4).coerceAtMost(2048)) } },
                enabled = !locked,
            )
            StepperRow(
                "Output tokens",
                settings.outputTokens.toString(),
                { vm.updateSettings { it.copy(outputTokens = (it.outputTokens - 8).coerceAtLeast(1)) } },
                { vm.updateSettings { it.copy(outputTokens = (it.outputTokens + 8).coerceAtMost(1024)) } },
                enabled = !locked,
            )
            StepperRow(
                "Context length",
                settings.contextLen.toString(),
                { vm.updateSettings { it.copy(contextLen = (it.contextLen - 128).coerceAtLeast(64)) } },
                { vm.updateSettings { it.copy(contextLen = (it.contextLen + 128).coerceAtMost(8192)) } },
                enabled = !locked,
            )
            StepperRow(
                "Workers",
                settings.workers.toString(),
                { vm.updateSettings { it.copy(workers = (it.workers - 1).coerceAtLeast(1)) } },
                { vm.updateSettings { it.copy(workers = (it.workers + 1).coerceAtMost(16)) } },
                enabled = !locked,
            )
            StepperRow(
                "Repetitions (measured runs)",
                settings.measuredRuns.toString(),
                { vm.updateSettings { it.copy(measuredRuns = (it.measuredRuns - 1).coerceAtLeast(1)) } },
                { vm.updateSettings { it.copy(measuredRuns = (it.measuredRuns + 1).coerceAtMost(50)) } },
                enabled = !locked,
            )
            StepperRow(
                "Warm-up runs",
                settings.warmupRuns.toString(),
                { vm.updateSettings { it.copy(warmupRuns = (it.warmupRuns - 1).coerceAtLeast(0)) } },
                { vm.updateSettings { it.copy(warmupRuns = (it.warmupRuns + 1).coerceAtMost(10)) } },
                enabled = !locked,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Stop at EOS (off = fixed work)",
                    modifier = Modifier.weight(1f),
                    style = MaterialTheme.typography.bodyMedium,
                )
                Switch(
                    checked = settings.stopAtEos,
                    onCheckedChange = { checked ->
                        vm.updateSettings { it.copy(stopAtEos = checked) }
                    },
                    enabled = !locked,
                    modifier = Modifier.semantics { contentDescription = "Stop at EOS toggle" },
                )
            }
            Text(
                "Sampling: temp ${String.format(Locale.US, "%.2f", settings.temperature)} · " +
                    "top-k ${settings.topK} · top-p ${String.format(Locale.US, "%.2f", settings.topP)} · " +
                    "seed ${settings.seed} (edit in Settings)",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                modifier = Modifier.padding(top = 2.dp),
            )
        }

        state.settingsError?.let { ErrorBanner(it, onDismiss = vm::dismissSettingsMessage) }
        state.settingsNotice?.let { WarningBanner(it) }
        configError?.let { WarningBanner(it) }

        Row(
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.padding(vertical = 4.dp),
        ) {
            Button(
                onClick = vm::runBenchmark,
                enabled = !bench.running && !state.chat.generating && !state.chat.loadingModel &&
                    state.chat.selectedModel != null && configError == null,
                modifier = Modifier.semantics { contentDescription = "Run benchmark" },
            ) { Text("Run benchmark") }
            OutlinedButton(
                onClick = vm::cancelBenchmark,
                enabled = bench.running,
                modifier = Modifier.semantics { contentDescription = "Cancel benchmark" },
            ) { Text("Cancel") }
        }
        if (bench.running) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                color = palette.primary,
                trackColor = palette.border,
            )
        }
        bench.status?.let {
            Text(it, style = MaterialTheme.typography.bodySmall, color = palette.primary)
        }
        bench.error?.let { error ->
            ErrorBanner(error, onDismiss = vm::dismissBenchError)
        }
        bench.exportMessage?.let {
            val failed = it.startsWith("Export failed")
            Text(
                it,
                style = MaterialTheme.typography.bodySmall,
                color = if (failed) palette.error else palette.primary,
                modifier = Modifier.padding(vertical = 2.dp),
            )
        }
        bench.lastEntry?.let { entry ->
            SectionCard("Last result") {
                Text(entry.summary, style = MaterialTheme.typography.bodySmall)
                ResultSummary(entry)
            }
        }

        Text(
            "Results history",
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 8.dp),
        )
        Text(
            "Persisted as schema-v1 JSON in app-private storage.",
            style = MaterialTheme.typography.labelSmall,
            color = palette.metadata,
        )
        if (bench.history.isEmpty()) {
            Text(
                "No benchmark results yet.",
                style = MaterialTheme.typography.bodySmall,
                color = palette.metadata,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        bench.history.forEach { entry ->
            val stamp = formatTimestamp(entry.timestampMs)
            SectionCard(stamp) {
                Text(entry.summary, style = MaterialTheme.typography.bodySmall)
                ResultSummary(entry)
                Spacer(Modifier.width(2.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = {
                            val name = vm.prepareExport(entry, csv = false)
                            jsonExport.launch(name)
                        },
                        modifier = Modifier.semantics {
                            contentDescription = "Export result from $stamp as JSON"
                        },
                    ) { Text("Export JSON") }
                    OutlinedButton(
                        onClick = {
                            val name = vm.prepareExport(entry, csv = true)
                            csvExport.launch(name)
                        },
                        modifier = Modifier.semantics {
                            contentDescription = "Export result from $stamp as CSV"
                        },
                    ) { Text("Export CSV") }
                }
            }
        }
        Text(
            "Export is user-initiated through the Storage Access Framework create-document picker; no storage permission is requested. " +
                "The written document is read back and verified byte-for-byte before success is shown. " +
                "JSON is the schema-v1 record returned by native; CSV has one row per measured run plus supplementary thermal columns.",
            style = MaterialTheme.typography.labelSmall,
            color = palette.metadata,
            modifier = Modifier.padding(top = 4.dp, bottom = 8.dp),
        )
    }
}
