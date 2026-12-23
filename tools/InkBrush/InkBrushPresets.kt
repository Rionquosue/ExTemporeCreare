package com.extemporecreare.app.tools.inkbrush

import android.content.Context
import org.json.JSONObject

/**
 * The Ink Brush's built-in presets: data files in `tools/Libraries/presets/ink-brushes`
 * (packaged as the `presets/ink-brushes` assets), read at run time. Its `index.json` lists them
 * in menu order, `{"presets": [{"id", "name", "file"}]}`; each file holds a whole
 * [InkBrushToolSettings] as JSON.
 */
class InkBrushPresets(private val context: Context) {

    /** One preset: its id, its menu name and the settings it gives the Ink Brush. */
    data class Preset(val id: String, val name: String, val settings: InkBrushToolSettings)

    /** The presets in menu order, read once; a preset whose file can't be read is left out. */
    val all: List<Preset> by lazy {
        val index = runCatching { JSONObject(read("index.json")) }.getOrNull() ?: return@lazy emptyList()
        val list = index.optJSONArray("presets") ?: return@lazy emptyList()
        (0 until list.length()).mapNotNull { i ->
            val entry = list.optJSONObject(i) ?: return@mapNotNull null
            runCatching {
                Preset(entry.getString("id"), entry.getString("name"), InkBrushToolSettings.fromJson(JSONObject(read(entry.getString("file")))))
            }.getOrNull()
        }
    }

    /** The preset whose settings are [settings] whatever the size, or null. */
    fun matching(settings: InkBrushToolSettings): Preset? = all.firstOrNull { it.settings.copy(size = settings.size) == settings }

    /** The text of preset file [name]. */
    private fun read(name: String): String = context.assets.open("$ASSETS/$name").bufferedReader().use { it.readText() }

    companion object {
        /** The assets folder the presets are packaged in. */
        const val ASSETS = "presets/ink-brushes"
    }
}

// GLOSSARY
// - InkBrushPresets(context): the Ink Brush's built-in presets, read from the presets/ink-brushes assets.
// - Preset(id, name, settings): one preset.
// - all: the presets in menu order. matching(settings): the preset with these settings, whatever the size.
// - read(name): a preset file's text. ASSETS: "presets/ink-brushes".
