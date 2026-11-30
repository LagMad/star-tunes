package com.startunes.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject

/** What the notification shows, and where its buttons send their presses. Set by NativePlugin. */
object Playback {
  var title = ""
  var playing = false
  var artist: String? = null
  /** A picture file on the phone, or a web address. */
  var art: String? = null
  /** Where the song was, and when (elapsedRealtime) that was true: Android moves the progress bar on from there. */
  var positionMs = 0L
  var positionAt = 0L
  var durationMs = 0L
  /** The card's accent (the theme's title-bar color), where the phone lets an app choose one. */
  var color = 0xFF6A1BFF.toInt()

  /** The web page's listener for button presses (notification, lock screen, headset). */
  var handler: Channel? = null

  /** True while the service runs. */
  var running = false

  fun send(action: String) {
    handler?.send(JSObject().put("action", action))
  }
}

/**
 * Keeps the app alive while music plays with the screen off or another app in front, and shows the
 * notification with its controls. The music itself still plays in the web page.
 */
class PlaybackService : Service() {
  private var session: MediaSession? = null
  private val main = Handler(Looper.getMainLooper())

  // The cover shown on the card. Loading it can be slow (a file, or YouTube's thumbnail from the web), so it
  // is read on a worker thread and the card is redrawn when it arrives.
  private var artKey: String? = null
  private var artBitmap: Bitmap? = null
  /** Shown when a song has no picture: the app's pixel icon on a starry night, like the app itself. */
  private val starCard: Bitmap by lazy { drawStarCard() }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    Playback.running = true
    createChannel()
    session = MediaSession(this, "Star Tunes").apply {
      setCallback(
        object : MediaSession.Callback() {
          override fun onPlay() = Playback.send("play")
          override fun onPause() = Playback.send("pause")
          override fun onSkipToNext() = Playback.send("next")
          override fun onSkipToPrevious() = Playback.send("previous")
          // Dragging the card's progress bar.
          override fun onSeekTo(pos: Long) {
            Playback.handler?.send(JSObject().put("action", "seek").put("position", pos / 1000.0))
          }
        },
      )
      isActive = true
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      ACTION_UPDATE -> show()
      ACTION_STOP -> {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
      }
      // A button on the notification: pass it to the player, which then reports its new state back.
      ACTION_PLAY_PAUSE -> Playback.send(if (Playback.playing) "pause" else "play")
      ACTION_NEXT -> Playback.send("next")
      ACTION_PREVIOUS -> Playback.send("previous")
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    Playback.running = false
    session?.release()
    session = null
    super.onDestroy()
  }

