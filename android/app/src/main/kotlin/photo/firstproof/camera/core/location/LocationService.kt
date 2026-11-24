package photo.firstproof.camera.core.location

import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import java.util.concurrent.atomic.AtomicReference

/**
 * Zero-Latency GPS Ingestion Service.
 *
 * Invariant: The camera NEVER stalls the shutter waiting for a fresh satellite fix.
 * It continually listens for location updates in the background and provides the
 * latest cached coordinates instantly (O(1)) when a shutter event fires.
 */
class LocationService(private val context: Context) {

    private val locationManager = context.getSystemService(Context.LOCATION_SERVICE) as? LocationManager
    private val lastKnownLocation = AtomicReference<Location?>(null)

    private val locationListener = object : LocationListener {
        override fun onLocationChanged(location: Location) {
            lastKnownLocation.set(location)
        }
        @Deprecated("Deprecated in Java")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
        override fun onProviderEnabled(provider: String) {}
        override fun onProviderDisabled(provider: String) {}
    }

    /**
     * Starts background passive and active location listening if permissions allow.
     */
    @SuppressLint("MissingPermission")
    fun startListening() {
        val lm = locationManager ?: return
        try {
            // Seed immediately with best available last known location
            val gpsLoc = lm.getLastKnownLocation(LocationManager.GPS_PROVIDER)
            val netLoc = lm.getLastKnownLocation(LocationManager.NETWORK_PROVIDER)
            val passiveLoc = lm.getLastKnownLocation(LocationManager.PASSIVE_PROVIDER)

            val bestSeed = listOfNotNull(gpsLoc, netLoc, passiveLoc)
                .maxByOrNull { it.time }
            if (bestSeed != null) {
                lastKnownLocation.set(bestSeed)
            }

            // Register low-overhead location updates
            if (lm.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
                lm.requestLocationUpdates(
                    LocationManager.GPS_PROVIDER,
                    5000L, // 5 seconds
                    10.0f, // 10 meters
                    locationListener
                )
            }
            if (lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) {
                lm.requestLocationUpdates(
                    LocationManager.NETWORK_PROVIDER,
                    5000L,
                    20.0f,
                    locationListener
                )
            }
        } catch (_: SecurityException) {
            // Permissions not granted yet; proceed gracefully without location
        }
    }

    fun stopListening() {
        try {
            locationManager?.removeUpdates(locationListener)
        } catch (e: SecurityException) {
            android.util.Log.w("LocationService", "Missing location permission while stopping updates: ${e.message}")
        }
    }

    /**
     * Instantly returns the latest cached location without blocking.
     */
    fun getInstantLocation(): Location? = lastKnownLocation.get()

    companion object {
        /**
         * Converts decimal degrees into EXIF GPS Rational coordinate format:
         * "degrees/1,minutes/1,seconds/1000"
         */
        fun toExifDmsString(decimalCoord: Double): String {
            val absVal = Math.abs(decimalCoord)
            val degrees = absVal.toInt()
            val minutesDouble = (absVal - degrees) * 60.0
            val minutes = minutesDouble.toInt()
            val seconds = ((minutesDouble - minutes) * 60.0 * 1000.0).toLong()
            return "$degrees/1,$minutes/1,$seconds/1000"
        }

        fun getLatitudeRef(latitude: Double): String = if (latitude >= 0.0) "N" else "S"
        fun getLongitudeRef(longitude: Double): String = if (longitude >= 0.0) "E" else "W"
    }
}
