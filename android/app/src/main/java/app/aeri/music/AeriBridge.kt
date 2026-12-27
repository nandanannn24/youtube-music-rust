package app.aeri.music

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.File
import java.lang.ref.WeakReference
import java.security.KeyStore
import java.util.Locale
import java.util.TimeZone
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object AeriBridge {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "aeri_vault_master_key"
    private const val PREFS_NAME = "aeri_vault"
    private const val GCM_IV_LEN = 12
    private const val GCM_TAG_BITS = 128

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var activityRef: WeakReference<MainActivity>? = null

    @Volatile
    private var initialized: Boolean = false

    @JvmStatic
    external fun nativeInit(
        bridge: AeriBridge,
        filesDir: String,
        musicDir: String,
        locale: String,
        timezone: String,
    )

    @JvmStatic
    external fun nativeOnInsets(top: Float, bottom: Float, left: Float, right: Float, imeBottom: Float)

    @JvmStatic
    external fun nativeOnDeepLink(uri: String)

    @JvmStatic
    external fun nativeOnMediaCommand(cmd: Int, arg: Long)

    @JvmStatic
    external fun nativeOnLoginResult(reqId: Long, status: Int, payload: String)

    @JvmStatic
    external fun nativeOnTurnstileResult(reqId: Long, status: Int, payload: String)

    @JvmStatic
    external fun nativeOnFilePicked(reqId: Long, paths: Array<String>)

    @JvmStatic
    external fun nativeOnBack(): Boolean

    fun attach(activity: MainActivity) {
        val ctx = activity.applicationContext
        appContext = ctx
        activityRef = WeakReference(activity)
        val musicDir = File(ctx.getExternalFilesDir(null) ?: ctx.filesDir, "Music/Aeri").apply { mkdirs() }
        val localeTag = Locale.getDefault().toLanguageTag()
        val tzId = TimeZone.getDefault().id
        nativeInit(this, ctx.filesDir.absolutePath, musicDir.absolutePath, localeTag, tzId)
        initialized = true
    }

    fun detach(activity: MainActivity) {
        if (activityRef?.get() === activity) {
            activityRef = null
        }
    }

    fun reportInsets(top: Float, bottom: Float, left: Float, right: Float, imeBottom: Float) {
        if (initialized) nativeOnInsets(top, bottom, left, right, imeBottom)
    }

    fun reportDeepLink(uri: String) {
        if (initialized) nativeOnDeepLink(uri)
    }

    fun sendMediaCommand(cmd: Int, arg: Long = 0L) {
        if (initialized) nativeOnMediaCommand(cmd, arg)
    }

    fun deliverLoginResult(reqId: Long, status: Int, payload: String) {
        if (initialized) nativeOnLoginResult(reqId, status, payload)
    }

    fun deliverTurnstileResult(reqId: Long, status: Int, payload: String) {
        if (initialized) nativeOnTurnstileResult(reqId, status, payload)
    }

    fun deliverPickedFiles(reqId: Long, paths: Array<String>) {
        if (initialized) nativeOnFilePicked(reqId, paths)
    }

    fun handleBack(): Boolean {
        return if (initialized) nativeOnBack() else false
    }

    // --------------------------------------------------- Called from Rust JNI

    @Suppress("unused")
    fun vaultGet(key: String): ByteArray? {
        val ctx = appContext ?: return null
        val encoded = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(key, null) ?: return null
        return try {
            val blob = Base64.decode(encoded, Base64.NO_WRAP)
            if (blob.size <= GCM_IV_LEN) return null
            val iv = blob.copyOfRange(0, GCM_IV_LEN)
            val ct = blob.copyOfRange(GCM_IV_LEN, blob.size)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
            cipher.doFinal(ct)
        } catch (_: Exception) {
            null
        }
    }

    @Suppress("unused")
    fun vaultSet(key: String, secret: ByteArray) {
        val ctx = appContext ?: return
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val iv = cipher.iv
        val ct = cipher.doFinal(secret)
        val blob = ByteArray(iv.size + ct.size)
        System.arraycopy(iv, 0, blob, 0, iv.size)
        System.arraycopy(ct, 0, blob, iv.size, ct.size)
        val encoded = Base64.encodeToString(blob, Base64.NO_WRAP)
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit().putString(key, encoded).apply()
    }

    @Suppress("unused")
    fun vaultDelete(key: String) {
        val ctx = appContext ?: return
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit().remove(key).apply()
    }

    @Suppress("unused")
    fun openLogin(reqId: Long, site: String) {
        val act = activityRef?.get()
        if (act != null) {
            act.runOnUiThread {
                val intent = Intent(act, WebViewAuthActivity::class.java).apply {
                    putExtra(WebViewAuthActivity.EXTRA_REQ_ID, reqId)
                    putExtra(WebViewAuthActivity.EXTRA_MODE, site)
                }
                try {
                    act.startActivity(intent)
                } catch (e: Exception) {
                    deliverLoginResult(reqId, 2, e.message ?: "Failed to open sign-in")
                }
            }
            return
        }
        val ctx = appContext ?: run {
            deliverLoginResult(reqId, 2, "Application context unavailable")
            return
        }
        val intent = Intent(ctx, WebViewAuthActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(WebViewAuthActivity.EXTRA_REQ_ID, reqId)
            putExtra(WebViewAuthActivity.EXTRA_MODE, site)
        }
        try {
            ctx.startActivity(intent)
        } catch (e: Exception) {
            deliverLoginResult(reqId, 2, e.message ?: "Failed to open sign-in")
        }
    }

    @Suppress("unused")
    fun openTurnstile(reqId: Long) {
        val act = activityRef?.get()
        if (act != null) {
            act.runOnUiThread {
                val intent = Intent(act, WebViewAuthActivity::class.java).apply {
                    putExtra(WebViewAuthActivity.EXTRA_REQ_ID, reqId)
                    putExtra(WebViewAuthActivity.EXTRA_MODE, "turnstile")
                }
                try {
                    act.startActivity(intent)
                } catch (e: Exception) {
                    deliverTurnstileResult(reqId, 2, e.message ?: "Failed to open verification")
                }
            }
            return
        }
        val ctx = appContext ?: run {
            deliverTurnstileResult(reqId, 2, "Application context unavailable")
            return
        }
        val intent = Intent(ctx, WebViewAuthActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(WebViewAuthActivity.EXTRA_REQ_ID, reqId)
            putExtra(WebViewAuthActivity.EXTRA_MODE, "turnstile")
        }
        try {
            ctx.startActivity(intent)
        } catch (e: Exception) {
            deliverTurnstileResult(reqId, 2, e.message ?: "Failed to open verification")
        }
    }

    @Suppress("unused")
    fun updateMedia(
        title: String,
        artist: String,
        album: String,
        cover: String,
        durationMs: Long,
        positionMs: Long,
        playing: Boolean,
        shuffle: Boolean,
        repeat: Int,
    ) {
        val ctx = appContext ?: return
        val intent = Intent(ctx, MediaPlaybackService::class.java).apply {
            action = MediaPlaybackService.ACTION_UPDATE
            putExtra(MediaPlaybackService.EXTRA_TITLE, title)
            putExtra(MediaPlaybackService.EXTRA_ARTIST, artist)
            putExtra(MediaPlaybackService.EXTRA_ALBUM, album)
            putExtra(MediaPlaybackService.EXTRA_COVER, cover)
            putExtra(MediaPlaybackService.EXTRA_DURATION_MS, durationMs)
            putExtra(MediaPlaybackService.EXTRA_POSITION_MS, positionMs)
            putExtra(MediaPlaybackService.EXTRA_PLAYING, playing)
            putExtra(MediaPlaybackService.EXTRA_SHUFFLE, shuffle)
            putExtra(MediaPlaybackService.EXTRA_REPEAT, repeat)
        }
        try {
            if (playing && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                ctx.startForegroundService(intent)
            } else {
                ctx.startService(intent)
            }
        } catch (_: Exception) {
            // Android 12+ may restrict starting a foreground service while backgrounded.
        }
    }

    @Suppress("unused")
    fun stopMedia() {
        val ctx = appContext ?: return
        try {
            ctx.startService(Intent(ctx, MediaPlaybackService::class.java).apply {
                action = MediaPlaybackService.ACTION_STOP
            })
        } catch (_: Exception) {
        }
    }

    @Suppress("unused")
    fun setKeepScreenOn(on: Boolean) {
        activityRef?.get()?.applyKeepScreenOn(on)
    }

    @Suppress("unused")
    fun showKeyboard() {
        activityRef?.get()?.showSoftKeyboard()
    }

    @Suppress("unused")
    fun hideKeyboard() {
        activityRef?.get()?.hideSoftKeyboard()
    }

    @Suppress("unused")
    fun openUrl(url: String) {
        val ctx = appContext ?: return
        try {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            ctx.startActivity(intent)
        } catch (_: Exception) {
        }
    }

    @Suppress("unused")
    fun pickFile(reqId: Long, mode: Int, title: String, fileName: String, extCsv: String, multiple: Boolean) {
        val activity = activityRef?.get() ?: run {
            deliverPickedFiles(reqId, emptyArray())
            return
        }
        activity.launchDocumentPicker(reqId, mode, title, fileName, extCsv, multiple)
    }

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = ks.getKey(KEY_ALIAS, null) as? SecretKey
        if (existing != null) return existing
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        gen.init(
            KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }
}
