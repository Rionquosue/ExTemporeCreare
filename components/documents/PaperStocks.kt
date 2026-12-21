package com.extemporecreare.app.components.documents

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
    val ink = mapOf("document" to "Follow document") + papers
}

// GLOSSARY
// PaperStocks supplies the document and brush choices and their saved names.
