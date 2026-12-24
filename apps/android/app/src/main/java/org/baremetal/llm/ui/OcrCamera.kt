package org.baremetal.llm.ui

import android.graphics.Bitmap
import android.graphics.Matrix
import android.util.Size
import android.view.Surface
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.FocusMeteringAction
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.AspectRatioStrategy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size as GeoSize
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.baremetal.llm.ocr.OcrEngine
import java.util.Locale
import java.util.concurrent.TimeUnit

/** Size of the framing guide as fractions of the preview's width and height. */
private enum class FrameShape(val label: String, val width: Float, val height: Float) {
    LINE("Khung: dòng", 0.90f, 0.14f),
    PARAGRAPH("Khung: đoạn", 0.90f, 0.32f),
    PAGE("Khung: trang", 0.90f, 0.62f),
}

/** The guide's rectangle in a preview of [view] size; centred a little above the middle. */
private fun frameRect(view: IntSize, shape: FrameShape): Rect {
    val w = view.width * shape.width
    val h = view.height * shape.height
    val cx = view.width / 2f
    val cy = view.height * 0.42f
    val top = (cy - h / 2).coerceAtLeast(view.height * 0.08f)
    return Rect(cx - w / 2, top, cx + w / 2, top + h)
}

/** Sharpness verdict shown on the review screen; thresholds from [OcrEngine.sharpness]. */
private fun sharpnessVerdict(score: Double): Pair<String, Color> = when {
    score >= 150 -> "Rõ nét" to Color(0xFF7BC8A4)
    score >= 60 -> "Hơi mờ: chữ nhỏ có thể bị đọc sai, nên chụp lại" to Color(0xFFE6B450)
    else -> "Mờ: nên chụp lại (giữ máy chắc, chạm vào chữ để lấy nét)" to Color(0xFFE0706B)
}

/**
 * Full-screen camera for reading text: a framing guide the user fits the text
 * into, tap-to-focus, an optional torch, and a review of the cropped shot with
 * a sharpness check before it is used. [onPicture] gets the cropped image.
 */
