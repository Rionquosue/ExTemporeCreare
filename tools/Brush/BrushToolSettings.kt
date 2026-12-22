package com.extemporecreare.app.tools.brush

import com.extemporecreare.app.components.tools.ToolSettings
import org.json.JSONObject

/**
 * The Brush tool's settings, as a raster painting app's brush has them: the dab's [size] (0.5 to
 * 5000; screen pixels, or with the canvas locked the locked splotch's pixels), its [hardness]
 * (percent of the dab that is solid before it fades), the [spacing] between dabs (percent of the
 * dab's diameter, 1 to 1000), the [flow] each dab adds (percent, 1 to 100), the most the stroke
 * covers, [opacity] (percent, 1 to 100), and whether the pen's pressure scales the dabs
 * ([pressureSize]).
 *
 * Ink, all off by default (engine `paint.stroke`): how much the pen's speed thins the dabs
 * ([speedSize]) and lowers their flow ([speedFlow]), percent; the lengths the stroke tapers in and
 * out over ([taperIn], [taperOut], screen pixels, 0 to 2000); [streamline], the smoothing of the
 * pen's path (percent, 0 to 95); how much light pressure lowers each dab's flow ([pressureFlow])
 * and opacity ([pressureOpacity]), percent; the [tip] (`round` or `bristle`), what turns it
 * ([tipAngleFrom]: `fixed`, `direction`, `tilt`), its [tipAngle] (degrees) and [tipRoundness]
 * (percent, 5 to 100); the paper [grain] (`none` or `paper`, fixed to the canvas), its
 * [grainScale] (percent, 10 to 1000) and [grainStrength] (percent); [dryness], how fast the
 * bristles run out of ink (percent); and [wetEdges], how much darker the edges are than the middle
 * (percent).
 *
 * Wet ink (`docs/inkmodel.md`), off while [inkLoad] is 0: the water a dab lays ([inkLoad], shown as
 * Water load), the ink carried in it ([inkDensity], shown as Ink load), the strands' [bristleCount],
 * hair length ([bristleLength]) and stiffness ([bristleStiffness], percent, 25 to 300), the front's capillary suction ([absorbency]), how freely the
 * capillaries carry it ([spread]), how much the fibre density varies, roughening the edge
 * ([feathering]), how fast the fibres absorb the carbon ([fixing]), how much that varies with the
 * paper grain ([granulation]), the evaporation on the way ([drying]) and how much of the dark edge
 * at the stroke's boundary is kept ([darkEdge]), each percent.
 */
