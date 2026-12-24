package com.extemporecreare.app.components.storage

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import com.extemporecreare.app.components.engine.UriReplace
import kotlin.reflect.KMutableProperty0

/**
 * The folders the user chose as defaults (tree URIs kept as text in the settings): the app's lasting
 * access to them, their names, and whether they can still be written in.
 */
class ChosenFolders(private val context: Context) {

    private val access = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

    /** Keep [tree] in [setting], with access to it across restarts. */
    fun choose(tree: Uri, setting: KMutableProperty0<String?>) {
        runCatching { context.contentResolver.takePersistableUriPermission(tree, access) }
        setting.set(tree.toString())
    }

    /** [folder]'s own document URI (where a system picker opens), or null when none is set. */
    fun document(folder: String?): Uri? = folder?.let { runCatching { Uri.parse(it).let { t -> DocumentsContract.buildDocumentUriUsingTree(t, DocumentsContract.getTreeDocumentId(t)) } }.getOrNull() }

    /** [folder]'s name, or null when it can't be reached (deleted, or its storage taken out). Asks its provider: call off the main thread. */
    fun name(folder: String): String? = document(folder)?.let { runCatching { UriReplace(context).displayName(it) }.getOrNull() }?.ifEmpty { null }

    /** Whether files can be written in [folder]: the app still has access and the folder is there. */
    fun usable(folder: String): Boolean =
        context.contentResolver.persistedUriPermissions.any { it.uri.toString() == folder && it.isWritePermission } && name(folder) != null
}

// GLOSSARY
// - ChosenFolders(context): the default folders' access and names. access: read and write.
// - choose(tree, setting): keep a folder in a setting, with lasting access. document(folder): its document URI.
// - name(folder): its name, null when it can't be reached. usable(folder): whether files can be written in it.
