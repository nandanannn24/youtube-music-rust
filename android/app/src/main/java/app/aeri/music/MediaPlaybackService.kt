package app.aeri.music

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.media.app.NotificationCompat.MediaStyle
import androidx.media.session.MediaButtonReceiver
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

class MediaPlaybackService : Service() {
    companion object {
        const val CHANNEL_ID = "aeri_playback"
        const val NOTIF_ID = 1001

        const val ACTION_UPDATE = "app.aeri.music.MEDIA_UPDATE"
        const val ACTION_STOP = "app.aeri.music.MEDIA_STOP"
        const val ACTION_CMD_PREV = "app.aeri.music.CMD_PREV"
        const val ACTION_CMD_TOGGLE = "app.aeri.music.CMD_TOGGLE"
        const val ACTION_CMD_NEXT = "app.aeri.music.CMD_NEXT"

        const val EXTRA_TITLE = "title"
        const val EXTRA_ARTIST = "artist"
        const val EXTRA_ALBUM = "album"
        const val EXTRA_COVER = "cover"
        const val EXTRA_DURATION_MS = "duration_ms"
        const val EXTRA_POSITION_MS = "position_ms"
        const val EXTRA_PLAYING = "playing"
        const val EXTRA_SHUFFLE = "shuffle"
        const val EXTRA_REPEAT = "repeat"
    }

