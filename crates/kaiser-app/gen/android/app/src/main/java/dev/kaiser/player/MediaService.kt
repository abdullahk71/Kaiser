package dev.kaiser.player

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
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.net.URL
import kotlin.concurrent.thread

/**
 * A service that keeps music going out of sight, and puts the song and its
 * buttons in the notification and on the lock screen. What makes the sound, and
 * so what the buttons do, is up to the one that extends it.
 */
abstract class MediaService : Service() {
  private companion object {
    const val CHANNEL = "playback"
  }

  /** The two services are one app to the system, so each needs its own. */
  protected abstract val notificationId: Int

  /** A button was pressed: "play", "pause", "next", "previous", "seek". */
  protected abstract fun command(action: String, at: Double = 0.0)

  /** A start asked for by something of this app. */
  protected open fun handle(intent: Intent) {
    intent.action?.let { command(it) }
  }

  /** Buttons after previous, play and next. */
  protected open fun more(builder: Notification.Builder) {}

  private lateinit var session: MediaSession
  private lateinit var awake: PowerManager.WakeLock
  private lateinit var wifi: WifiManager.WifiLock
  protected val main = Handler(Looper.getMainLooper())
  private var picture: Bitmap? = null
  private var pictureOf = ""
  private var alive = false
  private var quitting = false

  // Headphones pulled out: the song must not carry on from the speaker.
  private val unplugged = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = command("pause")
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    alive = true
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val channel = NotificationChannel(CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW)
      channel.setShowBadge(false)
      getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }
    session = MediaSession(this, "Kaiser")
    session.setCallback(object : MediaSession.Callback() {
      override fun onPlay() = command("play")
      override fun onPause() = command("pause")
      override fun onStop() = command("pause")
      override fun onSkipToNext() = command("next")
      override fun onSkipToPrevious() = command("previous")
      override fun onSeekTo(pos: Long) = command("seek", pos / 1000.0)
    })
    session.isActive = true
    awake = getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "kaiser:playback")
    awake.setReferenceCounted(false)
    @Suppress("DEPRECATION")
    wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
      .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "kaiser:playback")
    wifi.setReferenceCounted(false)
    registerReceiver(unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    quitting = false
    // A service started for the foreground has to get there, whatever follows.
    val notification = notification()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      startForeground(notificationId, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    } else {
      startForeground(notificationId, notification)
    }
    intent?.let(::handle)
    if (Playback.now == null) quit() else refresh()
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    alive = false
    unregisterReceiver(unplugged)
    hold(false)
    session.release()
    super.onDestroy()
  }

  protected fun quit() {
    quitting = true
    hold(false)
    @Suppress("DEPRECATION")
    stopForeground(true)
    stopSelf()
  }

  /** While playing, the processor and Wi-Fi stay up to fetch the next song. */
  private fun hold(on: Boolean) {
    if (on == awake.isHeld) return
    if (on) {
      awake.acquire()
      wifi.acquire()
    } else {
      awake.release()
      if (wifi.isHeld) wifi.release()
    }
  }

  /** Shows what [Playback.now] says, everywhere it is shown. */
  fun refresh() {
    // Once taken down, the notification is not to be put up again.
    if (quitting) return
    val now = Playback.now ?: return quit()
    if (now.artwork != pictureOf) fetch(now.artwork)

    val metadata = MediaMetadata.Builder()
      .putString(MediaMetadata.METADATA_KEY_TITLE, now.title)
      .putString(MediaMetadata.METADATA_KEY_ARTIST, now.artist)
      .putLong(MediaMetadata.METADATA_KEY_DURATION, now.duration)
    picture?.let { metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
    session.setMetadata(metadata.build())

    val state = when {
      !now.playing -> PlaybackState.STATE_PAUSED
      now.moving -> PlaybackState.STATE_PLAYING
      else -> PlaybackState.STATE_BUFFERING
    }
    session.setPlaybackState(
      PlaybackState.Builder()
        .setActions(
          PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO
        )
        .setState(state, now.position, if (now.moving) 1f else 0f)
        .build()
    )
    getSystemService(NotificationManager::class.java).notify(notificationId, notification())
    hold(now.playing)
  }

  private fun fetch(url: String) {
    pictureOf = url
    picture = null
    if (!url.startsWith("https://")) return
    thread {
      val found = try {
        URL(url).openStream().use { BitmapFactory.decodeStream(it) }
      } catch (error: Exception) {
        null
      }
      main.post {
        // The song may have changed meanwhile.
        if (found != null && url == pictureOf && alive) {
          picture = found
          refresh()
        }
      }
    }
  }

  private fun notification(): Notification {
    val now = Playback.now
    val playing = now?.playing == true
    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Notification.Builder(this, CHANNEL)
    } else {
      @Suppress("DEPRECATION")
      Notification.Builder(this)
    }
    val open = PendingIntent.getActivity(
      this, 0,
      Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )
    builder
      .setSmallIcon(R.drawable.ic_stat_kaiser)
      .setContentTitle(now?.title ?: "Kaiser")
      .setContentText(now?.artist)
      .setLargeIcon(picture)
      .setContentIntent(open)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .setOnlyAlertOnce(true)
      .setShowWhen(false)
      .setOngoing(playing)
      .addAction(button(android.R.drawable.ic_media_previous, "Previous", "previous"))
      .addAction(
        if (playing) button(android.R.drawable.ic_media_pause, "Pause", "pause")
        else button(android.R.drawable.ic_media_play, "Play", "play")
      )
      .addAction(button(android.R.drawable.ic_media_next, "Next", "next"))
      .setStyle(
        Notification.MediaStyle()
          .setMediaSession(session.sessionToken)
          .setShowActionsInCompactView(0, 1, 2)
      )
    more(builder)
    return builder.build()
  }

  protected fun button(icon: Int, label: String, action: String): Notification.Action {
    val press = PendingIntent.getService(
      this, 0,
      Intent(this, javaClass).setAction(action),
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )
    @Suppress("DEPRECATION")
    return Notification.Action.Builder(icon, label, press).build()
  }
}
