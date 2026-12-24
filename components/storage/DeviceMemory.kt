package com.extemporecreare.app.components.storage

import android.app.ActivityManager
import android.content.Context

/** The device's memory, as the system reports it. */
object DeviceMemory {

    /** The device's memory in bytes. */
    fun total(context: Context): Long =
        ActivityManager.MemoryInfo().also { context.getSystemService(ActivityManager::class.java).getMemoryInfo(it) }.totalMem

    /** [percent] of the device's memory, in bytes. */
    fun share(context: Context, percent: Int): Long = total(context) / 100 * percent
}

// GLOSSARY
// - DeviceMemory: the device's memory. total(context): in bytes. share(context, percent): a part of it.
