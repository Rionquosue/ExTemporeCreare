package com.extemporecreare.app.ui.tools.brush

import com.extemporecreare.app.components.documents.PaperStocks
import com.extemporecreare.app.ui.document.PaperPicker
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.ToolResult
import com.extemporecreare.app.tools.brush.BrushPresets
import com.extemporecreare.app.tools.brush.BrushTool
import com.extemporecreare.app.tools.brush.BrushToolSettings
import com.extemporecreare.app.ui.tools.SettingChoice
import com.extemporecreare.app.ui.tools.SettingNote
import com.extemporecreare.app.ui.tools.SettingSlider
import com.extemporecreare.app.ui.tools.SettingSwitch
import com.extemporecreare.app.ui.tools.ToolSettingsWindow

/**
 * The raster Brush tool's settings window: the built-in presets ([BrushPresets]: choosing one gives
 * the Brush all its settings; the one the settings match shows chosen), size (screen pixels, or the locked canvas's pixels),
 * hardness, spacing, flow, opacity, pressure sizing, and the Lock canvas toggle; then the ink
 * settings: Dynamics (speed, taper, streamline, pressure on flow and opacity), Tip (round or
 * bristle, what turns it, angle, roundness), Grain (none or paper, scale, strength) and Ink
 * (dryness, wet edges), then Wet ink (`docs/inkmodel.md`: water load, which turns it on, strands
 * with bristle count, length and stiffness, ink load,
 * absorbency, spread, feathering, fixing, granulation, drying, dark edge).
 */
