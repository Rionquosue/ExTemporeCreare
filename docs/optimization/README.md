# Wet ink optimization

This is a research plan for `inkflow` at [5de85be](https://github.com/Rionquosue/ExTemporeCreare/commit/5de85be). The equations describe the existing implementation or a proposed experiment as labelled. The [boundary transfer experiment](boundary-flux.md#engine-results) now includes measured results. Start with the [transport model](transport-model.md) and the [measurement protocol](profiling-and-validation.md). See also the [paper model](../inkmodel.md).

## Where to start

For two-second Wet strokes at 202.2 px on the API 35 emulator, the median cumulative `sheet.tick` time was 28.85 s. Tracing bristles took 5.91 s and fetching pixels took 1.41 s. Timings span work after pen-up. They cannot be added to infer latency. The simulator already uses sparse 8 × 8 tiles, parallel jobs, cached material data and changed regions.

A useful upper bound comes from measuring the fraction $p$ of the critical path affected by a change. If that part becomes $s$ times faster, the ideal overall speedup is

$$
S=\frac{1}{(1-p)+p/s}.
$$

For example, doubling the speed of a stage occupying 60% of a serial path yields only $1/0.7\approx1.43$ times overall. This example is hypothetical. Measure the path to visible ink separately from the path to a fully quiet process.

## Order of experiments

Each link describes a separate experiment. Change one variable at a time. Keep the reference implementation available throughout.

1. **Measure and remove unnecessary work.** [Zero-transfer proofs](zero-transfer.md), [cell classification](cell-classification.md), [paper coefficient caching](paper-coefficients.md) and [tile boundary reuse](boundary-flux.md). Start with the cheapest test that rejects the most work per nanosecond.
2. **Accelerate independent work.** [SIMD](simd.md) on dense tiles. Keep the sparse scalar path and the original accumulation order.
3. **Study long pauses.** [Evaporation](analytical-evaporation.md), [pigment fixation](analytical-fixation.md), [optical development](optical-development.md) and [event scheduling](event-scheduling.md). A closed form for a single quantity does not justify jumping the entire coupled state.
4. **Explore alternative solvers separately.** [FFT diffusion](fourier-diffusion.md), [implicit integration](implicit-integration.md), [multigrid](multigrid.md) and [adaptive timesteps](adaptive-timesteps.md). These change the numerical model unless equivalence is proved.
5. **Evaluate hardware offload.** [GPU and hybrid execution](gpu-compute.md). Include synchronization, transfers, battery use and thermal throttling in the decision.

## Acceptance rule

Keep paper resolution, bristle count, physical parameters, output sharpness and input samples fixed. For production, require identical reference states and images on each target, including pauses, interrupted strokes and undo. Reject a faster variant if it harms responsiveness or exceeds the memory budget. Treat any visually close but numerically different solution as experimental until explicitly accepted.

## Coverage of the remaining experiments

The 17 files comprise an index, transport model, validation protocol and 14 optimization topics. These experiments screen numerical changes against the CPU implementation. A failed equivalence check excludes that shortcut from production. Hardware and end-to-end backend validation remain partial.

| Area | Evidence and decision |
|---|---|
| Boundary flux | Shipped with gather changes after the 15-replay check. |
| Paper coefficients | Extra cached factors gave no consistent replay gain. Combining cached permeability with vector reuse gave the same rounded 5.0% synthetic saving as the pushed build against the old baseline in 11 rounds. |
| Zero transfer, cell classification and SIMD | Compared scalar rejection, four-lane x86 masks, safe four- and eight-cell loops, local-only settlement and combinations. All 16 occupancy patterns × three capacity values × 20 steps matched with one and three workers on a 17 × 13 sheet with pause, resume and rewetting. The explicit vector masks were experimental. No ARM NEON timing. |
| Evaporation, fixation, optical development and adaptive timesteps | The settlement tests above reject jumping by closed forms or scaled evaporation. Even a threshold predictor was off by at least one tick for 1,065 of 2,400 inputs selected near crossing boundaries. This is a stress test, not an estimate of typical frequency. |
| Event scheduling | Compared 40 combinations of eight pause durations and five interruption budgets, including immediately around 15 and 30 ms. After resuming and depositing again, state fingerprints and 71,350 observation records matched with exact tick replay. All 28 cases that allowed speculative ticks changed state. No evidence to skip those updates. The existing dry-sheet shortcut remains. |
| Fourier diffusion | Applied an 8 × 8 periodic FFT diffusion step calibrated to the first impulse. Peak water errors were 0.00597 and 0.01326 for adjacent impulses on heterogeneous engine paper. |
| Implicit integration and multigrid | Solved an isolated heterogeneous backward-Euler diffusion problem by a Galerkin V-cycle. Residual norms below 8 × 10⁻¹⁵ still gave peak differences of 0.00046 and 0.00053 versus explicit steps of that same operator. Peak differences versus the two engine impulses were 0.00685 and 0.01419. Solver convergence does not recover the original physical model. |
| GPU compute | Android emulator, SwiftShader through ANGLE, OpenGL ES 3.1. Eight batches of 16,384 captured directed transfer inputs matched all four output components and transfer presence at group widths 16, 32, 64 and 128. A separate Android C versus shader test matched all 4,096 evaporation cases but differed on 2,311 pooled fixation cases at each width. Supplying CPU exponential results restored exact agreement in that probe. |

The GPU tests cover isolated arithmetic. Full GPU state management, gather order across ticks, presentation, recovery, backend switching, thermal cost and real-device performance remain unverified. Do not infer acceleration from software rendering.

Four alternating rounds across mixed, quick40, std40 and wet40 produced 48 replays and 9,540 matching comparisons. Relative to 83cb332, the scalar storage guard increased median summed tick time by 1.00% and cut whole time by 0.02%. The grouped mask cut tick time by 0.07% and increased whole time by 0.06%. Neither improved both consistently. Keep 83cb332.
