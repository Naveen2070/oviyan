package io.oviyan

import android.content.Context
import android.graphics.Canvas
import android.view.View

/** One chart. Set it up through [chart] with [Native], then call [refresh]. */
class OviyanView(context: Context) : View(context) {
    /** Released when the view leaves the window. */
    var chart = Native.create()
        private set
    val player = Player()

    /** Nanoseconds the last layout and the last recording of the drawing took. */
    var buildNanos = 0L
        private set
    var drawNanos = 0L
        private set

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

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        Native.destroy(chart)
        chart = 0
    }
}