  private fun createChannel() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val channel = NotificationChannel(CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW)
    channel.setShowBadge(false)
    getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
  }

  private fun action(icon: Int, label: String, action: String): Notification.Action {
    val intent = Intent(this, PlaybackService::class.java).setAction(action)
    val pending = PendingIntent.getService(this, action.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    return Notification.Action.Builder(Icon.createWithResource(this, icon), label, pending).build()
  }

  private fun show() {
    loadArt()
    val cover = artBitmap ?: starCard
    val state = PlaybackState.Builder()
      .setActions(
        PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
          PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO,
      )
      .setState(
        if (Playback.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
        Playback.positionMs,
        if (Playback.playing) 1f else 0f,
        Playback.positionAt.takeIf { it > 0 } ?: SystemClock.elapsedRealtime(),
      )
      .build()
    session?.setPlaybackState(state)
    session?.setMetadata(
      MediaMetadata.Builder()
        .putString(MediaMetadata.METADATA_KEY_TITLE, Playback.title)
        .putString(MediaMetadata.METADATA_KEY_ARTIST, Playback.artist ?: "Star Tunes")
        .putLong(MediaMetadata.METADATA_KEY_DURATION, Playback.durationMs)
        // The system music card (Android 13+, HyperOS) draws and tints itself from this picture.
        .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover)
        .build(),
    )

    val open = packageManager.getLaunchIntentForPackage(packageName)
    val openPending = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
    builder
      .setSmallIcon(R.drawable.ic_notification)
      .setLargeIcon(cover)
      .setContentTitle(Playback.title.ifEmpty { "Star Tunes" })
      .setContentText(Playback.artist ?: "Star Tunes")
      .setSubText(if (Playback.playing) "NOW PLAYING" else "PAUSED")
      .setColor(Playback.color)
      .setColorized(true)
      .setContentIntent(openPending)
      .setOnlyAlertOnce(true)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .setOngoing(Playback.playing)
      .addAction(action(R.drawable.ic_pixel_previous, "Previous", ACTION_PREVIOUS))
      .addAction(
        if (Playback.playing) action(R.drawable.ic_pixel_pause, "Pause", ACTION_PLAY_PAUSE)
        else action(R.drawable.ic_pixel_play, "Play", ACTION_PLAY_PAUSE),
      )
      .addAction(action(R.drawable.ic_pixel_next, "Next", ACTION_NEXT))
      .setStyle(Notification.MediaStyle().setMediaSession(session?.sessionToken).setShowActionsInCompactView(0, 1, 2))
    val notification = builder.build()

    // Android insists on startForeground after every startForegroundService, even if we're paused.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    else startForeground(NOTIFICATION_ID, notification)
    // Paused: the notification stays (so Play is one tap away) but the app no longer needs to stay alive.
    if (!Playback.playing) stopForeground(STOP_FOREGROUND_DETACH)
  }

  /** Start reading the song's picture if it changed. The card shows the star card until it arrives. */
  private fun loadArt() {
    val key = Playback.art
    if (key == artKey) return
    artKey = key
    artBitmap = null
    if (key == null) return
    Thread {
      val picture = runCatching { readPicture(key) }.getOrNull()
      main.post {
        // Only if the song hasn't changed again meanwhile, and the service still runs.
        if (artKey == key && Playback.running && picture != null) {
          artBitmap = picture
          show()
        }
      }
    }.start()
  }

  /** A file or a web picture, shrunk to at most 512 px: the card never shows it bigger. */
  private fun readPicture(source: String): Bitmap? {
    val raw = if (source.startsWith("http")) {
      java.net.URL(source).openStream().use { BitmapFactory.decodeStream(it) }
    } else {
      BitmapFactory.decodeFile(source)
    } ?: return null
    val scale = 512f / maxOf(raw.width, raw.height)
    return if (scale >= 1f) raw else Bitmap.createScaledBitmap(raw, (raw.width * scale).toInt(), (raw.height * scale).toInt(), true)
  }

  /** The app's pixel icon, crisp (no smoothing), centered on a dark night sky with pixel stars. */
  private fun drawStarCard(): Bitmap {
    val size = 256
    val card = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(card)
    canvas.drawColor(0xFF07071A.toInt())
    val star = Paint().apply { color = 0xFFCFD8FF.toInt() }
    val bright = Paint().apply { color = 0xFF00E5FF.toInt() }
    // A fixed pattern, like the app's sky: spread out, never reshuffled.
    for (i in 0 until 40) {
      val x = (i * 97 % size).toFloat()
      val y = ((i * 61 + (i % 7) * 23) % size).toFloat()
      val big = i % 9 == 0
      val side = if (big) 4f else 2f
      canvas.drawRect(x, y, x + side, y + side, if (big) bright else star)
    }
    BitmapFactory.decodeResource(resources, R.mipmap.ic_launcher)?.let { icon ->
      val side = 160
      val left = (size - side) / 2
      val crisp = Paint().apply { isFilterBitmap = false } // keep the pixel art's hard edges
      canvas.drawBitmap(icon, null, Rect(left, left, left + side, left + side), crisp)
    }
    return card
  }

  companion object {
    private const val CHANNEL = "playback"
    private const val NOTIFICATION_ID = 1
    const val ACTION_UPDATE = "com.startunes.app.UPDATE"
    const val ACTION_STOP = "com.startunes.app.STOP"
    private const val ACTION_PLAY_PAUSE = "com.startunes.app.PLAY_PAUSE"
    private const val ACTION_NEXT = "com.startunes.app.NEXT"
    private const val ACTION_PREVIOUS = "com.startunes.app.PREVIOUS"

    /** Show or update the notification; starts the service the first time. */
    fun update(context: Context) {
      val intent = Intent(context, PlaybackService::class.java).setAction(ACTION_UPDATE)
      if (Playback.running) context.startService(intent) else context.startForegroundService(intent)
    }

    fun stop(context: Context) {
      if (Playback.running) context.startService(Intent(context, PlaybackService::class.java).setAction(ACTION_STOP))
    }
  }
}
