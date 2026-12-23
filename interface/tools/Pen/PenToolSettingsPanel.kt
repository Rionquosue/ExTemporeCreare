package com.extemporecreare.app.ui.tools.pen

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.ToolResult
import com.extemporecreare.app.tools.pen.PenTool
import com.extemporecreare.app.tools.pen.PenToolSettings
import com.extemporecreare.app.ui.tools.SettingSlider
import com.extemporecreare.app.ui.tools.ToolSettingsWindow

/** The Pen tool's settings window: hardness. The size (the new path's stroke weight) is the dial's. */
@Composable
fun PenToolSettingsPanel(tool: PenTool, engine: EngineBridge, onResult: (ToolResult) -> Unit) {
    var s by remember { mutableStateOf(tool.settings) }
    fun set(changed: PenToolSettings) {
        // The dial may have changed the size since the window opened.
        s = changed.copy(size = tool.settings.size)
        onResult(tool.update(engine, s))
    }
    ToolSettingsWindow(PenTool.NAME) {
        SettingSlider("Hardness", s.hardness, 0.0, 100.0, "%", { set(s.copy(hardness = it)) }, whole = true)
    }
}

// GLOSSARY
// - PenToolSettingsPanel(tool, engine, onResult): the Pen settings window.
