# Optical development and exact branch reductions

**Mixed candidate.** The distinction between physical and visible pigment is essential. The final part of [`settle`](../../engine/crates/ink-sim/src/water.rs) can keep changing the picture after transport stops.

## Existing recurrence

Let $M=b+c$ be pigment mass after fixation, $z$ developed mass and $\tau=\text{wetting}(0.7+0.6g)$. Dry cells and instant development set $z'=M$. Otherwise the strand path first advances hydration $h'=\min(1,h+15/\tau)$. Write $C(x)=\operatorname{clamp}(x,0,1)$.

$$
F=C((w-0.24)/0.5),\quad O=C((h'-0.31)/0.015),\quad
U=C(1-z/\max(M,10^{-6})).
$$

When $z\ne M$ the nonlinear rate and visible update are

$$
r=0.34(0.15+0.85O)+38.5FU^4O,
\qquad z'=z+(M-z)(1-e^{-15r/\tau}).
$$

The engine already uses `f.slow` for the fully open, zero-film case and for non-strand development.

## Refinements

1. When $O=0$ the film contribution vanishes for finite valid inputs. Precompute the exact reference expression for this rate. Preserve the operation order of the constant term. Count how often the branch occurs before adding storage.
2. If $z=M$, avoid any extra work beyond the existing equality guard. Hydration still advances. If $h=1$ and the increment is nonnegative, test skipping the saturated update.
3. For constant mass and fixed development share $u$, real arithmetic gives $z_m=M-(M-z_0)(1-u)^m$. The fresh fraction in the nonlinear branch depends on $z$ and prevents this simplification in general.

**Test.** Sweep across film limits 0.24 and 0.74 and opening limits 0.31 and 0.325. Include very low mass, paper changes and rewetting. Compare the time of first visible pigment, every changed rectangle, display pixels and final pigment. A hidden hydration discrepancy can change the next stroke.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)
