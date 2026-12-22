package org.baremetal.llm.ui

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.baremetal.llm.AppViewModel
import java.util.Locale

fun fmtBytes(bytes: Long): String = when {
    bytes >= 1_000_000_000L -> String.format(Locale.US, "%.2f GB", bytes / 1e9)
    bytes >= 1_000_000L -> String.format(Locale.US, "%.1f MB", bytes / 1e6)
    bytes >= 1000L -> String.format(Locale.US, "%.1f kB", bytes / 1e3)
    else -> "$bytes B"
}

fun fmtSpeed(v: Double): String = if (!v.isFinite()) "N/A" else String.format(Locale.US, "%.2f", v)

fun queryDisplayName(context: Context, uri: Uri): String? = try {
    context.contentResolver.query(
        uri,
        arrayOf(OpenableColumns.DISPLAY_NAME),
        null,
        null,
        null,
    )?.use { cursor ->
        if (cursor.moveToFirst()) {
            val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (idx >= 0) cursor.getString(idx) else null
        } else {
            null
        }
    }
} catch (_: Throwable) {
    null
}

@Composable
fun ImportModelButton(vm: AppViewModel, enabled: Boolean = true) {
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            vm.importModel(uri, queryDisplayName(context, uri))
        }
    }
    OutlinedButton(
        onClick = { launcher.launch(arrayOf("*/*")) },
        enabled = enabled,
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
        modifier = Modifier
            .height(48.dp)
            .semantics { contentDescription = "Import GGUF model file" },
    ) {
        Text("Import model", style = MaterialTheme.typography.labelLarge)
    }
}

@Composable
fun StepperRow(
    label: String,
    value: String,
    onMinus: () -> Unit,
    onPlus: () -> Unit,
    enabled: Boolean = true,
    minusEnabled: Boolean = enabled,
    plusEnabled: Boolean = enabled,
    hint: String? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .semantics(mergeDescendants = false) { },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                label,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (hint != null) {
                Text(
                    hint,
                    style = MaterialTheme.typography.labelSmall,
                    color = LocalBmllmPalette.current.metadata,
                )
            }
        }
        OutlinedButton(
            onClick = onMinus,
            enabled = minusEnabled,
            contentPadding = PaddingValues(0.dp),
            modifier = Modifier
                .size(48.dp)
                .semantics { contentDescription = "Decrease $label" },
        ) { Text("−", style = MaterialTheme.typography.titleMedium) }
        Text(
            value,
            modifier = Modifier
                .widthIn(min = 64.dp)
                .padding(horizontal = 6.dp),
            style = MaterialTheme.typography.labelLarge,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        OutlinedButton(
            onClick = onPlus,
            enabled = plusEnabled,
            contentPadding = PaddingValues(0.dp),
            modifier = Modifier
                .size(48.dp)
                .semantics { contentDescription = "Increase $label" },
        ) { Text("+", style = MaterialTheme.typography.titleMedium) }
    }
}

@Composable
fun SectionCard(
    title: String,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val palette = LocalBmllmPalette.current
    Surface(
        color = palette.card,
        shape = RoundedCornerShape(4.dp),
        border = BorderStroke(1.dp, palette.border),
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Text(
                title.uppercase(Locale.US),
                style = MaterialTheme.typography.titleSmall,
                color = palette.primary,
                fontWeight = FontWeight.SemiBold,
            )
            Spacer(Modifier.height(6.dp))
            content()
        }
    }
}

@Composable
fun MetricRow(
    label: String,
    value: String,
    valueColor: Color? = null,
    hint: String? = null,
) {
    val palette = LocalBmllmPalette.current
    val resolvedColor = valueColor ?: if (value == "N/A") palette.metadata else MaterialTheme.colorScheme.onSurface
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .semantics(mergeDescendants = true) {
                contentDescription = "$label: $value" + (hint?.let { ", $it" } ?: "")
            },
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label,
                modifier = Modifier.weight(1f),
                style = MaterialTheme.typography.bodySmall,
                color = palette.metadata,
            )
            Text(
                value,
                style = MaterialTheme.typography.labelLarge,
                color = resolvedColor,
                textAlign = TextAlign.End,
            )
        }
        if (hint != null) {
            Text(
                hint,
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
            )
        }
    }
}

