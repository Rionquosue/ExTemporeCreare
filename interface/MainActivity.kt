package com.extemporecreare.app.ui

import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.view.ContextThemeWrapper
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import com.extemporecreare.app.components.documents.DocumentSettings
import com.extemporecreare.app.components.documents.RecentFiles
import com.extemporecreare.app.ui.common.UnsavedDialog
import com.extemporecreare.app.ui.document.NewDocumentDialog
import com.extemporecreare.app.ui.editor.EditorRequests
import com.extemporecreare.app.ui.editor.EditorScreen
import com.extemporecreare.app.ui.editor.EditorState
import com.extemporecreare.app.ui.panels.BoardActions
import com.extemporecreare.app.ui.settings.SettingsActions
import com.extemporecreare.app.ui.settings.SettingsScreen
import com.extemporecreare.app.ui.settings.SettingsView
import com.extemporecreare.app.ui.splash.SplashActions
import com.extemporecreare.app.ui.splash.SplashScreen
import com.extemporecreare.app.ui.theme.EtcColors
import com.extemporecreare.app.ui.theme.EtcScheme
import kotlin.math.roundToInt

/**
 * The app's activity (`uistandards.md` §5.1): a cold launch shows the opening splash; returning
 * from another app, sleep or a configuration change keeps the editor as it was (the activity
 * isn't recreated for configuration changes). It holds the system pickers for Save As (a new `.etc`
 * file), Open, Locate (a missing recent file), the folder Export writes into, the Settings page's
 * default folders and the reference board (add an image, open, save, relink), and the New Document
 * dialog. The interface is laid out at the size the settings choose ([showInterface]).
 */
class MainActivity : ComponentActivity() {

    /** The editor's state, made once. */
    private lateinit var state: EditorState

    /** The dialog showing over the screen, if any. */
    private enum class DialogShown { NONE, NEW_DOCUMENT }
    private var dialog by mutableStateOf(DialogShown.NONE)

    /** The recent file a Locate replaces. */
    private var locating: RecentFiles.Recent? = null

