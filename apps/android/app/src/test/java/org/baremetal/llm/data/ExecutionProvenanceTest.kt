package org.baremetal.llm.data

import org.junit.Assert.assertNotNull
import org.baremetal.llm.model.ExecutionProvenance
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ExecutionProvenanceTest {
    private fun parseCsvLine(line: String): List<String> {
        val fields = mutableListOf<String>()
        val current = StringBuilder()
        var quoted = false
        var i = 0
        while (i < line.length) {
            val ch = line[i]
            if (quoted) {
                if (ch == '"') {
                    if (i + 1 < line.length && line[i + 1] == '"') {
                        current.append('"')
                        i++
                    } else {
                        quoted = false
                    }
                } else {
                    current.append(ch)
                }
            } else {
                when (ch) {
                    '"' -> quoted = true
                    ',' -> {
                        fields += current.toString()
                        current.clear()
                    }
                    else -> current.append(ch)
                }
            }
            i++
        }
        fields += current.toString()
        return fields
    }

    private fun telemetryWithProvenance(provenance: String): String = """
        {
          "session_active": true,
          "backend": "ounpu",
          "workers": 4,
          "position": 2,
          "context_len": 512,
          "inference": {"decode_tok_s": 12.5},
          "memory": {"weights_bytes": 1024},
          "cpus": [],
          "execution_provenance": $provenance
        }
    """.trimIndent()

    @Test
    fun parsesAcceleratorSessionProvenance() {
        val snapshot = parseTelemetry(
            telemetryWithProvenance(
                """
                {
                  "requested_backend": "ounpu",
                  "effective_backend": "ounpu",
                  "accelerator_device_class": "dsp",
                  "accelerator_ops": 37,
                  "cpu_ops": 11,
                  "fallback_ops": 0,
                  "last_fallback_reason": null
                }
                """.trimIndent(),
            ),
        )
        val provenance = snapshot.provenance
        assertTrue(provenance.present)
        assertEquals("ounpu", provenance.requestedBackendText())
        assertEquals("ounpu", provenance.effectiveBackendText())
        assertEquals("dsp", provenance.deviceClassText())
        assertEquals("37", provenance.acceleratorOpsText())
        assertEquals("11", provenance.cpuOpsText())
        assertEquals("0", provenance.fallbackOpsText())
        assertEquals("none", provenance.lastFallbackReasonText())
        assertNull(backendMismatchText(provenance))
    }

    @Test
    fun cpuOnlyPlacementOfOunpuRequestIsShownAsCpuAndMismatchInWords() {
        val json = telemetryWithProvenance(
            """
            {
              "requested_backend": "ounpu",
              "effective_backend": "aarch64-neon-dotprod",
              "accelerator_device_class": "cpu",
              "accelerator_ops": 0,
              "cpu_ops": 42,
              "fallback_ops": 0,
              "last_fallback_reason": null
            }
            """.trimIndent(),
        )
        val provenance = parseTelemetry(json).provenance
        assertTrue(provenance.present)
        assertEquals("ounpu", provenance.requestedBackendText())
        assertEquals("aarch64-neon-dotprod", provenance.effectiveBackendText())
        assertEquals("cpu", provenance.deviceClassText())
        assertFalse(provenance.deviceClassText().contains("GPU", ignoreCase = true))
        assertFalse(provenance.deviceClassText().contains("NPU", ignoreCase = true))
        assertEquals("0", provenance.acceleratorOpsText())
        assertEquals("42", provenance.cpuOpsText())
        assertEquals("0", provenance.fallbackOpsText())
        val mismatch = backendMismatchText(provenance)
        assertTrue(mismatch != null && mismatch.contains("differs"))
        assertTrue(mismatch!!.contains("ounpu"))
        assertTrue(mismatch.contains("aarch64-neon-dotprod"))
        assertTrue(mismatch.contains("ran on"))
    }

    @Test
    fun fallbackKeepsTypedReasonAndCounts() {
        val provenance = parseExecutionProvenance(
            JSONObject(
                """
                {
                  "backend": "ounpu",
                  "execution_provenance": {
                    "requested_backend": "ounpu",
                    "effective_backend": "ounpu",
                    "accelerator_device_class": "cpu",
                    "accelerator_ops": 5,
                    "cpu_ops": 10,
                    "fallback_ops": 3,
                    "last_fallback_reason": "submission_rejected"
                  }
                }
                """.trimIndent(),
            ),
        )
        assertTrue(provenance.present)
        assertEquals("submission_rejected", provenance.lastFallbackReasonText())
        assertEquals("5", provenance.acceleratorOpsText())
        assertEquals("10", provenance.cpuOpsText())
        assertEquals("3", provenance.fallbackOpsText())
        assertEquals("cpu", provenance.deviceClassText())
    }

    @Test
    fun missingObjectParsesAsUnknownNotDefaultBackend() {
        val legacyTelemetry = """
            {
              "session_active": true,
              "backend": "ounpu",
              "workers": 4,
              "context_len": 512,
              "inference": {},
              "memory": {},
              "cpus": []
            }
        """.trimIndent()
        val provenance = parseTelemetry(legacyTelemetry).provenance
        assertFalse(provenance.present)
        assertEquals(ExecutionProvenance(), provenance)
        assertEquals(UNKNOWN_PROVENANCE, provenance.requestedBackendText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.effectiveBackendText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.deviceClassText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.acceleratorOpsText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.cpuOpsText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.fallbackOpsText())
        assertEquals(UNKNOWN_PROVENANCE, provenance.lastFallbackReasonText())
        assertFalse(provenance.requestedBackendText() == "ounpu" || provenance.effectiveBackendText() == "ounpu")
        assertNull(backendMismatchText(provenance))
    }

    @Test
    fun oldHistoryRecordAndCsvShowUnknownProvenance() {
        val record = """
            {
              "schema_version": 2,
              "device": "test",
              "backend": "aarch64",
              "quantization": "Q4_0",
              "evidence": "host",
              "config": {"prompt_tokens": [1, 2], "output_tokens": 1},
              "runs": [{"prefill_ns": 1000, "ttft_ns": 2000000, "token_latencies_ns": [100]}]
            }
        """.trimIndent()
        val entry = parseHistoryEntry("benchmark-1", 1L, record, null)
        assertFalse(entry.provenance.present)
        assertEquals(UNKNOWN_PROVENANCE, entry.provenance.requestedBackendText())
        assertEquals(UNKNOWN_PROVENANCE, entry.provenance.effectiveBackendText())
        assertEquals(UNKNOWN_PROVENANCE, entry.provenance.deviceClassText())
        assertEquals(UNKNOWN_PROVENANCE, entry.provenance.lastFallbackReasonText())

        val lines = buildCsv(entry).trim().split('\n')
        val headers = parseCsvLine(lines[0])
        val values = parseCsvLine(lines[1])
        assertEquals(headers.size, values.size)
        val requestedIndex = headers.indexOf("requested_backend")
        assertTrue(requestedIndex >= 0)
        assertEquals(UNKNOWN_PROVENANCE, values[requestedIndex])
        assertEquals(UNKNOWN_PROVENANCE, values[headers.indexOf("effective_backend")])
        assertEquals(UNKNOWN_PROVENANCE, values[headers.indexOf("accelerator_device_class")])
        assertEquals(UNKNOWN_PROVENANCE, values[headers.indexOf("last_fallback_reason")])
    }

    @Test
    fun unknownDeviceClassStringIsNeverGpuOrNpu() {
        assertEquals(UNKNOWN_PROVENANCE, deviceClassText("npu"))
        assertEquals(UNKNOWN_PROVENANCE, deviceClassText("neural-engine"))
        assertEquals(UNKNOWN_PROVENANCE, deviceClassText(null))
        val provenance = parseExecutionProvenance(
            JSONObject(
                """
                {
                  "execution_provenance": {
                    "requested_backend": "ounpu",
                    "effective_backend": "ounpu",
                    "accelerator_device_class": "tpu",
                    "accelerator_ops": 1,
                    "cpu_ops": 0,
                    "fallback_ops": 0,
                    "last_fallback_reason": null
                  }
                }
                """.trimIndent(),
            ),
        )
        assertEquals(UNKNOWN_PROVENANCE, provenance.deviceClassText())
        assertEquals("cpu", deviceClassText("cpu"))
    }

    @Test
    fun historyEntryAndCsvCarryKnownProvenance() {
        val record = """
            {
              "schema_version": 2,
              "device": "test",
              "backend": "aarch64-neon-dotprod",
              "quantization": "Q4_0",
              "evidence": "host",
              "config": {"prompt_tokens": [1, 2], "output_tokens": 1},
              "runs": [{"prefill_ns": 1000, "ttft_ns": 2000000, "token_latencies_ns": [100]}],
              "execution_provenance": {
                "requested_backend": "ounpu",
                "effective_backend": "aarch64-neon-dotprod",
                "accelerator_device_class": "cpu",
                "accelerator_ops": 0,
                "cpu_ops": 9,
                "fallback_ops": 0,
                "last_fallback_reason": null
              }
            }
        """.trimIndent()
        val entry = parseHistoryEntry("benchmark-1", 1L, record, null)
        assertTrue(entry.provenance.present)
        assertEquals("ounpu", entry.provenance.requestedBackendText())
        assertEquals("aarch64-neon-dotprod", entry.provenance.effectiveBackendText())
        assertEquals("cpu", entry.provenance.deviceClassText())
        val lines = buildCsv(entry).trim().split('\n')
        val headers = parseCsvLine(lines[0])
        val values = parseCsvLine(lines[1])
        assertEquals("ounpu", values[headers.indexOf("requested_backend")])
        assertEquals("cpu", values[headers.indexOf("accelerator_device_class")])
        assertEquals("9", values[headers.indexOf("cpu_ops")])
        assertEquals("none", values[headers.indexOf("last_fallback_reason")])
    }

    @Test
    fun cpuVariantNameIsNotAMismatch() {
        val of = { requested: String, effective: String ->
            backendMismatchText(
                ExecutionProvenance(present = true, requestedBackend = requested, effectiveBackend = effective),
            )
        }
        assertNull(of("aarch64", "aarch64-neon-dotprod-fp16"))
        assertNotNull(of("ounpu", "aarch64-neon-dotprod-fp16"))
        assertNotNull(of("aarch64", "scalar"))
    }
}
