package io.oviyan

import android.content.Context
import android.graphics.Canvas
import android.os.Handler
import android.os.Looper
import android.view.View

/**
 * One chart. Set it up through [chart] with [Native], then call [refresh]. Create the view on the
 * main thread: the chart belongs to the thread that made it.
 *
 * The chart lives as long as the view, on screen or not. Call [close] to free it at once;
 * otherwise it is freed some time after the view is garbage.
 */
class OviyanView(context: Context) : View(context) {
    /** 0 after [close]. */
    var chart = Native.create()
        private set
    val player = Player()

    /** Nanoseconds the last layout and the last recording of the drawing took. */
    var buildNanos = 0L
        private set
    var drawNanos = 0L
        private set

    /** Frees the chart; the view then draws nothing until [reset]. Safe to call twice. */
    fun close() {
        if (chart == 0L) return
        Native.destroy(chart)
        chart = 0
        player.load(null)
        invalidate()
    }

    /** Drops the chart and starts an empty one. */
    fun reset() {
        Native.destroy(chart)
        chart = Native.create()
        player.load(null)
    }

    fun refresh() {
        val density = resources.displayMetrics.density
        if (width == 0 || height == 0) return
        val start = System.nanoTime()
        val code = Native.build(chart, width / density, height / density, density)
        player.load(if (code == 0) Native.displayList(chart) else null)
        buildNanos = System.nanoTime() - start
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = refresh()

    override fun onDraw(canvas: Canvas) {
        val start = System.nanoTime()
        val density = resources.displayMetrics.density
        canvas.scale(density, density)
        player.draw(canvas)
        drawNanos = System.nanoTime() - start
    }

    // A view that leaves the window may come back, so detaching frees nothing. This is the net
    // for a view that was never closed: the finalizer's thread cannot destroy the chart, so it
    // asks the main thread to.
    protected fun finalize() {
        val left = chart
        if (left != 0L) Handler(Looper.getMainLooper()).post { Native.destroy(left) }
    }
}
