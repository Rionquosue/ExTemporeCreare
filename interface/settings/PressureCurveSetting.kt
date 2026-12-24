package com.extemporecreare.app.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.components.settings.PressureCurve
import com.extemporecreare.app.ui.theme.EtcColors

/** The ready-made curves, and the label of one the user shaped. */
private val READY = listOf(PressureCurve.SOFT to "Softer", PressureCurve.EVEN to "Even", PressureCurve.FIRM to "Firmer")

/** One touch of the test pad: where, and the pen's own pressure (the curve is applied when drawn, so strokes follow it). */
private class Mark(val at: Offset, val pressure: Float, val starts: Boolean)

/**
 * The pressure curve: ready-made ones to choose, the curve itself (drag its point, or tap where it
 * should go), and a pad to try it on with the pen. The pen's pressure on the pad shows as a dot on
 * the curve.
 */
@Composable
fun PressureCurveSetting(curve: PressureCurve, onChange: (PressureCurve) -> Unit) {
    val marks = remember { mutableStateListOf<Mark>() }
    var pressing by remember { mutableStateOf<Float?>(null) }
    Column {
        PageChoice("Pressure curve", READY, curve, "How hard you press for a full stroke, in every tool. Drag the point to shape it.", onSelect = onChange)
        Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            CurveGraph(curve, pressing, onChange)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                TestPad(marks, curve, { pressing = it }, Modifier.fillMaxWidth().height(GRAPH - 52.dp))
                PageButton("Clear pad", enabled = marks.isNotEmpty()) { marks.clear() }
            }
        }
    }
}

/** The curve over a grid, its point draggable, and [pressing] as a dot on it. */
@Composable
private fun CurveGraph(curve: PressureCurve, pressing: Float?, onChange: (PressureCurve) -> Unit) {
    val change by rememberUpdatedState(onChange)
    val shape = RoundedCornerShape(12.dp)
    Canvas(
        Modifier.size(GRAPH).clip(shape).background(EtcColors.Panel, shape).border(1.dp, EtcColors.Line, shape)
            .semantics { contentDescription = "Pressure curve: pen pressure across, stroke pressure up. Tap or drag to move its point" }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    var p = down.position
                    down.consume()
                    while (true) {
                        change(PressureCurve.through(p.x / size.width, 1 - p.y / size.height))
                        val next = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                        next.consume()
                        if (!next.pressed) break
                        p = next.position
                    }
                }
            },
    ) {
        for (i in 1..3) {
            val at = size.width * i / 4
            drawLine(EtcColors.LineSoft, Offset(at, 0f), Offset(at, size.height), 1.dp.toPx())
            drawLine(EtcColors.LineSoft, Offset(0f, at), Offset(size.width, at), 1.dp.toPx())
        }
        val path = Path().apply {
            moveTo(0f, size.height)
            for (i in 1..STEPS) lineTo(size.width * i / STEPS, size.height * (1 - curve.apply(i / STEPS.toFloat())))
        }
        drawPath(path, EtcColors.Gold, style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
        val point = Offset(curve.x * size.width, (1 - curve.y) * size.height)
        drawCircle(EtcColors.Gold, 10.dp.toPx(), point)
        drawCircle(EtcColors.Bg, 10.dp.toPx(), point, style = Stroke(2.dp.toPx()))
        pressing?.let { drawCircle(EtcColors.Teal, 6.dp.toPx(), Offset(it * size.width, (1 - curve.apply(it)) * size.height)) }
    }
}

/** A pad to draw on: strokes as wide as the pressure makes them through [curve] (a finger has no pressure: full width). */
@Composable
private fun TestPad(marks: MutableList<Mark>, curve: PressureCurve, onPressure: (Float?) -> Unit, modifier: Modifier) {
    val shape = RoundedCornerShape(12.dp)
    val pressure by rememberUpdatedState(onPressure)
    androidx.compose.foundation.layout.Box(modifier.background(EtcColors.Panel, shape).border(1.dp, EtcColors.Line, shape)) {
        if (marks.isEmpty()) Text("Try it here with the pen", color = EtcColors.Muted, fontSize = 13.sp, modifier = Modifier.padding(14.dp))
        Canvas(
            Modifier.matchParentSize().clipToBounds()
                .semantics { contentDescription = "Pad to try the pressure curve on" }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        val pen = down.type == PointerType.Stylus || down.type == PointerType.Eraser
                        fun mark(at: Offset, p: Float, starts: Boolean) {
                            val read = if (pen) p.coerceIn(0f, 1f) else 1f
                            marks.add(Mark(at, read, starts))
                            pressure(if (pen) read else null)
                        }
                        mark(down.position, down.pressure, true)
                        down.consume()
                        while (true) {
                            val next = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                            next.consume()
                            if (!next.pressed) break
                            mark(next.position, next.pressure, false)
                        }
                        pressure(null)
                    }
                },
        ) {
            val full = 22.dp.toPx()
            marks.forEachIndexed { i, m ->
                val width = (curve.apply(m.pressure) * full).coerceAtLeast(1f)
                if (m.starts) drawCircle(EtcColors.Text, width / 2, m.at) else drawLine(EtcColors.Text, marks[i - 1].at, m.at, width, StrokeCap.Round)
            }
        }
    }
}

/** The graph's side, and the straight pieces its curve is drawn in. */
private val GRAPH = 220.dp
private const val STEPS = 60

// GLOSSARY
// - PressureCurveSetting(curve, onChange): the pressure curve: ready-made ones, the graph and the test pad.
// - READY: the ready-made curves. Mark: one touch of the pad (place, the pen's pressure, whether it starts a stroke).
// - CurveGraph(curve, pressing, onChange): the curve with its draggable point. TestPad(marks, curve, onPressure, modifier): the pad.
// - GRAPH: 220 dp. STEPS: 60.
