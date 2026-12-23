package com.extemporecreare.app.components.documents

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/**
 * A paper type the user made: its [name], the built-in [paper] whose sheet it shows, and how it
 * takes ink ([ink]: [KEYS], percent). A document made on it keeps all of this in its file.
 */
data class CustomPaper(val name: String, val paper: String, val ink: Map<String, Double>) {

    /** As `document.setup` takes `customPaper`, with its [paper]. */
    fun toJson(): JSONObject = JSONObject(ink).put("name", name).put("paper", paper)

    companion object {
        /** The ink values and the names the creator shows. */
        val KEYS = linkedMapOf(
            "absorbency" to "Absorbency", "spread" to "Spread", "feathering" to "Feathering",
            "fixing" to "Fixing", "granulation" to "Granulation", "drying" to "Drying",
        )

        /** The ink values in [json]. */
        fun inkOf(json: JSONObject): Map<String, Double> = KEYS.keys.filter { json.has(it) }.associateWith { json.optDouble(it, 0.0).coerceIn(0.0, 100.0) }

        /** The paper type in [json], on [paper]'s sheet unless it names its own; `null` for none. */
        fun fromJson(json: JSONObject?, paper: String = ""): CustomPaper? {
            val name = json?.optString("name")?.takeIf { it.isNotBlank() } ?: return null
            val stock = json.optString("paper", paper).takeIf { it in PaperStocks.papers } ?: return null
            return CustomPaper(name, stock, inkOf(json))
        }

        /** The paper types the user made on this device, in the order they were made. */
        fun saved(context: Context): List<CustomPaper> {
            val text = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: return emptyList()
            val list = runCatching { JSONArray(text) }.getOrNull() ?: return emptyList()
            return (0 until list.length()).mapNotNull { fromJson(list.optJSONObject(it)) }
        }

        /** Keep [paper] in the list, in place of one with its name. */
        fun keep(context: Context, paper: CustomPaper) {
            val list = saved(context).toMutableList()
            val at = list.indexOfFirst { it.name == paper.name }
            if (at < 0) list.add(paper) else list[at] = paper
            val json = JSONArray().apply { list.forEach { put(it.toJson()) } }
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, json.toString()).apply()
        }

        /** The preferences file and key of the list. */
        const val PREFS = "paper-types"
        const val KEY = "papers"
    }
}

// GLOSSARY
// - CustomPaper: a paper type the user made: name, the built-in paper whose sheet it shows, and its ink values.
// - KEYS: the ink values and their labels. inkOf(json): those in a JSON object.
// - toJson(), fromJson(json, paper): as document.setup's customPaper.
// - saved(context), keep(context, paper): the user's list on this device; the same name replaces.
// - PREFS, KEY: "paper-types", "papers".
