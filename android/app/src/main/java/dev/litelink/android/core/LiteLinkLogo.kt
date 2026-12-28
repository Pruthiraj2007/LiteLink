package dev.litelink.android.core

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.litelink.android.R

/**
 * Reusable LiteLink brand mark rendered from the adaptive launcher gradient
 * and untinted foreground vector (never references mipmap launcher resources).
 */
@Composable
fun LiteLinkLogo(
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
    cornerRadius: Dp = size * 0.28f,
    contentDescription: String? = "LiteLink Logo"
) {
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(cornerRadius))
            .background(
                Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF3B7BFF),
                        0.55f to Color(0xFF1D56C9),
                        1.0f to Color(0xFF0F3A96)
                    ),
                    start = Offset.Zero,
                    end = Offset.Infinite
                )
            ),
        contentAlignment = Alignment.Center
    ) {
        Image(
            painter = painterResource(id = R.drawable.ic_launcher_foreground),
            contentDescription = contentDescription,
            contentScale = ContentScale.Fit,
            modifier = Modifier.requiredSize(size * 1.6f)
        )
    }
}
