package dev.litelink.android.ui.common

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudDownload
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.core.BatteryStyle
import kotlin.math.roundToInt
import dev.litelink.android.TransferProgress

/** Soft-Depth / Airy Bento card matching Stitch DESIGN.md (ambient shadow in Light, hairline tonal edge in Dark). */
@Composable
fun AiryCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 18.dp,
    content: @Composable ColumnScope.() -> Unit
) {
    val cs = MaterialTheme.colorScheme
    val isLight = cs.background.luminance() > 0.5f
    Card(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(cornerRadius),
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        border = BorderStroke(1.dp, cs.outlineVariant),
        elevation = CardDefaults.cardElevation(defaultElevation = if (isLight) 1.5.dp else 0.dp),
        content = content
    )
}

fun formatBytes(bytes: Long): String {
    if (bytes < 1024) return "$bytes B"
    val kb = bytes / 1024.0
    if (kb < 1024) return "%.1f KB".format(kb)
    val mb = kb / 1024.0
    if (mb < 1024) return "%.1f MB".format(mb)
    return "%.2f GB".format(mb / 1024.0)
}

@Composable
fun TransferProgressCard(
    transfer: TransferProgress,
    onCancel: (() -> Unit)? = null
) {
    val cs = MaterialTheme.colorScheme
    val pctText = if (transfer.totalBytes > 0) "${(transfer.percent * 100).toInt()}%" else "…"
    val detail = if (transfer.totalBytes > 0) {
        "${formatBytes(transfer.transferredBytes)} / ${formatBytes(transfer.totalBytes)}"
    } else {
        formatBytes(transfer.transferredBytes)
    }
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainerHigh),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Icon(
                        if (transfer.direction == "Uploading") Icons.Rounded.CloudUpload else Icons.Rounded.CloudDownload,
                        contentDescription = null,
                        tint = cs.primary,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        "${transfer.direction} ${transfer.fileName}",
                        color = cs.onSurface,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Spacer(Modifier.width(8.dp))
                Text(pctText, color = cs.primary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
            }
            if (transfer.totalBytes > 0) {
                LinearProgressIndicator(
                    progress = { transfer.percent },
                    trackColor = cs.surfaceContainerHighest,
                    gapSize = 0.dp,
                    drawStopIndicator = {},
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(99.dp))
                )
            } else {
                LinearProgressIndicator(
                    trackColor = cs.surfaceContainerHighest,
                    gapSize = 0.dp,
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(99.dp))
                )
            }
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(detail, color = cs.onSurfaceVariant, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                if (onCancel != null) {
                    TextButton(
                        onClick = onCancel,
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Cancel transfer",
                            tint = cs.error,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(Modifier.width(4.dp))
                        Text("Cancel", color = cs.error, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }
    }
}

@Composable
fun PcBatteryIndicator(
    style: BatteryStyle,
    percent: Int,
    isCharging: Boolean,
    successColor: Color,
    compact: Boolean = false,
    modifier: Modifier = Modifier
) {
    val cs = MaterialTheme.colorScheme
    val pct = percent.coerceIn(0, 100)
    val accent = when {
        isCharging -> successColor
        pct <= 20 -> cs.error
        else -> cs.primary
    }
    val track = cs.surfaceContainerHighest
    val textLabel = if (isCharging) "$pct% ⚡" else "$pct%"

    when (style) {
        BatteryStyle.Bar -> {
            Row(
                modifier = modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                LinearProgressIndicator(
                    progress = { pct / 100f },
                    color = accent,
                    trackColor = track,
                    gapSize = 0.dp,
                    drawStopIndicator = {},
                    modifier = Modifier.weight(1f).height(if (compact) 6.dp else 7.dp).clip(RoundedCornerShape(99.dp))
                )
                Text(
                    textLabel,
                    fontSize = if (compact) 11.sp else 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = cs.onSurfaceVariant
                )
            }
        }

        BatteryStyle.Ring -> {
            val ringSize = if (compact) 36.dp else 44.dp
            Row(
                modifier = modifier.semantics(mergeDescendants = true) {},
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Box(contentAlignment = Alignment.Center, modifier = Modifier.size(ringSize)) {
                    Canvas(modifier = Modifier.size(ringSize)) {
                        val sw = if (compact) 3.5.dp.toPx() else 4.dp.toPx()
                        val inset = sw / 2f
                        drawArc(
                            color = track,
                            startAngle = 0f,
                            sweepAngle = 360f,
                            useCenter = false,
                            topLeft = Offset(inset, inset),
                            size = Size(size.width - sw, size.height - sw),
                            style = Stroke(width = sw, cap = StrokeCap.Round)
                        )
                        drawArc(
                            color = accent,
                            startAngle = -90f,
                            sweepAngle = 360f * (pct / 100f),
                            useCenter = false,
                            topLeft = Offset(inset, inset),
                            size = Size(size.width - sw, size.height - sw),
                            style = Stroke(width = sw, cap = StrokeCap.Round)
                        )
                    }
                    Text(
                        "$pct%",
                        fontSize = if (compact) 9.5.sp else 10.5.sp,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface
                    )
                }
                if (!compact) {
                    Text(
                        if (isCharging) "Charging ⚡" else "PC Battery",
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        color = cs.onSurfaceVariant
                    )
                }
            }
        }

        BatteryStyle.Cells -> {
            val cells = 5
            val filled = if (pct == 0) 0 else (pct / 20f).roundToInt().coerceIn(1, cells)
            Row(
                modifier = modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (compact) 4.dp else 6.dp)
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    horizontalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 4.dp)
                ) {
                    repeat(cells) { i ->
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(if (compact) 8.dp else 10.dp)
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (i < filled) accent else track)
                        )
                    }
                }
                Text(
                    textLabel,
                    fontSize = if (compact) 11.sp else 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = cs.onSurfaceVariant
                )
            }
        }

        BatteryStyle.Capsule -> {
            val capW = if (compact) 38.dp else 46.dp
            val capH = if (compact) 18.dp else 22.dp
            Row(
                modifier = modifier,
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Canvas(modifier = Modifier.size(capW, capH)) {
                    val nubW = size.width * 0.08f
                    val bodyW = size.width - nubW - 2.dp.toPx()
                    val strokeW = 1.8.dp.toPx()
                    drawRoundRect(
                        color = accent,
                        topLeft = Offset(strokeW / 2f, strokeW / 2f),
                        size = Size(bodyW - strokeW, size.height - strokeW),
                        cornerRadius = CornerRadius(4.dp.toPx(), 4.dp.toPx()),
                        style = Stroke(width = strokeW)
                    )
                    drawRoundRect(
                        color = accent,
                        topLeft = Offset(bodyW + 1.dp.toPx(), size.height * 0.28f),
                        size = Size(nubW, size.height * 0.44f),
                        cornerRadius = CornerRadius(2.dp.toPx(), 2.dp.toPx())
                    )
                    val pad = 3.2.dp.toPx()
                    val innerW = (bodyW - pad * 2f).coerceAtLeast(0f)
                    val innerH = (size.height - pad * 2f).coerceAtLeast(0f)
                    drawRoundRect(
                        color = track,
                        topLeft = Offset(pad, pad),
                        size = Size(innerW, innerH),
                        cornerRadius = CornerRadius(2.dp.toPx(), 2.dp.toPx())
                    )
                    if (pct > 0) {
                        drawRoundRect(
                            color = accent,
                            topLeft = Offset(pad, pad),
                            size = Size((innerW * (pct / 100f)).coerceAtLeast(3.dp.toPx()), innerH),
                            cornerRadius = CornerRadius(2.dp.toPx(), 2.dp.toPx())
                        )
                    }
                }
                Text(
                    textLabel,
                    fontSize = if (compact) 11.sp else 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = cs.onSurfaceVariant
                )
            }
        }

        BatteryStyle.Sweep -> {
            Box(
                modifier = modifier
                    .fillMaxWidth()
                    .height(if (compact) 24.dp else 28.dp)
                    .clip(RoundedCornerShape(99.dp))
                    .background(cs.surfaceContainerHigh)
                    .border(1.dp, accent.copy(alpha = 0.45f), RoundedCornerShape(99.dp))
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(pct / 100f)
                        .fillMaxHeight()
                        .background(accent.copy(alpha = 0.24f))
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .fillMaxHeight()
                        .padding(horizontal = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        if (isCharging) "Charging" else "PC",
                        fontSize = if (compact) 10.5.sp else 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        color = cs.onSurfaceVariant
                    )
                    Text(
                        textLabel,
                        fontSize = if (compact) 11.sp else 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface
                    )
                }
            }
        }
    }
}
