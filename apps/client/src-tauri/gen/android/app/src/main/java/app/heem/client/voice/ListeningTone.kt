package app.heem.client.voice

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log
import app.heem.client.R
import java.nio.ByteBuffer
import java.nio.ByteOrder

// The tone when an assistant starts to listen. An AudioTrack of its own, not
// the speech track, so the playback positions of a reply stay right. It is not
// in the echo reference: a plain tone holds no words.
object ListeningTone {
  private const val TAG = "HeemListeningTone"

  private class Tone(val pcm: ByteArray, val sampleRate: Int)

  @Volatile private var tone: Tone? = null

  // Returns at once: the tone plays on a thread of its own.
  fun play(context: Context) {
    val application = context.applicationContext
    Thread {
      try {
        val loaded = tone ?: load(application).also { tone = it }
        playOnce(loaded)
      } catch (error: RuntimeException) {
        Log.e(TAG, "the listening tone did not play", error)
      }
    }.start()
  }

  private fun playOnce(tone: Tone) {
    val track = AudioTrack.Builder()
      .setAudioAttributes(
        AudioAttributes.Builder()
          .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
          .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
          .build()
      )
      .setAudioFormat(
        AudioFormat.Builder()
          .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
          .setSampleRate(tone.sampleRate)
          .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
          .build()
      )
      .setBufferSizeInBytes(tone.pcm.size)
      .setTransferMode(AudioTrack.MODE_STATIC)
      .build()
    try {
      track.write(tone.pcm, 0, tone.pcm.size)
      track.play()
      Thread.sleep(tone.pcm.size / 2L * 1000L / tone.sampleRate + 150L)
    } finally {
      track.release()
    }
  }

  // The WAV is the shared one of packages/assets, copied into res/raw by the
  // build. Mono, 16 bit; the chunks are walked to the `fmt ` and `data` ones.
  private fun load(context: Context): Tone {
    val bytes = context.resources.openRawResource(R.raw.listening).use { it.readBytes() }
    val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    var sampleRate = 0
    var offset = 12
    while (offset + 8 <= bytes.size) {
      val id = String(bytes, offset, 4, Charsets.US_ASCII)
      val size = buffer.getInt(offset + 4)
      val body = offset + 8
      if (id == "fmt ") {
        sampleRate = buffer.getInt(body + 4)
      } else if (id == "data") {
        val length = minOf(size, bytes.size - body)
        return Tone(bytes.copyOfRange(body, body + length), sampleRate)
      }
      offset = body + size + (size and 1)
    }
    throw IllegalStateException("the listening tone has no data chunk")
  }
}
