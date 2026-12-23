package com.extemporecreare.app.tools.brush

import com.extemporecreare.app.components.tools.RasterStrokeTool
import com.extemporecreare.app.components.tools.ToolSettingsStore
import org.json.JSONObject

/** The Brush tool: a dry raster brush ([RasterStrokeTool]). Wet ink is the Ink Brush's. */
class BrushTool(store: ToolSettingsStore) : RasterStrokeTool<BrushToolSettings>(NAME, store, BrushToolSettings::fromJson) {

    override val wetInk: Boolean get() = false

    override fun strokeJson(): JSONObject = settings.toJson()

    companion object {
        /** The tool's dial name and settings key. */
        const val NAME = "Brush"
    }
}

// GLOSSARY
// - BrushTool: the raster Brush tool. wetInk: never. strokeJson(): its settings, as the engine names them.
// - NAME: "Brush".