@Composable
fun OcrCameraDialog(onCancel: () -> Unit, onPicture: (Bitmap) -> Unit) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    val previewView = remember {
        PreviewView(context).apply {
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
            scaleType = PreviewView.ScaleType.FILL_CENTER
        }
    }
    var viewSize by remember { mutableStateOf(IntSize.Zero) }
    var shapeIndex by remember { mutableIntStateOf(FrameShape.PARAGRAPH.ordinal) }
    val shape = FrameShape.entries[shapeIndex]
    var camera by remember { mutableStateOf<Camera?>(null) }
    var capture by remember { mutableStateOf<ImageCapture?>(null) }
    var torch by remember { mutableStateOf(false) }
    var focusAt by remember { mutableStateOf<Offset?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var shot by remember { mutableStateOf<Bitmap?>(null) }
    var score by remember { mutableStateOf<Double?>(null) }

    fun focus(x: Float, y: Float) {
        val cam = camera ?: return
        val point = previewView.meteringPointFactory.createPoint(x, y)
        val action = FocusMeteringAction.Builder(point, FocusMeteringAction.FLAG_AF or FocusMeteringAction.FLAG_AE)
            .setAutoCancelDuration(4, TimeUnit.SECONDS)
            .build()
        runCatching { cam.cameraControl.startFocusAndMetering(action) }
        focusAt = Offset(x, y)
    }

    DisposableEffect(lifecycleOwner) {
        val future = ProcessCameraProvider.getInstance(context)
        var provider: ProcessCameraProvider? = null
        future.addListener({
            try {
                val p = future.get()
                provider = p
                // 4:3 at about 2 MP: the whole sensor view, enough detail for
                // printed text, and small enough for a 2-3 GB phone.
                val selector = ResolutionSelector.Builder()
                    .setAspectRatioStrategy(AspectRatioStrategy.RATIO_4_3_FALLBACK_AUTO_STRATEGY)
                    .setResolutionStrategy(
                        ResolutionStrategy(Size(1920, 1440), ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER),
                    )
                    .build()
                val preview = Preview.Builder().setResolutionSelector(selector).build()
                preview.setSurfaceProvider(previewView.surfaceProvider)
                val imageCapture = ImageCapture.Builder()
                    .setResolutionSelector(selector)
                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MAXIMIZE_QUALITY)
                    .build()
                p.unbindAll()
                camera = p.bindToLifecycle(lifecycleOwner, CameraSelector.DEFAULT_BACK_CAMERA, preview, imageCapture)
                capture = imageCapture
            } catch (e: Exception) {
                error = "Không mở được camera: ${e.message ?: e.javaClass.simpleName}"
            }
        }, ContextCompat.getMainExecutor(context))
        onDispose {
            runCatching { camera?.cameraControl?.enableTorch(false) }
            provider?.unbindAll()
        }
    }

    // Focus on the guide once the camera runs, so the first shot is sharp.
    LaunchedEffect(camera, viewSize, shapeIndex) {
        if (camera != null && viewSize != IntSize.Zero) {
            delay(400)
            val r = frameRect(viewSize, shape)
            focus(r.center.x, r.center.y)
        }
    }
    LaunchedEffect(focusAt) {
        if (focusAt != null) {
            delay(1200)
            focusAt = null
        }
    }
    LaunchedEffect(shot) {
        val bmp = shot
        score = null
        if (bmp != null) score = withContext(Dispatchers.Default) { OcrEngine.sharpness(bmp) }
    }

    fun takePicture() {
        val ic = capture ?: return
        if (busy || viewSize == IntSize.Zero) return
        busy = true
        val frame = frameRect(viewSize, shape)
        val view = viewSize
        ic.targetRotation = previewView.display?.rotation ?: Surface.ROTATION_0
        ic.takePicture(
            ContextCompat.getMainExecutor(context),
            object : ImageCapture.OnImageCapturedCallback() {
                override fun onCaptureSuccess(image: ImageProxy) {
                    scope.launch {
                        try {
                            shot = withContext(Dispatchers.Default) { cropToFrame(image, view, frame) }
                        } catch (e: Exception) {
                            error = "Không xử lý được ảnh: ${e.message ?: e.javaClass.simpleName}"
                        } catch (e: OutOfMemoryError) {
                            error = "Không đủ bộ nhớ để xử lý ảnh."
                        } finally {
                            busy = false
                        }
                    }
                }

                override fun onError(exception: ImageCaptureException) {
                    busy = false
                    error = "Chụp không thành công: ${exception.message ?: exception.imageCaptureError}"
                }
            },
        )
    }

    Dialog(
        onDismissRequest = { if (shot != null) shot = null else onCancel() },
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Box(modifier = Modifier.fillMaxSize().background(Color.Black)) {
            val review = shot
            if (review == null) {
                AndroidView(
                    factory = { previewView },
                    modifier = Modifier
                        .fillMaxSize()
                        .onSizeChanged { viewSize = it },
                )
                // Dim everything outside the guide; tap anywhere to focus there.
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(Unit) { detectTapGestures { focus(it.x, it.y) } }
                        .semantics { contentDescription = "Camera preview. Tap to focus." },
                ) {
                    if (viewSize == IntSize.Zero) return@Canvas
                    val r = frameRect(viewSize, shape)
                    val scrim = Color.Black.copy(alpha = 0.55f)
                    drawRect(scrim, Offset.Zero, GeoSize(size.width, r.top))
                    drawRect(scrim, Offset(0f, r.bottom), GeoSize(size.width, size.height - r.bottom))
                    drawRect(scrim, Offset(0f, r.top), GeoSize(r.left, r.height))
                    drawRect(scrim, Offset(r.right, r.top), GeoSize(size.width - r.right, r.height))
                    drawRoundRect(
                        Color.White,
                        r.topLeft,
                        r.size,
                        CornerRadius(8.dp.toPx()),
                        style = Stroke(2.dp.toPx()),
                    )
                    val c = 28.dp.toPx()
                    val t = 5.dp.toPx()
                    val green = Color(0xFF7BC8A4)
                    listOf(r.topLeft, Offset(r.right, r.top), Offset(r.left, r.bottom), Offset(r.right, r.bottom))
                        .forEachIndexed { i, p ->
                            val dx = if (i % 2 == 0) 1f else -1f
                            val dy = if (i < 2) 1f else -1f
                            drawLine(green, p, Offset(p.x + dx * c, p.y), t)
                            drawLine(green, p, Offset(p.x, p.y + dy * c), t)
                        }
                    focusAt?.let { drawCircle(Color.White, 34.dp.toPx(), it, style = Stroke(2.dp.toPx())) }
                }
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(onClick = onCancel) { Text("Huỷ", color = Color.White) }
                    Spacer(Modifier.weight(1f))
                    OutlinedButton(onClick = { shapeIndex = (shapeIndex + 1) % FrameShape.entries.size }) {
                        Text(shape.label, color = Color.White)
                    }
                    if (camera?.cameraInfo?.hasFlashUnit() == true) {
                        OutlinedButton(onClick = {
                            torch = !torch
                            camera?.cameraControl?.enableTorch(torch)
                        }) { Text(if (torch) "Đèn: bật" else "Đèn: tắt", color = Color.White) }
                    }
                }
                Column(
                    modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        error ?: "Đưa phần chữ cần đọc vào trong khung. Chạm vào chữ để lấy nét.",
                        color = if (error != null) Color(0xFFE0706B) else Color.White,
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.padding(bottom = 12.dp),
                    )
                    Box(contentAlignment = Alignment.Center) {
                        Button(
                            onClick = { takePicture() },
                            enabled = capture != null && !busy,
                            shape = CircleShape,
                            modifier = Modifier
                                .size(76.dp)
                                .semantics { contentDescription = "Chụp" },
                        ) {}
                        if (busy) CircularProgressIndicator(modifier = Modifier.size(40.dp))
                    }
                }
            } else {
                ReviewShot(
                    bitmap = review,
                    score = score,
                    onRetake = { shot = null },
                    onUse = { onPicture(review) },
                )
            }
        }
    }
}

