package io.oviyan

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Builds display lists by hand (docs/display-list-format.md), good and broken ones. */
class DisplayLists {
    private val ops = ByteArrayOutputStream()
    private val floats = ArrayList<Float>()
    private val ints = ArrayList<Int>()
    private val text = ByteArrayOutputStream()

    fun op(code: Int, f: FloatArray = floatArrayOf(), i: IntArray = intArrayOf()) = apply {
        ops.write(code)
        f.forEach { floats.add(it) }
        i.forEach { ints.add(it) }
    }

    fun clip(x: Float, y: Float, w: Float, h: Float) = op(3, floatArrayOf(x, y, w, h))
    fun restore() = op(4)
    fun fillRect(x: Float, y: Float, w: Float, h: Float, rgba: Long) =
        op(10, floatArrayOf(x, y, w, h, 0f), intArrayOf(rgba.toInt()))
    fun line(x0: Float, y0: Float, x1: Float, y1: Float, width: Float, rgba: Long) =
        op(20, floatArrayOf(x0, y0, x1, y1, width), intArrayOf(rgba.toInt(), 0))
    fun polyline(width: Float, rgba: Long, vararg xy: Float) =
        op(27, floatArrayOf(width) + xy, intArrayOf(xy.size / 2, rgba.toInt(), 0, 0))
    fun polygon(rgba: Long, vararg xy: Float) = op(28, xy, intArrayOf(xy.size / 2, rgba.toInt()))
    fun arc(cx: Float, cy: Float, inner: Float, outer: Float, start: Float, end: Float, rgba: Long) =
        op(31, floatArrayOf(cx, cy, inner, outer, start, end), intArrayOf(rgba.toInt()))

    fun text(x: Float, y: Float, size: Float, string: String, flags: Int) = apply {
        val bytes = string.toByteArray()
        rawText(x, y, size, text.size(), bytes.size, flags)
        text.write(bytes)
    }

    fun rawText(x: Float, y: Float, size: Float, from: Int, length: Int, flags: Int) =
        op(30, floatArrayOf(x, y, size), intArrayOf(BLACK.toInt(), 0, from, length, flags))

    fun blob(bytes: ByteArray) = apply { text.write(bytes) }

    fun build(magic: Int = 0x5949564F, version: Int = 0): ByteBuffer {
        fun pad(n: Int) = (n + 3) / 4 * 4
        val size = 48 + pad(ops.size()) + 4 * floats.size + 4 * ints.size + pad(text.size())
        val b = ByteBuffer.allocateDirect(size).order(ByteOrder.LITTLE_ENDIAN)
        listOf(magic, version, ops.size(), floats.size, ints.size, text.size(), 0, 0).forEach { b.putInt(it) }
        listOf(100f, 100f, 1f).forEach { b.putFloat(it) }
        b.putInt(0)
        b.put(ops.toByteArray())
        b.position(48 + pad(ops.size()))
        floats.forEach { b.putFloat(it) }
        ints.forEach { b.putInt(it) }
        b.put(text.toByteArray())
        b.position(0)
        return b
    }

    companion object {
        const val RED = 0xFF0000FFL
        const val BLUE = 0x0000FFFFL
        const val BLACK = 0x000000FFL
        const val HALF_RED = 0xFF000080L
    }
}
