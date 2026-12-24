package com.extemporecreare.app.ui.document

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.extemporecreare.app.ui.settings.PageButton
import com.extemporecreare.app.ui.color.ColorPicker
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.tools.formatNumber

/** The face of a dropdown: [label], the chosen [value] and an arrow, with an optional colour [swatch]. */
@Composable
fun PickFace(label: String, value: String, modifier: Modifier = Modifier, swatch: Color? = null, onClick: () -> Unit) {
    Box(modifier) {
        OutlinedTextField(
            value, {}, readOnly = true, singleLine = true, label = { Text(label) },
            leadingIcon = swatch?.let { { Box(Modifier.size(24.dp).background(it, CircleShape).border(1.dp, EtcColors.Line, CircleShape)) } },
            trailingIcon = { Icon(Icons.Outlined.ArrowDropDown, null) },
            modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
        )
        Box(Modifier.matchParentSize().clickable(role = Role.DropdownList, onClick = onClick).semantics { contentDescription = "$label: $value" })
    }
}

/** A dropdown of [options]. */
@Composable
fun <T> PickField(label: String, value: String, options: List<Pair<T, String>>, modifier: Modifier = Modifier, onPick: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        PickFace(label, value) { open = true }
        DropdownMenu(open, { open = false }) {
            for ((option, text) in options) DropdownMenuItem(text = { Text(text) }, onClick = { open = false; onPick(option) })
        }
    }
}

/**
 * A number to type; every change goes to [onChange], 0 for what is no number. [wrong] marks it.
 * [units] in the field open a dropdown that changes [unit].
 */
@Composable
fun NumberField(
    label: String,
    value: Double,
    wrong: Boolean,
    modifier: Modifier = Modifier,
    unit: String? = null,
    units: List<String> = emptyList(),
    onUnit: (String) -> Unit = {},
    onChange: (Double) -> Unit,
) {
    fun read(text: String) = text.replace(',', '.').toDoubleOrNull()?.takeIf { it.isFinite() } ?: 0.0
    var text by remember { mutableStateOf(formatNumber(value)) }
    // A value set from elsewhere (preset, swap, unit) shows; what is being typed stays as typed.
    SideEffect { if (read(text) != value) text = formatNumber(value) }
    OutlinedTextField(
        text, { text = it; onChange(read(it)) }, singleLine = true, isError = wrong, label = { Text(label) },
        trailingIcon = unit?.let { { UnitPicker(it, units, onUnit) } },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
        modifier = modifier,
    )
}

/** The unit in a number field, a dropdown of [units]. */
@Composable
private fun UnitPicker(unit: String, units: List<String>, onUnit: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier.heightIn(min = 48.dp).clickable(role = Role.DropdownList) { open = true }.padding(start = 8.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(unit, color = EtcColors.Text)
            Icon(Icons.Outlined.ArrowDropDown, "Units")
        }
        DropdownMenu(open, { open = false }) {
            for (u in units) DropdownMenuItem(text = { Text(u) }, onClick = { open = false; onUnit(u) })
        }
    }
}

/**
 * The page's colour: [color] (`#rrggbb`), or `null` for [plain] (what it is without one), whose own
 * colour is [own] if it has one. Opens a colour picker with a way back to [plain].
 */
@Composable
fun ColourField(color: String?, plain: String, own: String?, modifier: Modifier = Modifier, onPick: (String?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val now = color ?: own ?: "#ffffff"
    Box(modifier) {
        PickFace("Colour", color ?: plain, swatch = (color ?: own)?.let { Color(android.graphics.Color.parseColor(it)) } ?: Color.Transparent) { open = true }
        DropdownMenu(open, { open = false }) {
            Column(Modifier.width(320.dp).padding(horizontal = 14.dp, vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                ColorPicker(now, 0.05f) { onPick(it) }
                PageButton(plain, enabled = color != null) { onPick(null) }
            }
        }
    }
}

// GLOSSARY
// - PickFace(label, value, modifier, swatch, onClick): the face of a dropdown. PickField(label, value, options, modifier, onPick): a dropdown.
// - NumberField(label, value, wrong, modifier, unit, units, onUnit, onChange): a number to type, with its unit's dropdown (UnitPicker).
// - ColourField(color, plain, own, modifier, onPick): the page's colour, with a picker.
