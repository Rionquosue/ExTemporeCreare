package com.extemporecreare.app.ui.topbar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Redo
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.Contrast
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material.icons.outlined.Save
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.ui.theme.EtcColors

/**
 * The top bar (`uistandards.md` §4): Menu at the far left (a rounded square opening the [MainMenu]), the
 * essential actions Save, Undo and Redo as pills with an icon and a label, and beside
 * Redo a contrast circle that shows the canvas in greyscale and the horizontal mirror, which mirrors
 * the view across the document's up/down axis. No
 * branding while the app is in use (the owner's decision; the splash keeps it). [onUndo] or [onRedo] is `null` when there is no such step.
 */
@Composable
fun TopBar(
    menu: List<MenuCategory>,
    onSave: () -> Unit,
    onUndo: (() -> Unit)?,
    onRedo: (() -> Unit)?,
    onGreyscale: () -> Unit,
    greyscale: Boolean,
    onMirror: () -> Unit,
    mirrored: Boolean,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier.fillMaxWidth().height(BAR_HEIGHT).background(EtcColors.Shell).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        var open by remember { mutableStateOf(false) }
        Box {
            val shape = RoundedCornerShape(14.dp)
            Box(
                Modifier.size(48.dp).shadow(6.dp, shape, ambientColor = EtcColors.Bg, spotColor = EtcColors.Bg)
                    .background(EtcColors.Panel2, shape).border(1.dp, EtcColors.Line, shape)
                    .clickable { open = true }.semantics { contentDescription = "Menu" },
                contentAlignment = Alignment.Center,
            ) { Icon(Icons.Outlined.Menu, null, tint = EtcColors.Text, modifier = Modifier.size(24.dp)) }
            if (open) MainMenu(menu) { open = false }
        }
        Pill(Icons.Outlined.Save, "Save", onSave)
        Pill(Icons.AutoMirrored.Outlined.Undo, "Undo", onUndo)
        Pill(Icons.AutoMirrored.Outlined.Redo, "Redo", onRedo)
        RoundSwitch(Icons.Outlined.Contrast, "Greyscale view", greyscale, onGreyscale)
        RoundSwitch(MirrorIcon, "Horizontal mirror", mirrored, onMirror)
    }
}

/** A pill button: an icon and a label, greyed when there is nothing for it to do ([onClick] `null`). */
@Composable
private fun Pill(icon: ImageVector, label: String, onClick: (() -> Unit)?) {
    val ink = if (onClick != null) EtcColors.Text else EtcColors.Soft.copy(alpha = 0.6f)
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier
            .height(44.dp)
            .shadow(6.dp, shape, ambientColor = EtcColors.Bg, spotColor = EtcColors.Bg)
            .background(EtcColors.Panel2, shape)
            .border(1.dp, if (onClick != null) EtcColors.Line else EtcColors.LineSoft, shape)
            .clickable(enabled = onClick != null) { onClick?.invoke() }
            .semantics { contentDescription = label }
            .padding(horizontal = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(icon, null, tint = ink, modifier = Modifier.size(20.dp))
        Text(label, color = ink, fontSize = 15.sp)
    }
}

/** A round switch with an [icon] for a way of viewing the canvas, gold while [on]. */
@Composable
private fun RoundSwitch(icon: ImageVector, label: String, on: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .size(44.dp)
            .shadow(6.dp, CircleShape, ambientColor = EtcColors.Bg, spotColor = EtcColors.Bg)
            .background(EtcColors.Panel2, CircleShape)
            .border(1.dp, if (on) EtcColors.Gold else EtcColors.Line, CircleShape)
            .toggleable(on, role = Role.Switch) { onClick() }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { Icon(icon, null, tint = if (on) EtcColors.Gold else EtcColors.Text, modifier = Modifier.size(24.dp)) }
}

/** A shape and its mirror image on either side of an upright axis. */
private val MirrorIcon: ImageVector = ImageVector.Builder("Mirror", 24.dp, 24.dp, 24f, 24f).apply {
    val ink = SolidColor(Color.Black)
    path(fill = ink) { moveTo(9.5f, 5f); lineTo(9.5f, 19f); lineTo(2f, 19f); close() }
    path(stroke = ink, strokeLineWidth = 1.6f, strokeLineJoin = StrokeJoin.Round) { moveTo(15.3f, 7.8f); lineTo(15.3f, 18.2f); lineTo(20.8f, 18.2f); close() }
    path(stroke = ink, strokeLineWidth = 1.6f) { moveTo(12f, 2f); lineTo(12f, 22f) }
}.build()

/** The top bar's height: room for its 48 dp controls (§4: starting proportions, subject to touch readability). */
val BAR_HEIGHT = 68.dp

// GLOSSARY
// - TopBar(menu, onSave, onUndo, onRedo, onGreyscale, greyscale, onMirror, mirrored, modifier): the top bar.
// - RoundSwitch(icon, label, on, onClick): the greyscale and horizontal mirror switches. MirrorIcon: a shape and its mirror image.
// - Pill(icon, label, onClick): a pill button with an icon and a label, greyed without an onClick.
// - BAR_HEIGHT: the top bar's height, 68 dp.
