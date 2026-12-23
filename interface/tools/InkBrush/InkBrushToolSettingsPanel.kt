package com.extemporecreare.app.ui.tools.inkbrush

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.ToolResult
import com.extemporecreare.app.tools.inkbrush.InkBrushPresets
import com.extemporecreare.app.tools.inkbrush.InkBrushTool
import com.extemporecreare.app.tools.inkbrush.InkBrushToolSettings
import com.extemporecreare.app.ui.tools.SettingChoice
import com.extemporecreare.app.ui.tools.SettingNote
import com.extemporecreare.app.ui.tools.SettingSlider
import com.extemporecreare.app.ui.tools.ToolSettingsWindow
import kotlin.math.roundToInt

/**
 * The Ink Brush's settings window: the presets Wet, Dry and Standard ([InkBrushPresets]; they keep
 * the size), the brush and its bristles, then Dynamics. The size is set on the dial; how the paper
 * takes the ink is its paper type's.
 */
@Composable
fun InkBrushToolSettingsPanel(tool: InkBrushTool, engine: EngineBridge, onResult: (ToolResult) -> Unit) {
    var s by remember { mutableStateOf(tool.settings) }
    val context = LocalContext.current
    val presets = remember { InkBrushPresets(context) }
    fun set(changed: InkBrushToolSettings) {
        // The dial may have changed the size since the window opened.
        s = changed.copy(size = tool.settings.size)
        onResult(tool.update(engine, s))
    }
    ToolSettingsWindow(InkBrushTool.NAME) {
        SettingChoice("Preset", presets.all.map { it.id to it.name }, presets.matching(s)?.id) { id ->
            presets.all.firstOrNull { it.id == id }?.let { set(it.settings) }
        }
        SettingSlider("Hardness", s.hardness, 0.0, 100.0, "%", { set(s.copy(hardness = it)) }, whole = true)
        SettingSlider("Spacing", s.spacing, 25.0, 400.0, "%", { set(s.copy(spacing = it)) }, curve = 2.0, whole = true)
        SettingSlider("Roundness", s.roundness, 5.0, 100.0, "%", { set(s.copy(roundness = it)) }, whole = true)
        SettingSlider("Water load", s.waterLoad, 1.0, 100.0, "%", { set(s.copy(waterLoad = it)) }, whole = true)
        SettingSlider("Ink load", s.inkLoad, 0.0, 100.0, "%", { set(s.copy(inkLoad = it)) }, whole = true)
        SettingSlider("Bristle count", s.bristleCount.toDouble(), 1.0, 512.0, "", { set(s.copy(bristleCount = it.roundToInt())) }, whole = true)
        SettingSlider("Bristle length", s.bristleLength, 25.0, 300.0, "%", { set(s.copy(bristleLength = it)) }, whole = true)
        SettingSlider("Bristle stiffness", s.bristleStiffness, 25.0, 300.0, "%", { set(s.copy(bristleStiffness = it)) }, whole = true)
        SettingNote("DYNAMICS")
        SettingSlider("Speed thinning", s.speedThinning, 0.0, 100.0, "%", { set(s.copy(speedThinning = it)) }, whole = true)
        SettingSlider("Speed flow", s.speedFlow, 0.0, 100.0, "%", { set(s.copy(speedFlow = it)) }, whole = true)
        SettingSlider("Taper in", s.taperIn, 0.0, 2000.0, "px", { set(s.copy(taperIn = it)) }, curve = 2.0, whole = true)
        SettingSlider("Taper out", s.taperOut, 0.0, 2000.0, "px", { set(s.copy(taperOut = it)) }, curve = 2.0, whole = true)
        SettingSlider("Streamline", s.streamline, 0.0, 95.0, "%", { set(s.copy(streamline = it)) }, whole = true)
        SettingSlider("Pressure opacity", s.pressureOpacity, 0.0, 100.0, "%", { set(s.copy(pressureOpacity = it)) }, whole = true)
    }
}

// GLOSSARY
// - InkBrushToolSettingsPanel(tool, engine, onResult): the Ink Brush settings window: presets, the brush and its bristles, and dynamics.
