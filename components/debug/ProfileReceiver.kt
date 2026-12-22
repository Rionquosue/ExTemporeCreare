package com.extemporecreare.app.components.debug

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.core.content.ContextCompat
import com.extemporecreare.app.components.engine.EngineBridge
import org.json.JSONObject

/**
 * The ADB hook for section timing. Only a sender holding `android.permission.DUMP` (the ADB shell)
 * can reach it:
 *
 * - on: `adb shell am broadcast -a com.extemporecreare.app.PROFILE --es cmd on`
 * - report: `adb shell am broadcast -a com.extemporecreare.app.PROFILE --es cmd dump` (add
 *   `--ez reset true` to start a new window after reading)
 * - new window: `--es cmd reset`; off: `--es cmd off`
 *
 * The answer is the broadcast's result data, which `am broadcast` prints:
 * `{"app": Profiler.report(), "engine": debug.profile's report}`.
 */
class ProfileReceiver(private val activity: Activity, private val engine: () -> EngineBridge?) : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent) {
        val cmd = intent.getStringExtra("cmd") ?: "dump"
        val action = when (cmd) {
            "on" -> {
                Profiler.start(activity.window)
                "on"
            }
            "off" -> {
                Profiler.stop()
                "off"
            }
            "reset" -> {
                Profiler.reset()
                "reset"
            }
            "dump" -> "report"
            else -> {
                setResult(1, """{"error":"unknown cmd `$cmd` (on, off, reset, dump)"}""", null)
                return
            }
        }
        val answer = JSONObject().put("cmd", cmd).put("app", Profiler.report())
        val reply = engine()?.execute("debug.profile", JSONObject().put("action", action).toString())
        answer.put("engine", reply?.let { runCatching { JSONObject(it).opt("ok") ?: JSONObject(it) }.getOrNull() } ?: JSONObject.NULL)
        if (cmd == "dump" && intent.getBooleanExtra("reset", false)) {
            Profiler.reset()
            engine()?.execute("debug.profile", """{"action":"reset"}""")
        }
        setResult(0, answer.toString(), null)
    }

    /** Listen while the editor is open; [unregister] when it closes. */
    fun register() {
        ContextCompat.registerReceiver(activity, this, IntentFilter(ACTION), PERMISSION, null, ContextCompat.RECEIVER_EXPORTED)
    }

    fun unregister() {
        activity.unregisterReceiver(this)
        Profiler.stop()
    }

    companion object {
        /** The broadcast action ADB sends. */
        const val ACTION = "com.extemporecreare.app.PROFILE"

        /** The permission a sender must hold: the ADB shell has it, ordinary apps can't. */
        const val PERMISSION = "android.permission.DUMP"
    }
}

// GLOSSARY
// - ProfileReceiver(activity, engine): the ADB broadcast hook for section timing (on, off, reset, dump).
// - onReceive: switch the app and engine timing and answer with both reports as the broadcast's result data.
// - register(), unregister(): listen while the editor is open (only senders with DUMP); stop timing on close.
// - ACTION: "com.extemporecreare.app.PROFILE". PERMISSION: "android.permission.DUMP".
