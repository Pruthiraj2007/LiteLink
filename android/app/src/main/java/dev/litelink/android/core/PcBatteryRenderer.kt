package dev.litelink.android.core

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import kotlin.math.roundToInt

enum class BatteryStyle(val id: String, val label: String, val subtitle: String) {
    Bar("bar", "Airy Bar", "Minimal horizontal bar"),
    Ring("ring", "Circular Ring", "Donut arc gauge"),
    Cells("cells", "Fuel Cells", "5 capsule segments"),
    Capsule("capsule", "Battery Icon", "Horizontal cell fill"),
    Sweep("sweep", "Fill-Sweep Pill", "Proportional tint badge");

    companion object {
        fun fromId(raw: String?): BatteryStyle =
            entries.firstOrNull { it.id == raw } ?: Bar
    }
}

/**
 * Renders crisp high-DPI bitmaps for non-Bar PC battery styles inside Android's
 * native Notification.Builder large-icon slot (zero RemoteViews OEM clipping).
 */
object PcBatteryRenderer {
    fun renderNotificationBitmap(
        style: BatteryStyle,
        percent: Int,
        isCharging: Boolean,
        isDark: Boolean
    ): Bitmap? {
        if (style == BatteryStyle.Bar) return null
        val pct = percent.coerceIn(0, 100)

        val accent = when {
            isCharging -> if (isDark) Color.parseColor("#74DC8D") else Color.parseColor("#146C2E")
            pct <= 20 -> if (isDark) Color.parseColor("#FFB4AB") else Color.parseColor("#BA1A1A")
            else -> if (isDark) Color.parseColor("#B3C5FF") else Color.parseColor("#1D56C9")
        }
        val track = if (isDark) Color.parseColor("#33343C") else Color.parseColor("#E2E2EC")
        val textColor = if (isDark) Color.parseColor("#E2E2EC") else Color.parseColor("#191B22")
        val bgSurface = if (isDark) Color.parseColor("#282A31") else Color.parseColor("#EDEDF7")
        val sweepFill = Color.argb(
            if (isDark) 95 else 65,
            Color.red(accent),
            Color.green(accent),
            Color.blue(accent)
        )

        return when (style) {
            BatteryStyle.Bar -> null
            BatteryStyle.Ring -> drawRing(pct, isCharging, accent, track, textColor)
            BatteryStyle.Cells -> drawCells(pct, accent, track)
            BatteryStyle.Capsule -> drawCapsule(pct, isCharging, accent, track, textColor)
            BatteryStyle.Sweep -> drawSweep(pct, isCharging, sweepFill, bgSurface, accent, textColor)
        }
    }

    private fun drawRing(
        pct: Int,
        isCharging: Boolean,
        accent: Int,
        track: Int,
        textColor: Int
    ): Bitmap {
        val size = 160
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val stroke = 16f
        val inset = stroke / 2f + 10f
        val oval = RectF(inset, inset, size - inset, size - inset)

        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = stroke
            strokeCap = Paint.Cap.ROUND
            color = track
        }
        canvas.drawOval(oval, paint)

        paint.color = accent
        canvas.drawArc(oval, -90f, 360f * (pct / 100f), false, paint)

        val label = "$pct%"
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textColor
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textSize = if (isCharging) 36f else 42f
        }
        val textY = size / 2f - (textPaint.descent() + textPaint.ascent()) / 2f + (if (isCharging) -8f else 0f)
        canvas.drawText(label, size / 2f, textY, textPaint)

        if (isCharging) {
            drawBolt(canvas, size / 2f, size / 2f + 26f, 22f, accent)
        }
        return bmp
    }

    private fun drawCells(pct: Int, accent: Int, track: Int): Bitmap {
        val w = 168
        val h = 168
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val cells = 5
        val filled = if (pct == 0) 0 else (pct / 20f).roundToInt().coerceIn(1, cells)
        val gap = 10f
        val totalPad = 14f
        val cellW = (w - totalPad * 2f - gap * (cells - 1)) / cells
        val cellH = 64f
        val top = (h - cellH) / 2f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        for (i in 0 until cells) {
            val left = totalPad + i * (cellW + gap)
            paint.color = if (i < filled) accent else track
            canvas.drawRoundRect(RectF(left, top, left + cellW, top + cellH), 12f, 12f, paint)
        }
        return bmp
    }

    private fun drawCapsule(
        pct: Int,
        isCharging: Boolean,
        accent: Int,
        track: Int,
        textColor: Int
    ): Bitmap {
        val w = 168
        val h = 168
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val bodyLeft = 14f
        val bodyTop = 44f
        val bodyRight = 140f
        val bodyBottom = 124f
        val bodyRect = RectF(bodyLeft, bodyTop, bodyRight, bodyBottom)

        val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 9f
            color = accent
        }
        canvas.drawRoundRect(bodyRect, 20f, 20f, borderPaint)

        // Terminal nub on right side
        val nubPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent }
        canvas.drawRoundRect(RectF(bodyRight + 5f, 68f, bodyRight + 16f, 100f), 6f, 6f, nubPaint)

        // Soft inner track + proportional fill
        val inner = RectF(bodyLeft + 10f, bodyTop + 10f, bodyRight - 10f, bodyBottom - 10f)
        val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = track }
        canvas.drawRoundRect(inner, 12f, 12f, fillPaint)

        val fillRight = inner.left + (inner.width() * (pct / 100f)).coerceAtLeast(if (pct > 0) 14f else 0f)
        fillPaint.color = accent
        canvas.drawRoundRect(RectF(inner.left, inner.top, fillRight, inner.bottom), 12f, 12f, fillPaint)

        if (isCharging) {
            val boltColor = if (pct >= 50) Color.WHITE else textColor
            drawBolt(canvas, bodyRect.centerX(), bodyRect.centerY(), 42f, boltColor)
        }
        return bmp
    }

    private fun drawSweep(
        pct: Int,
        isCharging: Boolean,
        sweepFill: Int,
        bgSurface: Int,
        accent: Int,
        textColor: Int
    ): Bitmap {
        val w = 168
        val h = 168
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val pill = RectF(8f, 44f, w - 8f, h - 44f)
        val radius = pill.height() / 2f

        val clipPath = Path().apply {
            addRoundRect(pill, radius, radius, Path.Direction.CW)
        }
        canvas.save()
        canvas.clipPath(clipPath)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = bgSurface }
        canvas.drawRect(pill, paint)
        paint.color = sweepFill
        canvas.drawRect(pill.left, pill.top, pill.left + pill.width() * (pct / 100f), pill.bottom, paint)
        canvas.restore()

        val border = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 3.5f
            color = accent
        }
        canvas.drawRoundRect(pill, radius, radius, border)

        val label = if (isCharging) "$pct%⚡" else "$pct%"
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textColor
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textSize = 38f
        }
        val y = pill.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f
        canvas.drawText(label, pill.centerX(), y, textPaint)
        return bmp
    }

    private fun drawBolt(canvas: Canvas, cx: Float, cy: Float, height: Float, color: Int) {
        val s = height / 24f
        val path = Path().apply {
            moveTo(cx + 2f * s, cy - 11f * s)
            lineTo(cx - 7f * s, cy + 1f * s)
            lineTo(cx - 1f * s, cy + 1f * s)
            lineTo(cx - 2f * s, cy + 11f * s)
            lineTo(cx + 7f * s, cy - 1f * s)
            lineTo(cx + 1f * s, cy - 1f * s)
            close()
        }
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
            this.color = color
        }
        canvas.drawPath(path, paint)
    }
}
