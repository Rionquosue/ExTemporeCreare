package com.extemporecreare.app.ui.panels

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.text.input.byValue
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.material3.SliderState
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.AutoFixHigh
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.Contrast
import androidx.compose.material.icons.outlined.DragIndicator
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.Layers
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material.icons.outlined.Texture
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateMap
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.ui.common.MenuOption
import com.extemporecreare.app.ui.common.typedField
import com.extemporecreare.app.ui.theme.EtcColors
import org.json.JSONObject

/** The blend modes the cards offer (`uistandards.md` §7.2) in their groups, as (engine name, label). */
val BLEND_GROUPS = listOf(
    listOf("Normal" to "Normal"),
    listOf("Darken" to "Darken", "Multiply" to "Multiply", "ColorBurn" to "Color Burn"),
    listOf("Lighten" to "Lighten", "Screen" to "Screen", "ColorDodge" to "Color Dodge"),
    listOf("Overlay" to "Overlay", "SoftLight" to "Soft Light", "HardLight" to "Hard Light"),
    listOf("Difference" to "Difference"),
    listOf("Hue" to "Hue", "Saturation" to "Saturation", "Color" to "Color", "Luminosity" to "Luminosity"),
)

/**
 * The modifier menu's layer styles (`uistandards.md` §7.2), as (label, engine command and params
 * to apply, or null where the engine has no matching operation, shown unavailable).
 */
val LAYER_STYLES: List<Pair<String, Pair<String, JSONObject>?>> = listOf(
    "Stroke" to ("effect.apply" to JSONObject().put("effect", "style.stroke")),
    "Bevel & Emboss" to ("effect.apply" to JSONObject().put("effect", "style.bevelEmboss")),
    "Color Overlay" to ("effect.apply" to JSONObject().put("effect", "style.colorOverlay")),
    "Gradient Overlay" to ("effect.apply" to JSONObject().put("effect", "style.gradientOverlay")),
    "Drop Shadow" to ("effect.apply" to JSONObject().put("effect", "stylize.dropShadow")),
    "Outer Glow" to ("effect.apply" to JSONObject().put("effect", "stylize.outerGlow")),
)

/** What a card can ask of the document. */
class LayerCardActions(
    val select: (Long) -> Unit,
    val setVisible: (Long, Boolean) -> Unit,
    val setLocked: (Long, Boolean) -> Unit,
    /** A row's thumbnail ([Thumbnail]), or null when it has nothing to show. */
    val thumbnail: (Long) -> ImageBitmap?,
    val setOpacity: (Long, Int) -> Unit,
    val setFill: (Long, Int) -> Unit,
    /** A texture layer's scale, in percent (100: one image pixel a point). */
    val setTextureScale: (Long, Int) -> Unit,
    val setBlend: (Long, String) -> Unit,
    val addStyle: (Long, String, JSONObject) -> Unit,
    val mask: MaskActions,
)

/** Where a dragged card would go: beside or inside the card [id]. */
data class DropHint(val id: Long, val place: String)

/** The drag of cards by their grips, shared by the panel's cards. */
class CardDrag(
    val onBounds: (Long, Rect, Boolean) -> Unit,
    val onStart: (Long, Float) -> Unit,
    val onMove: (Float) -> Unit,
    val onEnd: () -> Unit,
    val hint: DropHint?,
)

/**
 * One row of the stack as a card (`uistandards.md` §7.1): the modifier menu, the name, its type
 * chip, visibility and the drag grip; below, the type icon, blend mode, Opacity (typed percentage
 * and a larger slider from its arrow, kept in step), Fill (as Photoshop's: the content's opacity,
 * apart from the layer styles) and the mask button ([MaskButton]); a layer's mask shows below as its
 * sublayer ([MaskRow]). A folder has a chevron that shows its rows,
 * indented. The current layer's card is gold-bordered; a drop line shows where a dragged card would go.
 */
