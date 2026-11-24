package photo.firstproof.camera.core.darkroom

import uniffi.firstproof_core.evaluateAllCurvesLut
import uniffi.firstproof_engine.CurvePointRecord
import uniffi.firstproof_engine.ToneCurvesRecord
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt

enum class ToneCurveChannel(val label: String) {
    MASTER("Master"),
    RED("R"),
    GREEN("G"),
    BLUE("B")
}

data class PackedCurveLuts(
    val masterRgba: ByteArray,
    val rgbRgba: ByteArray,
    val hasMasterCurve: Boolean,
    val hasRgbCurves: Boolean
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is PackedCurveLuts) return false
        return hasMasterCurve == other.hasMasterCurve &&
            hasRgbCurves == other.hasRgbCurves &&
            masterRgba.contentEquals(other.masterRgba) &&
            rgbRgba.contentEquals(other.rgbRgba)
    }

    override fun hashCode(): Int {
        var result = masterRgba.contentHashCode()
        result = 31 * result + rgbRgba.contentHashCode()
        result = 31 * result + hasMasterCurve.hashCode()
        result = 31 * result + hasRgbCurves.hashCode()
        return result
    }
}

/**
 * Evaluates 4-channel monotone cubic spline tone curves via the shared Rust engine (`evaluateAllCurvesLut`)
 * and packs 256x1 RGBA8 lookup textures (`GL_TEXTURE2` master, `GL_TEXTURE3` RGB) matching WebGL and Metal.
 */
object ToneCurveLutPacker {

    const val LUT_SIZE = 256
    const val MAX_CURVE_POINTS = 16
    const val MIN_POINT_X_SEPARATION = 0.04f
    const val MIN_NEIGHBOR_MARGIN = 0.02f

    fun linearChannel(): List<CurvePointRecord> = listOf(
        CurvePointRecord(0.0f, 0.0f),
        CurvePointRecord(1.0f, 1.0f)
    )

    fun isChannelActive(points: List<CurvePointRecord>): Boolean {
        if (points.size < 2) return false
        if (points.size > 2) return true
        return abs(points[0].x) > 0.0001f ||
            abs(points[0].y) > 0.0001f ||
            abs(points[1].x - 1.0f) > 0.0001f ||
            abs(points[1].y - 1.0f) > 0.0001f
    }

    fun hasAnyActiveCurve(curves: ToneCurvesRecord): Boolean {
        return isChannelActive(curves.master) ||
            isChannelActive(curves.red) ||
            isChannelActive(curves.green) ||
            isChannelActive(curves.blue)
    }

    fun getChannelPoints(curves: ToneCurvesRecord, channel: ToneCurveChannel): List<CurvePointRecord> {
        return when (channel) {
            ToneCurveChannel.MASTER -> curves.master
            ToneCurveChannel.RED -> curves.red
            ToneCurveChannel.GREEN -> curves.green
            ToneCurveChannel.BLUE -> curves.blue
        }
    }

    fun withChannelPoints(
        curves: ToneCurvesRecord,
        channel: ToneCurveChannel,
        points: List<CurvePointRecord>
    ): ToneCurvesRecord {
        val sorted = points.sortedBy { it.x }
        return when (channel) {
            ToneCurveChannel.MASTER -> curves.copy(master = sorted)
            ToneCurveChannel.RED -> curves.copy(red = sorted)
            ToneCurveChannel.GREEN -> curves.copy(green = sorted)
            ToneCurveChannel.BLUE -> curves.copy(blue = sorted)
        }
    }

