package org.baremetal.llm.data

import android.content.Context
import org.json.JSONObject
import org.baremetal.llm.model.ModelInfo
import org.baremetal.llm.model.ModelLicenseNotice

/**
 * Resolves a model licence for display after import. GGUF licence metadata is
 * preferred when present; otherwise the bundled known-model list is matched by
 * SHA-256. Unknown models are reported honestly as N/A (never invented).
 */
object ModelLicenses {
    fun resolve(context: Context, info: ModelInfo): ModelLicenseNotice {
        val embeddedName = info.licenseName?.takeIf { it.isNotBlank() }
        if (embeddedName != null) {
            return ModelLicenseNotice(
                fileName = info.name,
                sha256 = info.sha256,
                license = embeddedName,
                source = info.licenseLink,
                notice = "Licence read from the GGUF metadata (general.license / general.license.name" +
                    (if (info.licenseLink != null) "; link: ${info.licenseLink}" else "") + ").",
                embedded = true,
            )
        }
        val known = knownModel(context, info.sha256, info.name)
        if (known != null) return known
        val fallbackNotice = "This GGUF does not declare a licence in its metadata and its SHA-256 is not " +
            "in this app's known-model list. Verify the model's licence and provenance before use; " +
            "this APK does not redistribute model weights."
        return ModelLicenseNotice(
            fileName = info.name,
            sha256 = info.sha256,
            license = "N/A (not declared)",
            source = null,
            notice = fallbackNotice,
            embedded = false,
        )
    }

    private fun knownModel(context: Context, sha256: String?, fileName: String): ModelLicenseNotice? {
        if (sha256.isNullOrBlank()) return null
        return try {
            val text = context.assets.open("model-licenses.json").bufferedReader().use { it.readText() }
            val root = JSONObject(text)
            val models = root.optJSONArray("models") ?: return null
            for (i in 0 until models.length()) {
                val model = models.optJSONObject(i) ?: continue
                val hashes = model.optJSONArray("sha256") ?: continue
                var match = false
                for (j in 0 until hashes.length()) {
                    if (hashes.optString(j).equals(sha256, ignoreCase = true)) {
                        match = true
                        break
                    }
                }
                if (match) {
                    val knownName = model.optString("name", "model")
                    return ModelLicenseNotice(
                        fileName = fileName,
                        sha256 = sha256,
                        license = model.optString("license", "N/A"),
                        source = if (model.isNull("source")) null else model.optString("source"),
                        notice = "$knownName — ${model.optString("notice", "")}",
                        embedded = false,
                    )
                }
            }
            null
        } catch (_: Throwable) {
            null
        }
    }

    fun readAsset(context: Context, name: String): String = try {
        context.assets.open(name).bufferedReader().use { it.readText() }
    } catch (t: Throwable) {
        "Unable to read $name: ${t.message ?: t.javaClass.simpleName}"
    }
}