@Composable
fun LayerCard(row: JSONObject, depth: Int, actions: LayerCardActions, drag: CardDrag, folders: SnapshotStateMap<Long, Boolean>, masks: MaskContext) {
    val id = row.optLong("id")
    val kind = row.optString("kind")
    val folder = kind == "folder"
    val open = folders[id] ?: true
    val selected = row.optBoolean("current")
    val hint = drag.hint?.takeIf { it.id == id }
    val shape = RoundedCornerShape(14.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .padding(start = (depth * 14).dp)
            .onGloballyPositioned { drag.onBounds(id, it.boundsInRoot(), folder) }
            .background(if (selected) SELECTED_TINT else EtcColors.Panel2.copy(alpha = 0.55f), shape)
            .border(if (hint?.place == "inside" || selected) 1.5.dp else 1.dp, if (hint?.place == "inside" || selected) EtcColors.Gold else EtcColors.LineSoft, shape)
            .clickable { actions.select(id) }
            .padding(start = 4.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (hint?.place == "above") DropLine()
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            var gripY by remember { mutableFloatStateOf(0f) }
            Icon(
                Icons.Outlined.DragIndicator,
                "Drag to reorder",
                tint = EtcColors.Soft,
                modifier = Modifier.size(width = 22.dp, height = 44.dp)
                    .onGloballyPositioned { gripY = it.boundsInRoot().center.y }
                    .pointerInput(id) {
                        var y = 0f
                        detectDragGestures(
                            onDragStart = { y = gripY; drag.onStart(id, y) },
                            onDragEnd = { drag.onEnd() },
                            onDragCancel = { drag.onEnd() },
                        ) { change, delta ->
                            change.consume()
                            y += delta.y
                            drag.onMove(y)
                        }
                    },
            )
            Thumbnail(actions.thumbnail(id), kind)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (folder) {
                        Icon(
                            if (open) Icons.Outlined.ExpandMore else Icons.Outlined.ChevronRight,
                            if (open) "Collapse" else "Expand",
                            tint = EtcColors.Muted,
                            modifier = Modifier.size(22.dp).clickable { folders[id] = !open },
                        )
                    }
                    Text(row.optString("name"), color = EtcColors.Text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                    // A filter layer filters what is below it, mixed at its Opacity; it has no styles, blend, Fill or mask of its own.
                    if (kind != "filter") {
                        StyleMenu { label, command, params -> actions.addStyle(id, command, params.put("_label", label)) }
                        MaskButton(row, masks, actions.mask)
                    }
                    val visible = row.optBoolean("visible", true)
                    CardIcon(if (visible) Icons.Outlined.Visibility else Icons.Outlined.VisibilityOff, if (visible) "Hide" else "Show", if (visible) EtcColors.Text else EtcColors.Soft) { actions.setVisible(id, !visible) }
                    val locked = row.optBoolean("locked")
                    CardIcon(if (locked) Icons.Outlined.Lock else Icons.Outlined.LockOpen, if (locked) "Unlock" else "Lock", if (locked) EtcColors.Gold else EtcColors.Text) { actions.setLocked(id, !locked) }
                }
                // With large text the blend mode has a row of its own, so that its name can be read.
                val large = LocalDensity.current.fontScale > 1.3f
                if (large && kind != "filter") BlendPicker(row.optString("blend", "Normal"), Modifier.fillMaxWidth()) { actions.setBlend(id, it) }
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (!large && kind != "filter") BlendPicker(row.optString("blend", "Normal"), Modifier.weight(1f)) { actions.setBlend(id, it) }
                    PercentControl("Opacity", row.optDouble("opacity", 100.0).toInt(), Modifier) { actions.setOpacity(id, it) }
                    if (kind != "filter") PercentControl("Fill", row.optDouble("fill", 100.0).toInt(), Modifier) { actions.setFill(id, it) }
                }
            }
        }
        if (kind == "texture") {
            Row(Modifier.padding(start = 30.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PercentControl("Scale", (row.optDouble("scale", 1.0) * 100).toInt(), Modifier, max = 1000) { actions.setTextureScale(id, it.coerceAtLeast(1)) }
            }
        }
        Box(Modifier.padding(start = 16.dp)) { MaskRow(row, masks, actions.mask) }
        if (hint?.place == "below") DropLine()
    }
    if (folder && open) {
        val children = row.optJSONArray("children")
        for (i in 0 until (children?.length() ?: 0)) children?.optJSONObject(i)?.let { LayerCard(it, depth + 1, actions, drag, folders, masks) }
    }
}

/**
 * A row's thumbnail: its art on a checkerboard (transparency), or the row type's icon when it has
 * nothing to show (an empty layer, a folder, a filter layer).
 */