    fun packLuts(curves: ToneCurvesRecord): PackedCurveLuts {
        val evaluated = evaluateAllCurvesLut(curves)
        val masterRgba = ByteArray(LUT_SIZE * 4)
        val rgbRgba = ByteArray(LUT_SIZE * 4)

        for (i in 0 until LUT_SIZE) {
            val base = i * 4
            val mVal = toUnormByte(evaluated.master.getOrElse(i) { i / 255.0f })
            masterRgba[base] = mVal
            masterRgba[base + 1] = mVal
            masterRgba[base + 2] = mVal
            masterRgba[base + 3] = 255.toByte()

            rgbRgba[base] = toUnormByte(evaluated.red.getOrElse(i) { i / 255.0f })
            rgbRgba[base + 1] = toUnormByte(evaluated.green.getOrElse(i) { i / 255.0f })
            rgbRgba[base + 2] = toUnormByte(evaluated.blue.getOrElse(i) { i / 255.0f })
            rgbRgba[base + 3] = 255.toByte()
        }

        val hasMaster = isChannelActive(curves.master)
        val hasRgb = isChannelActive(curves.red) ||
            isChannelActive(curves.green) ||
            isChannelActive(curves.blue)

        return PackedCurveLuts(
            masterRgba = masterRgba,
            rgbRgba = rgbRgba,
            hasMasterCurve = hasMaster,
            hasRgbCurves = hasRgb
        )
    }

    fun findClosestPointIndex(
        points: List<CurvePointRecord>,
        normX: Float,
        normY: Float,
        hitRadiusNorm: Float
    ): Int? {
        var bestIdx: Int? = null
        var bestDist = Float.POSITIVE_INFINITY
        for ((idx, pt) in points.withIndex()) {
            val dist = hypot((pt.x - normX).toDouble(), (pt.y - normY).toDouble()).toFloat()
            if (dist < hitRadiusNorm && dist < bestDist) {
                bestDist = dist
                bestIdx = idx
            }
        }
        return bestIdx
    }

    fun addPoint(
        points: List<CurvePointRecord>,
        normX: Float,
        normY: Float
    ): Pair<List<CurvePointRecord>, Int?> {
        if (points.size >= MAX_CURVE_POINTS) {
            return points to null
        }
        val cx = normX.coerceIn(0.0f, 1.0f)
        val cy = normY.coerceIn(0.0f, 1.0f)
        if (points.any { abs(it.x - cx) < MIN_POINT_X_SEPARATION }) {
            return points to null
        }
        val newPt = CurvePointRecord(cx, cy)
        val updated = (points + newPt).sortedBy { it.x }
        val newIndex = updated.indexOfFirst { abs(it.x - cx) < 0.0005f && abs(it.y - cy) < 0.0005f }
            .takeIf { it >= 0 }
        return updated to newIndex
    }

    fun movePoint(
        points: List<CurvePointRecord>,
        index: Int,
        normX: Float,
        normY: Float
    ): List<CurvePointRecord> {
        if (index !in points.indices) return points
        val cy = normY.coerceIn(0.0f, 1.0f)
        val updated = points.toMutableList()
        when (index) {
            0 -> updated[0] = CurvePointRecord(0.0f, cy)
            points.lastIndex -> updated[index] = CurvePointRecord(1.0f, cy)
            else -> {
                val minX = points[index - 1].x + MIN_NEIGHBOR_MARGIN
                val maxX = points[index + 1].x - MIN_NEIGHBOR_MARGIN
                val clampedX = if (minX <= maxX) normX.coerceIn(minX, maxX) else points[index].x
                updated[index] = CurvePointRecord(clampedX, cy)
            }
        }
        return updated
    }

    fun deleteOrResetPoint(points: List<CurvePointRecord>, index: Int): List<CurvePointRecord> {
        if (index !in points.indices || points.size < 2) return points
        val updated = points.toMutableList()
        when (index) {
            0 -> updated[0] = CurvePointRecord(0.0f, 0.0f)
            points.lastIndex -> updated[index] = CurvePointRecord(1.0f, 1.0f)
            else -> updated.removeAt(index)
        }
        return updated
    }

    private fun toUnormByte(value: Float): Byte {
        return (value.coerceIn(0.0f, 1.0f) * 255.0f).roundToInt().coerceIn(0, 255).toByte()
    }
}