@Composable
fun BrushToolSettingsPanel(tool: BrushTool, engine: EngineBridge, onResult: (ToolResult) -> Unit) {
    var s by remember { mutableStateOf(tool.settings) }
    var locked by remember { mutableStateOf(tool.locked != null) }
    val context = LocalContext.current
    val presets = remember { BrushPresets(context) }
    fun set(changed: BrushToolSettings) {
        s = changed
        onResult(tool.update(engine, changed))
    }
    ToolSettingsWindow(BrushTool.NAME) {
        if (presets.all.isNotEmpty()) {
            SettingChoice("Preset", presets.all.map { it.id to it.name }, presets.matching(s)?.id) { id ->
                presets.all.firstOrNull { it.id == id }?.let { set(it.settings) }
            }
        }
        SettingSlider("Size", s.size, 0.5, 5000.0, "px", { set(s.copy(size = it)) }, curve = 3.0)
        SettingSlider("Hardness", s.hardness, 0.0, 100.0, "%", { set(s.copy(hardness = it)) }, whole = true)
        SettingSlider("Spacing", s.spacing, 1.0, 1000.0, "%", { set(s.copy(spacing = it)) }, curve = 2.0, whole = true)
        SettingSlider("Flow", s.flow, 1.0, 100.0, "%", { set(s.copy(flow = it)) }, whole = true)
        SettingSlider("Opacity", s.opacity, 1.0, 100.0, "%", { set(s.copy(opacity = it)) }, whole = true)
        SettingSwitch("Pressure sets size", s.pressureSize) { set(s.copy(pressureSize = it)) }
        SettingSwitch("Lock canvas", locked) {
            val result = tool.setLocked(it)
            locked = tool.locked != null
            onResult(result)
        }
        SettingNote("DYNAMICS")
        SettingSlider("Speed thins", s.speedSize, 0.0, 100.0, "%", { set(s.copy(speedSize = it)) }, whole = true)
        SettingSlider("Speed lowers flow", s.speedFlow, 0.0, 100.0, "%", { set(s.copy(speedFlow = it)) }, whole = true)
        SettingSlider("Taper in", s.taperIn, 0.0, 2000.0, "px", { set(s.copy(taperIn = it)) }, curve = 2.0, whole = true)
        SettingSlider("Taper out", s.taperOut, 0.0, 2000.0, "px", { set(s.copy(taperOut = it)) }, curve = 2.0, whole = true)
        SettingSlider("Streamline", s.streamline, 0.0, 95.0, "%", { set(s.copy(streamline = it)) }, whole = true)
        SettingSlider("Pressure sets flow", s.pressureFlow, 0.0, 100.0, "%", { set(s.copy(pressureFlow = it)) }, whole = true)
        SettingSlider("Pressure sets opacity", s.pressureOpacity, 0.0, 100.0, "%", { set(s.copy(pressureOpacity = it)) }, whole = true)
        SettingNote("TIP")
        SettingChoice("Tip", listOf(BrushToolSettings.TIP_ROUND to "Round", BrushToolSettings.TIP_BRISTLE to "Bristle"), s.tip) { set(s.copy(tip = it)) }
        SettingChoice(
            "Turned by",
            listOf(BrushToolSettings.ANGLE_FIXED to "Angle", BrushToolSettings.ANGLE_DIRECTION to "Direction", BrushToolSettings.ANGLE_TILT to "Pen tilt"),
            s.tipAngleFrom,
        ) { set(s.copy(tipAngleFrom = it)) }
        SettingSlider("Angle", s.tipAngle, -180.0, 180.0, "°", { set(s.copy(tipAngle = it)) }, whole = true)
        SettingSlider("Roundness", s.tipRoundness, 5.0, 100.0, "%", { set(s.copy(tipRoundness = it)) }, whole = true)
        SettingNote("GRAIN")
        SettingChoice("Grain", listOf(BrushToolSettings.GRAIN_NONE to "None", BrushToolSettings.GRAIN_PAPER to "Paper"), s.grain) { set(s.copy(grain = it)) }
        if (s.grain != BrushToolSettings.GRAIN_NONE) {
            SettingSlider("Grain scale", s.grainScale, 10.0, 1000.0, "%", { set(s.copy(grainScale = it)) }, curve = 2.0, whole = true)
            SettingSlider("Grain strength", s.grainStrength, 0.0, 100.0, "%", { set(s.copy(grainStrength = it)) }, whole = true)
        }
        SettingNote("INK")
        SettingSlider("Dryness", s.dryness, 0.0, 100.0, "%", { set(s.copy(dryness = it)) }, whole = true)
        SettingSlider("Wet edges", s.wetEdges, 0.0, 100.0, "%", { set(s.copy(wetEdges = it)) }, whole = true)
        SettingNote("WET INK")
        SettingSlider("Water load (0: off)", s.inkLoad, 0.0, 100.0, "%", { set(s.copy(inkLoad = it)) }, whole = true)
        if (s.wetInk) {
            if (s.tip == BrushToolSettings.TIP_BRISTLE) {
                SettingSwitch("Simulate strands", s.simulateStrands) { set(s.copy(simulateStrands = it)) }
                if (s.simulateStrands) {
                    SettingSlider("Bristle count", s.bristleCount.toDouble(), 1.0, 512.0, "",
                        { set(s.copy(bristleCount = kotlin.math.round(it).toInt().coerceIn(1, 512))) }, whole = true)
                    SettingSlider("Bristle length", s.bristleLength, 25.0, 300.0, "%", { set(s.copy(bristleLength = it)) }, whole = true)
                    SettingSlider("Bristle stiffness", s.bristleStiffness, 25.0, 300.0, "%", { set(s.copy(bristleStiffness = it)) }, whole = true)
                    if (s.taperOut > 0.0 || s.dryness > 0.0) {
                        SettingNote("Set Dryness and Taper out to zero for strand simulation.")
                    }
                }
            }
            PaperPicker(s.inkPaper, PaperStocks.ink) { set(s.copy(inkPaper = it)) }
            if (s.inkPaper == "document") SettingNote("Blank documents use Soft Xuan for ink.")
            SettingSlider("Ink load", s.inkDensity, 0.0, 100.0, "%", { set(s.copy(inkDensity = it)) }, whole = true)
            SettingSlider("Absorbency", s.absorbency, 0.0, 100.0, "%", { set(s.copy(absorbency = it)) }, whole = true)
            SettingSlider("Spread", s.spread, 0.0, 100.0, "%", { set(s.copy(spread = it)) }, whole = true)
            SettingSlider("Feathering", s.feathering, 0.0, 100.0, "%", { set(s.copy(feathering = it)) }, whole = true)
            SettingSlider("Fixing", s.fixing, 0.0, 100.0, "%", { set(s.copy(fixing = it)) }, whole = true)
            SettingSlider("Granulation", s.granulation, 0.0, 100.0, "%", { set(s.copy(granulation = it)) }, whole = true)
            SettingSlider("Drying", s.drying, 0.0, 100.0, "%", { set(s.copy(drying = it)) }, whole = true)
            SettingSlider("Dark edge", s.darkEdge, 0.0, 100.0, "%", { set(s.copy(darkEdge = it)) }, whole = true)
        }
    }
}

// GLOSSARY
// - BrushToolSettingsPanel(tool, engine, onResult): the raster Brush settings window: presets, the Lock canvas toggle, the ink settings (dynamics, tip, grain, ink) and wet ink.
