package com.extemporecreare.app.ui.document

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import com.extemporecreare.app.ui.tools.SettingButton

@Composable
fun PaperPicker(value: String, choices: Map<String, String>, select: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        SettingButton("Paper · ${choices[value] ?: choices.values.first()}", { open = true })
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((key, label) in choices) {
                DropdownMenuItem(text = { Text(label) }, onClick = { open = false; select(key) })
            }
        }
    }
}

// GLOSSARY
// PaperPicker keeps the paper list inside a compact settings control.