data class BrushToolSettings(
    val size: Double = 20.0,
    val hardness: Double = 80.0,
    val spacing: Double = 25.0,
    val flow: Double = 100.0,
    val opacity: Double = 100.0,
    val pressureSize: Boolean = true,
    val speedSize: Double = 0.0,
    val speedFlow: Double = 0.0,
    val taperIn: Double = 0.0,
    val taperOut: Double = 0.0,
    val streamline: Double = 0.0,
    val pressureFlow: Double = 0.0,
    val pressureOpacity: Double = 0.0,
    val tip: String = TIP_ROUND,
    val tipAngleFrom: String = ANGLE_FIXED,
    val tipAngle: Double = 0.0,
    val tipRoundness: Double = 100.0,
    val grain: String = GRAIN_NONE,
    val grainScale: Double = 100.0,
    val grainStrength: Double = 60.0,
    val dryness: Double = 0.0,
    val wetEdges: Double = 0.0,
    val inkPaper: String = "document",
    val simulateStrands: Boolean = false,
    val bristleCount: Int = 64,
    val bristleLength: Double = 100.0,
    val bristleStiffness: Double = 100.0,
    val inkLoad: Double = 0.0,
    val inkDensity: Double = 80.0,
    val absorbency: Double = 50.0,
    val spread: Double = 30.0,
    val feathering: Double = 40.0,
    val fixing: Double = 40.0,
    val granulation: Double = 30.0,
    val drying: Double = 30.0,
    val darkEdge: Double = 30.0,
) : ToolSettings {

    /** Whether the Brush lays wet ink. */
    val wetInk: Boolean get() = inkLoad > 0.0

    override fun toJson(): JSONObject = JSONObject()
        .put("size", size)
        .put("hardness", hardness)
        .put("spacing", spacing)
        .put("flow", flow)
        .put("opacity", opacity)
        .put("pressureSize", pressureSize)
        .put("speedSize", speedSize)
        .put("speedFlow", speedFlow)
        .put("taperIn", taperIn)
        .put("taperOut", taperOut)
        .put("streamline", streamline)
        .put("pressureFlow", pressureFlow)
        .put("pressureOpacity", pressureOpacity)
        .put("tip", tip)
        .put("tipAngleFrom", tipAngleFrom)
        .put("tipAngle", tipAngle)
        .put("tipRoundness", tipRoundness)
        .put("grain", grain)
        .put("grainScale", grainScale)
        .put("grainStrength", grainStrength)
        .put("dryness", dryness)
        .put("wetEdges", wetEdges)
        .put("inkPaper", inkPaper)
        .put("simulateStrands", simulateStrands)
        .put("bristleCount", bristleCount)
        .put("bristleLength", bristleLength)
        .put("bristleStiffness", bristleStiffness)
        .put("inkLoad", inkLoad)
        .put("inkDensity", inkDensity)
        .put("absorbency", absorbency)
        .put("spread", spread)
        .put("feathering", feathering)
        .put("fixing", fixing)
        .put("granulation", granulation)
        .put("drying", drying)
        .put("darkEdge", darkEdge)

    companion object {
        /** The tips, what turns them, and the grains the engine knows. */
        const val TIP_ROUND = "round"
        const val TIP_BRISTLE = "bristle"
        const val ANGLE_FIXED = "fixed"
        const val ANGLE_DIRECTION = "direction"
        const val ANGLE_TILT = "tilt"
        const val GRAIN_NONE = "none"
        const val GRAIN_PAPER = "paper"

        /** The settings saved as [json]; missing values take the defaults. */
        fun fromJson(json: JSONObject): BrushToolSettings {
            val d = BrushToolSettings()
            fun percent(key: String, default: Double, lo: Double = 0.0, hi: Double = 100.0) = json.optDouble(key, default).coerceIn(lo, hi)
            fun oneOf(key: String, default: String, options: List<String>) = json.optString(key, default).takeIf { it in options } ?: default
            return BrushToolSettings(
                size = json.optDouble("size", d.size).coerceIn(0.5, 5000.0),
                hardness = percent("hardness", d.hardness),
                spacing = percent("spacing", d.spacing, 1.0, 1000.0),
                flow = percent("flow", d.flow, 1.0),
                opacity = percent("opacity", d.opacity, 1.0),
                pressureSize = json.optBoolean("pressureSize", d.pressureSize),
                speedSize = percent("speedSize", d.speedSize),
                speedFlow = percent("speedFlow", d.speedFlow),
                taperIn = percent("taperIn", d.taperIn, 0.0, 2000.0),
                taperOut = percent("taperOut", d.taperOut, 0.0, 2000.0),
                streamline = percent("streamline", d.streamline, 0.0, 95.0),
                pressureFlow = percent("pressureFlow", d.pressureFlow),
                pressureOpacity = percent("pressureOpacity", d.pressureOpacity),
                tip = oneOf("tip", d.tip, listOf(TIP_ROUND, TIP_BRISTLE)),
                tipAngleFrom = oneOf("tipAngleFrom", d.tipAngleFrom, listOf(ANGLE_FIXED, ANGLE_DIRECTION, ANGLE_TILT)),
                tipAngle = json.optDouble("tipAngle", d.tipAngle).coerceIn(-360.0, 360.0),
                tipRoundness = percent("tipRoundness", d.tipRoundness, 5.0),
                grain = oneOf("grain", d.grain, listOf(GRAIN_NONE, GRAIN_PAPER)),
                grainScale = percent("grainScale", d.grainScale, 10.0, 1000.0),
                grainStrength = percent("grainStrength", d.grainStrength),
                dryness = percent("dryness", d.dryness),
                wetEdges = percent("wetEdges", d.wetEdges),
                inkPaper = oneOf("inkPaper", d.inkPaper, com.extemporecreare.app.components.documents.PaperStocks.ink.keys.toList()),
                simulateStrands = json.optBoolean("simulateStrands", d.simulateStrands),
                bristleCount = json.optInt("bristleCount", d.bristleCount).coerceIn(1, 512),
                bristleLength = percent("bristleLength", d.bristleLength, 25.0, 300.0),
                bristleStiffness = percent("bristleStiffness", d.bristleStiffness, 25.0, 300.0),
                inkLoad = percent("inkLoad", d.inkLoad),
                inkDensity = percent("inkDensity", d.inkDensity),
                absorbency = percent("absorbency", d.absorbency),
                spread = percent("spread", d.spread),
                feathering = percent("feathering", d.feathering),
                fixing = percent("fixing", d.fixing),
                granulation = percent("granulation", d.granulation),
                drying = percent("drying", d.drying),
                darkEdge = percent("darkEdge", d.darkEdge),
            )
        }
    }
}

// GLOSSARY
// - BrushToolSettings: size (screen px, or the locked splotch's px), hardness, spacing, flow, opacity (%) and pressureSize of the raster Brush tool, and its ink settings: speedSize, speedFlow, taperIn, taperOut, streamline, pressureFlow, pressureOpacity, tip, tipAngleFrom, tipAngle, tipRoundness, grain, grainScale, grainStrength, dryness, wetEdges; wet ink: inkLoad (0: off), inkDensity, absorbency, spread, feathering, fixing, granulation, drying, darkEdge. wetInk: whether wet ink is on.
// - TIP_ROUND, TIP_BRISTLE, ANGLE_FIXED, ANGLE_DIRECTION, ANGLE_TILT, GRAIN_NONE, GRAIN_PAPER: the engine's tip, angle and grain names.
// - toJson(): the settings as JSON.
// - fromJson(json): the settings from JSON, defaults for what is missing.
