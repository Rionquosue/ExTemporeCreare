package com.extemporecreare.app.tools.brush

import android.content.Context
import org.json.JSONObject

/**
 * The raster Brush's built-in presets: data files in `tools/Libraries/presets/raster-brushes`
 * (packaged as the `presets/raster-brushes` assets), read at run time. Its `index.json` lists them
 * in menu order, `{"presets": [{"id", "name", "file"}]}`; each file holds a whole
 * [BrushToolSettings] as JSON.
 */
class BrushPresets(private val context: Context) {

    /** One preset: its id, its menu name and the settings it gives the Brush. */
    data class Preset(val id: String, val name: String, val settings: BrushToolSettings)

    /** The presets in menu order, read once; a preset whose file can't be read is left out. */
    val all: List<Preset> by lazy {
        val index = runCatching { JSONObject(read("index.json")) }.getOrNull() ?: return@lazy emptyList()
        val list = index.optJSONArray("presets") ?: return@lazy emptyList()
        (0 until list.length()).mapNotNull { i ->
            val entry = list.optJSONObject(i) ?: return@mapNotNull null
            runCatching {
                Preset(entry.getString("id"), entry.getString("name"), BrushToolSettings.fromJson(JSONObject(read(entry.getString("file")))))
            }.getOrNull()
        }
    }

    /** The preset whose settings are exactly [settings], or null. */
    fun matching(settings: BrushToolSettings): Preset? = all.firstOrNull { it.settings == settings }

    /** The text of preset file [name]. */
    private fun read(name: String): String = context.assets.open("$ASSETS/$name").bufferedReader().use { it.readText() }

    companion object {
        /** The assets folder the presets are packaged in. */
        const val ASSETS = "presets/raster-brushes"
    }
}

// GLOSSARY
// - BrushPresets(context): the raster Brush's built-in presets, read from the presets/raster-brushes assets.
// - Preset(id, name, settings): one preset.
// - all: the presets in menu order. matching(settings): the preset with exactly these settings.
// - read(name): a preset file's text. ASSETS: "presets/raster-brushes".
