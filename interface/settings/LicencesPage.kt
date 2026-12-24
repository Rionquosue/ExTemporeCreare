package com.extemporecreare.app.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.extemporecreare.app.ui.theme.EtcColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A licence text packaged with the app: what it covers, its name and its file in the `licences` assets. */
class Licence(val covers: String, val name: String, val file: String)

/** The licences shown (`bundleLicences` in `app/build.gradle.kts` packages their texts). */
val LICENCES = listOf(
    Licence("Ex-Tempore Creare", "GNU General Public License 3.0", "app-gpl-3.0.txt"),
    Licence("Engine (from VectorCraft)", "MIT License", "engine-mit.txt"),
    Licence("Engine: third-party notices", "Notices", "engine-notice.txt"),
    Licence("Engine, Jetpack Compose, AndroidX, Kotlin and Material icons", "Apache License 2.0", "apache-2.0.txt"),
    Licence("JPEG encoder", "MIT License", "jpeg-encoder-mit.txt"),
    Licence("JPEG encoder: Independent JPEG Group", "Notice", "jpeg-encoder-ijg.txt"),
    Licence("JPEG encoder: SIMD code", "Notice", "jpeg-encoder-simd.txt"),
    Licence("PDF reader (hayro)", "MIT License", "hayro-mit.txt"),
    Licence("PDF character maps (hayro-cmap)", "Licence", "hayro-cmap.txt"),
    Licence("Inter", "SIL Open Font License 1.1", "font-inter.txt"),
    Licence("Source Sans 3", "SIL Open Font License 1.1", "font-source-sans.txt"),
    Licence("Source Serif 4", "SIL Open Font License 1.1", "font-source-serif.txt"),
)

/** The licences: what each covers, opening its text with [onOpen]. */
@Composable
fun LicenceList(onOpen: (Licence) -> Unit) {
    LICENCES.forEachIndexed { i, licence ->
        if (i > 0) PageLine()
        Column(Modifier.fillMaxWidth().clickable(role = Role.Button) { onOpen(licence) }.padding(vertical = 14.dp)) {
            Text(licence.covers, color = EtcColors.Text, fontSize = 16.sp)
            Text(licence.name, color = EtcColors.Muted, fontSize = 13.sp)
        }
    }
}

/** [licence]'s text. */
@Composable
fun LicenceText(licence: Licence) {
    val context = LocalContext.current
    val text by produceState("", licence) {
        value = withContext(Dispatchers.IO) {
            runCatching { context.assets.open("licences/${licence.file}").bufferedReader().use { it.readText() } }.getOrElse { "The text couldn't be read: ${it.message}" }
        }
    }
    Text(text, color = EtcColors.Text, fontSize = 12.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.padding(vertical = 14.dp))
}

// GLOSSARY
// - Licence(covers, name, file): a packaged licence text. LICENCES: those shown.
// - LicenceList(onOpen): the list. LicenceText(licence): one's text.
