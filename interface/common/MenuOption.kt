package com.extemporecreare.app.ui.common

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import com.extemporecreare.app.ui.theme.EtcColors

/** One choice in a dropdown: [text], in gold with a tick when it is the [chosen] one. */
@Composable
fun MenuOption(text: String, chosen: Boolean, onClick: () -> Unit) {
    DropdownMenuItem(
        text = { Text(text, color = if (chosen) EtcColors.Gold else EtcColors.Text) },
        trailingIcon = if (chosen) { { Icon(Icons.Outlined.Check, null, tint = EtcColors.Gold) } } else null,
        onClick = onClick,
        modifier = Modifier.semantics { selected = chosen },
    )
}

// GLOSSARY
// - MenuOption(text, chosen, onClick): one choice in a dropdown, ticked when chosen.
