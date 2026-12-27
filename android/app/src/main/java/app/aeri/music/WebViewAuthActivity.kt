package app.aeri.music

import android.annotation.SuppressLint
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Message
import android.util.Log
import android.view.Gravity
import android.view.Menu
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.ProgressBar
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.webkit.UserAgentMetadata
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject

class WebViewAuthActivity : AppCompatActivity() {
    companion object {
        private const val TAG = "YtmRustAuth"
        const val EXTRA_REQ_ID = "req_id"
        const val EXTRA_MODE = "mode"
        private const val MENU_RELOAD = 1001
        private const val MENU_DONE = 1002
        private const val CHROME_MOBILE_UA =
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Mobile Safari/537.36"
    }

    private var reqId: Long = 0L
    private var mode: String = "google"
    private var completed: Boolean = false
    private lateinit var webView: WebView
    private lateinit var progressBar: ProgressBar
    private val mainHandler = Handler(Looper.getMainLooper())

    private val cookiePollRunnable = object : Runnable {
        override fun run() {
            if (completed || mode == "turnstile") return
            val currentUrl = webView.url.orEmpty()
            if (isTargetHost(currentUrl)) {
                checkCookies(currentUrl, forceAnyHost = false)
            }
            if (!completed) {
                mainHandler.postDelayed(this, 800)
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        reqId = intent.getLongExtra(EXTRA_REQ_ID, 0L)
        mode = intent.getStringExtra(EXTRA_MODE) ?: "google"

        supportActionBar?.apply {
            setDisplayHomeAsUpEnabled(true)
            setBackgroundDrawable(ColorDrawable(Color.parseColor("#0F0F0F")))
        }
        window.statusBarColor = Color.parseColor("#030303")
        title = when (mode) {
            "spotify" -> "Sign in to Spotify"
            "turnstile" -> "Verify lyrics access"
            else -> "Sign in to YouTube Music"
        }

        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.parseColor("#030303"))
        }

        webView = WebView(this)
        root.addView(
            webView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )

        progressBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            isIndeterminate = false
            max = 100
            progressTintList = ColorStateList.valueOf(Color.parseColor("#FF0000"))
            progressBackgroundTintList = ColorStateList.valueOf(Color.parseColor("#212121"))
            visibility = View.VISIBLE
        }
        root.addView(
            progressBar,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                (3 * resources.displayMetrics.density).toInt().coerceAtLeast(4),
                Gravity.TOP,
            ),
        )
        setContentView(root)

        val cm = CookieManager.getInstance()
        cm.setAcceptCookie(true)
        cm.setAcceptThirdPartyCookies(webView, true)

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            javaScriptCanOpenWindowsAutomatically = true
            setSupportMultipleWindows(true)
            useWideViewPort = true
            loadWithOverviewMode = true
            mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            userAgentString = CHROME_MOBILE_UA
        }

        // Remove X-Requested-With header so Google does not identify an embedded WebView.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
            try {
                WebSettingsCompat.setRequestedWithHeaderOriginAllowList(webView.settings, emptySet())
            } catch (_: Exception) {
            }
        }

        // Replace "Android WebView" brand in Sec-CH-UA Client Hints with standard Chrome Mobile
        // so modern Google Accounts sign-in never blocks with 403 disallowed_useragent.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
            try {
                val brands = listOf(
                    UserAgentMetadata.BrandVersion.Builder()
                        .setBrand("Google Chrome")
                        .setMajorVersion("135")
                        .setFullVersion("135.0.0.0")
                        .build(),
                    UserAgentMetadata.BrandVersion.Builder()
                        .setBrand("Chromium")
                        .setMajorVersion("135")
                        .setFullVersion("135.0.0.0")
                        .build(),
                    UserAgentMetadata.BrandVersion.Builder()
                        .setBrand("Not-A.Brand")
                        .setMajorVersion("8")
                        .setFullVersion("8.0.0.0")
                        .build(),
                )
                val meta = UserAgentMetadata.Builder()
                    .setBrandVersionList(brands)
                    .setPlatform("Android")
                    .setPlatformVersion("14.0.0")
                    .setModel("Pixel 8")
                    .setMobile(true)
                    .setFullVersion("135.0.0.0")
                    .build()
                WebSettingsCompat.setUserAgentMetadata(webView.settings, meta)
            } catch (e: Exception) {
                Log.w(TAG, "UserAgentMetadata override skipped: ${e.message}")
            }
        }

        if (mode == "turnstile") {
            webView.addJavascriptInterface(TurnstileBridge(), "AeriTurnstile")
            val bridgeJs = """
                window.addEventListener('message', function(e) {
                    if (e.data && typeof e.data.type === 'string' && e.data.type.indexOf('turnstile-') === 0) {
                        AeriTurnstile.post(JSON.stringify(e.data));
                    }
                });
                window.ytmTurnstileInteractive = function() {
                    AeriTurnstile.post(JSON.stringify({ type: 'turnstile-interactive' }));
                };
                document.addEventListener('DOMContentLoaded', function() {
                    document.querySelectorAll('.cf-turnstile').forEach(function(el) {
                        if (!el.getAttribute('data-before-interactive-callback')) {
                            el.setAttribute('data-before-interactive-callback', 'ytmTurnstileInteractive');
                        }
                    });
                });
            """.trimIndent()
            if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                WebViewCompat.addDocumentStartJavaScript(webView, bridgeJs, setOf("https://lyrics.api.dacubeking.com"))
            }
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView?, newProgress: Int) {
                progressBar.progress = newProgress
                progressBar.visibility = if (newProgress >= 100) View.GONE else View.VISIBLE
            }

            override fun onCreateWindow(
                view: WebView?,
                isDialog: Boolean,
                isUserGesture: Boolean,
                resultMsg: Message?,
            ): Boolean {
                // Keep OAuth / 2FA popups inside this same WebView instead of dropping them.
                val temp = WebView(this@WebViewAuthActivity)
                temp.webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(v: WebView?, req: WebResourceRequest?): Boolean {
                        val url = req?.url?.toString() ?: return false
                        if (url.startsWith("http://") || url.startsWith("https://")) {
                            webView.loadUrl(url)
                        }
                        temp.destroy()
                        return true
                    }
                }
                val transport = resultMsg?.obj as? WebView.WebViewTransport ?: return false
                transport.webView = temp
                resultMsg.sendToTarget()
                return true
            }
        }

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val uri = request?.url ?: return false
                val scheme = uri.scheme?.lowercase().orEmpty()
                if (scheme == "http" || scheme == "https") {
                    checkCookies(uri.toString(), forceAnyHost = false)
                    return false
                }
                // Intercept intent:// or vnd.youtube:// redirects triggered after login so
                // WebView never errors with ERR_UNKNOWN_URL_SCHEME or hands off to YT Music app.
                if (scheme == "intent") {
                    try {
                        val parsed = Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME)
                        val fallback = parsed.getStringExtra("browser_fallback_url")
                        if (!fallback.isNullOrBlank()) {
                            view?.loadUrl(fallback)
                            return true
                        }
                    } catch (_: Exception) {
                    }
                }
                if (mode == "google") {
                    checkCookies("https://music.youtube.com/", forceAnyHost = true)
                    if (!completed) {
                        view?.loadUrl("https://music.youtube.com/")
                    }
                }
                return true
            }

            override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                super.onPageStarted(view, url, favicon)
                val pageUrl = url.orEmpty()
                if (mode != "turnstile") {
                    checkCookies(pageUrl, forceAnyHost = false)
                }
            }

            override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
                super.doUpdateVisitedHistory(view, url, isReload)
                val pageUrl = url.orEmpty()
                if (mode != "turnstile") {
                    checkCookies(pageUrl, forceAnyHost = false)
                }
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                super.onPageFinished(view, url)
                val pageUrl = url.orEmpty()
                if (mode == "turnstile") {
                    view?.evaluateJavascript(
                        """
                        window.addEventListener('message', function(e) {
                            if (e.data && typeof e.data.type === 'string' && e.data.type.indexOf('turnstile-') === 0) {
                                AeriTurnstile.post(JSON.stringify(e.data));
                            }
                        });
                        """.trimIndent(),
                        null,
                    )
                    return
                }
                checkCookies(pageUrl, forceAnyHost = false)
                if (!completed && isTargetHost(pageUrl)) {
                    mainHandler.postDelayed({ checkCookies(pageUrl, forceAnyHost = false) }, 600)
                }
            }

            override fun onReceivedError(
                view: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?,
            ) {
                super.onReceivedError(view, request, error)
                if (request?.isForMainFrame == true) {
                    Log.w(TAG, "WebView main-frame error ${error?.errorCode}: ${error?.description}")
                }
            }
        }

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (webView.canGoBack()) {
                    webView.goBack()
                } else {
                    finish()
                }
            }
        })

        // IMPORTANT: Do NOT pass passive=true — on a fresh cookie jar passive=true makes Google
        // skip the sign-in form and bounce straight back to music.youtube.com unauthenticated.
        val startUrl = when (mode) {
            "spotify" -> "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F"
            "turnstile" -> "https://lyrics.api.dacubeking.com/challenge"
            else -> "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&continue=https%3A%2F%2Fmusic.youtube.com%2F&hl=en"
        }

        if (mode != "turnstile") {
            cm.removeAllCookies {
                cm.flush()
                webView.loadUrl(startUrl)
                mainHandler.postDelayed(cookiePollRunnable, 1200)
            }
        } else {
            webView.loadUrl(startUrl)
        }
    }

    override fun onCreateOptionsMenu(menu: Menu): Boolean {
        if (mode != "turnstile") {
            menu.add(0, MENU_RELOAD, 0, "Reload").setShowAsAction(MenuItem.SHOW_AS_ACTION_IF_ROOM)
            menu.add(0, MENU_DONE, 1, "Done").setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
        }
        return true
    }

    override fun onOptionsItemSelected(item: MenuItem): Boolean {
        return when (item.itemId) {
            android.R.id.home -> {
                finish()
                true
            }
            MENU_RELOAD -> {
                webView.reload()
                true
            }
            MENU_DONE -> {
                val ok = checkCookies(webView.url.orEmpty(), forceAnyHost = true)
                if (!ok) {
                    Toast.makeText(this, "Finish signing in first, then tap Done.", Toast.LENGTH_SHORT).show()
                }
                true
            }
            else -> super.onOptionsItemSelected(item)
        }
    }

    private fun isTargetHost(url: String): Boolean {
        val host = Uri.parse(url).host?.lowercase().orEmpty()
        return when (mode) {
            "spotify" -> host == "open.spotify.com" || host.endsWith(".spotify.com")
            else -> host == "music.youtube.com" || host == "www.youtube.com" || host == "m.youtube.com" || host == "youtube.com"
        }
    }

    private fun checkCookies(url: String, forceAnyHost: Boolean): Boolean {
        if (completed) return true
        if (!forceAnyHost && !isTargetHost(url)) return false
        val cm = CookieManager.getInstance()
        cm.flush()
        if (mode == "spotify") {
            val header = cm.getCookie("https://open.spotify.com/").orEmpty()
            val spDc = header.split(';')
                .map { it.trim() }
                .firstOrNull { it.startsWith("sp_dc=") }
                ?.removePrefix("sp_dc=")
            if (!spDc.isNullOrBlank()) {
                completeLogin(0, spDc)
                return true
            }
            return false
        }

        val merged = LinkedHashMap<String, String>()
        for (origin in arrayOf(
            "https://youtube.com/",
            "https://www.youtube.com/",
            "https://m.youtube.com/",
            "https://music.youtube.com/",
        )) {
            val raw = cm.getCookie(origin).orEmpty()
            for (part in raw.split(';')) {
                val trimmed = part.trim()
                val eq = trimmed.indexOf('=')
                if (eq > 0) {
                    val name = trimmed.substring(0, eq).trim()
                    val value = trimmed.substring(eq + 1).trim()
                    if (name.isNotEmpty() && value.isNotEmpty()) {
                        merged[name] = value
                    }
                }
            }
        }
        val hasApisid = !merged["SAPISID"].isNullOrBlank() ||
            !merged["__Secure-1PAPISID"].isNullOrBlank() ||
            !merged["__Secure-3PAPISID"].isNullOrBlank()
        val hasSid = !merged["SID"].isNullOrBlank() ||
            !merged["__Secure-1PSID"].isNullOrBlank() ||
            !merged["__Secure-3PSID"].isNullOrBlank()
        if (hasApisid && hasSid) {
            val header = merged.entries.joinToString("; ") { "${it.key}=${it.value}" }
            Log.i(TAG, "Captured Google session (${merged.size} cookies)")
            completeLogin(0, header)
            return true
        }
        return false
    }

    private inner class TurnstileBridge {
        @JavascriptInterface
        fun post(raw: String) {
            if (completed) return
            try {
                val obj = JSONObject(raw)
                val type = obj.optString("type")
                if (type == "turnstile-token" || type == "turnstile-success") {
                    val token = obj.optString("token")
                    if (token.isNotBlank()) {
                        completeTurnstile(0, token)
                    }
                } else if (type == "turnstile-error") {
                    completeTurnstile(2, obj.optString("error", "Verification failed"))
                }
            } catch (_: Exception) {
            }
        }
    }

    private fun completeLogin(status: Int, payload: String) {
        if (completed) return
        completed = true
        mainHandler.removeCallbacks(cookiePollRunnable)
        AeriBridge.deliverLoginResult(reqId, status, payload)
        runOnUiThread { finish() }
    }

    private fun completeTurnstile(status: Int, payload: String) {
        if (completed) return
        completed = true
        mainHandler.removeCallbacks(cookiePollRunnable)
        AeriBridge.deliverTurnstileResult(reqId, status, payload)
        runOnUiThread { finish() }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        if (!completed) {
            completed = true
            if (mode == "turnstile") {
                AeriBridge.deliverTurnstileResult(reqId, 1, "Verification cancelled")
            } else {
                AeriBridge.deliverLoginResult(reqId, 1, "")
            }
        }
        webView.destroy()
        super.onDestroy()
    }
}
