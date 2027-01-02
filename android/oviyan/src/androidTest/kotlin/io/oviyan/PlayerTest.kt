package io.oviyan

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.oviyan.DisplayLists.Companion.BLUE
import io.oviyan.DisplayLists.Companion.HALF_RED
import io.oviyan.DisplayLists.Companion.RED
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.nio.ByteBuffer

@RunWith(AndroidJUnit4::class)
class PlayerTest {
    private val player = Player()

    private fun draw(list: ByteBuffer): Bitmap {
        assertTrue("the list loads", player.load(list))
        return paint()
    }

    private fun paint(): Bitmap {
        val bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888)
        player.draw(Canvas(bitmap))
        return bitmap
    }

    private fun Bitmap.empty(x: Int, y: Int) = getPixel(x, y) == 0
    private fun Bitmap.blank() = (0 until width).all { x -> (0 until height).all { y -> empty(x, y) } }

    /** The columns with any ink in them. */
    private fun Bitmap.inked() = (0 until width).filter { x -> (0 until height).any { y -> !empty(x, y) } }

    @Test
    fun aRectangleHasItsColour() {
        val b = draw(DisplayLists().fillRect(10f, 10f, 20f, 20f, RED).build())
        assertEquals(Color.RED, b.getPixel(20, 20))
        assertTrue(b.empty(40, 40))
    }

    @Test
    fun aClipHoldsUntilItsRestore() {
        val b = draw(
            DisplayLists().clip(0f, 0f, 50f, 100f).fillRect(0f, 0f, 100f, 10f, RED).restore()
                .fillRect(0f, 20f, 100f, 10f, BLUE).build(),
        )
        assertEquals(Color.RED, b.getPixel(25, 5))
        assertTrue(b.empty(75, 5))
        assertEquals(Color.BLUE, b.getPixel(75, 25))
    }

    @Test
    fun aRectangleBatchKeepsEachColour() {
        val list = DisplayLists().op(
            12,
            floatArrayOf(0f, 0f, 0f, 10f, 10f, 20f, 0f, 10f, 10f),
            intArrayOf(2, RED.toInt(), BLUE.toInt()),
        )
        val b = draw(list.build())
        assertEquals(Color.RED, b.getPixel(5, 5))
        assertEquals(Color.BLUE, b.getPixel(25, 5))
    }

    @Test
    fun aLineOfNoWidthDrawsNothing() {
        assertTrue(draw(DisplayLists().line(0f, 50f, 100f, 50f, 0f, RED).build()).blank())
        assertEquals(Color.RED, draw(DisplayLists().line(0f, 50f, 100f, 50f, 4f, RED).build()).getPixel(50, 50))
    }

    @Test
    fun aPolylineJoinsItsPoints() {
        val b = draw(DisplayLists().polyline(6f, RED, 10f, 10f, 50f, 90f, 90f, 10f).build())
        assertEquals(Color.RED, b.getPixel(30, 50))
        assertEquals(Color.RED, b.getPixel(70, 50))
        assertEquals(Color.RED, b.getPixel(50, 89))
        assertTrue(b.empty(50, 30))
    }

    @Test
    fun aSeeThroughLineDoesNotDarkenOverItself() {
        val b = draw(DisplayLists().polyline(8f, HALF_RED, 10f, 50f, 90f, 50f, 10f, 50f).build())
        assertEquals(128, Color.alpha(b.getPixel(50, 50)))
    }

    @Test
    fun aPolygonIsFilled() {
        val b = draw(DisplayLists().polygon(BLUE, 10f, 10f, 90f, 10f, 50f, 90f).build())
        assertEquals(Color.BLUE, b.getPixel(50, 30))
        assertTrue(b.empty(15, 80))
    }

    @Test
    fun aRingIsHollowAndASliceStopsAtItsAngle() {
        val full = (2 * Math.PI).toFloat()
        val ring = draw(DisplayLists().arc(50f, 50f, 20f, 40f, 0f, full, RED).build())
        assertTrue(ring.empty(50, 50))
        for ((x, y) in listOf(80 to 50, 20 to 50, 50 to 80, 50 to 20)) assertEquals(Color.RED, ring.getPixel(x, y))
        // from 3 o'clock clockwise to 9 o'clock: the lower half
        val half = draw(DisplayLists().arc(50f, 50f, 0f, 40f, 0f, Math.PI.toFloat(), RED).build())
        assertEquals(Color.RED, half.getPixel(50, 70))
        assertTrue(half.empty(50, 30))
    }

    @Test
    fun textSitsOnTheSideItsAlignmentSays() {
        fun columns(flags: Int) = draw(DisplayLists().text(50f, 50f, 20f, "88", flags).build()).inked()
        assertTrue(columns(0).first() >= 49)
        assertTrue(columns(2).last() <= 51)
        val centred = columns(1)
        assertTrue(centred.first() < 50 && centred.last() > 50)
    }

    @Test
    fun textInAnotherScriptLoads() {
        assertFalse(draw(DisplayLists().text(5f, 50f, 20f, "ஓவியன்", 0).build()).blank())
    }

    @Test
    fun brokenListsAreRefused() {
        val nan = Float.NaN
        val broken = mapOf(
            "nothing" to ByteBuffer.allocateDirect(0),
            "magic" to DisplayLists().build(magic = 1),
            "version" to DisplayLists().build(version = 1),
            "length" to DisplayLists().fillRect(0f, 0f, 1f, 1f, RED).build().limit(48).let { (it as ByteBuffer).slice() },
            "unknown opcode" to DisplayLists().op(99).build(),
            "missing floats" to DisplayLists().op(10, floatArrayOf(1f), intArrayOf(0)).build(),
            "count past the end" to DisplayLists().op(28, floatArrayOf(1f, 1f), intArrayOf(1000, 0)).build(),
            "negative count" to DisplayLists().op(28, floatArrayOf(), intArrayOf(-1, 0)).build(),
            "restore without clip" to DisplayLists().restore().build(),
            "clip left open" to DisplayLists().clip(0f, 0f, 1f, 1f).build(),
            "not a number" to DisplayLists().fillRect(nan, 0f, 1f, 1f, RED).build(),
            "text past the end" to DisplayLists().rawText(0f, 0f, 10f, 0, 9, 0).build(),
            "half a character" to DisplayLists().rawText(0f, 0f, 10f, 0, 1, 0).blob("é".toByteArray()).build(),
            "floats left over" to DisplayLists().op(4 - 1, floatArrayOf(0f, 0f, 1f, 1f, 7f)).restore().build(),
        )
        for ((why, list) in broken) assertFalse(why, player.load(list))
    }

    @Test
    fun aRefusedListLeavesNothingToDraw() {
        draw(DisplayLists().fillRect(0f, 0f, 100f, 100f, RED).build())
        assertFalse(player.load(DisplayLists().op(99).build()))
        assertTrue(paint().blank())
    }
}
