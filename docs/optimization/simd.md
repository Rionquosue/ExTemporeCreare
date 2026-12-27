# SIMD over independent cells

**Exact candidate.** The [tile arrays](../../engine/crates/ink-sim/src/water.rs) give contiguous runs of water, suspended pigment and flow. Use independent cells as lanes. Four 32-bit floats fit a 128-bit ARM NEON register.

## Candidate operations

For lanes $i$ through $i+3$, with provisional water vector $\mathbf w$ and drying multiplier $d$,

$$
\boldsymbol\ell=\min(\mathbf w,15(0.000033+0.00025\mathbf w)d),\quad
\mathbf w'=\mathbf w-\boldsymbol\ell.
$$

Each minimum is lane-wise. The drag factor uses the original provisional water,

$$
\mathbf q=\mathbf q_0\left(1-\frac{\boldsymbol\ell}{\max(\mathbf w,10^{-9})}\right).
$$

Apply drag to both momentum components. Retain the scalar per-cell sequence when adding losses to the double-precision evaporation total. Parallelizing a reduction can change its low bits.

## Implementation

1. Inspect optimized ARM64 assembly for existing vectorization before writing intrinsics. Time a scalar reference and compiler-vectorized dense loop.
2. First vectorize capacity comparisons and dry-edge predicates. Generate a lane mask for eligible cells. Invalid lanes must never read outside a partial tile or divide by zero.
3. Try dense settlement only when enough consecutive lanes are active. Keep sparse bit iteration for isolated pixels. Use a scalar path for exponentials until target-specific equality is demonstrated.
4. Preserve rounding, subnormal handling and multiplication order. Do not silently enable fused multiply-add, approximate reciprocals, fast math or unordered accumulation.

If a vector group costs $c_v$ and a scalar cell costs $c_s$, vector processing is worthwhile when the number $k$ of useful lanes satisfies $kc_s>c_v+c_{\rm mask}$. Measure that crossover on the actual processor.

**Acceptance.** Check every four-lane occupancy pattern, non-multiple widths, threshold neighbours, one versus multiple workers and interrupted strokes. An x86 emulator can check one implementation. Only ARM64 measurements establish NEON cost and precision on the tablet.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)
