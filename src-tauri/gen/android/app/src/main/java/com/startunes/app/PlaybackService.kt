package com.startunes.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject

/** What the notification shows, and where its buttons send their presses. Set by NativePlugin. */
object Playback {
  var title = ""
  var playing = false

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
    val state = PlaybackState.Builder()
      .setActions(
        PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
          PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS,
      )
      .setState(if (Playback.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED, PlaybackState.PLAYBACK_POSITION_UNKNOWN, 1f)
      .build()
    session?.setPlaybackState(state)
    session?.setMetadata(MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, Playback.title).build())

    val open = packageManager.getLaunchIntentForPackage(packageName)
    val openPending = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
    builder
      .setSmallIcon(android.R.drawable.ic_media_play)
      .setContentTitle(Playback.title.ifEmpty { "Star Tunes" })
      .setContentText("Star Tunes")
      .setContentIntent(openPending)
      .setOnlyAlertOnce(true)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .setOngoing(Playback.playing)
      .addAction(action(android.R.drawable.ic_media_previous, "Previous", ACTION_PREVIOUS))
      .addAction(
        if (Playback.playing) action(android.R.drawable.ic_media_pause, "Pause", ACTION_PLAY_PAUSE)
        else action(android.R.drawable.ic_media_play, "Play", ACTION_PLAY_PAUSE),
      )
      .addAction(action(android.R.drawable.ic_media_next, "Next", ACTION_NEXT))
      .setStyle(Notification.MediaStyle().setMediaSession(session?.sessionToken).setShowActionsInCompactView(0, 1, 2))
    val notification = builder.build()

    // Android insists on startForeground after every startForegroundService, even if we're paused.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    else startForeground(NOTIFICATION_ID, notification)
    // Paused: the notification stays (so Play is one tap away) but the app no longer needs to stay alive.
    if (!Playback.playing) stopForeground(STOP_FOREGROUND_DETACH)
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
