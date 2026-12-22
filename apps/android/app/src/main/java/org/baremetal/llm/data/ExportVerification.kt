package org.baremetal.llm.data

import android.content.ContentResolver
import android.net.Uri
import java.io.ByteArrayOutputStream

/**
 * Verifies an exported document by reading it back from the SAF URI and
 * comparing it byte-for-byte with the payload that was requested. Success is
 * only reported when verification passes.
 */
object ExportVerification {
    fun matches(expected: ByteArray, readBack: ByteArray?): Boolean =
        readBack != null && expected.contentEquals(readBack)

    fun readBack(resolver: ContentResolver, uri: Uri): ByteArray? = try {
        resolver.openInputStream(uri)?.use { input ->
            val out = ByteArrayOutputStream()
            val buf = ByteArray(8192)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                out.write(buf, 0, n)
            }
            out.toByteArray()
        }
    } catch (_: Throwable) {
        null
    }
}
