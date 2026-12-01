package com.startunes.app

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Environment
import android.provider.Settings
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import android.webkit.WebView
import android.content.pm.PackageManager
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import android.media.MediaScannerConnection
import android.os.Build
import android.provider.MediaStore
import android.view.WindowManager
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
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
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The kinds of audio file the player can open (see player/media.ts). */
private val AUDIO_EXTENSIONS = setOf("mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "weba")

@InvokeArg
class PlaybackStateArgs {
  var playing: Boolean = false
  var title: String? = null
  var artist: String? = null
  /** A picture file on the phone, or a web address. */
  var art: String? = null
  /** Seconds. */
  var position: Double = 0.0
  var duration: Double = 0.0
  /** "#rrggbb", the theme's title-bar color. */
  var color: String? = null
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
class ScanArgs {
  var paths: Array<String> = arrayOf()
}

@InvokeArg
class FullscreenArgs {
  var on: Boolean = false
  /** Turn the screen sideways (a wide video). */
  var landscape: Boolean = true
}

@InvokeArg
class AudioOnlyArgs {
  /** The video file. */
  lateinit var input: String
  /** Where to write the sound, without an extension: it gets .m4a or .webm to match what is inside. */
  lateinit var output: String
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

  // ---- Sharing: a link shared to Star Tunes from YouTube's (or any app's) share menu ----

  /** The shared text not yet picked up by the web page. */
  @Volatile private var shared: String? = null

  /** Keep the text of a "share" intent, and mark the intent used so turning the phone doesn't share it again. */
  private fun keepShared(intent: Intent?) {
    if (intent?.action != Intent.ACTION_SEND) return
    intent.getStringExtra(Intent.EXTRA_TEXT)?.takeIf { it.isNotBlank() }?.let { shared = it }
    intent.action = null
  }

  /** The app was opened by the share: the intent that started it. */
  override fun load(webView: WebView) {
    super.load(webView)
    keepShared(activity.intent)
  }

  /** The app was already running: Android hands the share to the open activity (it is singleTask). */
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    keepShared(intent)
  }

  /** The web page asks for a shared link whenever it comes to the front; each share is handed over once. */
  @Command
  fun takeShared(invoke: Invoke) {
    val text = shared
    shared = null
    invoke.resolve(JSObject().put("text", text))
  }

  @Command
  fun storageStatus(invoke: Invoke) = reply(invoke)

  @Command
  fun requestStorage(invoke: Invoke) {
    if (storageGranted()) return reply(invoke)
    requestPermissionForAlias(if (modern) "media" else "legacyStorage", invoke, "storageAnswered")
  }

  @PermissionCallback
  fun storageAnswered(invoke: Invoke) = reply(invoke)

  // ---- Keeping Android's song index up to date ----

  /** Files were renamed, retagged or deleted: have Android re-read them, so All songs shows them as they are now. */
  @Command
  fun scanPaths(invoke: Invoke) {
    val args = invoke.parseArgs(ScanArgs::class.java)
    if (args.paths.isEmpty()) return invoke.resolve()
    Thread {
      val done = CountDownLatch(args.paths.size)
      MediaScannerConnection.scanFile(activity, args.paths, null) { _, _ -> done.countDown() }
      done.await(10, TimeUnit.SECONDS)
      invoke.resolve()
    }.start()
  }

  // ---- Changing songs outside the Library ----

  /** Android lets an app change only its own files, unless it has "All files access" (granted in Settings). */
  private fun allFilesGranted() = Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager()

  /** Open Android's "All files access" page for this app; replies whether it's on once the person comes back. */
  @Command
  fun requestAllFiles(invoke: Invoke) {
    if (allFilesGranted()) return invoke.resolve(JSObject().put("granted", true))
    val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${activity.packageName}"))
    startActivityForResult(invoke, intent, "allFilesAnswered")
  }

  @ActivityCallback
  fun allFilesAnswered(invoke: Invoke, result: ActivityResult) {
    invoke.resolve(JSObject().put("granted", allFilesGranted()))
  }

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
   * has seen, a folder it skipped) and ask it to index them. Songs it still lists whose file is gone (renamed or
   * deleted by another app, or before Star Tunes told it) are re-read too, which drops them, and so are songs changed
   * since Android last read them (new tags), so their titles and artists are current. Returns how many.
   */
  private fun fullScan(): Int {
    val known = HashSet<String>()
    val unknown = ArrayList<String>()
    val columns = arrayOf(MediaStore.Audio.Media.DATA, MediaStore.Audio.Media.DATE_MODIFIED)
    activity.contentResolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, columns, null, null, null)?.use { c ->
      while (c.moveToNext()) {
        val path = c.getString(0) ?: continue
        known.add(path)
        val file = File(path)
        // Gone, or changed after Android read it (DATE_MODIFIED is in seconds).
        if (!file.exists() || file.lastModified() / 1000 > c.getLong(1)) unknown.add(path)
      }
    }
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

  // ---- Full-screen video ----

  /** Hide the status and navigation bars (a swipe from the edge shows them for a moment), keep the screen on, maybe turn sideways. */
  @Command
  fun setFullscreen(invoke: Invoke) {
    val args = invoke.parseArgs(FullscreenArgs::class.java)
    activity.runOnUiThread {
      val window = activity.window
      val bars = WindowCompat.getInsetsController(window, window.decorView)
      if (args.on) {
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(WindowInsetsCompat.Type.systemBars())
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        // Either way round, following how the phone is held.
        if (args.landscape) activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
      } else {
        bars.show(WindowInsetsCompat.Type.systemBars())
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
      }
      invoke.resolve()
    }
  }

  // ---- Background sound for video files ----

  /**
   * Copy a video file's sound track into a file of its own, as it is (no re-encoding, so it takes a moment).
   * Android pauses anything that has a picture once the app is hidden, even when only its sound is used,
   * so a video's sound can only carry on in the background from a file with no picture in it.
   * Replies with the new file's path.
   */
  @Command
  fun extractAudio(invoke: Invoke) {
    val args = invoke.parseArgs(AudioOnlyArgs::class.java)
    Thread {
      val extractor = MediaExtractor()
      var muxer: MediaMuxer? = null
      try {
        extractor.setDataSource(args.input)
        val track = (0 until extractor.trackCount).firstOrNull {
          extractor.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true
        } ?: throw Exception("This video has no sound.")
        val format = extractor.getTrackFormat(track)
        // Opus and Vorbis only fit in WebM; everything else (AAC, from YouTube's mp4) goes in an .m4a.
        val webm = format.getString(MediaFormat.KEY_MIME) in setOf(MediaFormat.MIMETYPE_AUDIO_OPUS, MediaFormat.MIMETYPE_AUDIO_VORBIS)
        val finalFile = File(args.output + if (webm) ".webm" else ".m4a")
        val tmp = File(args.output + ".part")
        finalFile.parentFile?.mkdirs()
        muxer = MediaMuxer(tmp.path, if (webm) MediaMuxer.OutputFormat.MUXER_OUTPUT_WEBM else MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        val out = muxer.addTrack(format)
        muxer.start()
        extractor.selectTrack(track)
        val size = if (format.containsKey(MediaFormat.KEY_MAX_INPUT_SIZE)) format.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE) else 1 shl 20
        val buffer = ByteBuffer.allocate(maxOf(size, 64 * 1024))
        val info = MediaCodec.BufferInfo()
        while (true) {
          val read = extractor.readSampleData(buffer, 0)
          if (read < 0) break
          val key = if (extractor.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC != 0) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
          info.set(0, read, extractor.sampleTime, key)
          muxer.writeSampleData(out, buffer, info)
          extractor.advance()
        }
        muxer.stop()
        muxer.release()
        muxer = null
        // Renamed only when complete, so a half-written file is never played.
        if (!tmp.renameTo(finalFile)) throw Exception("Couldn't save the video's sound.")
        invoke.resolve(JSObject().put("path", finalFile.path))
      } catch (e: Exception) {
        runCatching { muxer?.release() }
        File(args.output + ".part").delete()
        invoke.reject(e.message ?: "Couldn't read the video's sound.")
      } finally {
        extractor.release()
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
      Playback.artist = args.artist
      Playback.art = args.art
      Playback.positionMs = (args.position * 1000).toLong()
      Playback.positionAt = android.os.SystemClock.elapsedRealtime()
      Playback.durationMs = (args.duration * 1000).toLong()
      args.color?.let { runCatching { Playback.color = android.graphics.Color.parseColor(it) } }
      PlaybackService.update(activity)
    }
    invoke.resolve()
  }
}
