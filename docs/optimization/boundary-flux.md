# Compute a directed tile-boundary transfer once

**Exact candidate with a synchronization cost.** In [`Job::run`](../../engine/crates/ink-sim/src/water.rs) a sender computes an outgoing edge transfer. The neighbouring job can independently reconstruct that same directed transfer from the old rim. This avoids a barrier at the expense of repeated computation.

## Work bound

A dense square tile of side $b$ attempts $4b^2$ outgoing directions and has $4b$ edge directions. The upper count of extra edge evaluations relative to primary attempts is $1/b$. For $b=8$ there are 256 primary and up to 32 repeated calls. Eliminating those calls saves at most $32/288\approx11.1\%$ of this dense example's call count. This is neither a time estimate nor a bound for sparse tiles.

For each directed face, compute the [transfer](transport-model.md) $T_{ij}$ once. Its contribution is

$$
\Delta U_i=-T_{ij},\qquad \Delta U_j=+T_{ij}.
$$

The opposite direction $T_{ji}$ is independent. Do not combine them into a net flux before accumulation.

## Algorithm

1. Freeze the old state and construct a read-only lookup for occupied neighbours.
2. Compute only outgoing boundary transfers into uniquely owned buffers. Keep a presence bit for each transfer plus the sender order. Four floats per transfer cost up to 512 bytes per tile before metadata.
3. Synchronize. Compute internal transfers normally. Use the boundary buffer both for donor subtraction and recipient gathering. Preserve direction, sender order, new-cell ordering and `owed` semantics.
4. Reuse the buffers. Avoid materializing the full interior outflow grid for every tile simultaneously.

The candidate wins when $n_e C_{\rm repeat}>C_{\rm barrier}+C_{\rm store}+C_{\rm read}$. Measure all terms under one and multiple worker threads. A cheaper alternative is to reuse the existing rim representation and cache only its invariant sender fields.

**Tests.** Cross every seam and corner with a narrow diagonal stroke, opposing flows, stationary neighbours, partial tiles and large nearly empty sheets. Assert identical sender order, evaporated totals, changed rectangles and per-tick output.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

## Engine results

The implementation stores each directed transfer once in the tick workspace. At 8 × 8 cells this costs 32 optional four-float vectors per tile (640 bytes on the test host). Capacity persists after the peak. The gather loop reuses its four-entry buffer, counts earlier senders during insertion and subtracts the zero-filled outgoing lanes in direction order.

In one alternating pass of 15 release replays with three workers against 5de85be, all 3,470 sampled records matched. Summed sheet tick time fell from 54.362 to 50.219 seconds and whole replay time from 113.75 to 109.70 seconds. In a separate three-round comparison, paired median tick savings were 11.6% for mixed, 7.6% for std40 and 7.1% for wet40. Quick40 fluctuated between a small gain and a small regression across runs. These measure host CPU work on fixed workloads. Tablet performance remains unmeasured.

The transport translation test compares live and final pixel values across tile seams. Two reference tests still fail on both builds, moving_lift_leaves_multiple_ink_tracks and pressure_primes_the_visible_front.
