package com.extemporecreare.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.ui.theme.EtcColors
import kotlin.math.roundToInt

/** The space above and below a setting on the page. */
private val ROOM = 14.dp

/** A setting's name, with a [note] under it when it needs one. */
@Composable
private fun Label(title: String, note: String?, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(title, color = EtcColors.Text, fontSize = 16.sp)
        if (note != null) Text(note, color = EtcColors.Muted, fontSize = 13.sp)
    }
}

/** A setting with a few choices: its name, then [options] as buttons, the [selected] one gold; a [swatch] shows a colour before each label. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun <T> PageChoice(title: String, options: List<Pair<T, String>>, selected: T, note: String? = null, swatch: ((T) -> Color)? = null, onSelect: (T) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(vertical = ROOM), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Label(title, note)
        FlowRow(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((option, text) in options) {
                val on = option == selected
                val shape = RoundedCornerShape(10.dp)
                Row(
                    Modifier.height(44.dp)
                        .background(if (on) EtcColors.Gold else EtcColors.Panel2, shape)
                        .border(1.dp, if (on) EtcColors.Gold else EtcColors.Line, shape)
                        .selectable(on, role = Role.RadioButton) { onSelect(option) }
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    swatch?.let { Box(Modifier.size(18.dp).background(it(option), CircleShape).border(1.dp, if (on) EtcColors.Bg else EtcColors.Muted, CircleShape)) }
                    Text(text, color = if (on) EtcColors.Bg else EtcColors.Text, fontSize = 14.sp)
                }
            }
        }
    }
}

/**
 * A setting on a slider of whole numbers in [range]: its name with the value as [text] says it, and
 * a button back to the [automatic] value. [onChange] gets the value when the slider is let go.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PageSlider(title: String, value: Int, range: IntRange, automatic: Int, note: String, text: (Int) -> String, onChange: (Int) -> Unit) {
    val change by rememberUpdatedState(onChange)
    val slider = remember(value) { SliderState(value.toFloat(), trackRange = range.first.toFloat()..range.last.toFloat()) }
    val now = slider.value.roundToInt()
    Column(Modifier.fillMaxWidth().padding(vertical = ROOM), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Label(title, note, Modifier.weight(1f))
            Text(text(now), color = EtcColors.Gold, fontSize = 16.sp)
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Slider(
                state = slider,
                onValueChange = { slider.value = it },
                onValueChangeFinished = { change(slider.value.roundToInt()) },
                modifier = Modifier.weight(1f).semantics { contentDescription = title; stateDescription = text(now) },
                colors = SliderDefaults.colors(thumbColor = EtcColors.Gold, activeTrackColor = EtcColors.Gold2, inactiveTrackColor = EtcColors.Line),
            )
            PageButton("Automatic", enabled = now != automatic) { change(automatic) }
        }
    }
}

/** A setting that is on or off: the whole row switches it. */
@Composable
fun PageSwitch(title: String, checked: Boolean, note: String? = null, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().toggleable(checked, role = Role.Switch, onValueChange = onChange).padding(vertical = ROOM),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Label(title, note, Modifier.weight(1f))
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = EtcColors.Bg, checkedTrackColor = EtcColors.Gold,
                uncheckedThumbColor = EtcColors.Muted, uncheckedTrackColor = EtcColors.Panel2, uncheckedBorderColor = EtcColors.Line,
            ),
        )
    }
}

/** A setting changed or an action done with buttons: its name and what it is now ([note]), and [actions] at the right. */
@Composable
fun PageAction(title: String, note: String?, actions: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = ROOM),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Label(title, note, Modifier.weight(1f))
        actions()
    }
}

/** A button on the page. */
@Composable
fun PageButton(text: String, enabled: Boolean = true, onClick: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    Box(
        Modifier.heightIn(min = 44.dp).background(EtcColors.Panel2, shape).border(1.dp, if (enabled) EtcColors.Line else EtcColors.LineSoft, shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick).padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (enabled) EtcColors.Text else EtcColors.Soft, fontSize = 14.sp) }
}

/** The line between two settings. */
@Composable
fun PageLine() = Box(Modifier.fillMaxWidth().height(1.dp).background(EtcColors.LineSoft))

// GLOSSARY
// - PageChoice(title, options, selected, note, swatch, onSelect): a setting with a few choices as buttons.
// - PageSlider(title, value, range, automatic, note, text, onChange): a setting on a slider, with a way back to its automatic value.
// - PageSwitch(title, checked, note, onChange): a setting that is on or off. PageAction(title, note, actions): a setting or action with buttons.
// - PageButton(text, enabled, onClick): a button. PageLine(): the line between settings. Label(title, note, modifier): a setting's name and note. ROOM: 14 dp.
