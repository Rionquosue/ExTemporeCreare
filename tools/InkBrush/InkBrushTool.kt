package com.extemporecreare.app.tools.inkbrush

import com.extemporecreare.app.components.tools.RasterStrokeTool
import com.extemporecreare.app.components.tools.ToolSettingsStore
import org.json.JSONObject

/**
 * The Ink Brush tool: wet ink laid bristle by bristle ([RasterStrokeTool]) on the document's paper,
 * which decides how the ink spreads, grains and dries.
 */
class InkBrushTool(store: ToolSettingsStore) : RasterStrokeTool<InkBrushToolSettings>(NAME, store, InkBrushToolSettings::fromJson) {

    override val wetInk: Boolean get() = true

    override fun strokeJson(): JSONObject {
        val s = settings
        return JSONObject()
            .put("tip", "bristle").put("tipAngleFrom", "direction")
            .put("grain", "paper").put("grainStrength", PAPER_GRAIN)
            .put("size", s.size)
            .put("hardness", s.hardness)
            .put("bristleSpacing", s.spacing)
            .put("tipRoundness", s.roundness)
            // The engine's names: its inkLoad is the water, inkDensity the ink in it.
            .put("inkLoad", s.waterLoad)
            .put("inkDensity", s.inkLoad)
            .put("bristleCount", s.bristleCount)
            .put("bristleLength", s.bristleLength)
            .put("bristleStiffness", s.bristleStiffness)
            .put("speedSize", s.speedThinning)
            .put("speedFlow", s.speedFlow)
            .put("taperIn", s.taperIn)
            .put("taperOut", s.taperOut)
            .put("streamline", s.streamline)
            .put("pressureOpacity", s.pressureOpacity)
    }

    companion object {
        /** The tool's dial name and settings key. */
        const val NAME = "Ink Brush"

        /** The grain strength at which the paper type's own grain shows as it is (percent). */
        const val PAPER_GRAIN = 70
    }
}

// GLOSSARY
// - InkBrushTool: the Ink Brush tool. wetInk: always. strokeJson(): its settings as the engine names them.
// - NAME: "Ink Brush". PAPER_GRAIN: 70 %, the paper type's grain as it is.
