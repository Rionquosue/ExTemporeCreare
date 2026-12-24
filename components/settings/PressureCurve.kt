package com.extemporecreare.app.components.settings

/**
 * How the pen's pressure is read, for every tool: a smooth rising curve from no pressure to full
 * pressure through one point ([x]: the pen's pressure, [y]: the pressure the tools get), each
 * within [LOW]–[HIGH]. With the point on the diagonal the pressure is passed on as the pen gives it.
 */
data class PressureCurve(val x: Float = 0.5f, val y: Float = 0.5f) {

    /** The pressure the tools get for the pen's [pressure] (0..1): a monotone cubic through the three points. */
    fun apply(pressure: Float): Float {
        val p = pressure.coerceIn(0f, 1f)
        val first = p <= x
        // The slopes of the two stretches, and the curve's slope at each point.
        val d0 = y / x
        val d1 = (1 - y) / (1 - x)
        val middle = 3f / ((2 - x) / d0 + (1 + x) / d1)
        val start = if (first) end(x, 1 - x, d0, d1) else middle
        val stop = if (first) middle else end(1 - x, x, d1, d0)
        val width = if (first) x else 1 - x
        val from = if (first) 0f else y
        val to = if (first) y else 1f
        val t = (if (first) p else p - x) / width
        val t2 = t * t
        val t3 = t2 * t
        val out = (2 * t3 - 3 * t2 + 1) * from + (t3 - 2 * t2 + t) * width * start + (3 * t2 - 2 * t3) * to + (t3 - t2) * width * stop
        return out.coerceIn(0f, 1f)
    }

    /** The slope at an end: of the stretch of width [near] and slope [slope] beside one of width [far] and slope [other], kept rising. */
    private fun end(near: Float, far: Float, slope: Float, other: Float): Float =
        (((2 * near + far) * slope - near * other) / (near + far)).coerceIn(0f, 3 * slope)

    companion object {
        /** The furthest the point goes towards the edges. */
        const val LOW = 0.1f
        const val HIGH = 0.9f

        /** The curve through ([x], [y]), kept in range. */
        fun through(x: Float, y: Float) = PressureCurve(x.coerceIn(LOW, HIGH), y.coerceIn(LOW, HIGH))

        /** Ready-made curves: full strokes from a light hand, the pen as it is, and a heavier hand needed. */
        val SOFT = PressureCurve(0.35f, 0.65f)
        val EVEN = PressureCurve()
        val FIRM = PressureCurve(0.65f, 0.35f)
    }
}

// GLOSSARY
// - PressureCurve(x, y): the pen's pressure curve through one point. apply(pressure): the pressure the tools get.
// - end(near, far, slope, other): the curve's slope at an end.
// - LOW, HIGH: the point's range, 0.1–0.9. through(x, y): a curve in range. SOFT, EVEN, FIRM: ready-made curves.
