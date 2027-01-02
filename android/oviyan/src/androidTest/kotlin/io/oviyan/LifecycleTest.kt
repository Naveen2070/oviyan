package io.oviyan

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.widget.FrameLayout
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

class HostActivity : Activity()

/** What happens to a chart when its view leaves the window, as rows of a scrolling list do. */
@RunWith(AndroidJUnit4::class)
class LifecycleTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    /** A drawn line chart inside a window, then `test` on the main thread. */
    private fun attached(test: (FrameLayout, OviyanView) -> Unit) {
        val intent = Intent(instrumentation.context, HostActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val activity = instrumentation.startActivitySync(intent)
        instrumentation.runOnMainSync {
            val parent = FrameLayout(activity)
            activity.setContentView(parent)
            val view = OviyanView(activity)
            Native.setOptions(view.chart, byteArrayOf(2, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0))
            Native.addSeriesRegular(view.chart, 0.0, 1.0, floatArrayOf(1f, 3f, 2f, 4f))
            parent.addView(view, 600, 400)
        }
        instrumentation.waitForIdleSync()
        instrumentation.runOnMainSync {
            val parent = activity.findViewById<FrameLayout>(android.R.id.content).getChildAt(0) as FrameLayout
            test(parent, parent.getChildAt(0) as OviyanView)
        }
        activity.finish()
    }

    /** Whether the default series colour is anywhere in the view. */
    private fun OviyanView.drawsTheLine(): Boolean {
        val b = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        draw(Canvas(b))
        return (0 until width).any { x ->
            (0 until height).any { y ->
                val p = b.getPixel(x, y)
                Color.alpha(p) == 255 && Color.blue(p) > Color.red(p) + 40
            }
        }
    }

    @Test
    fun aViewThatComesBackStillHasItsChart() = attached { parent, view ->
        assertTrue(view.drawsTheLine())
        parent.removeView(view)
        parent.addView(view)
        view.refresh()
        assertTrue(view.drawsTheLine())
    }

    @Test
    fun aClosedViewDrawsNothingAndDoesNotFail() = attached { _, view ->
        view.close()
        view.close()
        view.refresh()
        assertFalse(view.drawsTheLine())
    }
}
