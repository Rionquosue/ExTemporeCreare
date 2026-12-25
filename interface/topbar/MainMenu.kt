package com.extemporecreare.app.ui.topbar

import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import com.extemporecreare.app.ui.theme.EtcColors

/** A main menu entry. */
data class MenuEntry(val label: String, val action: () -> Unit)

/** A main menu category and its [entries]. */
data class MenuCategory(val label: String, val entries: List<MenuEntry>)

/** The height of a category or an entry. */
private val ROW = 48.dp

/**
 * The main menu (`uistandards.md` §4): a window popping up under the Menu button, its [categories]
 * on the left and the chosen one's entries on the right, each as wide as its longest text needs. It is as tall as the longest category
 * needs, so it stays the same size from one to the next. A tap outside or Back closes it.
 */
@Composable
fun MainMenu(categories: List<MenuCategory>, onClose: () -> Unit) {
    var chosen by remember { mutableIntStateOf(0) }
    val shape = RoundedCornerShape(16.dp)
    val below = with(LocalDensity.current) { 56.dp.roundToPx() }
    Popup(offset = IntOffset(0, below), onDismissRequest = onClose, properties = PopupProperties(focusable = true)) {
        Row(
            Modifier.shadow(12.dp, shape).background(EtcColors.Panel, shape).border(1.dp, EtcColors.Line, shape)
                .height(ROW * maxOf(categories.size, categories.maxOf { it.entries.size }) + 16.dp),
        ) {
            Column(Modifier.widthIn(min = 132.dp).width(IntrinsicSize.Max).fillMaxHeight().padding(8.dp).selectableGroup()) {
                categories.forEachIndexed { i, category ->
                    val on = i == chosen
                    MenuRow(
                        category.label, if (on) EtcColors.Gold else EtcColors.Muted,
                        Modifier.background(if (on) EtcColors.Panel2 else Color.Transparent).selectable(on, role = Role.Tab) { chosen = i },
                    )
                }
            }
            Box(Modifier.width(1.dp).fillMaxHeight().background(EtcColors.Line))
            Column(Modifier.widthIn(min = 220.dp).width(IntrinsicSize.Max).padding(8.dp)) {
                for (entry in categories[chosen].entries) {
                    MenuRow(entry.label, EtcColors.Text, Modifier.clickable(role = Role.Button) { onClose(); entry.action() })
                }
            }
        }
    }
}

/** A row of the menu; [behaviour] is its background and what a tap does. */
@Composable
private fun MenuRow(text: String, color: Color, behaviour: Modifier) {
    Box(
        Modifier.fillMaxWidth().height(ROW).clip(RoundedCornerShape(10.dp)).then(behaviour).padding(horizontal = 12.dp),
        contentAlignment = Alignment.CenterStart,
    ) { Text(text, color = color, fontSize = 15.sp, maxLines = 1) }
}

// GLOSSARY
// - MenuEntry: a main menu entry (label, action). MenuCategory: a category (label, entries).
// - MainMenu(categories, onClose): the main menu's window. chosen: the category shown.
// - MenuRow(text, color, behaviour): a category or an entry. ROW: its height, 48 dp.
