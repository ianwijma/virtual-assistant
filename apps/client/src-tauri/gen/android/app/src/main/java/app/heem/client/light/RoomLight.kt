package app.heem.client.light

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.webkit.JavascriptInterface
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.appcompat.app.AppCompatActivity

// Keeps the latest room light (lux) from the device's light sensor. It listens
// only while the activity is resumed. No permission is needed.
class RoomLight(private val activity: AppCompatActivity) :
  SensorEventListener, DefaultLifecycleObserver {
  private val sensorManager =
    activity.getSystemService(Context.SENSOR_SERVICE) as SensorManager
  private val lightSensor: Sensor? = sensorManager.getDefaultSensor(Sensor.TYPE_LIGHT)

  @Volatile
  var latestLux: Float = Float.NaN
    private set

  init {
    activity.lifecycle.addObserver(this)
  }

  override fun onResume(owner: LifecycleOwner) {
    lightSensor?.let {
      sensorManager.registerListener(this, it, SensorManager.SENSOR_DELAY_NORMAL)
    }
  }

  override fun onPause(owner: LifecycleOwner) {
    sensorManager.unregisterListener(this)
  }

  override fun onSensorChanged(event: SensorEvent) {
    latestLux = event.values[0]
  }

  override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}

// The web page reads the room light as window.HeemLight.currentLux().
class HeemLight(private val roomLight: RoomLight) {
  // NaN when the device has no light sensor or no reading yet.
  @JavascriptInterface
  fun currentLux(): Float = roomLight.latestLux
}
