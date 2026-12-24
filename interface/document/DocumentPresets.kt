package com.extemporecreare.app.ui.document

import com.extemporecreare.app.components.documents.DocumentSettings

/** A size in pixels for a screen: RGB, at the resolution already set. */
private fun screen(width: Double, height: Double) = { s: DocumentSettings ->
    val rgb = if (s.colorMode == "rgb") s else s.copy(colorMode = "rgb", profile = null)
    rgb.copy(width = width, height = height, units = "px")
}

/** The presets of a Normal document (`uistandards.md` §5.3): each fills the settings it names, which stay editable. */
val DOCUMENT_PRESETS: List<Pair<String, (DocumentSettings) -> DocumentSettings>> = listOf(
    "Screen 1920 × 1080" to screen(1920.0, 1080.0),
    "Tablet 2560 × 1600" to screen(2560.0, 1600.0),
    "Square 2048" to screen(2048.0, 2048.0),
    "A4 300 ppi" to { s -> s.copy(width = 210.0, height = 297.0, units = "mm", ppi = 300.0) },
    "Letter 300 ppi" to { s -> s.copy(width = 8.5, height = 11.0, units = "in", ppi = 300.0) },
)

// GLOSSARY
// - DOCUMENT_PRESETS: the Normal document presets (label, settings change). screen(width, height): a size in pixels, RGB.
