package dev.litelink.android.core

import android.content.Context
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
    private const val DEFAULT_SIZE_PX = 168

    private data class CacheKey(
        val style: BatteryStyle,
        val pct: Int,
        val isCharging: Boolean,
        val isDark: Boolean,
        val sizePx: Int
    )

    private val cacheLock = Any()

    @Volatile
    private var cachedEntry: Pair<CacheKey, Bitmap>? = null

    fun resolveNotificationIconSize(ctx: Context): Int = runCatching {
        ctx.resources.getDimensionPixelSize(android.R.dimen.notification_large_icon_width)
            .coerceIn(96, 256)
    }.getOrDefault(DEFAULT_SIZE_PX)

    fun renderNotificationBitmap(
        style: BatteryStyle,
        percent: Int,
        isCharging: Boolean,
        isDark: Boolean,
        sizePx: Int = DEFAULT_SIZE_PX
    ): Bitmap? {
        if (style == BatteryStyle.Bar) return null
        val pct = percent.coerceIn(0, 100)
        val safeSize = sizePx.coerceIn(96, 256)
        val key = CacheKey(style, pct, isCharging, isDark, safeSize)

        synchronized(cacheLock) {
            val cached = cachedEntry
            if (cached != null && cached.first == key && !cached.second.isRecycled) {
                return cached.second
            }

            val accent = when {
                isCharging -> if (isDark) Color.parseColor("#74DC8D") else Color.parseColor("#146C2E")
                pct <= 20 -> if (isDark) Color.parseColor("#FFB4AB") else Color.parseColor("#BA1A1A")
                else -> if (isDark) Color.parseColor("#B3C5FF") else Color.parseColor("#1D56C9")
            }
            val onAccent = when {
                isCharging -> if (isDark) Color.parseColor("#0D2614") else Color.WHITE
                pct <= 20 -> if (isDark) Color.parseColor("#410002") else Color.WHITE
                else -> if (isDark) Color.parseColor("#00297A") else Color.WHITE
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

            val rendered = when (style) {
                BatteryStyle.Bar -> return null
                BatteryStyle.Ring -> drawRing(pct, isCharging, accent, track, textColor, safeSize)
                BatteryStyle.Cells -> drawCells(pct, isCharging, accent, track, safeSize)
                BatteryStyle.Capsule -> drawCapsule(pct, isCharging, accent, onAccent, track, textColor, safeSize)
                BatteryStyle.Sweep -> drawSweep(pct, isCharging, sweepFill, bgSurface, accent, textColor, safeSize)
            }
            // Never recycle the previous bitmap because Notification.Builder may still reference it.
            cachedEntry = key to rendered
            return rendered
        }
    }

    private fun drawRing(
        pct: Int,
        isCharging: Boolean,
        accent: Int,
        track: Int,
        textColor: Int,
        size: Int
    ): Bitmap {
        val s = size / 160f
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val stroke = 16f * s
        val inset = stroke / 2f + 10f * s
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

        val innerDiameter = (size - 2f * (inset + stroke / 2f)).coerceAtLeast(1f)
        val maxTextWidth = innerDiameter * (if (isCharging) 0.78f else 0.82f)
        val label = "$pct%"
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textColor
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textSize = (if (isCharging) 34f else 40f) * s
        }
        val minTextSize = 18f * s
        while (textPaint.textSize > minTextSize && textPaint.measureText(label) > maxTextWidth) {
            textPaint.textSize -= 1f * s
        }
        val textY = size / 2f - (textPaint.descent() + textPaint.ascent()) / 2f +
            (if (isCharging) -9f * s else 0f)
        canvas.drawText(label, size / 2f, textY, textPaint)

        if (isCharging) {
            drawBolt(canvas, size / 2f, size / 2f + 26f * s, 21f * s, accent)
        }
        return bmp
    }

    private fun drawCells(
        pct: Int,
        isCharging: Boolean,
        accent: Int,
        track: Int,
        size: Int
    ): Bitmap {
        val s = size / 168f
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val cells = 5
        val filled = if (pct == 0) 0 else (pct / 20f).roundToInt().coerceIn(1, cells)
        val gap = 10f * s
        val totalPad = 14f * s
        val cellW = (size - totalPad * 2f - gap * (cells - 1)) / cells
        val cellH = (if (isCharging) 52f else 64f) * s
        val top = if (isCharging) 40f * s else (size - cellH) / 2f
        val radius = 12f * s
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        for (i in 0 until cells) {
            val left = totalPad + i * (cellW + gap)
            paint.color = if (i < filled) accent else track
            canvas.drawRoundRect(RectF(left, top, left + cellW, top + cellH), radius, radius, paint)
        }
        if (isCharging) {
            drawBolt(canvas, size / 2f, top + cellH + 28f * s, 30f * s, accent)
        }
        return bmp
    }

    private fun drawCapsule(
        pct: Int,
        isCharging: Boolean,
        accent: Int,
        onAccent: Int,
        track: Int,
        textColor: Int,
        size: Int
    ): Bitmap {
        val s = size / 168f
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val bodyLeft = 14f * s
        val bodyTop = 44f * s
        val bodyRight = 140f * s
        val bodyBottom = 124f * s
        val bodyRect = RectF(bodyLeft, bodyTop, bodyRight, bodyBottom)

        val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 9f * s
            color = accent
        }
        canvas.drawRoundRect(bodyRect, 20f * s, 20f * s, borderPaint)

        // Terminal nub on right side
        val nubPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent }
        canvas.drawRoundRect(
            RectF(bodyRight + 5f * s, 68f * s, bodyRight + 16f * s, 100f * s),
            6f * s,
            6f * s,
            nubPaint
        )

        // Soft inner track + proportional fill
        val inner = RectF(bodyLeft + 10f * s, bodyTop + 10f * s, bodyRight - 10f * s, bodyBottom - 10f * s)
        val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = track }
        canvas.drawRoundRect(inner, 12f * s, 12f * s, fillPaint)

        val fillRight = inner.left + (inner.width() * (pct / 100f)).coerceAtLeast(if (pct > 0) 14f * s else 0f)
        fillPaint.color = accent
        if (pct > 0) {
            canvas.drawRoundRect(RectF(inner.left, inner.top, fillRight, inner.bottom), 12f * s, 12f * s, fillPaint)
        }

        if (isCharging) {
            // Clip bolt cleanly at fill edge so neither side ever loses contrast.
            val cx = bodyRect.centerX()
            val cy = bodyRect.centerY()
            val boltH = 42f * s

            canvas.save()
            canvas.clipRect(0f, 0f, fillRight, size.toFloat())
            drawBolt(canvas, cx, cy, boltH, onAccent)
            canvas.restore()

            canvas.save()
            canvas.clipRect(fillRight, 0f, size.toFloat(), size.toFloat())
            drawBolt(canvas, cx, cy, boltH, textColor)
            canvas.restore()
        }
        return bmp
    }

    private fun drawSweep(
        pct: Int,
        isCharging: Boolean,
        sweepFill: Int,
        bgSurface: Int,
        accent: Int,
        textColor: Int,
        size: Int
    ): Bitmap {
        val s = size / 168f
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val pill = RectF(8f * s, 44f * s, size - 8f * s, size - 44f * s)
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
            strokeWidth = 3.5f * s
            color = accent
        }
        canvas.drawRoundRect(pill, radius, radius, border)

        val label = "$pct%"
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textColor
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textSize = 38f * s
        }
        val boltWidth = if (isCharging) 20f * s else 0f
        val boltGap = if (isCharging) 5f * s else 0f
        val maxContentWidth = pill.width() - 28f * s
        val minTextSize = 20f * s
        while (textPaint.textSize > minTextSize &&
            textPaint.measureText(label) + boltGap + boltWidth > maxContentWidth
        ) {
            textPaint.textSize -= 1f * s
        }
        val textWidth = textPaint.measureText(label)
        val textCenterX = if (isCharging) {
            pill.centerX() - (boltGap + boltWidth) / 2f
        } else {
            pill.centerX()
        }
        val y = pill.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f
        canvas.drawText(label, textCenterX, y, textPaint)

        if (isCharging) {
            val boltCenterX = textCenterX + textWidth / 2f + boltGap + boltWidth / 2f
            drawBolt(canvas, boltCenterX, pill.centerY(), 28f * s, accent)
        }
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
