package io.oviyan

import java.nio.ByteBuffer

/** The C ABI, one function each. A chart belongs to the thread that created it. */
object Native {
    init {
        System.loadLibrary("oviyan_ffi")
    }

    external fun create(): Long
    external fun destroy(chart: Long): Int
    external fun setOptions(chart: Long, blob: ByteArray): Int
    external fun addSeriesRegular(chart: Long, x0: Double, dx: Double, y: FloatArray): Int
    external fun setViewport(chart: Long, min: Double, max: Double): Int
    external fun build(chart: Long, width: Float, height: Float, dpr: Float): Int

    /** The engine's own memory: read it before the next call on the chart. */
    external fun displayList(chart: Long): ByteBuffer?
}
