package com.extemporecreare.app.tools.inkbrush

import com.extemporecreare.app.components.tools.ToolSettings
import org.json.JSONObject

/**
 * The Ink Brush's settings. [size] is the dial's (0.5 to 5000 screen pixels). The brush: how hard
 * its edge is ([hardness], percent), the distance between its stamps ([spacing], percent of its
 * size, 1 to 1000; 1 is an unbroken stroke), how round the tuft is ([roundness], percent, 5 to 100), the water it carries ([waterLoad],
 * percent, from 1) and the ink in that water ([inkLoad], percent), and its bristles: [bristleCount]
 * (1 to 512), [bristleLength] and [bristleStiffness] (percent, 25 to 300).
 *
 * Dynamics: how much the pen's speed thins the stroke ([speedThinning]) and lowers its flow
 * ([speedFlow]), percent; the lengths it tapers over ([taperIn], [taperOut], screen pixels, 0 to
 * 2000); [streamline], the smoothing of the pen's path (percent, 0 to 95); and how much light
 * pressure lowers its opacity ([pressureOpacity], percent). How the paper takes the ink, its grain
 * included, is the document's paper type's.
 */
data class InkBrushToolSettings(
    val size: Double = 40.0,
    val hardness: Double = 100.0,
    val spacing: Double = 1.0,
    val roundness: Double = 70.0,
    val waterLoad: Double = 70.0,
    val inkLoad: Double = 80.0,
    val bristleCount: Int = 64,
    val bristleLength: Double = 100.0,
    val bristleStiffness: Double = 100.0,
    val speedThinning: Double = 60.0,
    val speedFlow: Double = 30.0,
    val taperIn: Double = 60.0,
    val taperOut: Double = 0.0,
    val streamline: Double = 20.0,
    val pressureOpacity: Double = 30.0,
) : ToolSettings {

    override fun toJson(): JSONObject = JSONObject()
        .put("size", size)
        .put("hardness", hardness)
        .put("spacing", spacing)
        .put("roundness", roundness)
        .put("waterLoad", waterLoad)
        .put("inkLoad", inkLoad)
        .put("bristleCount", bristleCount)
        .put("bristleLength", bristleLength)
        .put("bristleStiffness", bristleStiffness)
        .put("speedThinning", speedThinning)
        .put("speedFlow", speedFlow)
        .put("taperIn", taperIn)
        .put("taperOut", taperOut)
        .put("streamline", streamline)
        .put("pressureOpacity", pressureOpacity)

    companion object {
        /** The settings saved as [json]; missing values take the defaults. */
        fun fromJson(json: JSONObject): InkBrushToolSettings {
            val d = InkBrushToolSettings()
            fun value(key: String, default: Double, lo: Double = 0.0, hi: Double = 100.0) = json.optDouble(key, default).coerceIn(lo, hi)
            return InkBrushToolSettings(
                size = value("size", d.size, 0.5, 5000.0),
                hardness = value("hardness", d.hardness),
                spacing = value("spacing", d.spacing, 1.0, 1000.0),
                roundness = value("roundness", d.roundness, 5.0),
                waterLoad = value("waterLoad", d.waterLoad, 1.0),
                inkLoad = value("inkLoad", d.inkLoad),
                bristleCount = json.optInt("bristleCount", d.bristleCount).coerceIn(1, 512),
                bristleLength = value("bristleLength", d.bristleLength, 25.0, 300.0),
                bristleStiffness = value("bristleStiffness", d.bristleStiffness, 25.0, 300.0),
                speedThinning = value("speedThinning", d.speedThinning),
                speedFlow = value("speedFlow", d.speedFlow),
                taperIn = value("taperIn", d.taperIn, 0.0, 2000.0),
                taperOut = value("taperOut", d.taperOut, 0.0, 2000.0),
                streamline = value("streamline", d.streamline, 0.0, 95.0),
                pressureOpacity = value("pressureOpacity", d.pressureOpacity),
            )
        }
    }
}

// GLOSSARY
// - InkBrushToolSettings: size (screen px, set on the dial), hardness, spacing (distance between stamps), roundness, waterLoad, inkLoad, bristleCount, bristleLength, bristleStiffness; dynamics: speedThinning, speedFlow, taperIn, taperOut, streamline, pressureOpacity.
// - toJson(), fromJson(json): the settings as JSON, defaults for what is missing.