@Composable
fun StatusBadge(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
) {
    Surface(
        color = color.copy(alpha = 0.10f),
        border = BorderStroke(1.dp, color.copy(alpha = 0.45f)),
        shape = RoundedCornerShape(2.dp),
        modifier = modifier.semantics(mergeDescendants = true) {
            contentDescription = text
        },
    ) {
        Text(
            text,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
            style = MaterialTheme.typography.labelSmall,
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun ContextUsageBar(
    used: Int,
    limit: Int,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBmllmPalette.current
    val fraction = if (limit > 0) (used.toFloat() / limit).coerceIn(0f, 1f) else 0f
    val color = if (fraction >= 0.8f) palette.amber else palette.primary
    val percent = (fraction * 100).toInt()
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(6.dp)
            .border(1.dp, palette.border, RoundedCornerShape(1.dp))
            .clearAndSetSemantics {
                contentDescription = "Context used $used of $limit tokens, $percent percent"
            },
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth(fraction)
                .height(6.dp)
                .background(color),
        )
    }
}

@Composable
fun Sparkline(
    values: List<Double>,
    label: String,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBmllmPalette.current
    if (values.isEmpty()) {
        Box(
            modifier = modifier
                .fillMaxWidth()
                .height(96.dp)
                .border(1.dp, palette.border, RoundedCornerShape(2.dp))
                .clearAndSetSemantics {
                    contentDescription = "$label: N/A, no measured samples"
                },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                "N/A — no measured samples yet",
                style = MaterialTheme.typography.bodySmall,
                color = palette.metadata,
            )
        }
        return
    }
    val latest = values.last()
    val minValue = values.minOrNull() ?: latest
    val maxValue = values.maxOrNull() ?: latest
    val lo = if (maxValue > minValue) minValue else minValue * 0.9 - 1.0
    val hi = if (maxValue > minValue) maxValue else maxValue * 1.1 + 1.0
    val description = String.format(
        Locale.US,
        "%s sparkline, %d measured samples, latest %.2f, minimum %.2f, maximum %.2f",
        label,
        values.size,
        latest,
        minValue,
        maxValue,
    )
    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(96.dp)
            .border(1.dp, palette.border, RoundedCornerShape(2.dp))
            .padding(6.dp)
            .clearAndSetSemantics { contentDescription = description },
    ) {
        val stroke = 1.5.dp.toPx()
        val midY = size.height / 2f
        drawLine(
            color = palette.border,
            start = Offset(0f, midY),
            end = Offset(size.width, midY),
            strokeWidth = 1f,
        )
        val span = (hi - lo).takeIf { it > 0.0 } ?: 1.0
        val step = if (values.size > 1) size.width / (values.size - 1) else 0f
        var previous: Offset? = null
        values.forEachIndexed { index, value ->
            val x = if (values.size > 1) index * step else size.width / 2f
            val normalized = ((value - lo) / span).coerceIn(0.0, 1.0)
            val y = (size.height * (1.0 - normalized)).toFloat()
            val point = Offset(x.toFloat(), y)
            if (previous != null) {
                drawLine(
                    color = palette.primary,
                    start = previous!!,
                    end = point,
                    strokeWidth = stroke,
                    cap = StrokeCap.Round,
                )
            }
            previous = point
        }
        val lastPoint = previous
        if (lastPoint != null) {
            drawCircle(color = palette.primary, radius = stroke * 1.6f, center = lastPoint)
        }
    }
}

@Composable
fun ErrorBanner(message: String, onDismiss: () -> Unit) {
    val palette = LocalBmllmPalette.current
    Surface(
        color = MaterialTheme.colorScheme.errorContainer,
        border = BorderStroke(1.dp, palette.error.copy(alpha = 0.6f)),
        shape = RoundedCornerShape(3.dp),
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                message,
                color = MaterialTheme.colorScheme.onErrorContainer,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.weight(1f).padding(10.dp),
            )
            TextButton(
                onClick = onDismiss,
                modifier = Modifier.semantics { contentDescription = "Dismiss error" },
            ) { Text("Dismiss", color = palette.error) }
        }
    }
}

@Composable
fun WarningBanner(
    message: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    val palette = LocalBmllmPalette.current
    Surface(
        color = palette.amber.copy(alpha = 0.08f),
        border = BorderStroke(1.dp, palette.amber.copy(alpha = 0.5f)),
        shape = RoundedCornerShape(3.dp),
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                message,
                color = palette.amber,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.weight(1f),
            )
            if (actionLabel != null && onAction != null) {
                TextButton(
                    onClick = onAction,
                    modifier = Modifier.semantics { contentDescription = actionLabel },
                ) { Text(actionLabel, color = palette.amber, style = MaterialTheme.typography.labelLarge) }
            }
        }
    }
}

@Composable
fun InfoBanner(message: String) {
    val palette = LocalBmllmPalette.current
    Surface(
        color = palette.cardElevated,
        border = BorderStroke(1.dp, palette.border),
        shape = RoundedCornerShape(3.dp),
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
    ) {
        Text(
            message,
            modifier = Modifier.padding(10.dp),
            color = palette.metadata,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
