package com.extemporecreare.app.ui.dial

import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.tools.formatNumber

/**
 * The tool readout beside the dial (`uistandards.md` §6.2): the active tool's name and, for tools
 * with a size, the size; dragging it up or down adjusts the size ([onSize], by a share of the size
 * per point dragged). Tapping it opens the settings ([onTap]). With [alignEnd] its lines end at the right.
 */
@Composable
fun ToolReadout(name: String, size: Pair<Double, String>?, onSize: (Double) -> Unit, onTap: () -> Unit, modifier: Modifier = Modifier, alignEnd: Boolean = false) {
    // Read as the drag goes on: a gesture keyed on the size would end at its first change.
    val current by rememberUpdatedState(size?.first)
    val change by rememberUpdatedState(onSize)
    val tap by rememberUpdatedState(onTap)
    Column(
        modifier.pointerInput(Unit) {
            detectVerticalDragGestures { _, dy ->
                val s = current ?: return@detectVerticalDragGestures
                change(s * (1.0 - dy / 200.0))
            }
        }.pointerInput(Unit) { detectTapGestures { tap() } },
        horizontalAlignment = if (alignEnd) Alignment.End else Alignment.Start,
    ) {
        Text(name, color = EtcColors.Text, fontSize = inDial(22), lineHeight = 1.1.em, fontWeight = FontWeight.Medium)
        if (size != null) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text(formatNumber(size.first, 1), color = EtcColors.Text, fontSize = inDial(20), lineHeight = 1.1.em)
                Text(" ${size.second}", color = EtcColors.Muted, fontSize = inDial(18), lineHeight = 1.1.em)
            }
        }
    }
}

/** [size] sp, enlarged by the system's text size by a sixth at most: the dial's inner disc has no room for more. */
@Composable
private fun inDial(size: Int): TextUnit = with(LocalDensity.current) { minOf(size.sp.toPx(), (size * 7 / 6f).dp.toPx()).toSp() }

// GLOSSARY
// - inDial(size): a text size that still fits the dial's inner disc when the system's text is large.
// - ToolReadout(name, size, onSize, onTap, modifier, alignEnd): the active tool's name and size, with drag-to-adjust.
