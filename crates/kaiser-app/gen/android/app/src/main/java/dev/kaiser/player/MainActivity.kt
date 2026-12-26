package dev.kaiser.player

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.lang.ref.WeakReference
import org.json.JSONObject

class MainActivity : TauriActivity() {
  private companion object {
    /** The song playing and those the app looks up ahead of it. */
    const val LOOKED_UP = 4

    init {
      System.loadLibrary("kaiser_app_lib")
    }
  }

  private var backTaken = false

  /** Lets the Rust side check certificates against the phone's own. */
  private external fun trustPhone(context: Context)

  /** Where the app keeps its files. */
  private external fun dataDirectory(): String

  /** Where a song already looked up is, as JSON, or "". */
  private external fun knownStream(videoId: String): String

  override fun onCreate(savedInstanceState: Bundle?) {
    // Before anything can ask the network for something.
    trustPhone(applicationContext)

    // The app is dark whatever the phone is set to, so the bar icons are light.
    val bars = SystemBarStyle.dark(Color.TRANSPARENT)
    enableEdgeToEdge(bars, bars)
    super.onCreate(savedInstanceState)

    // Keep the page clear of the status bar, navigation bar, notch and keyboard.
    val content = findViewById<View>(android.R.id.content)
    content.setBackgroundColor(Color.rgb(12, 12, 14))
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val taken = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(taken.left, taken.top, taken.right, taken.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    Playback.page = WeakReference(webView)
    webView.addJavascriptInterface(Phone(applicationContext), "KaiserPhone")
    // Out of sight, the page is still the thing making the sound.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      webView.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT, false)
    }
  }

  // The base class stops the page here; with music playing it has to carry on.
  override fun onPause() {
    super.onPause()
    if (Playback.now?.playing == true) Playback.page.get()?.onResume()
  }

  // Swiped away: the page goes, and the app's process with it. Music that is
  // playing is passed on first.
  override fun onDestroy() {
    if (!isChangingConfigurations) {
      carryOn()
      PlaybackService.end()
    }
    super.onDestroy()
  }

  private fun carryOn() {
    if (Playback.now?.playing != true) return
    val queue = JSONObject(Playback.queue ?: return)
    // What has already been looked up spares the player asking YouTube again.
    val songs = queue.getJSONArray("songs")
    val current = queue.getInt("index")
    for (i in current until minOf(songs.length(), current + LOOKED_UP)) {
      val entry = songs.getJSONObject(i)
      val stream = knownStream(entry.getJSONObject("song").getString("video_id"))
      if (stream.isNotEmpty()) entry.put("stream", stream)
    }
    CarryOnService.start(applicationContext, queue.toString(), Playback.position(), dataDirectory())
  }

  // Added once everything else is set up, so that it is asked first.
  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (!hasFocus || backTaken) return
    backTaken = true
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val page = Playback.page.get()
        if (page == null) {
          moveTaskToBack(true)
          return
        }
        // The page closes what is open or goes back. With nothing left, the app
        // steps aside without closing, so the music carries on.
        page.evaluateJavascript("window.kaiserBack?.()") { taken ->
          if (taken != "true") moveTaskToBack(true)
        }
      }
    })
  }

  /** What the page may tell the phone. Called off the main thread. */
  private class Phone(private val context: Context) {
    private val main = Handler(Looper.getMainLooper())

    @JavascriptInterface
    fun playing(
      title: String,
      artist: String,
      artwork: String,
      playing: Boolean,
      moving: Boolean,
      position: Double,
      duration: Double,
    ) {
      val now = Playback.Now(
        title, artist, artwork, playing, moving,
        (position * 1000).toLong(), (duration * 1000).toLong(),
      )
      main.post { PlaybackService.show(context, now) }
    }

    @JavascriptInterface
    fun stopped() {
      main.post { PlaybackService.end() }
    }

    /** The songs around the one playing, for after the page is gone. */
    @JavascriptInterface
    fun queue(json: String) {
      Playback.queue = json
    }

    /** What played on while the page was gone. */
    @JavascriptInterface
    fun takeBack(): String = CarryOnService.takeBack(context)

    /** For signing in to an account, which happens in the phone's browser. */
    @JavascriptInterface
    fun browse(url: String) {
      if (!url.startsWith("https://")) return
      main.post {
        val open = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
          context.startActivity(open)
        } catch (error: ActivityNotFoundException) {
          Log.w("Kaiser", "There is no browser to open", error)
        }
      }
    }
  }
}
