package dev.kaiser.player

import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.webkit.WebView
import java.lang.ref.WeakReference

/** What is playing, and, in the app's own process, the way back to the page. */
object Playback {
  data class Now(
    val title: String,
    val artist: String,
    val artwork: String,
    /** Meant to be playing, also while the song is still on its way. */
    val playing: Boolean,
    /** Sound is actually coming out, so the time is advancing. */
    val moving: Boolean,
    val position: Long,
    val duration: Long,
  )

  private val main = Handler(Looper.getMainLooper())
  var now: Now? = null
  /** When [now] was said, to work out where the song has got to since. */
  var saidAt = 0L
  /** The songs around this one, as the page wrote them, for [CarryOnService]. */
  @Volatile var queue: String? = null
  var page = WeakReference<WebView>(null)

  /** Where the song is by now. */
  fun position(): Long {
    val now = now ?: return 0
    return now.position + if (now.moving) SystemClock.elapsedRealtime() - saidAt else 0
  }

  /** Asks the page to do what a button outside it was pressed for. */
  fun send(action: String, at: Double = 0.0) {
    main.post {
      val view = page.get() ?: return@post
      view.onResume()
      Log.i("Kaiser", "asking the page to $action")
      view.evaluateJavascript("window.kaiserPhone?.('$action', $at)") {
        Log.i("Kaiser", "the page took $action")
      }
    }
  }
}

/**
 * Keeps the app running while music plays with the screen off or another app in
 * front. The music itself comes from the page.
 */
class PlaybackService : MediaService() {
  companion object {
    private var running: PlaybackService? = null

    fun show(context: Context, now: Playback.Now) {
      Playback.now = now
      Playback.saidAt = SystemClock.elapsedRealtime()
      running?.let { return it.refresh() }
      // Nothing is put up before the first song has been asked to play.
      if (!now.playing) return
      val intent = Intent(context, PlaybackService::class.java)
      try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent)
        else context.startService(intent)
      } catch (error: Exception) {
        Log.w("Kaiser", "Could not start the playback service", error)
      }
    }

    fun end() {
      Playback.now = null
      running?.quit()
    }
  }

  override val notificationId = 1

  override fun command(action: String, at: Double) = Playback.send(action, at)

  override fun onCreate() {
    super.onCreate()
    running = this
  }

  override fun onDestroy() {
    running = null
    super.onDestroy()
  }

  // Swiped away from the recent apps. With music playing, the activity has
  // already passed it on to CarryOnService.
  override fun onTaskRemoved(rootIntent: Intent?) {
    if (Playback.now?.playing != true) quit()
  }
}
