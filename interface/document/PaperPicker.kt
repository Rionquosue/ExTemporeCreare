package com.extemporecreare.app.ui.document

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.extemporecreare.app.components.documents.CustomPaper
import com.extemporecreare.app.components.documents.PaperStocks
import com.extemporecreare.app.components.engine.EngineBridge
import com.extemporecreare.app.components.tools.EngineAnswer
import com.extemporecreare.app.ui.common.MenuOption
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.tools.SettingButton
import com.extemporecreare.app.ui.tools.SettingSlider

/**
 * The paper type list: Blank, the built-in types, the user's own, and **+** to make one
 * ([PaperCreator]). [paper] is the chosen sheet and [custom] the user's type on it, if any; a choice
 * calls [select] with both. [trigger] is what opens the list, given the chosen type's name.
 */
@Composable
fun PaperPicker(
    paper: String,
    custom: CustomPaper?,
    engine: EngineBridge,
    trigger: @Composable (String, () -> Unit) -> Unit = { name, open -> SettingButton("Paper type · $name", open) },
    select: (String, CustomPaper?) -> Unit,
) {
    val context = LocalContext.current
    var open by remember { mutableStateOf(false) }
    var creating by remember { mutableStateOf(false) }
    Box {
        trigger(custom?.name ?: PaperStocks.backgrounds[paper] ?: "Blank") { open = true }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((key, label) in PaperStocks.backgrounds) {
                MenuOption(label, custom == null && key == paper) { open = false; select(key, null) }
            }
            val own = remember(open) { CustomPaper.saved(context) }
            if (own.isNotEmpty()) HorizontalDivider()
            for (type in own) {
                MenuOption(type.name, type == custom) { open = false; select(type.paper, type) }
            }
            HorizontalDivider()
            DropdownMenuItem(
                text = { Text("Custom paper type…") },
                leadingIcon = { Icon(Icons.Outlined.Add, null) },
                onClick = { open = false; creating = true },
            )
        }
    }
    if (creating) {
        PaperCreator(paper.takeIf { it in PaperStocks.papers } ?: "soft", engine, { creating = false }) { made ->
            CustomPaper.keep(context, made)
            creating = false
            select(made.paper, made)
        }
    }
}

/**
 * Makes a paper type: a name, the sheet it shows (starting from [base]) and how it takes ink, which
 * starts at that sheet's own values. [onSave] gets the new type.
 */
@Composable
private fun PaperCreator(base: String, engine: EngineBridge, onCancel: () -> Unit, onSave: (CustomPaper) -> Unit) {
    val types = remember { EngineAnswer(engine.execute("document.paperTypes")).okObject }
    fun inkOf(paper: String) = types?.optJSONObject(paper)?.let(CustomPaper::inkOf) ?: emptyMap()
    var made by remember { mutableStateOf(CustomPaper("", base, inkOf(base))) }
    var sheets by remember { mutableStateOf(false) }
    Dialog(onDismissRequest = onCancel) {
        Column(
            Modifier
                .widthIn(max = 420.dp)
                .background(EtcColors.Shell, RoundedCornerShape(16.dp))
                .border(1.dp, EtcColors.Line, RoundedCornerShape(16.dp))
                .verticalScroll(rememberScrollState())
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Custom paper type", color = EtcColors.Text, fontSize = 18.sp)
            OutlinedTextField(made.name, { made = made.copy(name = it) }, label = { Text("Name") }, singleLine = true, textStyle = TextStyle(color = EtcColors.Text, fontSize = 16.sp), modifier = Modifier.fillMaxWidth())
            Box {
                SettingButton("Based on · ${PaperStocks.papers[made.paper]}", { sheets = true })
                DropdownMenu(expanded = sheets, onDismissRequest = { sheets = false }) {
                    for ((key, label) in PaperStocks.papers) {
                        MenuOption(label, key == made.paper) { sheets = false; made = made.copy(paper = key, ink = inkOf(key)) }
                    }
                }
            }
            for ((key, label) in CustomPaper.KEYS) {
                SettingSlider(label, made.ink[key] ?: 0.0, 0.0, 100.0, "%", { made = made.copy(ink = made.ink + (key to it)) }, whole = true)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                BigButton("Cancel", false, true, Modifier.weight(1f), onCancel)
                BigButton("Save", true, made.name.isNotBlank(), Modifier.weight(1f)) { onSave(made.copy(name = made.name.trim())) }
            }
        }
    }
}

// GLOSSARY
// PaperPicker(paper, custom, engine, trigger, select): the paper type list, opened from trigger, with + for a custom one.
// PaperCreator(base, engine, onCancel, onSave): names a custom paper type and sets how it takes ink.
