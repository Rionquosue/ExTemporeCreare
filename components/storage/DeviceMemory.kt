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

    /** What the decoded images of the open document may take, in bytes: an eighth of the device's memory, at most [IMAGES_MOST]. */
    fun images(context: Context): Long = minOf(total(context) / 8, IMAGES_MOST)

    /** The most memory for decoded images on any device, 384 MB. */
    private const val IMAGES_MOST = 384L shl 20
}

// GLOSSARY
// - DeviceMemory: the device's memory. total(context): in bytes. share(context, percent): a part of it. images(context), IMAGES_MOST: what decoded images may take, an eighth, at most 384 MB.