    private lateinit var session: MediaSessionCompat
    private lateinit var audioManager: AudioManager
    private var focusRequest: AudioFocusRequest? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private val artExecutor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())

    private var lastTitle = "YouTube Music Rust"
    private var lastArtist = ""
    private var lastAlbum = ""
    private var lastCoverSource = ""
    private var lastCoverBitmap: Bitmap? = null
    private var lastDurationMs = 0L
    private var lastPositionMs = 0L
    private var lastPlaying = false
    private var noisyRegistered = false

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                AeriBridge.sendMediaCommand(2)
            }
        }
    }

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> AeriBridge.sendMediaCommand(2)
        }
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
        audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager

        session = MediaSessionCompat(this, "AeriMediaSession").apply {
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() = AeriBridge.sendMediaCommand(1)
                override fun onPause() = AeriBridge.sendMediaCommand(2)
                override fun onStop() = AeriBridge.sendMediaCommand(4)
                override fun onSkipToNext() = AeriBridge.sendMediaCommand(5)
                override fun onSkipToPrevious() = AeriBridge.sendMediaCommand(6)
                override fun onSeekTo(pos: Long) = AeriBridge.sendMediaCommand(7, pos)
                override fun onSetShuffleMode(shuffleMode: Int) = AeriBridge.sendMediaCommand(
                    8,
                    if (shuffleMode == PlaybackStateCompat.SHUFFLE_MODE_ALL) 1L else 0L,
                )
                override fun onSetRepeatMode(repeatMode: Int) = AeriBridge.sendMediaCommand(
                    9,
                    when (repeatMode) {
                        PlaybackStateCompat.REPEAT_MODE_ONE -> 1L
                        PlaybackStateCompat.REPEAT_MODE_ALL -> 2L
                        else -> 0L
                    },
                )
            })
            isActive = true
        }

        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "aeri:playback").apply { setReferenceCounted(false) }

        val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val wifiMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            @Suppress("DEPRECATION")
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
        wifiLock = wm.createWifiLock(wifiMode, "aeri:stream").apply { setReferenceCounted(false) }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null) return START_NOT_STICKY
        MediaButtonReceiver.handleIntent(session, intent)
        when (intent.action) {
            ACTION_STOP -> {
                releaseHolds()
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                } else {
                    @Suppress("DEPRECATION")
                    stopForeground(true)
                }
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_CMD_PREV -> AeriBridge.sendMediaCommand(6)
            ACTION_CMD_TOGGLE -> AeriBridge.sendMediaCommand(3)
            ACTION_CMD_NEXT -> AeriBridge.sendMediaCommand(5)
            ACTION_UPDATE -> {
                lastTitle = intent.getStringExtra(EXTRA_TITLE).orEmpty().ifBlank { "YouTube Music Rust" }
                lastArtist = intent.getStringExtra(EXTRA_ARTIST).orEmpty()
                lastAlbum = intent.getStringExtra(EXTRA_ALBUM).orEmpty()
                val cover = intent.getStringExtra(EXTRA_COVER).orEmpty()
                lastDurationMs = intent.getLongExtra(EXTRA_DURATION_MS, 0L)
                lastPositionMs = intent.getLongExtra(EXTRA_POSITION_MS, 0L)
                lastPlaying = intent.getBooleanExtra(EXTRA_PLAYING, false)
                val shuffle = intent.getBooleanExtra(EXTRA_SHUFFLE, false)
                val repeat = intent.getIntExtra(EXTRA_REPEAT, 0)

                if (lastPlaying) acquireHolds() else releaseHolds()

                session.setShuffleMode(
                    if (shuffle) PlaybackStateCompat.SHUFFLE_MODE_ALL else PlaybackStateCompat.SHUFFLE_MODE_NONE,
                )
                session.setRepeatMode(
                    when (repeat) {
                        1 -> PlaybackStateCompat.REPEAT_MODE_ONE
                        2 -> PlaybackStateCompat.REPEAT_MODE_ALL
                        else -> PlaybackStateCompat.REPEAT_MODE_NONE
                    },
                )
                updateSessionState()
                updateNotification()

                if (cover.isNotBlank() && cover != lastCoverSource) {
                    lastCoverSource = cover
                    artExecutor.execute {
                        val bmp = loadCover(cover)
                        if (bmp != null) {
                            mainHandler.post {
                                if (cover == lastCoverSource) {
                                    lastCoverBitmap = bmp
                                    updateSessionState()
                                    updateNotification()
                                }
                            }
                        }
                    }
                }
            }
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onTaskRemoved(rootIntent: Intent?) {
        // When the user swipes the app from Recents while music is paused, stop the
        // service cleanly so Android removes the notification and reclaims memory.
        // While playing, keep the foreground service alive; reopening MainActivity now
        // reattaches seamlessly to the live audio engine without deadlocking.
        if (!lastPlaying) {
            releaseHolds()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                stopForeground(STOP_FOREGROUND_REMOVE)
            } else {
                @Suppress("DEPRECATION")
                stopForeground(true)
            }
            stopSelf()
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        releaseHolds()
        artExecutor.shutdownNow()
        session.release()
        super.onDestroy()
    }

    private fun acquireHolds() {
        if (focusRequest == null) {
            val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build(),
                )
                .setOnAudioFocusChangeListener(focusListener)
                .build()
            focusRequest = req
            audioManager.requestAudioFocus(req)
        }
        if (wakeLock?.isHeld == false) wakeLock?.acquire(6 * 60 * 60 * 1000L)
        if (wifiLock?.isHeld == false) wifiLock?.acquire()
        if (!noisyRegistered) {
            ContextCompat.registerReceiver(
                this,
                noisyReceiver,
                IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                ContextCompat.RECEIVER_NOT_EXPORTED,
            )
            noisyRegistered = true
        }
    }

    private fun releaseHolds() {
        focusRequest?.let { audioManager.abandonAudioFocusRequest(it) }
        focusRequest = null
        if (wakeLock?.isHeld == true) wakeLock?.release()
        if (wifiLock?.isHeld == true) wifiLock?.release()
        if (noisyRegistered) {
            try {
                unregisterReceiver(noisyReceiver)
            } catch (_: Exception) {
            }
            noisyRegistered = false
        }
    }

    private fun updateSessionState() {
        val actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_STOP or
            PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
            PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
            PlaybackStateCompat.ACTION_SEEK_TO or
            PlaybackStateCompat.ACTION_SET_SHUFFLE_MODE or
            PlaybackStateCompat.ACTION_SET_REPEAT_MODE

        val state = PlaybackStateCompat.Builder()
            .setActions(actions)
            .setState(
                if (lastPlaying) PlaybackStateCompat.STATE_PLAYING else PlaybackStateCompat.STATE_PAUSED,
                lastPositionMs,
                if (lastPlaying) 1.0f else 0.0f,
            )
            .build()
        session.setPlaybackState(state)

        val meta = MediaMetadataCompat.Builder()
            .putString(MediaMetadataCompat.METADATA_KEY_TITLE, lastTitle)
            .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, lastArtist)
            .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, lastAlbum)
            .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, lastDurationMs)
        lastCoverBitmap?.let { meta.putBitmap(MediaMetadataCompat.METADATA_KEY_ALBUM_ART, it) }
        session.setMetadata(meta.build())
    }

    private fun updateNotification() {
        val notif = buildNotification()
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (lastPlaying) {
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
                } else {
                    startForeground(NOTIF_ID, notif)
                }
            } catch (_: Exception) {
                nm.notify(NOTIF_ID, notif)
            }
        } else {
            nm.notify(NOTIF_ID, notif)
        }
    }

    private fun buildNotification(): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            action = Intent.ACTION_MAIN
            addCategory(Intent.CATEGORY_LAUNCHER)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                Intent.FLAG_ACTIVITY_SINGLE_TOP or
                Intent.FLAG_ACTIVITY_CLEAR_TOP or
                Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED
        }
        val openApp = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val prevIntent = serviceIntent(ACTION_CMD_PREV, 10)
        val toggleIntent = serviceIntent(ACTION_CMD_TOGGLE, 11)
        val nextIntent = serviceIntent(ACTION_CMD_NEXT, 12)

        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_music)
            .setContentTitle(lastTitle)
            .setContentText(lastArtist)
            .setSubText(lastAlbum.takeIf { it.isNotBlank() })
            .setLargeIcon(lastCoverBitmap)
            .setContentIntent(openApp)
            .setOngoing(lastPlaying)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .addAction(android.R.drawable.ic_media_previous, getString(R.string.action_prev), prevIntent)
            .addAction(
                if (lastPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
                getString(if (lastPlaying) R.string.action_pause else R.string.action_play),
                toggleIntent,
            )
            .addAction(android.R.drawable.ic_media_next, getString(R.string.action_next), nextIntent)
            .setStyle(
                MediaStyle()
                    .setMediaSession(session.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2),
            )
        return builder.build()
    }

    private fun serviceIntent(action: String, code: Int): PendingIntent {
        val intent = Intent(this, MediaPlaybackService::class.java).apply { this.action = action }
        return PendingIntent.getService(this, code, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun loadCover(source: String): Bitmap? = try {
        when {
            source.startsWith("http://") || source.startsWith("https://") -> {
                val conn = (URL(source).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 5000
                    readTimeout = 5000
                }
                conn.inputStream.use { BitmapFactory.decodeStream(it) }
            }
            source.startsWith("file://") -> BitmapFactory.decodeFile(source.removePrefix("file://"))
            File(source).isFile -> BitmapFactory.decodeFile(source)
            else -> null
        }
    } catch (_: Exception) {
        null
    }

    private fun createChannel() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (nm.getNotificationChannel(CHANNEL_ID) != null) return
        val ch = NotificationChannel(
            CHANNEL_ID,
            getString(R.string.notification_channel_name),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = getString(R.string.notification_channel_desc)
            setShowBadge(false)
        }
        nm.createNotificationChannel(ch)
    }
}
