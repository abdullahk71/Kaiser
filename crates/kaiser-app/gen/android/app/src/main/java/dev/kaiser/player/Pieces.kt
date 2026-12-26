package dev.kaiser.player

import android.media.MediaDataSource
import java.io.IOException
import java.nio.ByteBuffer
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit

/**
 * A song on YouTube's server, asked for a piece at a time. Android's player
 * would ask for the whole file at once, which the server slows to a crawl.
 * `fetch` gives the length of the file in eight bytes and then up to `length`
 * bytes from `start`, or nothing.
 */
class Pieces(private val fetch: (start: Long, length: Long) -> ByteArray) : MediaDataSource() {
  private companion object {
    const val PIECE = 256 * 1024L
    const val KEPT = 6
    const val PATIENCE = 30L // seconds
  }

  private val worker = Executors.newSingleThreadExecutor()
  // The pieces had or on their way, the longest unused first to go.
  private val asked = object : LinkedHashMap<Long, Future<ByteArray>>(16, 0.75f, true) {
    override fun removeEldestEntry(eldest: Map.Entry<Long, Future<ByteArray>>) = size > KEPT
  }
  @Volatile private var total = -1L
  private var closed = false

  private fun ask(start: Long): Future<ByteArray> = synchronized(asked) {
    if (closed) throw IOException("closed")
    asked.getOrPut(start) {
      worker.submit(Callable {
        val got = fetch(start, PIECE)
        if (got.size <= 8) throw IOException("could not get the song")
        total = ByteBuffer.wrap(got, 0, 8).long
        got.copyOfRange(8, got.size)
      })
    }
  }

  private fun piece(start: Long): ByteArray = try {
    ask(start).get(PATIENCE, TimeUnit.SECONDS)
  } catch (error: Exception) {
    // Not remembered, so that it is asked for again.
    synchronized(asked) { asked.remove(start) }
    throw IOException(error)
  }

  override fun getSize(): Long {
    if (total < 0) piece(0)
    return total
  }

  override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
    if (size == 0) return 0
    if (position >= getSize()) return -1
    val start = position - position % PIECE
    val piece = piece(start)
    // Have the next one on its way.
    if (start + PIECE < total) ask(start + PIECE)
    val from = (position - start).toInt()
    if (from >= piece.size) throw IOException("the piece is short")
    val count = minOf(size, piece.size - from)
    System.arraycopy(piece, from, buffer, offset, count)
    return count
  }

  override fun close() = synchronized(asked) {
    closed = true
    for (future in asked.values) future.cancel(true)
    asked.clear()
    worker.shutdown()
  }
}
