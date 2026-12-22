package org.baremetal.llm.engine

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import java.util.Locale

data class NativeBenchRequest(
    val contextLen: Int,
    val workers: Int,
    val backend: String,
    val promptTokens: Int,
    val outputTokens: Int,
    val warmupRuns: Int,
    val measuredRuns: Int,
    val temperature: Float,
    val topK: Int,
    val topP: Float,
    val seed: Long,
    val stopAtEos: Boolean,
)

/**
 * Shared metadata/thermal helpers and the single JNI call into
 * `platform/android`'s headless benchmark adapter. Used by the UI
 * (`AppViewModel`) and by the instrumentation entry point.
 */
object BenchRunner {
    fun isEmulator(): Boolean {
        val fp = Build.FINGERPRINT.lowercase(Locale.US)
        val model = Build.MODEL.lowercase(Locale.US)
        val product = Build.PRODUCT.lowercase(Locale.US)
        val hardware = Build.HARDWARE.lowercase(Locale.US)
        val device = Build.DEVICE.lowercase(Locale.US)
        return fp.startsWith("generic") ||
            fp.contains("emulator") ||
            model.contains("emulator") ||
            model.contains("sdk_gphone") ||
            product.contains("sdk") ||
            product.contains("emulator") ||
            hardware.contains("goldfish") ||
            hardware.contains("ranchu") ||
            hardware.contains("qemu") ||
            device.contains("generic")
    }

    fun deviceLabel(): String = "${Build.MANUFACTURER} ${Build.MODEL}".trim()

    fun hardwareVariant(): String = "${Build.DEVICE}/${Build.HARDWARE}/${Build.BOARD}"

    fun systemAvailableBytes(context: Context): Long = try {
        val am = context.getSystemService(ActivityManager::class.java)
        val info = ActivityManager.MemoryInfo()
        am.getMemoryInfo(info)
        info.availMem
    } catch (_: Throwable) {
        -1L
    }

    fun thermalStatus(context: Context): Int {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return -1
        return try {
            val pm = context.getSystemService(PowerManager::class.java)
            pm.currentThermalStatus
        } catch (_: Throwable) {
            -1
        }
    }

    fun batteryTempMillicelsius(context: Context): Int = try {
        val intent = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val tenths = intent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, -1) ?: -1
        if (tenths < 0) -1 else tenths * 100
    } catch (_: Throwable) {
        -1
    }

    fun run(context: Context, modelHandle: Long, req: NativeBenchRequest): String {
        val emulator = isEmulator()
        val thermalProvider = object : NativeBridge.ThermalProvider {
            override fun batteryTempMillicelsius(): Int =
                BenchRunner.batteryTempMillicelsius(context)
        }
        return NativeBridge.nativeRunBenchmark(
            modelHandle,
            req.contextLen,
            req.workers.coerceAtLeast(1),
            req.backend,
            req.promptTokens,
            req.outputTokens,
            req.warmupRuns,
            req.measuredRuns,
            req.temperature,
            req.topK,
            req.topP,
            req.seed,
            req.stopAtEos,
            thermalProvider,
            if (emulator) "android-emulator" else deviceLabel(),
            hardwareVariant(),
            Build.FINGERPRINT,
            emulator,
            systemAvailableBytes(context),
        )
    }
}
