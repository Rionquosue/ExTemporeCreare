package com.extemporecreare.app.ui.common

import androidx.compose.foundation.layout.Row
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.theme.EtcScheme

/** A question to confirm before a destructive action: its [question], the action's [label], and what it does. */
class Confirmation(val question: String, val label: String, val action: () -> Unit)

/** Ask [confirmation]'s question; its action runs only when confirmed. [onDone] closes it either way. */
@Composable
fun ConfirmDialog(confirmation: Confirmation, onDone: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDone,
        textContentColor = EtcColors.Text,
        text = { Text(confirmation.question) },
        confirmButton = { TextButton(onClick = { onDone(); confirmation.action() }) { Text(confirmation.label) } },
        dismissButton = { TextButton(onClick = onDone) { Text("Cancel") } },
    )
}

/** Unsaved changes in document [name], about to be replaced: [save] them, [discard] them, or [stay]. */
class Unsaved(val name: String, val save: () -> Unit, val discard: () -> Unit, val stay: () -> Unit)

/** Ask what to do with [unsaved] changes; closing the question stays. */
@Composable
fun UnsavedDialog(unsaved: Unsaved) {
    MaterialTheme(EtcScheme) {
        AlertDialog(
            onDismissRequest = unsaved.stay,
            textContentColor = EtcColors.Text,
            text = { Text("Save the changes to “${unsaved.name}”?") },
            confirmButton = { TextButton(onClick = unsaved.save) { Text("Save") } },
            dismissButton = {
                Row {
                    TextButton(onClick = unsaved.discard) { Text("Discard") }
                    TextButton(onClick = unsaved.stay) { Text("Cancel") }
                }
            },
        )
    }
}

// GLOSSARY
// - Confirmation: a question, its action's label and the action.
// - ConfirmDialog(confirmation, onDone): ask it; act only when confirmed.
// - Unsaved, UnsavedDialog(unsaved): Save, Discard or Cancel for a document about to be replaced.
