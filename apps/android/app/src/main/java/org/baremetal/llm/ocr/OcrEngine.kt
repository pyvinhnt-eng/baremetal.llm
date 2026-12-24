package org.baremetal.llm.ocr

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import com.googlecode.tesseract.android.TessBaseAPI
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Offline text recognition with Tesseract. The language data
 * (tessdata_fast `vie` and `eng`) ships in the APK's assets and is copied to
 * app storage on first use; nothing leaves the phone.
 */
class OcrEngine(context: Context) {
    private val appContext = context.applicationContext
    private val root = File(appContext.filesDir, "tesseract")
    private val lock = Mutex()
    private var api: TessBaseAPI? = null
    private var apiLanguage: String? = null

    /** Reads the text in the image at [uri]. [language] is a Tesseract code: "vie" or "eng". */
    suspend fun recognize(uri: Uri, language: String): String = withContext(Dispatchers.Default) {
        val bitmap = loadBitmap(uri)
        try {
            read(bitmap, language)
        } finally {
            bitmap.recycle()
        }
    }

    /** Reads the text in [bitmap] (for example a framed camera shot). The caller keeps [bitmap]. */
    suspend fun recognize(bitmap: Bitmap, language: String): String = withContext(Dispatchers.Default) {
        val longSide = maxOf(bitmap.width, bitmap.height)
        val input = if (longSide > MAX_SIDE) {
            val scale = MAX_SIDE.toFloat() / longSide
            Bitmap.createScaledBitmap(bitmap, (bitmap.width * scale).toInt().coerceAtLeast(1), (bitmap.height * scale).toInt().coerceAtLeast(1), true)
        } else {
            bitmap
        }
        try {
            read(input, language)
        } finally {
            if (input !== bitmap) input.recycle()
        }
    }

    private suspend fun read(bitmap: Bitmap, language: String): String = lock.withLock {
        val tess = engineFor(language)
        tess.setImage(bitmap)
        val text = tess.utF8Text.orEmpty()
        tess.clear()
        tidy(text)
    }

    fun close() {
        api?.recycle()
        api = null
        apiLanguage = null
    }

    private fun engineFor(language: String): TessBaseAPI {
        api?.let { if (apiLanguage == language) return it }
        close()
        installData(language)
        val tess = TessBaseAPI()
        if (!tess.init(root.absolutePath, language, TessBaseAPI.OEM_LSTM_ONLY)) {
            tess.recycle()
            throw IllegalStateException("Tesseract could not load the \"$language\" language data.")
        }
        tess.pageSegMode = TessBaseAPI.PageSegMode.PSM_AUTO
        api = tess
        apiLanguage = language
        return tess
    }

    private fun installData(language: String) {
        val dir = File(root, "tessdata").apply { mkdirs() }
        val target = File(dir, "$language.traineddata")
        val asset = "tessdata/$language.traineddata"
        val size = appContext.assets.openFd(asset).use { it.length }
        if (target.length() == size) return
        val tmp = File(dir, "$language.traineddata.tmp")
        appContext.assets.open(asset).use { input -> tmp.outputStream().use { input.copyTo(it) } }
        if (!tmp.renameTo(target)) {
            tmp.delete()
            throw IllegalStateException("Could not install the \"$language\" language data.")
        }
    }

    /**
     * Decodes [uri] as a software ARGB bitmap no larger than [MAX_SIDE] on its
     * long side, upright (EXIF rotation applied on Android 9+).
     */
    private fun loadBitmap(uri: Uri): Bitmap {
        val resolver = appContext.contentResolver
        if (Build.VERSION.SDK_INT >= 28) {
            val source = ImageDecoder.createSource(resolver, uri)
            return ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val w = info.size.width
                val h = info.size.height
                val scale = MAX_SIDE.toFloat() / maxOf(w, h)
                if (scale < 1f) decoder.setTargetSize((w * scale).toInt().coerceAtLeast(1), (h * scale).toInt().coerceAtLeast(1))
            }.let { if (it.config == Bitmap.Config.ARGB_8888) it else it.copy(Bitmap.Config.ARGB_8888, false).also { _ -> it.recycle() } }
        }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        resolver.openInputStream(uri).use { BitmapFactory.decodeStream(it, null, bounds) }
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= MAX_SIDE) sample *= 2
        val opts = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        return resolver.openInputStream(uri).use { BitmapFactory.decodeStream(it, null, opts) }
            ?: throw IllegalArgumentException("This file is not an image the phone can read.")
    }

    private fun tidy(text: String): String =
        text.lines()
            .map { it.trimEnd() }
            .joinToString("\n")
            .replace(Regex("\n{3,}"), "\n\n")
            .trim()

    companion object {
        /** Long side of the image given to Tesseract; enough for printed text, small enough for 2-3 GB phones. */
        const val MAX_SIDE = 2000

        /**
         * Focus measure of [bitmap]: the variance of the Laplacian of its grey
         * levels, computed on a copy at most 800 px on the long side. Higher is
         * sharper; text in focus is usually well above 100, a blurred shot well
         * below. A rough guide, not a guarantee.
         */
        fun sharpness(bitmap: Bitmap): Double {
            val longSide = maxOf(bitmap.width, bitmap.height)
            val small = if (longSide > 800) {
                val scale = 800f / longSide
                Bitmap.createScaledBitmap(bitmap, (bitmap.width * scale).toInt().coerceAtLeast(3), (bitmap.height * scale).toInt().coerceAtLeast(3), true)
            } else {
                bitmap
            }
            val w = small.width
            val h = small.height
            if (w < 3 || h < 3) return 0.0
            val pixels = IntArray(w * h)
            small.getPixels(pixels, 0, w, 0, 0, w, h)
            if (small !== bitmap) small.recycle()
            val grey = IntArray(w * h) { i ->
                val c = pixels[i]
                (((c shr 16) and 0xff) * 299 + ((c shr 8) and 0xff) * 587 + (c and 0xff) * 114) / 1000
            }
            var sum = 0.0
            var sumSq = 0.0
            var n = 0
            for (y in 1 until h - 1) {
                for (x in 1 until w - 1) {
                    val i = y * w + x
                    val lap = (grey[i - 1] + grey[i + 1] + grey[i - w] + grey[i + w] - 4 * grey[i]).toDouble()
                    sum += lap
                    sumSq += lap * lap
                    n++
                }
            }
            val mean = sum / n
            return sumSq / n - mean * mean
        }
    }
}
