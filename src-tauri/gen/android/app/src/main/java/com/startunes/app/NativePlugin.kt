package com.startunes.app

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.os.Build
import android.provider.MediaStore
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The kinds of audio file the player can open (see player/media.ts). */
private val AUDIO_EXTENSIONS = setOf("mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "weba")

@InvokeArg
class PlaybackStateArgs {
  var playing: Boolean = false
  var title: String? = null
}

@InvokeArg
class PlaybackHandlerArgs {
  lateinit var handler: Channel
}

@InvokeArg
class SongsArgs {
  var fullScan: Boolean = false
}

@InvokeArg
class YtdlpArgs {
  /** The whole yt-dlp command line, exactly as the Rust side built it. */
  lateinit var args: List<String>

  /** Gets every line yt-dlp prints, as it prints it. Left out when only the final output matters. */
  var lines: Channel? = null
}

/**
 * What the web page can't do on a phone itself. Registered from src-tauri/src/native.rs; the Rust
 * commands there call into this class. Nothing here is reachable from a web page directly.
 */
@TauriPlugin(
  permissions = [
    Permission(
      strings = [Manifest.permission.READ_MEDIA_AUDIO, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_IMAGES],
      alias = "media",
    ),
    Permission(strings = [Manifest.permission.READ_EXTERNAL_STORAGE], alias = "legacyStorage"),
    Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications"),
  ],
)
class NativePlugin(private val activity: Activity) : Plugin(activity) {
  // Android 13 split storage access into audio, video and pictures; older versions have one permission.
  private val modern = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

  private fun has(permission: String) = ContextCompat.checkSelfPermission(activity, permission) == PackageManager.PERMISSION_GRANTED

  // Being able to see the user's music is what matters; video and pictures are a bonus.
  private fun storageGranted() = has(if (modern) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE)

  private fun reply(invoke: Invoke) = invoke.resolve(JSObject().put("granted", storageGranted()))

  @Command
  fun storageStatus(invoke: Invoke) = reply(invoke)

  @Command
  fun requestStorage(invoke: Invoke) {
    if (storageGranted()) return reply(invoke)
    requestPermissionForAlias(if (modern) "media" else "legacyStorage", invoke, "storageAnswered")
  }

  @PermissionCallback
  fun storageAnswered(invoke: Invoke) = reply(invoke)

  // ---- All songs: Android's own index of the music on the phone ----

  /** The songs Android knows about (not notification sounds or ringtones), sorted by title. */
  private fun querySongs(): JSArray {
    val songs = JSArray()
    val columns = arrayOf(
      MediaStore.Audio.Media.DATA,
      MediaStore.Audio.Media.TITLE,
      MediaStore.Audio.Media.ARTIST,
      MediaStore.Audio.Media.DURATION,
    )
    val where = "${MediaStore.Audio.Media.IS_MUSIC} != 0"
    val order = "${MediaStore.Audio.Media.TITLE} COLLATE NOCASE ASC"
    activity.contentResolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, columns, where, null, order)?.use { c ->
      while (c.moveToNext()) {
        val path = c.getString(0) ?: continue
        songs.put(
          JSObject()
            .put("path", path)
            .put("title", c.getString(1) ?: File(path).nameWithoutExtension)
            .put("artist", c.getString(2)?.takeIf { it != "<unknown>" })
            .put("duration", c.getLong(3) / 1000),
        )
      }
    }
    return songs
  }

  /**
   * Look through the whole storage for audio files Android hasn't indexed yet (a download that no scan
   * has seen, a folder it skipped) and ask it to index them. Returns how many it was asked about.
   */
  private fun fullScan(): Int {
    val known = HashSet<String>()
    activity.contentResolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, arrayOf(MediaStore.Audio.Media.DATA), null, null, null)?.use { c ->
      while (c.moveToNext()) c.getString(0)?.let { known.add(it) }
    }
    val unknown = ArrayList<String>()
    val pending = ArrayDeque<File>()
    pending.add(File("/storage/emulated/0"))
    while (pending.isNotEmpty()) {
      for (file in pending.removeFirst().listFiles() ?: continue) {
        // Hidden folders and Android/ (other apps' private files) hold nothing to index.
        if (file.name.startsWith(".")) continue
        if (file.isDirectory) {
          if (file.name != "Android") pending.add(file)
        } else if (file.extension.lowercase() in AUDIO_EXTENSIONS && file.path !in known) {
          unknown.add(file.path)
        }
      }
    }
    if (unknown.isEmpty()) return 0
    val done = CountDownLatch(unknown.size)
    MediaScannerConnection.scanFile(activity, unknown.toTypedArray(), null) { _, _ -> done.countDown() }
    done.await(60, TimeUnit.SECONDS)
    return unknown.size
  }

  /** The song list; with `fullScan`, after asking Android to index files it hasn't seen. Slow work runs off the main thread. */
  @Command
  fun listSongs(invoke: Invoke) {
    val args = invoke.parseArgs(SongsArgs::class.java)
    Thread {
      try {
        val asked = if (args.fullScan) fullScan() else 0
        invoke.resolve(JSObject().put("songs", querySongs()).put("asked", asked))
      } catch (e: Exception) {
        invoke.reject(e.message ?: "Couldn't read the song list.")
      }
    }.start()
  }

  // ---- Downloads: yt-dlp, with its own Python, JavaScript runtime and ffmpeg, from the youtubedl-android library ----

  /** Unpacks Python, yt-dlp and ffmpeg the first time (a few seconds); instant afterwards. */
  private fun readyYtdlp() {
    YoutubeDL.getInstance().init(activity.applicationContext)
    FFmpeg.getInstance().init(activity.applicationContext)
  }

  /**
   * Run yt-dlp with the command line from Rust. The library adds the JavaScript runtime and ffmpeg
   * options itself. Replies with what yt-dlp printed, or with its error text.
   */
  @Command
  fun runYtdlp(invoke: Invoke) {
    val args = invoke.parseArgs(YtdlpArgs::class.java)
    Thread {
      try {
        readyYtdlp()
        val request = YoutubeDLRequest(emptyList<String>()).addCommands(args.args)
        val response = YoutubeDL.getInstance().execute(request, null, false) { _, _, line ->
          args.lines?.send(JSObject().put("line", line))
        }
        invoke.resolve(JSObject().put("ok", true).put("out", response.out))
      } catch (e: Exception) {
        invoke.resolve(JSObject().put("ok", false).put("error", e.message ?: e.toString()))
      }
    }.start()
  }

  /** Sites change often and break yt-dlp: fetch the newest release. */
  @Command
  fun updateYtdlp(invoke: Invoke) {
    Thread {
      try {
        readyYtdlp()
        val status = YoutubeDL.getInstance().updateYoutubeDL(activity.applicationContext, YoutubeDL.UpdateChannel.STABLE)
        invoke.resolve(JSObject().put("message", if (status == YoutubeDL.UpdateStatus.DONE) "yt-dlp was updated." else "yt-dlp is already up to date."))
      } catch (e: Exception) {
        invoke.reject(e.message ?: "The update failed.")
      }
    }.start()
  }

  // ---- Playback: the notification and the service that keeps the app alive ----

  /** The notification only shows with this permission (Android 13 and newer), so ask once, when music first plays. */
  @Command
  fun requestNotifications(invoke: Invoke) {
    if (!modern || has(Manifest.permission.POST_NOTIFICATIONS)) return invoke.resolve()
    requestPermissionForAlias("notifications", invoke, "notificationsAnswered")
  }

  @PermissionCallback
  fun notificationsAnswered(invoke: Invoke) = invoke.resolve()

  @Command
  fun setPlaybackHandler(invoke: Invoke) {
    Playback.handler = invoke.parseArgs(PlaybackHandlerArgs::class.java).handler
    invoke.resolve()
  }

  @Command
  fun playbackState(invoke: Invoke) {
    val args = invoke.parseArgs(PlaybackStateArgs::class.java)
    if (args.title == null) {
      PlaybackService.stop(activity)
    } else {
      Playback.title = args.title!!
      Playback.playing = args.playing
      PlaybackService.update(activity)
    }
    invoke.resolve()
  }
}
