package io.oviyan

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.view.View
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.concurrent.thread

/** The native library on the device, up to the pixels of a view. */
@RunWith(AndroidJUnit4::class)
class NativeTest {
    private val line = byteArrayOf(2, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0)

    private fun lineChart(): Long {
        val chart = Native.create()
        assertEquals(0, Native.setOptions(chart, line))
        assertEquals(0, Native.addSeriesRegular(chart, 0.0, 1.0, floatArrayOf(1f, 3f, 2f, 4f)))
        return chart
    }

    @Test
    fun aChartBuildsADisplayListThePlayerReads() {
        val chart = lineChart()
        assertNull(Native.displayList(chart))
        assertEquals(0, Native.build(chart, 400f, 300f, 1f))
        val list = Native.displayList(chart)
        assertNotNull(list)
        assertTrue(Player().load(list))
        assertEquals(0, Native.destroy(chart))
    }

    @Test
    fun errorsComeBackAsCodes() {
        val chart = lineChart()
        assertNotEquals(0, Native.build(chart, -1f, 300f, 1f))
        assertNotEquals(0, Native.setOptions(chart, byteArrayOf(2, 0, 9)))
        var elsewhere = 0
        thread { elsewhere = Native.destroy(chart) }.join()
        assertNotEquals("another thread cannot destroy it", 0, elsewhere)
        assertEquals(0, Native.destroy(chart))
        assertNotEquals(0, Native.destroy(chart))
        assertNotEquals(0, Native.build(chart, 400f, 300f, 1f))
        assertNull(Native.displayList(chart))
    }

    @Test
    fun aViewDrawsItsChartAndStartsEmptyAfterReset() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val view = OviyanView(InstrumentationRegistry.getInstrumentation().targetContext)
            Native.setOptions(view.chart, line)
            Native.addSeriesRegular(view.chart, 0.0, 1.0, floatArrayOf(1f, 3f, 2f, 4f))
            view.measure(
                View.MeasureSpec.makeMeasureSpec(600, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(400, View.MeasureSpec.EXACTLY),
            )
            view.layout(0, 0, 600, 400)
            fun colours(): Set<Int> {
                val b = Bitmap.createBitmap(600, 400, Bitmap.Config.ARGB_8888)
                view.draw(Canvas(b))
                return (0 until 600).flatMap { x -> (0 until 400).map { y -> b.getPixel(x, y) } }.toSet()
            }
            // the default series colour
            assertTrue(colours().any { Color.blue(it) > Color.red(it) + 40 && Color.alpha(it) == 255 })
            view.reset()
            assertEquals(setOf(0), colours())
        }
    }
}
