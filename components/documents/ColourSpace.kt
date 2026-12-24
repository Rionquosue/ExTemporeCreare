package com.extemporecreare.app.components.documents

/**
 * A colour space a document can work in: its colour [mode] (`rgb` or `cmyk`) and the engine's name of
 * its [profile] (`null`: that mode's standard one).
 */
data class ColourSpace(val label: String, val mode: String, val profile: String? = null) {
    companion object {
        /** The colour spaces the engine has, in menu order. */
        val ALL = listOf(
            ColourSpace("RGB · sRGB", "rgb"),
            ColourSpace("RGB · Adobe RGB (1998) compatible", "rgb", "Wide Gamut RGB (1998 primaries)"),
            ColourSpace("RGB · Display P3", "rgb", "Display P3"),
            ColourSpace("RGB · ProPhoto RGB", "rgb", "ProPhoto RGB"),
            ColourSpace("CMYK · Coated press (SWOP-like)", "cmyk"),
            ColourSpace("CMYK · Uncalibrated", "cmyk", "Device CMYK (uncalibrated)"),
        )

        /** The colour space of [settings]. */
        fun of(settings: DocumentSettings): ColourSpace =
            ALL.firstOrNull { it.mode == settings.colorMode && it.profile == settings.profile } ?: ALL.first { it.mode == settings.colorMode }
    }
}

// GLOSSARY
// - ColourSpace: a colour space for New Document: label, mode, the engine's profile name.
// - ALL: those the engine has. of(settings): the one a document's settings name.
