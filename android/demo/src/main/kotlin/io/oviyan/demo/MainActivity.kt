package io.oviyan.demo

import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.Choreographer
import android.view.FrameMetrics
import android.view.WindowManager
import io.oviyan.Native
import io.oviyan.OviyanView
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/** One line chart. With `--ez bench true` it zooms and pans by itself and logs the frame times. */
class MainActivity : Activity() {
    private lateinit var view: OviyanView
    private val runs = ArrayDeque<Pair<Int, Boolean>>()
    private var points = 0
    private var frame = 0
    private val build = ArrayList<Long>()
    private val record = ArrayList<Long>()
    private val total = ArrayList<Long>()
    private val gpu = ArrayList<Long>()
    // where a frame's time goes, as Android reports it
    private val stages = linkedMapOf(
        "wait" to FrameMetrics.UNKNOWN_DELAY_DURATION,
        "app" to FrameMetrics.ANIMATION_DURATION,
        "draw" to FrameMetrics.DRAW_DURATION,
        "sync" to FrameMetrics.SYNC_DURATION,
        "issue" to FrameMetrics.COMMAND_ISSUE_DURATION,
        "swap" to FrameMetrics.SWAP_BUFFERS_DURATION,
    )
    private val spent = stages.keys.associateWith { ArrayList<Long>() }
    private val gaps = ArrayList<Long>()
    private var last = 0L

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        // ask for 120 Hz, so a fast frame is not held to 60
        window.attributes = window.attributes.apply { preferredRefreshRate = 120f }
        view = OviyanView(this)
        view.setBackgroundColor(-1)
        setContentView(view)
        // one line series with the default colour and no name
        check(Native.setOptions(view.chart, byteArrayOf(2, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0)) == 0)

        if (!intent.getBooleanExtra("bench", false)) {
            load(100_000)
            view.post { view.refresh() }
            return
        }
        for (n in intArrayOf(10_000, 100_000, 1_000_000)) for (segments in booleanArrayOf(false, true)) runs.add(n to segments)
        val metrics = HandlerThread("metrics").apply { start() }
        window.addOnFrameMetricsAvailableListener({ _, m, _ ->
            synchronized(total) {
                total.add(m.getMetric(FrameMetrics.TOTAL_DURATION))
                gpu.add(m.getMetric(FrameMetrics.GPU_DURATION))
                for ((name, id) in stages) spent.getValue(name).add(m.getMetric(id))
            }
        }, Handler(metrics.looper))
        view.postDelayed({ next() }, 1000)
    }

    /** A noisy wave: every pixel column spans many values, the most there is to draw. */
    private fun load(n: Int) {
        points = n
        val random = Random(7)
        val y = FloatArray(n) { (100 * sin(it * 12 * PI / n) + 40 * random.nextDouble()).toFloat() }
        check(Native.addSeriesRegular(view.chart, 0.0, 1.0, y) == 0)
    }

    private fun next() {
        val run = runs.removeFirstOrNull()
        if (run == null) {
            Log.i(TAG, "done")
            return
        }
        val (n, segments) = run
        if (n != points) {
            // a new chart for each size
            view.reset()
            check(Native.setOptions(view.chart, byteArrayOf(2, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0)) == 0)
            load(n)
            view.refresh()
            Log.i(TAG, "n=$n first build ${view.buildNanos / 1_000_000.0} ms")
        }
        view.player.segments = segments
        frame = 0
        Choreographer.getInstance().postFrameCallback(::step)
    }

    private fun step(time: Long) {
        // the first 30 frames warm up
        if (frame == 30) {
            build.clear()
            record.clear()
            gaps.clear()
            synchronized(total) {
                total.clear()
                gpu.clear()
                spent.values.forEach { it.clear() }
            }
        }
        if (frame > 30) {
            build.add(view.buildNanos)
            record.add(view.drawNanos)
            gaps.add(time - last)
        }
        last = time
        if (frame == FRAMES) {
            report()
            next()
            return
        }
        // zoom between the whole series and a tenth of it while panning across
        val t = frame / FRAMES.toDouble()
        val span = points * (0.55 + 0.45 * cos(t * 6 * PI))
        val from = (points - span) * t
        Native.setViewport(view.chart, from, from + span)
        view.refresh()
        frame++
        Choreographer.getInstance().postFrameCallback(::step)
    }

    private fun report() {
        val way = if (view.player.segments) "lines" else "path"
        val hz = display.refreshRate
        synchronized(total) {
            Log.i(TAG, "n=$points $way ${view.width}x${view.height} ${hz}Hz frames=${total.size} build ${stats(build)} record ${stats(record)} total ${stats(total)} gpu ${stats(gpu)}")
            Log.i(TAG, "  between frames ${stats(gaps)} fps=${"%.1f".format(gaps.size * 1e9 / gaps.sum())} | p50 " +
                spent.entries.joinToString(" ") { (name, v) -> "$name=${"%.2f".format(v.sorted()[v.size / 2] / 1e6)}" })
        }
    }

    private fun stats(values: List<Long>): String {
        val v = values.sorted()
        if (v.isEmpty()) return "-"
        fun at(q: Double) = "%.2f".format(v[((v.size - 1) * q).toInt()] / 1e6)
        return "p50=${at(0.5)} p95=${at(0.95)} max=${at(1.0)}"
    }

    private companion object {
        const val TAG = "oviyanbench"
        const val FRAMES = 390
    }
}
