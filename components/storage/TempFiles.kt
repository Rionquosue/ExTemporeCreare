package com.extemporecreare.app.components.storage

import android.content.Context

/**
 * The app's temporary files: everything in its cache folder (copies of documents and boards being
 * opened or saved, and texture images handed to the engine). Nothing there is the only copy of
 * anything. Both calls read the disk: call them off the main thread.
 */
object TempFiles {

    /** The bytes the temporary files take. */
    fun size(context: Context): Long = context.cacheDir.walkBottomUp().filter { it.isFile }.sumOf { it.length() }

    /** Delete the temporary files; their folders stay for the next ones. */
    fun clear(context: Context) {
        context.cacheDir.walkBottomUp().filter { it.isFile }.forEach { it.delete() }
    }
}

// GLOSSARY
// - TempFiles: the app's temporary files (its cache folder). size(context): their bytes. clear(context): delete them, keeping the folders.
