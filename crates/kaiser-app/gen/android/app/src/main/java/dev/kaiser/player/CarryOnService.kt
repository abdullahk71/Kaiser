package dev.kaiser.player

import android.app.Notification
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.os.Build
import android.os.PowerManager
import android.util.Log
import java.io.File
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

/**
 * Plays the rest of the queue once the app has been swiped away, and the page
 * that was making the sound with it. It runs in a process of its own, which is
 * left alone when the app's own one ends. Where it has got to is kept in a file,
 * from which the page takes over when the app is opened again.
 */
class CarryOnService : MediaService() {
  companion object {
    const val TAKE_OVER = "take over"
    private const val SAVE_EVERY = 5000L

    private fun file(context: Context) = File(context.filesDir, "carried.json")

    /** Carries on from `position`, in milliseconds. */
    fun start(context: Context, queue: String, position: Long, directory: String) {
      val intent = Intent(context, CarryOnService::class.java)
        .setAction(TAKE_OVER)
        .putExtra("queue", queue)
        .putExtra("position", position)
        .putExtra("directory", directory)
      try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent)
        else context.startService(intent)
      } catch (error: Exception) {
        Log.w("Kaiser", "Could not carry on playing", error)
      }
    }

    /**
     * Stops the service and gives what it was playing, as JSON, or "" if it
     * never had anything. Called from the app's process.
     */
    fun takeBack(context: Context): String {
      val file = file(context)
      if (!file.exists()) return ""
      val carried = try {
        val state = JSONObject(file.readText())
        if (state.getBoolean("playing")) {
          val since = System.currentTimeMillis() - state.getLong("at")
          // Not written for a while: it was ended without saying so.
          if (since > 3 * SAVE_EVERY) state.put("playing", false)
          else state.put("position", state.getDouble("position") + since / 1000.0)
        }
        state.toString()
      } catch (error: Exception) {
        ""
      }
      context.stopService(Intent(context, CarryOnService::class.java))
      file.delete()
      return carried
    }
  }

  private external fun nativeStart(context: Context, directory: String)
  private external fun nativeKeep(videoId: String, stream: String)
  private external fun nativeSource(videoId: String): String
  private external fun nativePiece(videoId: String, start: Long, length: Long): ByteArray
  private external fun nativeForget(videoId: String)

  override val notificationId = 2

  private var songs = JSONArray()
  private var index = 0
  private var repeat = "off"
  private var player: MediaPlayer? = null
  private var pieces: Pieces? = null // what the player reads a streamed song from
  private var wanted = false
  private var ready = false
  private var from = 0L
  private var retried = false
  private var failures = 0
  private var request = 0 // bumps when the song changes

  private val audio by lazy { getSystemService(AudioManager::class.java) }
  private var interrupted = false

  // Another app wants the speaker: a call, a video, another player.
  private val focus = AudioManager.OnAudioFocusChangeListener { change ->
    when (change) {
      AudioManager.AUDIOFOCUS_LOSS -> command("pause")
      AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (wanted) {
        command("pause")
        interrupted = true
      }
      AudioManager.AUDIOFOCUS_GAIN -> if (interrupted) command("play")
    }
  }

  private val keep = object : Runnable {
    override fun run() {
      if (wanted) save()
      main.postDelayed(this, SAVE_EVERY)
    }
  }

  override fun onCreate() {
    super.onCreate()
    System.loadLibrary("kaiser_app_lib")
    main.postDelayed(keep, SAVE_EVERY)
  }

  override fun onDestroy() {
    request++
    main.removeCallbacks(keep)
    drop()
    @Suppress("DEPRECATION")
    audio.abandonAudioFocus(focus)
    Playback.now = null
    super.onDestroy()
  }

  // The app swiped away again, from the look it had of the recent apps.
  override fun onTaskRemoved(rootIntent: Intent?) {}

  override fun handle(intent: Intent) {
    if (intent.action != TAKE_OVER) return super.handle(intent)
    val queue = intent.getStringExtra("queue") ?: return
    nativeStart(applicationContext, intent.getStringExtra("directory") ?: return)
    val told = JSONObject(queue)
    songs = told.getJSONArray("songs")
    repeat = told.getString("repeat")
    wanted = true
    retried = false
    load(told.getInt("index"), intent.getLongExtra("position", 0))
  }

  override fun more(builder: Notification.Builder) {
    builder.addAction(button(android.R.drawable.ic_menu_close_clear_cancel, "Stop", "stop"))
  }

  override fun command(action: String, at: Double) {
    interrupted = false
    if (songs.length() == 0) return
    when (action) {
      "play" -> {
        wanted = true
        if (ready) begin() else if (player == null) load(index, from)
      }
      "pause" -> {
        wanted = false
        if (ready) player?.pause()
        tell()
      }
      "next" -> step(1)
      "previous" -> if (position() > 4000) seek(0) else step(-1)
      "seek" -> seek((at * 1000).toLong())
      "stop" -> {
        wanted = false
        tell()
        quit()
      }
    }
  }

  private fun position(): Long = if (ready) player?.currentPosition?.toLong() ?: from else from

  private fun id(at: Int) = songs.getJSONObject(at).getJSONObject("song").getString("video_id")

  private fun load(at: Int, start: Long = 0) {
    index = at
    from = start
    ready = false
    drop()
    val number = ++request
    val videoId = id(at)
    // What the app had looked up is used once; if it fails, ask afresh.
    val entry = songs.getJSONObject(at)
    val handed = entry.optString("stream")
    entry.remove("stream")
    Log.i("Kaiser", "carrying on with $videoId from ${start / 1000} s")
    tell()
    thread {
      if (handed.isNotEmpty()) nativeKeep(videoId, handed)
      val source = nativeSource(videoId)
      main.post { if (number == request) open(source) }
    }
  }

  private fun open(source: String) {
    if (source.startsWith("!")) {
      Log.w("Kaiser", "No address for the song: ${source.drop(1)}")
      // With no way to YouTube, asking again and for the songs after it would
      // only make matters worse.
      if ("network error" in source || "blocking this connection" in source) return giveUp()
      return failed()
    }
    val next = MediaPlayer()
    player = next
    next.setAudioAttributes(
      AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
        .build()
    )
    next.setWakeMode(applicationContext, PowerManager.PARTIAL_WAKE_LOCK)
    next.setOnPreparedListener {
      ready = true
      failures = 0
      if (from > 0) it.seekTo(from.toInt())
      if (wanted) begin() else tell()
    }
    next.setOnSeekCompleteListener { tell() }
    next.setOnCompletionListener { ended() }
    next.setOnErrorListener { _, what, extra ->
      Log.w("Kaiser", "The player failed: $what $extra")
      from = position()
      ready = false
      failed()
      true
    }
    try {
      if (source.isNotEmpty()) next.setDataSource(source)
      else {
        val videoId = id(index)
        val streamed = Pieces { start, length -> nativePiece(videoId, start, length) }
        pieces = streamed
        next.setDataSource(streamed)
      }
      next.prepareAsync()
    } catch (error: Exception) {
      Log.w("Kaiser", "Could not open the song", error)
      failed()
    }
  }

  // Once more with a new address, then on to the next one, but not through the
  // whole queue without a connection.
  private fun failed() {
    if (!retried) {
      retried = true
      nativeForget(id(index))
      return load(index, from)
    }
    if (++failures < 3 && after(1) >= 0) return step(1)
    giveUp()
  }

  // Paused on this song; play tries it again.
  private fun giveUp() {
    failures = 0
    retried = false
    wanted = false
    drop()
    tell()
  }

  private fun drop() {
    // First, so that a read it is waiting on does not hold up the release.
    pieces?.close()
    pieces = null
    player?.release()
    player = null
  }

  private fun begin() {
    @Suppress("DEPRECATION")
    audio.requestAudioFocus(focus, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN)
    player?.start()
    tell()
  }

  private fun seek(to: Long) {
    if (ready) player?.seekTo(to.toInt()) else from = to
    tell()
  }

  /** The song `direction` from this one, or -1 past the end of the queue. */
  private fun after(direction: Int): Int {
    val next = index + direction
    return when {
      next in 0 until songs.length() -> next
      repeat != "all" -> -1
      direction > 0 -> 0
      else -> songs.length() - 1
    }
  }

  private fun step(direction: Int) {
    val next = after(direction)
    if (next < 0) return
    retried = false
    load(next)
  }

  private fun ended() {
    if (repeat == "one") return load(index)
    if (after(1) >= 0) return step(1)
    // Paused at the end of the last song.
    wanted = false
    tell()
  }

  private fun tell() {
    val entry = songs.getJSONObject(index)
    val length = if (ready) player?.duration?.toLong() ?: 0 else
      entry.getJSONObject("song").optLong("duration_seconds") * 1000
    Playback.now = Playback.Now(
      entry.getString("title"),
      entry.getString("artist"),
      entry.getString("art"),
      wanted,
      wanted && ready && player?.isPlaying == true,
      position(),
      length,
    )
    refresh()
    save()
  }

  private fun save() {
    val queue = JSONArray()
    for (i in 0 until songs.length()) queue.put(songs.getJSONObject(i).getJSONObject("song"))
    val state = JSONObject()
      .put("queue", queue)
      .put("index", index)
      .put("position", position() / 1000.0)
      .put("playing", wanted)
      .put("at", System.currentTimeMillis())
    // Whole or not at all: it may be read from the other process at any time.
    val file = File(filesDir, "carried.json")
    val half = File(filesDir, "carried.tmp")
    half.writeText(state.toString())
    half.renameTo(file)
  }
}