    private val saveAs = registerForActivityResult(SaveIn(ETC_MIME)) { uri -> state.savedAs(uri) }
    private val open = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { state.open(it) } }
    private val locate = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { relocated(it) } }
    private val exportFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri -> uri?.let { state.exportTo(it) } }

    /** The Settings page's folders. */
    private val pickSaveFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri -> uri?.let { state.folders.choose(it, state.settings::saveFolder) } }
    private val pickExportFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri -> uri?.let { state.folders.choose(it, state.settings::exportFolder) } }

    /** What the Settings page shows, kept while the interface is laid out again. */
    private val settingsView = SettingsView()

    /** The device's own density, which the interface size is a share of. */
    private var deviceDensity = 0

    /** The reference board's pickers: add an image, open or save a `.etcr`, relink a missing image. */
    private val boardAdd = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { state.boardDone(state.board.addImage(it)) } }
    private val boardOpen = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { state.boardSelected = null; state.boardDone(state.board.open(it)) } }
    private val boardSave = registerForActivityResult(SaveIn(ETCR_MIME)) { uri -> uri?.let { state.boardDone(state.board.save(it)) } }
    private val boardRelink = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { file -> relinking?.let { state.boardDone(state.board.relink(it, file)) } }; relinking = null }

    /** The board image a Relink replaces. */
    private var relinking: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // The system bars stay the system's: light icons over the app's dark shell, the app laid out between them.
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        state = EditorState(applicationContext)
        state.askSaveAs = { saveAs.launch(state.fileName()) }
        state.start()
        val requests = EditorRequests(
            newDocument = { dialog = DialogShown.NEW_DOCUMENT },
            saveAs = state.askSaveAs,
            open = { open.launch(arrayOf("*/*")) },
            exportFolder = { export() },
        )
        val board = BoardActions(
            add = { boardAdd.launch(arrayOf("image/*")) },
            newBoard = { state.boardSelected = null; state.board.newBoard(); state.boardChanged() },
            open = { boardOpen.launch(arrayOf("*/*")) },
            save = { state.board.uri?.let { state.boardDone(state.board.save(it)) } ?: boardSave.launch("References.etcr") },
            relink = { relinking = it; boardRelink.launch(arrayOf("image/*")) },
            embed = { state.boardEmbed(it) },
            select = { state.boardSelected = it },
            changed = { state.boardChanged() },
            picture = { state.boardPicture(it) },
        )
        val splash = SplashActions(
            back = { state.backToDocument() },
            newDocument = { dialog = DialogShown.NEW_DOCUMENT },
            open = { open.launch(arrayOf("*/*")) },
            openRecent = { state.open(it.uri) },
            locate = { locating = it; locate.launch(arrayOf("*/*")) },
            remove = { state.forget(it.uri) },
            settings = { state.openSettings() },
        )
        val settings = SettingsActions(
            chooseSaveFolder = { pickSaveFolder.launch(state.folders.document(state.settings.saveFolder)) },
            chooseExportFolder = { pickExportFolder.launch(state.folders.document(state.settings.exportFolder)) },
            resized = { showInterface() },
        )
        content = {
            // Laid out inside the status bar, navigation bar and any display cutout, never under them.
            Box(Modifier.fillMaxSize().background(EtcColors.Shell).windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout))) {
                when (state.screen) {
                    EditorState.Screen.SPLASH -> SplashScreen(state.recents, state.recentsRevision, state.documentOpen, splash)
                    EditorState.Screen.SETTINGS -> SettingsScreen(state, settingsView, settings)
                    EditorState.Screen.EDITOR -> EditorScreen(state, requests, board)
                }
            }
            when (dialog) {
                DialogShown.NEW_DOCUMENT -> NewDocumentDialog(DocumentSettings.defaults(this), state.engine, { dialog = DialogShown.NONE; state.newDocument(it) }, { dialog = DialogShown.NONE })
                DialogShown.NONE -> {}
            }
            state.unsaved?.let { UnsavedDialog(it) }
        }
        showInterface()
    }

    /** What the activity shows. */
    private var content: @Composable () -> Unit = {}

    /** Lay the interface out at the size the settings choose: pop-ups and dialogs follow it too. */
    private fun showInterface() {
        deviceDensity = resources.configuration.densityDpi
        val scale = state.settings.interfaceSize.scale
        val sized = ContextThemeWrapper(this, theme)
        if (scale != 1f) sized.applyOverrideConfiguration(Configuration().apply { densityDpi = (deviceDensity * scale).roundToInt() })
        // A change of the device's configuration (turning it) reaches the interface at the chosen size too.
        val frame = object : FrameLayout(this) {
            override fun dispatchConfigurationChanged(newConfig: Configuration) =
                super.dispatchConfigurationChanged(Configuration(newConfig).apply { densityDpi = (densityDpi * scale).roundToInt() })
        }
        frame.addView(ComposeView(sized).apply { setContent { MaterialTheme(EtcScheme) { content() } } })
        setContentView(frame)
    }

    /** The device's display size changed: lay out from the new one. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (newConfig.densityDpi != deviceDensity) showInterface()
    }

    /** Export into the default folder when one is set and can be written, else ask for one. */
    private fun export() {
        val folder = state.settings.exportFolder
        if (folder != null && state.folders.usable(folder)) {
            state.exportTo(Uri.parse(folder))
            return
        }
        if (folder != null) state.message = "The default export folder can't be reached: choose a folder"
        exportFolder.launch(state.folders.document(folder))
    }

    /** The system's Save as for a file of type [mime], opened in the default save folder when one is set. */
    private inner class SaveIn(mime: String) : ActivityResultContracts.CreateDocument(mime) {
        override fun createIntent(context: Context, input: String): Intent = super.createIntent(context, input).apply {
            state.folders.document(state.settings.saveFolder)?.let { putExtra(DocumentsContract.EXTRA_INITIAL_URI, it) }
        }
    }

    /** A Locate picked [uri] for a missing recent file: it takes the old entry's place and opens. */
    private fun relocated(uri: Uri) {
        locating?.let { state.forget(it.uri) }
        locating = null
        state.open(uri)
    }

    /** Going to the background: a recovery copy of unsaved work (§5.1). */
    override fun onPause() {
        super.onPause()
        state.saveRecovery()
        state.backgroundBoard()
    }

    /** The system wants memory back, or the app is out of sight. */
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        state.trimMemory(level)
    }

    override fun onDestroy() {
        super.onDestroy()
        if (isFinishing) state.close()
    }

    companion object {
        /** The `.etc` MIME type (`filestandard.md`). */
        const val ETC_MIME = "application/x-ex-tempore-creare"

        /** The `.etcr` MIME type (`filestandard.md` §7.1). */
        const val ETCR_MIME = "application/x-ex-tempore-creare-reference"
    }
}

// GLOSSARY
// - MainActivity: the app's activity: splash, Settings page or editor laid out between the system bars, the pickers and the dialogs.
// - state: the editor's state. DialogShown, dialog: the dialog showing. locating: the recent file a Locate replaces.
// - saveAs, open, locate, exportFolder: the pickers' launchers.
// - boardAdd, boardOpen, boardSave, boardRelink: the reference board's pickers. relinking: the image a Relink replaces.
// - onPause(): a recovery copy, and the reference board kept or saved, when going to the background.
// - onTrimMemory(level): give memory back when the system asks. onDestroy(): the session closes with the app.
// - relocated(uri): a located file replaces its missing entry and opens.
// - pickSaveFolder, pickExportFolder: the Settings page's folder pickers. SaveIn(mime): Save as, opened in the default save folder.
// - content, showInterface(), deviceDensity, onConfigurationChanged: the interface laid out at the chosen size. settingsView: what the Settings page shows.
// - export(): export into the default folder, or ask for one.
// - ETC_MIME, ETCR_MIME: the .etc and .etcr MIME types.
