package app.heem.client.kiosk

import android.app.admin.DeviceAdminReceiver

// The device admin component of the app. Setting it as device owner
// (`adb shell dpm set-device-owner app.heem.client/.kiosk.KioskAdminReceiver`)
// lets the app enter lock task mode without Android asking to confirm.
class KioskAdminReceiver : DeviceAdminReceiver()
