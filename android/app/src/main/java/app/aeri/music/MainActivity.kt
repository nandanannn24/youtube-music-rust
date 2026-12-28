package app.aeri.music

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.KeyEvent
import android.view.View
import android.view.WindowManager
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import com.google.androidgamesdk.GameActivity
import java.io.File
import java.io.FileOutputStream

class MainActivity : GameActivity() {
    companion object {
        init {
            System.loadLibrary("c++_shared")
            System.loadLibrary("ytm_rs")
        }
    }

    private var pendingPickReqId: Long = 0L
    private var pendingSaveName: String = "export"
    private lateinit var openDocLauncher: ActivityResultLauncher<Intent>
    private lateinit var notifPermLauncher: ActivityResultLauncher<String>

    override fun onCreate(savedInstanceState: Bundle?) {
        AeriBridge.attach(this)

        super.onCreate(savedInstanceState)

        WindowCompat.setDecorFitsSystemWindows(window, false)

        openDocLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val reqId = pendingPickReqId
            pendingPickReqId = 0L
            if (reqId == 0L) return@registerForActivityResult
            if (result.resultCode != RESULT_OK || result.data == null) {
                AeriBridge.deliverPickedFiles(reqId, emptyArray())
                return@registerForActivityResult
            }
            val data = result.data ?: return@registerForActivityResult
            val out = ArrayList<String>()
            val clip = data.clipData
            if (clip != null) {
                for (i in 0 until clip.itemCount) {
                    copyUriToCache(clip.getItemAt(i).uri)?.let(out::add)
                }
            } else {
                data.data?.let { uri ->
                    copyUriToCache(uri)?.let(out::add)
                }
            }
            AeriBridge.deliverPickedFiles(reqId, out.toTypedArray())
        }

        notifPermLauncher = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                window.decorView.postDelayed({
                    if (!isFinishing && !isDestroyed) {
                        notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }, 1500)
            }
        }

        ViewCompat.requestApplyInsets(window.decorView)

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (!AeriBridge.handleBack()) {
                    moveTaskToBack(true)
                }
            }
        })

        intent?.dataString?.let { AeriBridge.reportDeepLink(it) }
    }

    override fun onApplyWindowInsets(v: View, insets: WindowInsetsCompat): WindowInsetsCompat {
        val density = resources.displayMetrics.density.coerceAtLeast(1f)
        val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
        AeriBridge.reportInsets(
            top = bars.top / density,
            bottom = bars.bottom / density,
            left = bars.left / density,
            right = bars.right / density,
            imeBottom = (ime.bottom - bars.bottom).coerceAtLeast(0) / density,
        )
        return super.onApplyWindowInsets(v, insets)
    }

    override fun onResume() {
        super.onResume()
        AeriBridge.attach(this)
        ViewCompat.requestApplyInsets(window.decorView)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        AeriBridge.attach(this)
        intent.dataString?.let { AeriBridge.reportDeepLink(it) }
        ViewCompat.requestApplyInsets(window.decorView)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK) return true
        return super.onKeyDown(keyCode, event)
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK) {
            if (!AeriBridge.handleBack()) {
                moveTaskToBack(true)
            }
            return true
        }
        return super.onKeyUp(keyCode, event)
    }

    override fun onDestroy() {
        super.onDestroy()
        AeriBridge.detach(this)
    }

    fun launchDocumentPicker(reqId: Long, mode: Int, title: String, fileName: String, extCsv: String, multiple: Boolean) {
        runOnUiThread {
            pendingPickReqId = reqId
            pendingSaveName = fileName.ifBlank { "export" }
            val intent = when (mode) {
                2 -> Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
                3 -> Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = mimeForExt(extCsv.split(',').firstOrNull().orEmpty())
                    putExtra(Intent.EXTRA_TITLE, pendingSaveName)
                }
                else -> Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    if (multiple) putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                    val mimes = extCsv.split(',').filter { it.isNotBlank() }.map { mimeForExt(it) }.distinct()
                    if (mimes.isNotEmpty() && !mimes.contains("*/*")) {
                        putExtra(Intent.EXTRA_MIME_TYPES, mimes.toTypedArray())
                    }
                }
            }
            if (title.isNotBlank()) {
                intent.putExtra(Intent.EXTRA_TITLE, title)
            }
            try {
                openDocLauncher.launch(intent)
            } catch (_: Exception) {
                pendingPickReqId = 0L
                AeriBridge.deliverPickedFiles(reqId, emptyArray())
            }
        }
    }

    fun applyKeepScreenOn(on: Boolean) {
        runOnUiThread {
            if (on) {
                window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
    }

    fun showSoftKeyboard() {
        runOnUiThread {
            WindowCompat.getInsetsController(window, window.decorView).show(WindowInsetsCompat.Type.ime())
        }
    }

    fun hideSoftKeyboard() {
        runOnUiThread {
            WindowCompat.getInsetsController(window, window.decorView).hide(WindowInsetsCompat.Type.ime())
        }
    }

    private fun copyUriToCache(uri: Uri): String? {
        return try {
            val name = queryDisplayName(uri) ?: "import_${System.currentTimeMillis()}"
            val safe = name.replace(Regex("[^A-Za-z0-9._-]"), "_")
            val destDir = File(cacheDir, "picked").apply { mkdirs() }
            val dest = File(destDir, safe)
            contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(dest).use { output -> input.copyTo(output) }
            } ?: return null
            dest.absolutePath
        } catch (_: Exception) {
            null
        }
    }

    private fun queryDisplayName(uri: Uri): String? {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) return cursor.getString(idx)
            }
        }
        return uri.lastPathSegment
    }

    private fun mimeForExt(ext: String): String = when (ext.lowercase()) {
        "mp3" -> "audio/mpeg"
        "m4a" -> "audio/mp4"
        "flac" -> "audio/flac"
        "ogg", "opus" -> "audio/ogg"
        "wma" -> "audio/x-ms-wma"
        "jpg", "jpeg" -> "image/jpeg"
        "png" -> "image/png"
        "webp" -> "image/webp"
        "json" -> "application/json"
        "jsonl" -> "application/x-ndjson"
        "csv" -> "text/csv"
        "lrc", "txt" -> "text/plain"
        else -> "*/*"
    }
}