@Composable
private fun Thumbnail(image: ImageBitmap?, kind: String) {
    val shape = RoundedCornerShape(10.dp)
    Box(Modifier.size(56.dp).clip(shape).border(1.dp, EtcColors.Line, shape), contentAlignment = Alignment.Center) {
        Canvas(Modifier.matchParentSize()) {
            val cell = 7.dp.toPx()
            drawRect(CHECK_LIGHT)
            var y = 0f
            var row = 0
            while (y < size.height) {
                var x = if (row % 2 == 0) 0f else cell
                while (x < size.width) {
                    drawRect(CHECK_DARK, androidx.compose.ui.geometry.Offset(x, y), androidx.compose.ui.geometry.Size(cell, cell))
                    x += cell * 2
                }
                y += cell
                row++
            }
        }
        if (image != null) {
            Image(image, null, Modifier.matchParentSize(), contentScale = ContentScale.Fit)
        } else {
            Icon(iconOf(kind), null, tint = EtcColors.Shell, modifier = Modifier.size(24.dp))
        }
    }
}

/** How wide a card's controls are for the finger, whatever their picture's size. */
val CARD_TARGET = 44.dp

/** A small icon button on a card. */
@Composable
private fun CardIcon(icon: ImageVector, description: String, tint: androidx.compose.ui.graphics.Color, onClick: () -> Unit) {
    Box(Modifier.size(CARD_TARGET, 30.dp).clip(RoundedCornerShape(8.dp)).clickable(onClick = onClick).semantics { contentDescription = description }, contentAlignment = Alignment.Center) {
        Icon(icon, null, tint = tint, modifier = Modifier.size(20.dp))
    }
}

/** The current layer's card fill (`uistandards.md` §3.2: a warm tinted card) and the thumbnail checkerboard's two greys. */
private val SELECTED_TINT = androidx.compose.ui.graphics.Color(0xFF3A3328)
private val CHECK_LIGHT = androidx.compose.ui.graphics.Color(0xFFE9E9E9)
private val CHECK_DARK = androidx.compose.ui.graphics.Color(0xFFCFCFCF)

/** The drop indicator line. */
@Composable
private fun DropLine() {
    Box(Modifier.fillMaxWidth().height(3.dp).background(EtcColors.Gold, RoundedCornerShape(2.dp)))
}

/** A row type's icon. */
private fun iconOf(kind: String): ImageVector = when (kind) {
    "folder" -> Icons.Outlined.Folder
    "raster" -> Icons.Outlined.Image
    "texture" -> Icons.Outlined.Texture
    "filter" -> Icons.Outlined.AutoAwesome
    else -> Icons.Outlined.Layers
}

/** The modifier menu: the layer styles, those without an engine operation shown unavailable. */
@Composable
private fun StyleMenu(onPick: (String, String, JSONObject) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        CardIcon(Icons.Outlined.AutoFixHigh, "Layer styles", EtcColors.Text) { open = true }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((label, op) in LAYER_STYLES) {
                DropdownMenuItem(
                    text = { Text(if (op == null) "$label (not available yet)" else label) },
                    enabled = op != null,
                    onClick = { open = false; op?.let { (command, params) -> onPick(label, command, JSONObject(params.toString())) } },
                )
            }
        }
    }
}

/** The blend mode dropdown. */
@Composable
private fun BlendPicker(current: String, modifier: Modifier, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Column(modifier) {
        Text("Blend mode", color = EtcColors.Muted, fontSize = 12.sp)
        Box {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 32.dp).background(EtcColors.Shell.copy(alpha = 0.6f), RoundedCornerShape(8.dp)).border(1.dp, EtcColors.Line, RoundedCornerShape(8.dp))
                    .clickable { open = true }.padding(start = 8.dp, end = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(BLEND_GROUPS.flatten().firstOrNull { it.first == current }?.second ?: current, color = EtcColors.Text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                Icon(Icons.Outlined.KeyboardArrowDown, null, tint = EtcColors.Muted, modifier = Modifier.size(18.dp))
            }
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                BLEND_GROUPS.forEachIndexed { i, group ->
                    if (i > 0) HorizontalDivider()
                    for ((name, label) in group) MenuOption(label, name == current) { open = false; onPick(name) }
                }
            }
        }
    }
}

/**
 * A percentage property, 0–[max] % (100 by default; `uistandards.md` §7.1): the value typed
 * directly (committed on Done or when the field loses focus), the % sign, and an arrow opening a
 * larger slider that names the property; both show the same value.
 */
