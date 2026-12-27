package com.extemporecreare.app.components.settings

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.mutableStateOf
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

/** What one finger does on the canvas. */
enum class FingerUse(val label: String) { DRAW("Draw"), PAN("Move the canvas") }

/** What touching the canvas with the pen's button held does. */
enum class PenButton(val label: String) { NOTHING("Nothing"), ERASER("Eraser"), PICKER("Colour picker"), PAN("Move the canvas") }

/** What the pen's eraser end does. */
enum class EraserEnd(val label: String) { ERASER("Erase"), NOTHING("Nothing") }

/** What twisting two fingers does to the view: turn it, turn it but catch at the straight positions, or nothing. */
enum class TwistTurn(val label: String) { ON("On"), SNAP("Snap to straight"), OFF("Off") }

/** The interface's size, as a share of the device's own. */
enum class InterfaceSize(val label: String, val scale: Float) { SMALL("Small", 0.85f), NORMAL("Normal", 1f), LARGE("Large", 1.15f) }

/** The colour round the artwork (ARGB). */
enum class WorkspaceColour(val label: String, val argb: Int) {
    NAVY("Navy", 0xFF0C131B.toInt()),
    BLACK("Black", 0xFF000000.toInt()),
    GREY("Grey", 0xFF6E6E6E.toInt()),
    LIGHT("Light grey", 0xFFC8C8C8.toInt()),
}

/** The canvas's sharpness: rendered pixels per screen pixel, each way. */
enum class CanvasQuality(val label: String, val scale: Double) { FAST("Faster", 0.5), BALANCED("Balanced", 0.75), SHARP("Sharp", 1.0) }

/**
 * The app's global settings (the Settings page), kept in the preferences file [FILE]. Each is
 * Compose state, so what reads one follows it. The left-handed layout is the panel layout's own
 * (`PanelLayout.leftHanded`), and New Document keeps the last document's settings itself.
 */
class AppSettings(context: Context) {

    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    var fingerUse by choice("fingerUse", FingerUse.DRAW)
    var penButton by choice("penButton", PenButton.NOTHING)
    var eraserEnd by choice("eraserEnd", EraserEnd.ERASER)
    var twistTurn by choice("twistTurn", TwistTurn.ON)

    /** A two-finger tap undoes and a three-finger tap redoes. */
    var tapUndo by kept({ getBoolean("tapUndo", true) }) { putBoolean("tapUndo", it) }

    /** The pen's pressure curve, for every tool. */
    var pressureCurve by kept({ PressureCurve.through(getFloat("pressureX", 0.5f), getFloat("pressureY", 0.5f)) }) { putFloat("pressureX", it.x).putFloat("pressureY", it.y) }

    var interfaceSize by choice("interfaceSize", InterfaceSize.NORMAL)
    var workspaceColour by choice("workspaceColour", WorkspaceColour.NAVY)

    /** The screen stays on while a document is open. */
    var keepScreenOn by kept({ getBoolean("keepScreenOn", false) }) { putBoolean("keepScreenOn", it) }

    /** Minutes between recovery copies ([RECOVERY_MINUTES]). */
    var recoveryMinutes by kept({ getInt("recoveryMinutes", 2) }) { putInt("recoveryMinutes", it) }

    /** The folders Save as opens in and Export writes into (tree URIs), or null: ask as the system does. */
    var saveFolder by kept({ getString("saveFolder", null) }) { putString("saveFolder", it) }
    var exportFolder by kept({ getString("exportFolder", null) }) { putString("exportFolder", it) }

    var hybridInk by kept({ getBoolean("hybridInk", false) }) { putBoolean("hybridInk", it) }

    var canvasQuality by choice("canvasQuality", CanvasQuality.SHARP)

    /** The most memory undo steps may keep, in percent of the device's own ([UNDO_SHARES]), so it suits whichever device this is. */
    var undoShare by kept({ getInt("undoShare", UNDO_SHARE).coerceIn(UNDO_SHARES) }) { putInt("undoShare", it) }

    /** The debug readout shows over the canvas. */
    var debugReadout by kept({ getBoolean("debugReadout", false) }) { putBoolean("debugReadout", it) }

    /** A setting read once from the preferences with [read], then held as state and saved with [write] when changed. */
    private fun <T> kept(read: SharedPreferences.() -> T, write: SharedPreferences.Editor.(T) -> Unit): ReadWriteProperty<Any?, T> = object : ReadWriteProperty<Any?, T> {
        private val state = mutableStateOf(prefs.read())
        override fun getValue(thisRef: Any?, property: KProperty<*>): T = state.value
        override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
            state.value = value
            prefs.edit().apply { write(value) }.apply()
        }
    }

    /** A choice kept by its name under [key], [default] when unset or unknown. */
    private inline fun <reified E : Enum<E>> choice(key: String, default: E): ReadWriteProperty<Any?, E> {
        val all = enumValues<E>()
        return kept({ all.firstOrNull { it.name == getString(key, null) } ?: default }) { putString(key, it.name) }
    }

    companion object {
        /** The preferences file. */
        const val FILE = "app-settings"

        /** The recovery intervals offered, in minutes. */
        val RECOVERY_MINUTES = listOf(1, 2, 5, 10)

        /** The shares of the device's memory undo steps may be given, in percent, and the automatic one. */
        val UNDO_SHARES = 5..50
        const val UNDO_SHARE = 25
    }
}

// GLOSSARY
// - FingerUse, PenButton, EraserEnd, TwistTurn, InterfaceSize, WorkspaceColour, CanvasQuality: the choices, each with its label (and scale or colour).
// - AppSettings(context): the global settings, kept in the preferences as Compose state.
// - fingerUse, penButton, eraserEnd, twistTurn, tapUndo, pressureCurve: pen and touch.
// - interfaceSize, workspaceColour, keepScreenOn: the interface. recoveryMinutes, saveFolder, exportFolder: files and recovery.
// - hybridInk, canvasQuality, undoShare: performance. debugReadout: the debug readout.
// - kept(read, write), choice(key, default): a setting as state saved when changed; an enum setting.
// - FILE: "app-settings". RECOVERY_MINUTES: the intervals offered. UNDO_SHARES, UNDO_SHARE: the undo memory's range, 5–50 % of the device's, and the automatic 25 %.
