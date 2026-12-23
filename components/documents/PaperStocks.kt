package com.extemporecreare.app.components.documents

/** The built-in paper types the engine knows, in menu order, and their names. */
object PaperStocks {
    val papers = linkedMapOf(
        "soft" to "Soft Xuan",
        "xuan" to "Fine Xuan",
        "gold" to "Gold Fleck Xuan",
        "yunlong" to "Yunlong",
        "cotton" to "Cold press · Cotton",
        "fine" to "Cold press · Fine grain",
        "felt" to "Cold press · Felt",
    )
    val backgrounds = mapOf("blank" to "Blank") + papers
}

// GLOSSARY
// PaperStocks supplies the built-in paper types and their saved names (papers), and those with Blank (backgrounds).