@Composable
private fun PercentControl(label: String, value: Int, modifier: Modifier, enabled: Boolean = true, max: Int = 100, onSet: (Int) -> Unit) {
    var v by remember(value) { mutableFloatStateOf(value.toFloat()) }
    val typed = remember(value) { TextFieldState(value.toString()) }
    var open by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    // No number: back to the value it had.
    val commit = {
        val n = typed.text.toString().toIntOrNull()?.coerceIn(0, max) ?: value
        v = n.toFloat()
        typed.setTextAndPlaceCursorAtEnd(n.toString())
        if (n != value) onSet(n)
    }
    Column(modifier) {
        Text(label, color = EtcColors.Muted, fontSize = 12.sp)
        Row(
            Modifier.heightIn(min = 32.dp).background(EtcColors.Shell.copy(alpha = 0.6f), RoundedCornerShape(8.dp)).border(1.dp, EtcColors.Line, RoundedCornerShape(8.dp)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicTextField(
                state = typed,
                inputTransformation = InputTransformation.byValue { _, new -> new.filter { it.isDigit() }.take(max.toString().length) },
                enabled = enabled,
                lineLimits = TextFieldLineLimits.SingleLine,
                textStyle = TextStyle(color = if (enabled) EtcColors.Text else EtcColors.Soft, fontSize = 12.sp),
                cursorBrush = SolidColor(EtcColors.Gold),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
                onKeyboardAction = { focus.clearFocus() },
                modifier = Modifier.widthIn(min = CARD_TARGET).width(IntrinsicSize.Min).typedField(commit).semantics { contentDescription = "$label percent" },
                decorator = { field -> Box(Modifier.heightIn(min = 32.dp).padding(start = 8.dp), contentAlignment = Alignment.CenterStart) { field() } },
            )
            Box {
                Row(
                    Modifier.widthIn(min = CARD_TARGET).heightIn(min = 32.dp).clickable(enabled = enabled) { open = true }.semantics { contentDescription = "$label slider" },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.End,
                ) {
                    Text("%", color = EtcColors.Muted, fontSize = 12.sp)
                    Icon(Icons.Outlined.ArrowDropDown, null, tint = if (enabled) EtcColors.Muted else EtcColors.Soft, modifier = Modifier.size(22.dp))
                }
                DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                    Column(Modifier.width(240.dp).padding(horizontal = 14.dp, vertical = 6.dp)) {
                        Text("$label ${v.toInt()}%", color = EtcColors.Text, fontSize = 13.sp)
                        val slide = remember(max) { SliderState(v, trackRange = 0f..max.toFloat()) }
                        slide.value = v
                        Slider(
                            state = slide,
                            onValueChange = { v = it; typed.setTextAndPlaceCursorAtEnd(it.toInt().toString()) },
                            onValueChangeFinished = { onSet(v.toInt()) },
                            modifier = Modifier.semantics { contentDescription = label },
                            colors = SliderDefaults.colors(thumbColor = EtcColors.Gold, activeTrackColor = EtcColors.Gold2, inactiveTrackColor = EtcColors.Line),
                        )
                    }
                }
            }
        }
    }
}

// GLOSSARY
// - BLEND_GROUPS: the cards' blend modes in their groups (engine name, label). CARD_TARGET: how wide a card's controls are, 44 dp.
// - LAYER_STYLES: the modifier menu's styles (label, engine command and params, or null when unavailable).
// - LayerCardActions: what a card asks of the document (select, visibility, lock, thumbnail, opacity, Fill, blend, add a style, mask).
// - DropHint: where a dragged card would go. CardDrag: the grip drag shared by the cards.
// - LayerCard(row, depth, actions, drag, folders): one row as a card, a folder's rows below it unless collapsed in folders.
// - DropLine(): the drop indicator.
// - iconOf(kind): a row type's icon.
// - Thumbnail(image, kind): a row's art on a checkerboard, else its icon. CardIcon(icon, description, tint, onClick): a card's icon button.
// - SELECTED_TINT, CHECK_LIGHT, CHECK_DARK: the current card's fill and the checkerboard's greys.
// - StyleMenu(onPick): the modifier menu.
// - BlendPicker(current, modifier, onPick): the blend mode dropdown.
// - PercentControl(label, value, modifier, enabled, max, onSet): typed percentage with a slider popover.
