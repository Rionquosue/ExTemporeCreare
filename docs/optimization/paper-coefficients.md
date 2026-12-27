# Precompute the paper terms

**Exact candidate.** `Water::open` already stores grain, bed, drag, fixation, slow development and optional runs. The remaining opportunity is repeated arithmetic in `Sender::sends` and `settle` in [water.rs](../../engine/crates/ink-sim/src/water.rs).

## Factor the coefficient by lifetime

For direction along axis $a$, let $b_{ia}$ denote the directional bed of the source, $B_j$ the destination storage factor and $D$ diffusion. The reference starts with

$$
P_{ij}=0.09(0.75g_j+0.55)(b_{ia}+b_{ja})\,0.5 B_j D.
$$

When $w_j<0.06$, multiply by

$$
L_j=\min(1,\text{wick}\,[0.015+0.14\operatorname{clamp}(5(g_j-0.57),0,1)]).
$$

Then multiply by the optional destination run factor along the axis. Keep the dynamic cap and pressure head in the transport loop. A reverse transfer has different destination terms.

## Implementation order

1. First try caching the exact prefix $0.09(0.75g_j+0.55)$ and the dry-edge multiplier. Keep the same `f32` evaluation order. The selector $w_j<0.06$ is dynamic.
2. Test caching $sB_i$, the hydration increment $15/\tau_i$ and the fixation exponent coefficient. Do not substitute a rounded reciprocal for division.
3. Try per-direction $P_{ij}$ only if arithmetic remains expensive. Validate both endpoints before reading cross-tile data. Open tiles lazily and avoid creating a neighbour merely to fill a cache.
4. Treat paper and settings as dependencies. A changed wetting, diffusion, fibre or wicking setting must invalidate the corresponding entry. Test clone, undo, reopen and material switches.

## Memory break-even

Four cached floats per cell cost $16N$ bytes, or 1,024 bytes per allocated tile. At full occupancy that is 16 MB for 1,000² pixels, 64 MB for 2,000² and 256 MiB for 4,096². If build cost is $B$, original cost per use $C$ and cached cost $L$, a cache pays for itself only after $n>B/(C-L)$ uses with $C>L$.

Measure creation, steady state, cache misses and peak memory for sparse dabs and broad washes. Reject a cache if it makes first contact slower or drives memory pressure. Compare dry and wet branches just below, at and above 0.06.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)
