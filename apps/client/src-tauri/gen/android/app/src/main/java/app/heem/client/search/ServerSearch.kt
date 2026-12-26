package app.heem.client.search

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ext.SdkExtensions
import android.util.Log
import java.net.Inet6Address
import java.net.InetAddress
import uniffi.heem_client_lib.ResolvedServer
import uniffi.heem_client_lib.ServerAddress
import uniffi.heem_client_lib.serverSearchGone
import uniffi.heem_client_lib.serverSearchResolved
import uniffi.heem_client_lib.serverSearchStarted

// One search for Heem servers with the system's NsdManager. Each `_heem._tcp`
// service is resolved, one at a time, and told to Rust with the number of this
// search (discovery/android.rs). Used once; all state is on the main thread.
class ServerSearch(context: Context, val number: UInt) {
  private class Pending(var service: NsdServiceInfo) {
    var tries = 0
    var lost = false
  }

  private val manager = context.applicationContext.getSystemService(NsdManager::class.java)
  private val main = Handler(Looper.getMainLooper())
  private val queue = ArrayDeque<Pending>()
  private var resolving: Pending? = null
  private var stopped = false

  // Android 13 before T extension 7 hears no mDNS answers without this lock.
  private val multicastLock =
    if (Build.VERSION.SDK_INT == Build.VERSION_CODES.TIRAMISU &&
      SdkExtensions.getExtensionVersion(Build.VERSION_CODES.TIRAMISU) < 7
    ) {
      context.applicationContext.getSystemService(WifiManager::class.java)
        ?.createMulticastLock(TAG)
        ?.apply { setReferenceCounted(false) }
    } else {
      null
    }

  private val discovery = object : NsdManager.DiscoveryListener {
    override fun onDiscoveryStarted(serviceType: String) = onMain {
      serverSearchStarted(number, true)
    }

    override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) = onMain {
      Log.w(TAG, "could not search the home network: $errorCode")
      releaseLock()
      serverSearchStarted(number, false)
    }

    override fun onServiceFound(serviceInfo: NsdServiceInfo) = onMain {
      queue.removeAll { it.service.serviceName == serviceInfo.serviceName }
      queue.addLast(Pending(serviceInfo))
      resolveNext()
    }

    override fun onServiceLost(serviceInfo: NsdServiceInfo) = onMain {
      val name = serviceInfo.serviceName
      queue.removeAll { it.service.serviceName == name }
      resolving?.let { if (it.service.serviceName == name) it.lost = true }
      serverSearchGone(number, name)
    }

    override fun onDiscoveryStopped(serviceType: String) {}

    override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
      Log.w(TAG, "could not stop the search: $errorCode")
    }
  }

  fun start() {
    try {
      multicastLock?.acquire()
      manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discovery)
    } catch (error: RuntimeException) {
      Log.w(TAG, "could not search the home network", error)
      releaseLock()
      serverSearchStarted(number, false)
    }
  }

  fun stop() {
    if (stopped) return
    stopped = true
    queue.clear()
    main.removeCallbacksAndMessages(null)
    releaseLock()
    try {
      manager.stopServiceDiscovery(discovery)
    } catch (error: IllegalArgumentException) {
      // It never started.
    }
  }

  private fun releaseLock() {
    multicastLock?.let { if (it.isHeld) it.release() }
  }

  // NsdManager calls back on a thread of its own.
  private fun onMain(action: () -> Unit) {
    main.post { if (!stopped) action() }
  }

  private fun resolveNext() {
    if (resolving != null) return
    val next = queue.removeFirstOrNull() ?: return
    resolving = next
    resolve(next)
  }

  private fun done() {
    resolving = null
    resolveNext()
  }

  // `resolveService` for every version: its successor starts at API 34.
  @Suppress("DEPRECATION")
  private fun resolve(pending: Pending) {
    if (pending.lost) return done()
    pending.tries += 1
    val listener = object : NsdManager.ResolveListener {
      override fun onServiceResolved(serviceInfo: NsdServiceInfo) = onMain {
        if (!pending.lost) serverSearchResolved(number, serverOf(serviceInfo))
        done()
      }

      override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) = onMain {
        if (!pending.lost && pending.tries < MAX_TRIES) {
          main.postDelayed({ resolve(pending) }, RETRY_AFTER_MILLIS)
        } else {
          done()
        }
      }
    }
    try {
      manager.resolveService(pending.service, listener)
    } catch (error: RuntimeException) {
      Log.w(TAG, "could not resolve a server", error)
      done()
    }
  }

  @Suppress("DEPRECATION")
  private fun serverOf(service: NsdServiceInfo): ResolvedServer {
    val addresses: List<InetAddress> =
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
        service.hostAddresses
      } else {
        listOfNotNull(service.host)
      }
    fun text(key: String) = service.attributes[key]?.toString(Charsets.UTF_8)
    return ResolvedServer(
      instanceName = service.serviceName,
      addresses = addresses.mapNotNull(::addressOf),
      port = service.port.toUShort(),
      fingerprint = text("fp"),
      householdName = text("name"),
      protocolVersion = text("v"),
    )
  }

  private fun addressOf(address: InetAddress): ServerAddress? {
    val text = address.hostAddress?.substringBefore('%') ?: return null
    val scope = (address as? Inet6Address)?.let {
      if (it.scopeId > 0) it.scopeId else it.scopedInterface?.index
    } ?: 0
    return ServerAddress(address = text, interfaceIndex = scope.toUInt())
  }

  private companion object {
    const val TAG = "HeemSearch"
    const val SERVICE_TYPE = "_heem._tcp"
    const val MAX_TRIES = 3
    const val RETRY_AFTER_MILLIS = 1_000L
  }
}