@Composable
private fun ReviewShot(bitmap: Bitmap, score: Double?, onRetake: () -> Unit, onUse: () -> Unit) {
    var zoom by remember { mutableFloatStateOf(1f) }
    var pan by remember { mutableStateOf(Offset.Zero) }
    val transform = rememberTransformableState { zoomChange, panChange, _ ->
        zoom = (zoom * zoomChange).coerceIn(1f, 6f)
        pan = if (zoom == 1f) Offset.Zero else pan + panChange
    }
    Column(modifier = Modifier.fillMaxSize().padding(12.dp)) {
        Text(
            "Xem lại ảnh (chụm hai ngón để phóng to, chạm đúp để thu lại)",
            color = Color.White,
            style = MaterialTheme.typography.titleSmall,
        )
        Spacer(Modifier.height(8.dp))
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(Color(0xFF111111))
                .pointerInput(Unit) {
                    detectTapGestures(onDoubleTap = {
                        zoom = 1f
                        pan = Offset.Zero
                    })
                }
                .transformable(transform),
            contentAlignment = Alignment.Center,
        ) {
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = "Ảnh vừa chụp, đã cắt theo khung",
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        scaleX = zoom
                        scaleY = zoom
                        translationX = pan.x
                        translationY = pan.y
                    },
            )
        }
        Spacer(Modifier.height(8.dp))
        if (score == null) {
            Text("Đang kiểm tra độ nét…", color = Color.White, style = MaterialTheme.typography.bodyMedium)
        } else {
            val (verdict, colour) = sharpnessVerdict(score)
            Text(verdict, color = colour, style = MaterialTheme.typography.bodyLarge)
            Text(
                "Điểm độ nét ${String.format(Locale.US, "%.0f", score)} · ${bitmap.width}×${bitmap.height} px",
                color = Color(0xFFAAAAAA),
                style = MaterialTheme.typography.labelSmall,
            )
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(onClick = onRetake, modifier = Modifier.weight(1f)) { Text("Chụp lại", color = Color.White) }
            Button(onClick = onUse, modifier = Modifier.weight(1f)) { Text("Dùng ảnh này") }
        }
    }
}

/**
 * Turns [image] upright and crops it to [frame], given in the coordinates of
 * a FILL_CENTER preview of [view] size, with a small margin since the preview
 * and the capture may frame the scene slightly differently. Closes [image].
 */
private fun cropToFrame(image: ImageProxy, view: IntSize, frame: Rect): Bitmap {
    val rotation = image.imageInfo.rotationDegrees
    val raw = try {
        image.toBitmap()
    } finally {
        image.close()
    }
    val upright = if (rotation != 0) {
        val m = Matrix().apply { postRotate(rotation.toFloat()) }
        Bitmap.createBitmap(raw, 0, 0, raw.width, raw.height, m, true).also { if (it !== raw) raw.recycle() }
    } else {
        raw
    }
    val bw = upright.width.toFloat()
    val bh = upright.height.toFloat()
    val scale = maxOf(view.width / bw, view.height / bh)
    val dx = (bw * scale - view.width) / 2f
    val dy = (bh * scale - view.height) / 2f
    val marginX = frame.width * 0.04f
    val marginY = frame.height * 0.06f
    val left = ((frame.left - marginX + dx) / scale).toInt().coerceIn(0, upright.width - 1)
    val top = ((frame.top - marginY + dy) / scale).toInt().coerceIn(0, upright.height - 1)
    val right = ((frame.right + marginX + dx) / scale).toInt().coerceIn(left + 1, upright.width)
    val bottom = ((frame.bottom + marginY + dy) / scale).toInt().coerceIn(top + 1, upright.height)
    val cropped = Bitmap.createBitmap(upright, left, top, right - left, bottom - top)
    if (cropped !== upright) upright.recycle()
    return if (cropped.config == Bitmap.Config.ARGB_8888) cropped else cropped.copy(Bitmap.Config.ARGB_8888, false)
}
