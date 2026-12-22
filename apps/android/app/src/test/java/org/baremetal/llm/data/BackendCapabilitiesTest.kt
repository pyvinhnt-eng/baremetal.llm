package org.baremetal.llm.data

import org.baremetal.llm.model.AppSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BackendCapabilitiesTest {
    @Test
    fun parsesStandardCapabilities() {
        val caps = parseBackendCapabilities(
            """
            {"backends":["aarch64","scalar"],"accelerator_device_class":null}
            """.trimIndent(),
        )
        assertEquals(listOf("aarch64", "scalar"), caps.backends)
        assertNull(caps.acceleratorDeviceClass)
        assertFalse(caps.legacyLibrary)
    }

    @Test
    fun parsesOunpuCapabilitiesAndIgnoresDuplicates() {
        val caps = parseBackendCapabilities(
            """
            {
              "backends": ["aarch64", "scalar", "ounpu", "ounpu", ""],
              "accelerator_device_class": null,
              "future_field": true
            }
            """.trimIndent(),
        )
        assertEquals(listOf("aarch64", "scalar", "ounpu"), caps.backends)
        assertNull(caps.acceleratorDeviceClass)
        assertFalse(caps.legacyLibrary)
    }

    @Test
    fun missingBackendsOrDeviceClassStaysDefaultAndUnknown() {
        val missing = parseBackendCapabilities("{}")
        assertEquals(DEFAULT_BACKENDS, missing.backends)
        assertNull(missing.acceleratorDeviceClass)
        val empty = parseBackendCapabilities("{\"backends\":[]}")
        assertEquals(DEFAULT_BACKENDS, empty.backends)
        val cpu = parseBackendCapabilities(
            "{\"backends\":[\"aarch64\"],\"accelerator_device_class\":\"cpu\"}",
        )
        assertEquals(listOf("aarch64"), cpu.backends)
        assertEquals("cpu", cpu.acceleratorDeviceClass)
    }

    @Test
    fun oldLibraryWithoutNativeCallKeepsLegacyList() {
        val caps = loadBackendCapabilities {
            throw UnsatisfiedLinkError(
                "No implementation found for Java_org_baremetal_llm_engine_NativeBridge_nativeBackendCapabilities",
            )
        }
        assertEquals(listOf("aarch64", "scalar"), caps.backends)
        assertTrue(caps.legacyLibrary)
        assertFalse(caps.backends.contains("ounpu"))
    }

    @Test
    fun newerLibraryCapabilitiesAreParsedThroughTheQueryHelper() {
        val caps = loadBackendCapabilities {
            """{"backends":["aarch64","scalar","ounpu"],"accelerator_device_class":null}"""
        }
        assertEquals(listOf("aarch64", "scalar", "ounpu"), caps.backends)
        assertFalse(caps.legacyLibrary)
    }

    @Test
    fun unsupportedSavedChoiceFallsBackToDefaultWithVisibleMessage() {
        val selection = reconcileSavedBackend("ounpu", listOf("aarch64", "scalar"))
        assertEquals("aarch64", selection.backend)
        val message = selection.message
        assertNotNull(message)
        assertTrue(message!!.contains("ounpu"))
        assertTrue(message.contains("aarch64"))
        assertTrue(message.contains("not supported"))
    }

    @Test
    fun supportedSavedChoiceIsKeptWithoutMessage() {
        val selection = reconcileSavedBackend("ounpu", listOf("aarch64", "scalar", "ounpu"))
        assertEquals("ounpu", selection.backend)
        assertNull(selection.message)
    }

    @Test
    fun validationAndBenchmarkCheckUseTheSupportedList() {
        val base = AppSettings(backend = "ounpu")
        assertNotNull(validateSettings(base, null))
        assertNull(validateSettings(base, null, listOf("aarch64", "scalar", "ounpu")))
        assertNotNull(validateSettings(base.copy(backend = "neon"), null, listOf("aarch64", "scalar", "ounpu")))
        assertNull(validateSettings(AppSettings(backend = "scalar"), null, listOf("aarch64", "scalar")))
        assertTrue(isBackendSupported("ounpu", listOf("aarch64", "scalar", "ounpu")))
        assertFalse(isBackendSupported("ounpu", listOf("aarch64", "scalar")))
    }
}
