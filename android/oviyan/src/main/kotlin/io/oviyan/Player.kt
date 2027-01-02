package io.oviyan

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException

/**
 * Replays a display list (docs/display-list-format.md) in logical pixels, as the web player does.
 * The arrays and paints are kept, so drawing allocates nothing.
 */
class Player {
    /**
     * A polyline is drawn as separate segments, which the GPU does itself: one path is rasterised
     * on the CPU and drops frames (vivo I2221, 1M points: 90 against 120 frames a second). A
     * see-through colour is always a path, as its segments would darken where they overlap.
     */
    var segments = true

    private var bytes = ByteArray(0)
    private var floats = FloatArray(0)
    private var ints = IntArray(0)
    private var quads = FloatArray(0)
    private var ops = 0
    // decoded once by load, in the order of the Text ops
    private val strings = ArrayList<String>()
    private val utf8 = Charsets.UTF_8.newDecoder()

    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
    }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG)
    private val metrics = Paint.FontMetrics()
    private val path = Path()
    private val oval = RectF()

    /**
     * Takes a copy of `list`; false, and nothing to draw, for one this player does not read: the
     * reading rules of the format are all checked here, so `draw` trusts what it has.
     */
    fun load(list: ByteBuffer?): Boolean {
        ops = 0
        if (list == null || list.capacity() < HEADER) return false
        val b = list.order(ByteOrder.LITTLE_ENDIAN)
        val words = IntArray(6) { b.getInt(4 * it) }
        val (magic, version, nOps, nFloats, nInts) = words
        val nText = words[5]
        if (magic != MAGIC || version != 0) return false
        if (nOps < 0 || nFloats < 0 || nInts < 0 || nText < 0) return false
        val floatsAt = HEADER + pad(nOps)
        val intsAt = floatsAt + 4L * nFloats
        val textStart = intsAt + 4L * nInts
        if (textStart + pad(nText) != b.capacity().toLong()) return false

        if (bytes.size < b.capacity()) bytes = ByteArray(b.capacity() * 2)
        if (floats.size < nFloats) floats = FloatArray(nFloats * 2)
        if (ints.size < nInts) ints = IntArray(nInts * 2)
        b.position(0)
        b.get(bytes, 0, b.capacity())
        b.position(floatsAt.toInt())
        b.slice().order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(floats, 0, nFloats)
        b.position(intsAt.toInt())
        b.slice().order(ByteOrder.LITTLE_ENDIAN).asIntBuffer().get(ints, 0, nInts)
        if (!check(nOps, nFloats, nInts, textStart.toInt(), nText)) return false
        if (!(28..36 step 4).all { b.getFloat(it).isFinite() }) return false
        ops = nOps
        return true
    }

    /** Walks the ops as `draw` does: known codes, operands in range, balanced clips, good text. */
    private fun check(nOps: Int, nFloats: Int, nInts: Int, textStart: Int, nText: Int): Boolean {
        strings.clear()
        var f = 0L
        var i = 0L
        var open = 0
        var textUsed = 0L
        for (op in 0 until nOps) {
            val code = bytes[HEADER + op].toInt()
            var floatsHere: Long
            var intsHere: Long
            // a variable op starts with a count, which has to be readable before its size is known
            var count = 0L
            if (code == 12 || code == 27 || code == 28) {
                if (i >= nInts) return false
                count = ints[i.toInt()].toLong()
                if (count < 0) return false
            }
            when (code) {
                3 -> { floatsHere = 4; intsHere = 0; open++ }
                4 -> { floatsHere = 0; intsHere = 0; if (--open < 0) return false }
                10 -> { floatsHere = 5; intsHere = 1 }
                12 -> { floatsHere = 1 + 4 * count; intsHere = 1 + count }
                20 -> { floatsHere = 5; intsHere = 2 }
                27 -> { floatsHere = 1 + 2 * count; intsHere = 4 }
                28 -> { floatsHere = 2 * count; intsHere = 2 }
                30 -> { floatsHere = 3; intsHere = 5 }
                31 -> { floatsHere = 6; intsHere = 1 }
                else -> return false
            }
            if (f + floatsHere > nFloats || i + intsHere > nInts) return false
            for (at in f until f + floatsHere) if (!floats[at.toInt()].isFinite()) return false
            if (code == 30) {
                val from = ints[i.toInt() + 2]
                val length = ints[i.toInt() + 3]
                if (from < 0 || length < 0 || from.toLong() + length > nText) return false
                textUsed += length
                if (textUsed > nText) return false
                try {
                    // refuses bad UTF-8, and a range that starts or ends inside a character
                    strings.add(utf8.decode(ByteBuffer.wrap(bytes, textStart + from, length)).toString())
                } catch (_: CharacterCodingException) {
                    return false
                }
            }
            f += floatsHere
            i += intsHere
        }
        return open == 0 && f == nFloats.toLong() && i == nInts.toLong()
    }

    fun draw(canvas: Canvas) {
        var f = 0
        var i = 0
        var open = 0
        var texts = 0
        for (op in 0 until ops) {
            when (bytes[HEADER + op].toInt()) {
                3 -> {
                    canvas.save()
                    canvas.clipRect(floats[f], floats[f + 1], floats[f] + floats[f + 2], floats[f + 1] + floats[f + 3])
                    open++
                    f += 4
                }
                4 -> {
                    canvas.restore()
                    open--
                }
                10 -> {
                    rect(canvas, f, floats[f + 4], ints[i++])
                    f += 5
                }
                12 -> {
                    val n = ints[i++]
                    val radius = floats[f++]
                    repeat(n) {
                        rect(canvas, f, radius, ints[i++])
                        f += 4
                    }
                }
                20 -> {
                    val width = floats[f + 4]
                    // a zero width is a hairline here, and nothing on the web
                    if (width > 0) {
                        stroke(ints[i], width, Paint.Cap.BUTT)
                        canvas.drawLine(floats[f], floats[f + 1], floats[f + 2], floats[f + 3], stroke)
                    }
                    f += 5
                    i += 2
                }
                27 -> {
                    val width = floats[f++]
                    val n = ints[i]
                    val round = ints[i + 3] and 1 != 0
                    stroke(ints[i + 1], width, if (round) Paint.Cap.ROUND else Paint.Cap.BUTT)
                    if (n >= 2 && width > 0) polyline(canvas, f, n)
                    f += 2 * n
                    i += 4
                }
                28 -> {
                    val n = ints[i++]
                    fill.color = argb(ints[i++])
                    if (n >= 3) {
                        trace(f, n)
                        path.close()
                        canvas.drawPath(path, fill)
                    }
                    f += 2 * n
                }
                30 -> {
                    label(canvas, f, i, strings[texts++])
                    f += 3
                    i += 5
                }
                31 -> {
                    arc(canvas, f, ints[i++])
                    f += 6
                }
                else -> break
            }
        }
        repeat(open) { canvas.restore() }
    }

    private fun rect(canvas: Canvas, f: Int, radius: Float, rgba: Int) {
        fill.color = argb(rgba)
        val x = floats[f]
        val y = floats[f + 1]
        val right = x + floats[f + 2]
        val bottom = y + floats[f + 3]
        if (radius > 0) canvas.drawRoundRect(x, y, right, bottom, radius, radius, fill)
        else canvas.drawRect(x, y, right, bottom, fill)
    }

    private fun stroke(rgba: Int, width: Float, cap: Paint.Cap) {
        stroke.color = argb(rgba)
        stroke.strokeWidth = width
        stroke.strokeCap = cap
    }

    private fun trace(f: Int, n: Int) {
        path.rewind()
        path.moveTo(floats[f], floats[f + 1])
        for (p in 1 until n) path.lineTo(floats[f + 2 * p], floats[f + 2 * p + 1])
    }

    private fun polyline(canvas: Canvas, f: Int, n: Int) {
        if (!segments || stroke.alpha < 255) {
            trace(f, n)
            canvas.drawPath(path, stroke)
            return
        }
        // segments have no joins; round caps close the gaps at the corners
        stroke.strokeCap = Paint.Cap.ROUND
        val values = 4 * (n - 1)
        if (quads.size < values) quads = FloatArray(values * 2)
        for (p in 0 until n - 1) System.arraycopy(floats, f + 2 * p, quads, 4 * p, 4)
        canvas.drawLines(quads, 0, values, stroke)
    }

    private fun label(canvas: Canvas, f: Int, i: Int, string: String) {
        val flags = ints[i + 4]
        text.color = argb(ints[i])
        text.textSize = floats[f + 2]
        text.textAlign = when (flags and 3) {
            1 -> Paint.Align.CENTER
            2 -> Paint.Align.RIGHT
            else -> Paint.Align.LEFT
        }
        text.getFontMetrics(metrics)
        val baseline = floats[f + 1] + when ((flags shr 2) and 3) {
            0 -> -metrics.ascent
            1 -> -(metrics.ascent + metrics.descent) / 2
            3 -> -metrics.descent
            else -> 0f
        }
        canvas.drawText(string, floats[f], baseline, text)
    }

    private fun arc(canvas: Canvas, f: Int, rgba: Int) {
        val (cx, cy) = floats[f] to floats[f + 1]
        val inner = floats[f + 2]
        val outer = floats[f + 3]
        val start = Math.toDegrees(floats[f + 4].toDouble()).toFloat()
        val sweep = Math.toDegrees(floats[f + 5].toDouble()).toFloat() - start
        if (outer <= 0 || sweep <= 0) return
        fill.color = argb(rgba)
        path.rewind()
        // a full turn is two halves: one arc of 360 degrees closes on itself
        val half = sweep / 2
        oval.set(cx - outer, cy - outer, cx + outer, cy + outer)
        path.arcTo(oval, start, half, true)
        path.arcTo(oval, start + half, half, false)
        if (inner > 0) {
            oval.set(cx - inner, cy - inner, cx + inner, cy + inner)
            path.arcTo(oval, start + sweep, -half, false)
            path.arcTo(oval, start + half, -half, false)
        } else if (sweep < 359.9f) {
            path.lineTo(cx, cy)
        }
        path.close()
        canvas.drawPath(path, fill)
    }

    private companion object {
        const val HEADER = 48
        const val MAGIC = 0x5949564F // "OVIY"

        fun pad(n: Int) = (n.toLong() + 3) / 4 * 4
        fun argb(rgba: Int) = (rgba ushr 8) or (rgba shl 24)
    }
}
