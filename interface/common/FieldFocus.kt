package com.extemporecreare.app.ui.common

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalFocusManager

/** Where the number field being typed in is on the screen, or `null` ([leavesFields], [typedField]). */
class FieldFocus {
    internal var place: LayoutCoordinates? = null
}

/** The [FieldFocus] of the page, given by the page that has [leavesFields]. */
val LocalFieldFocus = compositionLocalOf { FieldFocus() }

/** A touch anywhere in this page outside the number field being typed in leaves the field first, so its number is applied. */
fun Modifier.leavesFields(fields: FieldFocus): Modifier = composed {
    val focus = LocalFocusManager.current
    val page = remember { arrayOfNulls<LayoutCoordinates>(1) }
    onGloballyPositioned { page[0] = it }.pointerInput(fields) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val field = fields.place?.takeIf { it.isAttached } ?: return@awaitEachGesture
            val at = (page[0]?.takeIf { it.isAttached } ?: return@awaitEachGesture).positionInRoot() + down.position
            if (!field.boundsInRoot().contains(at)) focus.clearFocus()
        }
    }
}

/** A number field that applies what was typed ([commit]) when it is left. */
fun Modifier.typedField(commit: () -> Unit): Modifier = composed {
    val fields = LocalFieldFocus.current
    val leave by rememberUpdatedState(commit)
    val own = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val typing = remember { mutableStateOf(false) }
    onFocusChanged {
        if (it.isFocused) {
            fields.place = own[0]
        } else if (typing.value) {
            if (fields.place === own[0]) fields.place = null
            leave()
        }
        typing.value = it.isFocused
    }.onGloballyPositioned {
        own[0] = it
        if (typing.value) fields.place = it
    }
}

// GLOSSARY
// - FieldFocus, LocalFieldFocus: where the number field being typed in is, for its page.
// - Modifier.leavesFields(fields): on a page: a touch outside the field being typed in leaves it.
// - Modifier.typedField(commit): on a number field: what was typed is applied when it is left.
